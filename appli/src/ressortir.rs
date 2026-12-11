//! Ressortir un modèle : le réglage qu'une courbe justifie, puis une copie du GGUF où seul ce réglage change. Le métier
//! (la règle de choix, la copie, ses contrôles) est dans etabli-metier ; ici, ce qui touche à Windows (la place libre
//! du disque), au dossier de données et aux fichiers que l'utilisateur a désignés.
//!
//! L'interface n'est pas de confiance : le modèle et le dossier de destination doivent avoir été désignés par
//! l'utilisateur (fenêtre de Windows, dépôt), et une seule copie tourne à la fois.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use aria_coeur::fenetre::{Etat, fichiers, taches};
use aria_coeur::journal;
use etabli_metier::choix::{self, Choix};
use etabli_metier::copie::{self, Provenance, Resultat, Suivi};
use serde::Serialize;
use tauri::{AppHandle, State};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::PCWSTR;

use crate::commandes::tous_designes;
use crate::courbes;
use crate::mesurer::maintenant;

/// Une seule copie à la fois : elle prend tout le disque et sa mémoire tampon.
static EN_COURS: AtomicBool = AtomicBool::new(false);

/// Dit pourquoi une mise à jour doit attendre, ou rien : l'appli remplacée au milieu d'une copie la laisserait à moitié
/// écrite.
pub fn occupee(_app: &AppHandle) -> Option<String> {
    EN_COURS
        .load(Ordering::SeqCst)
        .then(|| "Une copie de modèle est en cours.".to_owned())
}

struct Occupation;

impl Occupation {
    fn prendre() -> Result<Self, String> {
        EN_COURS
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Self)
            .map_err(|_| "Une copie est déjà en cours.".to_owned())
    }
}

impl Drop for Occupation {
    fn drop(&mut self) {
        EN_COURS.store(false, Ordering::SeqCst);
    }
}

/// La place libre, en octets, que l'utilisateur peut encore remplir sur le disque de ce dossier.
#[allow(unsafe_code)]
fn place_libre(dossier: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let large: Vec<u16> = dossier.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut libre = 0u64;
    // SAFETY: `large` finit par un zéro et vit pendant tout l'appel ; `libre` est un u64 valide que Windows remplit.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(large.as_ptr()), Some(&raw mut libre), None, None) }
        .ok()
        .map(|()| libre)
}

/// Le modèle et le dossier de destination viennent de l'utilisateur, pas de l'interface.
fn verifier(app: &AppHandle, chemins: &[PathBuf], dossier: &Path) -> Result<(), String> {
    if !tous_designes(app, chemins) {
        return Err("Ce modèle n'a pas été désigné : ouvre-le d'abord dans « Inspecter ».".to_owned());
    }
    if !fichiers::accorde(app, dossier) {
        return Err("Ce dossier n'a pas été choisi : choisis-le avec « Choisir le dossier ».".to_owned());
    }
    Ok(())
}

/// Le réglage qu'une courbe gardée justifie : le plus rapide dont la justesse reste à moins de `marge` points de celle
/// du nombre d'experts du fichier (`natif`). Rien n'est écrit.
///
/// # Errors
/// Une courbe qui n'est plus dans les mesures gardées, une marge hors de 0 à 50, ou une courbe sans point au nombre
/// d'experts du fichier.
#[tauri::command(async)]
pub fn proposer_reglage(
    etat: State<'_, Etat>,
    date: String,
    natif: u32,
    marge: f64,
) -> Result<Choix, String> {
    let courbe = courbes::lire(&etat.dossier)
        .into_iter()
        .find(|c| c.date == date)
        .ok_or("Cette courbe n'est plus dans les mesures gardées : trace-la de nouveau.")?;
    choix::choisir(&courbe.points, natif, marge)
}

/// Ce que la copie écrirait, avant de rien écrire.
#[derive(Serialize)]
pub struct Apercu {
    pub cle: String,
    pub natif: u32,
    pub experts: u32,
    /// Les noms des fichiers qui seraient créés, la fiche comprise.
    pub fichiers: Vec<String>,
    /// La taille du modèle copié, en octets.
    pub octets: u64,
    /// La place libre qu'il faut, marge comprise.
    pub besoin: u64,
    /// La place libre du disque, si Windows la dit.
    pub place_libre: Option<u64>,
}

/// Vérifie la demande et dit ce que la copie écrirait.
///
/// # Errors
/// Un modèle ou un dossier non désigné, un modèle qui n'a pas de réglage à changer, un nombre d'experts qui ne change
/// rien ou que le fichier ne permet pas, ou un fichier de même nom déjà dans le dossier.
#[tauri::command(async)]
pub fn apercu_copie(
    app: AppHandle,
    chemins: Vec<PathBuf>,
    dossier: PathBuf,
    experts: u32,
) -> Result<Apercu, String> {
    verifier(&app, &chemins, &dossier)?;
    let prevu = copie::preparer(&chemins, &dossier, experts)?;
    let nom = |p: &Path| {
        p.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    };
    let mut noms: Vec<String> = prevu.parties.iter().map(|p| nom(&p.destination)).collect();
    noms.push(nom(&prevu.fiche));
    Ok(Apercu {
        cle: prevu.cle.clone(),
        natif: prevu.natif,
        experts: prevu.experts,
        fichiers: noms,
        octets: prevu.octets,
        besoin: prevu.besoin(),
        place_libre: place_libre(&dossier),
    })
}

struct SuiviCopie {
    tache: taches::Tache,
}

impl Suivi for SuiviCopie {
    fn avancer(&mut self, part: f64, detail: &str) {
        self.tache.avancer(Some(part), detail);
    }
    fn annulee(&self) -> bool {
        self.tache.annulee()
    }
}

/// La courbe d'où vient le choix, et la phrase qui l'explique, pour la fiche : celle de la règle si l'utilisateur l'a
/// suivie, sinon son choix à la main. La date que l'interface envoie n'entre dans la fiche que si une courbe gardée la
/// porte : jamais un texte libre.
fn origine_du_choix(
    etat: &Etat,
    date: Option<&str>,
    natif: u32,
    experts: u32,
    marge: f64,
) -> (Option<String>, Option<String>) {
    let Some(courbe) = date.and_then(|d| courbes::lire(&etat.dossier).into_iter().find(|c| c.date == d))
    else {
        return (None, None);
    };
    let raison = match choix::choisir(&courbe.points, natif, marge) {
        Ok(propose) if propose.experts == experts => propose.raison,
        _ => format!("Réglage choisi à la main sur la courbe : {experts} experts au lieu de {natif}."),
    };
    (Some(courbe.date), Some(raison))
}

/// Écrit la copie du modèle avec `experts` experts actifs, dans le dossier choisi. `None` si l'utilisateur annule ;
/// rien ne reste alors d'écrit.
///
/// # Errors
/// Un modèle ou un dossier non désigné, une copie déjà en cours, un disque trop juste, un fichier de même nom, ou une
/// écriture qui échoue.
// Sur un fil à part : la copie d'un grand modèle dure plusieurs minutes, la fenêtre reste utilisable.
#[tauri::command(async)]
pub fn ressortir_modele(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemins: Vec<PathBuf>,
    dossier: PathBuf,
    experts: u32,
    courbe: Option<String>,
    marge: f64,
) -> Result<Option<Resultat>, String> {
    verifier(&app, &chemins, &dossier)?;
    // Le disque occupé par la copie fausserait la vitesse d'une mesure en cours.
    if crate::mesurer::occupee(&app).is_some() {
        return Err("Une mesure est en cours : attends sa fin avant de copier un modèle.".to_owned());
    }
    let _occupation = Occupation::prendre()?;
    let prevu = copie::preparer(&chemins, &dossier, experts)?;
    let libre = place_libre(&dossier)
        .ok_or("La place libre de ce disque n'a pas pu être lue : la copie est refusée.")?;
    let (courbe, raison) = origine_du_choix(&etat, courbe.as_deref(), prevu.natif, experts, marge);
    let provenance = Provenance {
        date: maintenant(),
        courbe,
        raison,
        appli: format!("Aria Etabli {}", env!("CARGO_PKG_VERSION")),
    };
    let nom = chemins
        .first()
        .and_then(|c| c.file_name())
        .map_or_else(|| "modèle".to_owned(), |n| n.to_string_lossy().into_owned());
    let mut suivi = SuiviCopie {
        tache: taches::commencer(&app, "Copie du modèle"),
    };
    let issue = copie::copier(&prevu, libre, &provenance, &mut suivi);
    let (bilan, rendu) = match issue {
        Ok(Some(resultat)) => (
            format!(
                "{nom} : copie à {experts} experts au lieu de {}, {} fichier(s) écrit(s)",
                prevu.natif,
                resultat.fichiers.len()
            ),
            Ok(Some(resultat)),
        ),
        Ok(None) => (format!("{nom} : copie annulée, rien n'est resté"), Ok(None)),
        Err(erreur) => (format!("{nom} : copie refusée : {erreur}"), Err(erreur)),
    };
    journal::consigner(&etat.dossier, "copie", &bilan);
    suivi.tache.finir(match &rendu {
        Err(erreur) => Err(erreur.clone()),
        Ok(_) => Ok(bilan),
    });
    rendu
}

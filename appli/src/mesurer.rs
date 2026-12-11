//! Les commandes de mesure : les moteurs partagés installés, la série de vitesses, et ce que toute série partage
//! (réservation, carte graphique, serveur attaché à l'appli, fichier gardé). Le métier est dans la crate
//! etabli-metier ; ici, ce qui touche à Windows, au dossier commun et au dossier de données.

use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};

use aria_coeur::carte_graphique::{self, Declaration};
use aria_coeur::commun::Commun;
use aria_coeur::donnees::{Dossier, ecrire_entier};
use aria_coeur::fenetre::{Etat, taches};
use aria_coeur::journal;
use aria_coeur::mises_a_jour::{Version, ecrire_version};
use aria_coeur::moteurs::{self, Plage};
use etabli_metier::banc::{self, Demande, Serie, Suivi};
use etabli_metier::mesure::{Options, Resultat};
use serde::Serialize;
use tauri::{AppHandle, State};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::carte;
use crate::commandes::tous_designes;
use crate::processus::Attache;

/// Le nom d'Etabli dans les registres du dossier commun.
const APPLI: &str = "Aria-Etabli";
/// Les moteurs qu'Etabli sait piloter, avec la première version acceptée de la majeure.
const MOTEURS: [(&str, Version); 2] = [("llama-cpp", (1, 0, 0)), ("llama-prism", (0, 0, 0))];
const EXECUTABLE: &str = "llama-server.exe";

/// Une seule série à la fois : deux serveurs fausseraient les vitesses l'un de l'autre.
static EN_COURS: AtomicBool = AtomicBool::new(false);

/// Dit pourquoi une mise à jour doit attendre, ou rien.
pub fn occupee(_app: &AppHandle) -> Option<String> {
    EN_COURS
        .load(Ordering::SeqCst)
        .then(|| "Une mesure est en cours.".to_owned())
}

struct Reservation;

impl Reservation {
    fn prendre() -> Result<Self, String> {
        EN_COURS
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Self)
            .map_err(|_| "Une mesure est déjà en cours.".to_owned())
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        EN_COURS.store(false, Ordering::SeqCst);
    }
}

/// Un moteur partagé que la page propose.
#[derive(Serialize)]
pub struct MoteurInstalle {
    pub nom: String,
    pub version: String,
}

/// Les versions d'un moteur acceptées, installées et qui ont un serveur, avec leur exécutable.
fn installes(commun: &Commun) -> Vec<(MoteurInstalle, Version, PathBuf)> {
    MOTEURS
        .iter()
        .flat_map(|&(nom, minimum)| {
            let plage = Plage::majeure(minimum);
            moteurs::versions(commun, nom)
                .into_iter()
                .rev()
                .filter(move |v| plage.contient(*v))
                .filter_map(move |v| {
                    let version = ecrire_version(v);
                    let executable = commun.moteurs().join(nom).join(&version).join(EXECUTABLE);
                    executable.is_file().then(|| {
                        let moteur = MoteurInstalle {
                            nom: nom.to_owned(),
                            version,
                        };
                        (moteur, v, executable)
                    })
                })
        })
        .collect()
}

/// Les moteurs partagés installés qu'Etabli sait piloter.
///
/// # Errors
/// Le dossier commun est introuvable.
#[tauri::command(async)]
pub fn moteurs_installes() -> Result<Vec<MoteurInstalle>, String> {
    Ok(installes(&Commun::du_profil()?)
        .into_iter()
        .map(|(moteur, _, _)| moteur)
        .collect())
}

pub fn maintenant() -> String {
    OffsetDateTime::now_local()
        .unwrap_or_else(|_| OffsetDateTime::now_utc())
        .format(&Rfc3339)
        .unwrap_or_default()
}

pub struct SuiviFenetre {
    tache: taches::Tache,
    attache: Attache,
}

impl Suivi for SuiviFenetre {
    fn avancer(&mut self, part: f64, detail: &str) {
        self.tache.avancer(Some(part), detail);
    }
    fn annulee(&self) -> bool {
        self.tache.annulee()
    }
    fn confier(&mut self, enfant: &Child) -> Result<(), String> {
        self.attache.confier(enfant)
    }
    fn occupation_carte(&self) -> Option<u32> {
        carte::occupation()
    }
    fn maintenant(&self) -> String {
        maintenant()
    }
}

/// Une série rendue à la page, avec le fichier où elle est gardée.
#[derive(Serialize)]
pub struct SerieRendue<R> {
    #[serde(flatten)]
    pub serie: Serie<R>,
    pub fichier: Option<String>,
}

/// Ce qu'une série réserve avant de commencer, et rend en finissant.
pub struct Preparation {
    /// Les fichiers du modèle, la première partie d'abord.
    modele: Vec<PathBuf>,
    _reservation: Reservation,
    _declaration: Declaration,
    avertissements: Vec<String>,
    executable: PathBuf,
    moteur: MoteurInstalle,
    suivi: SuiviFenetre,
}

/// Vérifie le modèle et le moteur, réserve la carte, et ouvre la tâche.
pub fn preparer(
    app: &AppHandle,
    etat: &Etat,
    mut chemins: Vec<PathBuf>,
    moteur: &str,
    version: &str,
    libelle: &str,
) -> Result<Preparation, String> {
    if !tous_designes(app, &chemins) {
        return Err("Ce modèle n'a pas été désigné : ouvre-le d'abord dans « Inspecter ».".to_owned());
    }
    let commun = Commun::du_profil()?;
    // Le moteur vient de la liste des installés : l'interface ne donne jamais un chemin d'exécutable.
    let (choisi, numero, executable) = installes(&commun)
        .into_iter()
        .find(|(m, _, _)| m.nom == moteur && m.version == version)
        .ok_or("Ce moteur n'est pas installé dans le dossier commun.")?;
    // Une copie de modèle lit et écrit le disque pendant des minutes : elle fausserait la vitesse.
    if crate::ressortir::occupee(app).is_some() {
        return Err("Une copie de modèle est en cours : attends sa fin pour mesurer.".to_owned());
    }
    let reservation = Reservation::prendre()?;

    let avertissements = carte_graphique::autres(&commun, APPLI)
        .into_iter()
        .map(|o| {
            format!(
                "{} occupe déjà {} Mo de la carte graphique : les résultats peuvent s'en ressentir.",
                o.appli, o.mo
            )
        })
        .collect();
    // Dans un même dossier, les noms des parties se rangent dans leur ordre : la première vient en tête.
    chemins.sort();
    let mo = chemins
        .iter()
        .map(|c| std::fs::metadata(c).map_or(0, |m| m.len()))
        .fold(0u64, u64::saturating_add)
        / 1_000_000;
    let declaration = carte_graphique::declarer(&commun, APPLI, mo)?;
    if let Err(e) = moteurs::declarer_moteur(&commun, APPLI, &choisi.nom, numero) {
        journal::consigner(&etat.dossier, "mesure", &format!("moteur non déclaré : {e}"));
    }

    Ok(Preparation {
        modele: chemins,
        _reservation: reservation,
        _declaration: declaration,
        avertissements,
        executable,
        moteur: choisi,
        suivi: SuiviFenetre {
            tache: taches::commencer(app, libelle),
            attache: Attache::nouvelle()?,
        },
    })
}

/// Garde une série, avec sa configuration complète, dans `mesures\` du dossier de données.
fn garder<T: Serialize>(dossier: &Dossier, modele: &Path, genre: &str, serie: &T) -> Result<PathBuf, String> {
    let quand: String = maintenant()
        .chars()
        .take(19)
        .map(|c| if c == ':' { '-' } else { c })
        .collect();
    let nom: String = modele
        .file_stem()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    let mesures = dossier.racine().join("mesures");
    std::fs::create_dir_all(&mesures).map_err(|e| format!("Série non gardée : {e}."))?;
    let chemin = mesures.join(format!("{quand}-{genre}-{nom}.json"));
    let texte = serde_json::to_vec_pretty(serie).map_err(|e| format!("Série non gardée : {e}."))?;
    ecrire_entier(&chemin, &texte).map_err(|e| format!("Série non gardée : {e}."))?;
    Ok(chemin)
}

impl Preparation {
    /// Mène la série, la note au journal, la garde, et ferme la tâche.
    pub fn mener<R: Serialize>(
        self,
        etat: &Etat,
        genre: &str,
        options: Options,
        valeurs: Vec<u32>,
        serie: impl FnOnce(&Demande<'_>, &mut dyn Suivi) -> Result<Serie<R>, String>,
    ) -> Result<SerieRendue<R>, String> {
        let Preparation {
            modele,
            _reservation,
            _declaration,
            mut avertissements,
            executable,
            moteur,
            mut suivi,
        } = self;
        let demande = Demande {
            executable: &executable,
            modele: &modele,
            moteur_nom: &moteur.nom,
            moteur_version: &moteur.version,
            carte_graphique: carte::nom(),
            options,
            valeurs,
        };
        let mut serie = match serie(&demande, &mut suivi) {
            Ok(serie) => serie,
            Err(raison) => {
                suivi.tache.finir(Err(raison.clone()));
                return Err(raison);
            }
        };
        serie.avertissements.append(&mut avertissements);

        let premier = modele.first().map_or_else(|| Path::new(""), PathBuf::as_path);
        let nom = premier
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        // "genre" nomme aussi le fichier, sans accent ; le journal, lui, s'écrit en français.
        let libelle = if genre == "qualite" { "qualité" } else { genre };
        let bilan = format!(
            "{libelle} : {nom} avec {} {} : {} valeur(s){}",
            moteur.nom,
            moteur.version,
            serie.resultats.len(),
            if serie.annulee { ", annulée" } else { "" }
        );
        journal::consigner(&etat.dossier, "mesure", &bilan);
        let fichier = if serie.resultats.is_empty() {
            None
        } else {
            match garder(&etat.dossier, premier, genre, &serie) {
                Ok(chemin) => Some(chemin.display().to_string()),
                Err(e) => {
                    serie.avertissements.push(e);
                    None
                }
            }
        };
        suivi.tache.finir(match &serie.erreur {
            Some(erreur) => Err(erreur.clone()),
            None => Ok(bilan),
        });
        Ok(SerieRendue { serie, fichier })
    }
}

/// Mesure la vitesse d'un modèle que l'utilisateur a désigné, pour chaque nombre d'experts actifs demandé.
///
/// # Errors
/// Un modèle non désigné ou illisible, un moteur absent, des réglages hors bornes, ou une mesure déjà en cours.
// Sur un fil à part : une série dure plusieurs minutes, la fenêtre reste utilisable.
#[tauri::command(async)]
pub fn mesurer_vitesse(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemins: Vec<PathBuf>,
    moteur: String,
    version: String,
    options: Options,
    valeurs: Vec<u32>,
) -> Result<SerieRendue<Resultat>, String> {
    preparer(&app, &etat, chemins, &moteur, &version, "Mesure de vitesse")?.mener(
        &etat,
        "vitesse",
        options,
        valeurs,
        banc::mesurer,
    )
}

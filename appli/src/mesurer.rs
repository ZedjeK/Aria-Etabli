//! Les commandes de la mesure de vitesse : les moteurs partagés installés, et la série de mesures. Le métier est dans
//! la crate etabli-metier ; ici, ce qui touche à Windows, au dossier commun et au dossier de données.

use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};

use aria_coeur::carte_graphique;
use aria_coeur::commun::Commun;
use aria_coeur::donnees::{Dossier, ecrire_entier};
use aria_coeur::fenetre::{Etat, fichiers, taches};
use aria_coeur::journal;
use aria_coeur::mises_a_jour::{Version, ecrire_version};
use aria_coeur::moteurs::{self, Plage};
use etabli_metier::banc::{self, Demande, Serie, Suivi};
use etabli_metier::mesure::Options;
use serde::Serialize;
use tauri::{AppHandle, State};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::carte;
use crate::processus::Attache;

/// Le nom d'Etabli dans les registres du dossier commun.
const APPLI: &str = "Aria-Etabli";
/// Les moteurs qu'Etabli sait piloter, avec la première version acceptée de la majeure.
const MOTEURS: [(&str, Version); 2] = [("llama-cpp", (1, 0, 0)), ("llama-prism", (0, 0, 0))];
const EXECUTABLE: &str = "llama-server.exe";

/// Une seule mesure à la fois : deux serveurs fausseraient les vitesses l'un de l'autre.
static EN_COURS: AtomicBool = AtomicBool::new(false);

/// Dit pourquoi une mise à jour doit attendre, ou rien.
pub fn occupee(_app: &AppHandle) -> Option<String> {
    EN_COURS
        .load(Ordering::SeqCst)
        .then(|| "Une mesure de vitesse est en cours.".to_owned())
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

fn maintenant() -> String {
    OffsetDateTime::now_local()
        .unwrap_or_else(|_| OffsetDateTime::now_utc())
        .format(&Rfc3339)
        .unwrap_or_default()
}

struct SuiviFenetre {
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
pub struct SerieRendue {
    #[serde(flatten)]
    pub serie: Serie,
    pub fichier: Option<String>,
}

/// Garde la série, avec sa configuration complète, dans `mesures\` du dossier de données.
fn garder(dossier: &Dossier, modele: &Path, serie: &Serie) -> Result<PathBuf, String> {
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
    let chemin = mesures.join(format!("{quand}-{nom}.json"));
    let texte = serde_json::to_vec_pretty(serie).map_err(|e| format!("Série non gardée : {e}."))?;
    ecrire_entier(&chemin, &texte).map_err(|e| format!("Série non gardée : {e}."))?;
    Ok(chemin)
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
    chemin: PathBuf,
    moteur: String,
    version: String,
    options: Options,
    valeurs: Vec<u32>,
) -> Result<SerieRendue, String> {
    // L'interface n'est pas de confiance : seul un chemin choisi par l'utilisateur est lu.
    if !fichiers::accorde(&app, &chemin) {
        return Err("Ce modèle n'a pas été désigné : ouvre-le d'abord dans « Inspecter ».".to_owned());
    }
    let commun = Commun::du_profil()?;
    // Le moteur vient de la liste des installés : l'interface ne donne jamais un chemin d'exécutable.
    let (choisi, numero, executable) = installes(&commun)
        .into_iter()
        .find(|(m, _, _)| m.nom == moteur && m.version == version)
        .ok_or("Ce moteur n'est pas installé dans le dossier commun.")?;
    let _reservation = Reservation::prendre()?;

    let mut avertissements: Vec<String> = carte_graphique::autres(&commun, APPLI)
        .into_iter()
        .map(|o| {
            format!(
                "{} occupe déjà {} Mo de la carte graphique : les vitesses peuvent être faussées.",
                o.appli, o.mo
            )
        })
        .collect();
    let mo = std::fs::metadata(&chemin).map_or(0, |m| m.len() / 1_000_000);
    let _declaration = carte_graphique::declarer(&commun, APPLI, mo)?;
    if let Err(e) = moteurs::declarer_moteur(&commun, APPLI, &choisi.nom, numero) {
        journal::consigner(&etat.dossier, "mesure", &format!("moteur non déclaré : {e}"));
    }

    let mut suivi = SuiviFenetre {
        tache: taches::commencer(&app, "Mesure de vitesse"),
        attache: Attache::nouvelle()?,
    };
    let demande = Demande {
        executable: &executable,
        modele: &chemin,
        moteur_nom: &choisi.nom,
        moteur_version: &choisi.version,
        carte_graphique: carte::nom(),
        options,
        valeurs,
    };
    let issue = banc::mesurer(&demande, &mut suivi);
    let mut serie = match issue {
        Ok(serie) => serie,
        Err(raison) => {
            suivi.tache.finir(Err(raison.clone()));
            return Err(raison);
        }
    };
    serie.avertissements.append(&mut avertissements);

    let nom = chemin
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let bilan = format!(
        "{nom} avec {} {} : {} mesure(s){}",
        choisi.nom,
        choisi.version,
        serie.resultats.len(),
        if serie.annulee { ", annulée" } else { "" }
    );
    journal::consigner(&etat.dossier, "mesure", &bilan);
    let fichier = if serie.resultats.is_empty() {
        None
    } else {
        match garder(&etat.dossier, &chemin, &serie) {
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

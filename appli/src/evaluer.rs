//! La qualité des réponses : le jeu GSM8K (téléchargé seulement sur demande, vérifié) et la série d'évaluations.

use std::path::{Path, PathBuf};

use aria_coeur::fenetre::{Etat, taches};
use aria_coeur::journal;
use aria_coeur::telechargement::{self, Attendu};
use etabli_metier::banc;
use etabli_metier::mesure::Options;
use etabli_metier::qualite::{self, FICHIERS, FichierJeu, Mode, ResultatQualite};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::mesurer::{SerieRendue, preparer};

fn dossier_du_jeu(racine: &Path) -> PathBuf {
    racine.join("jeux").join("gsm8k")
}

fn attendu(f: &FichierJeu) -> Attendu {
    Attendu {
        adresse: f.adresse.to_owned(),
        taille: f.taille,
        sha256: f.sha256.to_owned(),
    }
}

/// Un fichier du jeu, et s'il est là et conforme.
#[derive(Serialize)]
pub struct EtatFichier {
    pub nom: &'static str,
    pub taille: u64,
    pub present: bool,
}

/// Ce que la page dit du jeu avant tout téléchargement.
#[derive(Serialize)]
pub struct EtatJeu {
    pub fichiers: Vec<EtatFichier>,
    pub dossier: String,
    pub commit: &'static str,
}

fn etat_du_jeu(racine: &Path) -> EtatJeu {
    let dossier = dossier_du_jeu(racine);
    EtatJeu {
        fichiers: FICHIERS
            .iter()
            .map(|f| EtatFichier {
                nom: f.nom,
                taille: f.taille,
                present: telechargement::verifier(&dossier.join(f.nom), &attendu(f)).is_ok(),
            })
            .collect(),
        dossier: dossier.display().to_string(),
        commit: qualite::COMMIT,
    }
}

/// Le jeu GSM8K est-il là ? Aucune connexion.
#[tauri::command(async)]
pub fn etat_jeu(etat: State<'_, Etat>) -> EtatJeu {
    etat_du_jeu(etat.dossier.racine())
}

/// Télécharge ce qui manque du jeu, sur demande de l'utilisateur. Chaque fichier n'est gardé que s'il a la taille et
/// l'empreinte attendues.
///
/// # Errors
/// La connexion échoue, l'utilisateur annule, ou un fichier reçu n'est pas celui attendu.
#[tauri::command(async)]
pub fn telecharger_jeu(app: AppHandle, etat: State<'_, Etat>) -> Result<EtatJeu, String> {
    let racine = etat.dossier.racine();
    let dossier = dossier_du_jeu(racine);
    let tache = taches::commencer(&app, "Téléchargement de GSM8K");
    for f in &FICHIERS {
        let cible = dossier.join(f.nom);
        if telechargement::verifier(&cible, &attendu(f)).is_ok() {
            continue;
        }
        let issue = telechargement::telecharger(
            &attendu(f),
            &cible,
            |recu, total| {
                let part = recu as f64 / total.max(1) as f64;
                tache.avancer(Some(part), f.nom);
            },
            || tache.annulee(),
        );
        if let Err(raison) = issue {
            journal::consigner(&etat.dossier, "jeu", &format!("{} : {raison}", f.nom));
            tache.finir(Err(raison.clone()));
            return Err(raison);
        }
        journal::consigner(
            &etat.dossier,
            "jeu",
            &format!("{} téléchargé depuis raw.githubusercontent.com et vérifié", f.nom),
        );
    }
    tache.finir(Ok("GSM8K prêt".to_owned()));
    Ok(etat_du_jeu(racine))
}

/// Ce que la page demande d'évaluer.
#[derive(Deserialize)]
pub struct Epreuve {
    /// Les nombres d'experts actifs ; vide pour un modèle dense.
    valeurs: Vec<u32>,
    questions: u32,
    mode: Mode,
}

/// Évalue la qualité d'un modèle désigné, sur les mêmes questions pour chaque nombre d'experts actifs.
///
/// # Errors
/// Le jeu absent ou abîmé, un modèle non désigné, un moteur absent, des réglages hors bornes, ou une mesure déjà en
/// cours.
#[tauri::command(async)]
pub fn mesurer_qualite(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemin: PathBuf,
    moteur: String,
    version: String,
    epreuve: Epreuve,
) -> Result<SerieRendue<ResultatQualite>, String> {
    let Epreuve {
        valeurs,
        questions,
        mode,
    } = epreuve;
    let dossier = dossier_du_jeu(etat.dossier.racine());
    // Un fichier modifié depuis le téléchargement fausserait les scores sans rien dire.
    if etat_du_jeu(etat.dossier.racine())
        .fichiers
        .iter()
        .any(|f| !f.present)
    {
        return Err("Le jeu GSM8K manque ou a changé : télécharge-le d'abord.".to_owned());
    }
    let (exemples, posees) = qualite::charger(&dossier, questions)?;
    // Les réglages par défaut du moteur, avec un contexte qui contient les exemples, la question et la réponse.
    let options = Options::default();
    preparer(
        &app,
        &etat,
        &chemin,
        &moteur,
        &version,
        "Évaluation de la qualité",
    )?
    .mener(&etat, &chemin, "qualite", options, valeurs, |demande, suivi| {
        banc::evaluer(demande, &exemples, &posees, mode, suivi)
    })
}

//! Les commandes de l'appli que l'interface peut appeler, en plus de celles du socle. Chacune doit aussi figurer
//! dans build.rs et dans capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.

use std::path::PathBuf;

use aria_coeur::fenetre::{Etat, fichiers};
use aria_coeur::journal;
use etabli_metier::{gguf, inspecteur};
use tauri::{AppHandle, State};

/// Inspecte un fichier GGUF que l'utilisateur a désigné (fenêtre « Ouvrir » ou dépôt). Lecture seule.
///
/// # Errors
/// Un fichier que l'utilisateur n'a pas désigné, ou qui n'est pas un GGUF lisible.
// Sur un fil à part : un fichier sur un disque lent ne fige pas la fenêtre.
#[tauri::command(async)]
pub fn inspecter(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemin: PathBuf,
) -> Result<inspecteur::Resume, String> {
    // L'interface n'est pas de confiance : seul un chemin choisi par l'utilisateur est lu.
    if !fichiers::accorde(&app, &chemin) {
        return Err(
            "Ce fichier n'a pas été désigné : choisis-le avec « Ouvrir un modèle » ou dépose-le sur la fenêtre."
                .to_owned(),
        );
    }
    let nom = chemin
        .file_name()
        .map_or_else(|| "fichier".to_owned(), |n| n.to_string_lossy().into_owned());
    match gguf::lire(&chemin) {
        Ok(fichier) => {
            let bilan = format!("{nom} : lu, {} tenseurs", fichier.tenseurs.len());
            journal::consigner(&etat.dossier, "inspection", &bilan);
            Ok(inspecteur::resumer(fichier, &chemin.display().to_string(), false))
        }
        Err(erreur) => {
            journal::consigner(&etat.dossier, "inspection", &format!("{nom} : refusé : {erreur}"));
            Err(erreur.to_string())
        }
    }
}

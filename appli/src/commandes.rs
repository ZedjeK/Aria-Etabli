//! Les commandes de l'appli que l'interface peut appeler, en plus de celles du socle. Chacune doit aussi figurer
//! dans build.rs et dans capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.

use std::path::PathBuf;

use aria_coeur::fenetre::{Etat, fichiers};
use aria_coeur::journal;
use etabli_metier::{inspecteur, parties};
use tauri::{AppHandle, State};

/// L'interface n'est pas de confiance : seuls des chemins que l'utilisateur a désignés sont lus, et il en faut au moins
/// un.
pub fn tous_designes(app: &AppHandle, chemins: &[PathBuf]) -> bool {
    !chemins.is_empty() && chemins.iter().all(|c| fichiers::accorde(app, c))
}

/// Inspecte un modèle GGUF que l'utilisateur a désigné (fenêtre « Ouvrir » ou dépôt) : un fichier, ou toutes les
/// parties d'un modèle découpé. Lecture seule.
///
/// # Errors
/// Un fichier que l'utilisateur n'a pas désigné ou qui n'est pas un GGUF lisible, ou des fichiers qui ne sont pas les
/// parties d'un même modèle.
// Sur un fil à part : un fichier sur un disque lent ne fige pas la fenêtre.
#[tauri::command(async)]
pub fn inspecter(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemins: Vec<PathBuf>,
) -> Result<inspecteur::Resume, String> {
    // Tous vérifiés avant d'en ouvrir un seul.
    if !tous_designes(&app, &chemins) {
        return Err(
            "Ce fichier n'a pas été désigné : choisis-le avec « Ouvrir un modèle » ou dépose-le sur la fenêtre."
                .to_owned(),
        );
    }
    let mut nom = chemins
        .first()
        .and_then(|c| c.file_name())
        .map_or_else(|| "fichier".to_owned(), |n| n.to_string_lossy().into_owned());
    if chemins.len() > 1 {
        nom = format!("{nom} et {} autre(s) fichier(s)", chemins.len() - 1);
    }
    match parties::lire(&chemins) {
        Ok(modele) => {
            let bilan = format!("{nom} : lu, {} tenseurs", modele.fichier.tenseurs.len());
            journal::consigner(&etat.dossier, "inspection", &bilan);
            let lus: Vec<String> = modele.chemins.iter().map(|c| c.display().to_string()).collect();
            let premier = lus.first().cloned().unwrap_or_default();
            let mut resume = inspecteur::resumer(modele.fichier, &premier, false);
            resume.fichier.parties = lus;
            Ok(resume)
        }
        Err(erreur) => {
            journal::consigner(&etat.dossier, "inspection", &format!("{nom} : refusé : {erreur}"));
            Err(erreur.to_string())
        }
    }
}

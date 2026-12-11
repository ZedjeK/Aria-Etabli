//! Les courbes qualité contre vitesse, relues des séries gardées dans `mesures\` du dossier de données. Lecture seule.

use std::fs;

use aria_coeur::donnees::Dossier;
use aria_coeur::fenetre::Etat;
use etabli_metier::courbes::{self, Courbe};
use tauri::State;

/// Les séries les plus récentes relues, au plus.
const MAX_SERIES: usize = 200;
/// Taille d'un fichier de série relu, au plus.
const TAILLE_MAX: u64 = 20 * 1024 * 1024;

/// Les courbes que les séries gardées permettent de tracer, la plus récente d'abord.
#[tauri::command(async)]
pub fn lister_courbes(etat: State<'_, Etat>) -> Vec<Courbe> {
    lire(&etat.dossier)
}

/// Les courbes des séries gardées dans le dossier de données.
pub fn lire(donnees: &Dossier) -> Vec<Courbe> {
    let dossier = donnees.racine().join("mesures");
    // Pas encore de dossier : pas encore de courbe.
    let Ok(entrees) = fs::read_dir(dossier) else {
        return Vec::new();
    };
    let mut fichiers: Vec<_> = entrees
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    // Les noms commencent par la date : le plus récent d'abord.
    fichiers.sort();
    fichiers.reverse();
    let series = fichiers
        .into_iter()
        .take(MAX_SERIES)
        .filter(|p| fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= TAILLE_MAX))
        .filter_map(|p| fs::read_to_string(p).ok())
        .filter_map(|texte| courbes::lire_serie(&texte))
        .collect();
    courbes::courbes(series)
}

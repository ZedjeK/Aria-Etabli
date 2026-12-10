//! Le métier d'Aria Etabli, sans fenêtre : la crate de l'appli et l'exemple `inspecter` s'en servent, et ses tests
//! tournent sans fenêtre. Elle lit les modèles et lance un llama-server pour les mesurer ; elle n'écrit aucun fichier.

pub mod banc;
pub mod courbes;
pub mod gguf;
pub mod inspecteur;
pub mod mesure;
pub mod parties;
pub mod qualite;
pub mod serveur;

#[cfg(test)]
mod essai;

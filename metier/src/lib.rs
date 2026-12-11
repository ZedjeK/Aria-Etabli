//! Le métier d'Aria Etabli, sans fenêtre : la crate de l'appli et l'exemple `inspecter` s'en servent, et ses tests
//! tournent sans fenêtre. Elle lit les modèles et lance un llama-server pour les mesurer. Une seule chose écrit un
//! fichier : [`copie`], qui ressort une copie d'un modèle dans un dossier que l'utilisateur désigne.

pub mod banc;
pub mod choix;
pub mod copie;
pub mod courbes;
pub mod gguf;
pub mod inspecteur;
pub mod mesure;
pub mod parties;
pub mod qualite;
pub mod serveur;

#[cfg(test)]
mod essai;

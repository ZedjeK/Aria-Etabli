//! Le métier d'Aria Etabli, sans fenêtre : la crate de l'appli et l'exemple `inspecter` s'en servent, et ses tests
//! tournent sur n'importe quel système. Elle ne fait que lire : aucun fichier n'est écrit.

pub mod gguf;
pub mod inspecteur;

#[cfg(test)]
mod essai;

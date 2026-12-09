//! Outil de développement, non livré : la synthèse d'un fichier GGUF en JSON, comme la fenêtre la reçoit.
//!
//!     cargo run -p etabli-metier --example inspecter -- modele.gguf [--tenseurs]

use std::io::Write;
use std::path::PathBuf;

use etabli_metier::{gguf, inspecteur};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut chemin = None;
    let mut avec_tenseurs = false;
    for argument in std::env::args_os().skip(1) {
        if argument == "--tenseurs" {
            avec_tenseurs = true;
        } else {
            chemin = Some(PathBuf::from(argument));
        }
    }
    let chemin = chemin.ok_or("usage : inspecter modele.gguf [--tenseurs]")?;
    let fichier = gguf::lire(&chemin)?;
    let resume = inspecteur::resumer(fichier, &chemin.display().to_string(), avec_tenseurs);
    let mut sortie = std::io::stdout().lock();
    serde_json::to_writer_pretty(&mut sortie, &resume)?;
    writeln!(sortie)?;
    Ok(())
}

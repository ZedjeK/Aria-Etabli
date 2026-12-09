//! Ce que `nvidia-smi` dit de la carte graphique. Sans carte NVIDIA, rien : la mesure se fait quand même.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Pas de fenêtre de console derrière l'appli.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Un champ de la première carte. L'outil est pris dans le dossier système, jamais cherché dans le `PATH`.
fn lire(champ: &str) -> Option<String> {
    let outil = PathBuf::from(std::env::var_os("SystemRoot")?)
        .join("System32")
        .join("nvidia-smi.exe");
    let sortie = Command::new(outil)
        .arg(format!("--query-gpu={champ}"))
        .arg("--format=csv,noheader,nounits")
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .filter(|s| s.status.success())?;
    let texte = String::from_utf8_lossy(&sortie.stdout);
    let ligne = texte.lines().next()?.trim();
    (!ligne.is_empty()).then(|| ligne.to_owned())
}

/// Le nom de la carte graphique.
pub fn nom() -> Option<String> {
    lire("name")
}

/// Son utilisation en ce moment, en %.
pub fn occupation() -> Option<u32> {
    lire("utilization.gpu")?.parse().ok()
}

//! Aria Etabli : l'exe Windows. Le socle (crate aria-coeur, fonction `fenetre`) prépare le dossier de données,
//! propose l'installation, ouvre la fenêtre Tauri et tient tout le contrat ; l'appli lui donne son identité et ses
//! propres commandes, listées dans build.rs. Le métier, sans fenêtre, est dans la crate etabli-metier.

// Pas de console derrière la fenêtre, sauf en débogage.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod carte;
mod commandes;
mod courbes;
mod evaluer;
mod mesurer;
mod processus;
mod ressortir;

use aria_coeur::fenetre::icone::EntreeMenu;
use aria_coeur::fenetre::{self, Appli};
use aria_coeur::identite::Identite;

/// La promesse de l'appli, en une phrase.
// Laissée sur une ligne quelle que soit sa longueur : init.ps1 y écrit une promesse de 200 caractères au plus, et
// rustfmt couperait la ligne au-delà de la largeur fixée par rustfmt.toml (issue #57).
#[rustfmt::skip]
const PROMESSE: &str = "Ouvre un modèle de langage local, change un réglage, et mesure ce que ça change.";

/// Ce que l'appli dit d'elle-même, rempli par init.ps1.
const IDENTITE: Identite = Identite {
    nom: "Etabli",
    promesse: PROMESSE,
    // La version de `[workspace.package]` dans Cargo.toml : celle de l'appli, pas celle du socle.
    version: env!("CARGO_PKG_VERSION"),
    en_fond: false,
};

/// Les lignes de l'appli dans le menu de l'icône de notification (appli en arrière-plan). À adapter : « Agir sans
/// ouvrir » (`EntreeMenu::agir`, fait par `Appli::sur_menu`) et « Aller à » (`EntreeMenu::aller_a`, une page de
/// l'interface). Voir socle/LISEZ-MOI.md du modèle, « Icône de notification : état et menu ».
const MENU_ICONE: &[EntreeMenu] = &[EntreeMenu::aller_a("accueil", "Accueil")];

// L'état de l'icône de notification, lui, vient de l'appli : à chaque changement de son métier (un service démarre,
// s'arrête, demande attention), elle appelle `fenetre::icone::changer`. Sans cet appel, l'icône reste délavée sur
// « Rien d'actif », même quand l'appli travaille.

/// Pourquoi une mise à jour doit attendre, ou rien.
fn occupee(app: &tauri::AppHandle) -> Option<String> {
    mesurer::occupee(app).or_else(|| ressortir::occupee(app))
}

fn main() {
    fenetre::lancer(
        IDENTITE,
        Appli::new(
            tauri::generate_context!(),
            tauri::generate_handler![
                commandes::inspecter,
                mesurer::moteurs_installes,
                mesurer::mesurer_vitesse,
                evaluer::etat_jeu,
                evaluer::telecharger_jeu,
                evaluer::mesurer_qualite,
                courbes::lister_courbes,
                ressortir::proposer_reglage,
                ressortir::apercu_copie,
                ressortir::ressortir_modele
            ],
        )
        .menu_icone(MENU_ICONE)
        // Pas de mise à jour au milieu d'une mesure ni d'une copie de modèle.
        .empecher_mise_a_jour(occupee),
    );
}

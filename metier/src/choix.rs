//! Le réglage à retenir d'une courbe : le nombre d'experts actifs le plus rapide dont la justesse reste proche de celle
//! du réglage d'origine.
//!
//! La règle est écrite ici, à part, pour se tester sans modèle ni disque : elle ne lit que les points d'une courbe. Elle
//! ne retient jamais plus d'experts que le fichier n'en annonce (le routeur n'a pas été entraîné pour cela), ni un point
//! dont les répétitions divergent (sa vitesse n'est pas fiable). Elle ne change rien : elle propose, l'utilisateur
//! tranche.

use serde::Serialize;

use crate::courbes::Point;

/// La baisse de justesse admise par défaut, en points de pourcentage.
pub const MARGE_DEFAUT: f64 = 5.0;

/// La plus grande marge qu'on peut demander : au-delà, la règle ne choisit plus rien.
pub const MARGE_MAX: f64 = 50.0;

/// Le réglage retenu, et ce qui le justifie.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Choix {
    /// Le nombre d'experts actifs retenu.
    pub experts: u32,
    /// Le nombre d'experts du fichier d'origine.
    pub natif: u32,
    /// Génération du point retenu, en jetons par seconde.
    pub vitesse: f64,
    /// Génération du réglage d'origine, en jetons par seconde.
    pub vitesse_natif: f64,
    /// Réponses justes du point retenu, en %.
    pub justesse: f64,
    /// Réponses justes du réglage d'origine, en %.
    pub justesse_natif: f64,
    /// La baisse de justesse admise, en points.
    pub marge: f64,
    /// Les points qui auraient pu l'être, écartés parce que leur vitesse est instable.
    pub ecartes: Vec<u32>,
    /// Une phrase pour l'utilisateur : ce qui est retenu, et pourquoi.
    pub raison: String,
}

/// Un nombre à `decimales` chiffres, avec la virgule française.
fn nombre(valeur: f64, decimales: usize) -> String {
    format!("{valeur:.decimales$}").replace('.', ",")
}

/// Choisit le réglage dans les points d'une courbe.
///
/// # Errors
/// Une marge hors de 0 à 50 points, ou une courbe qui n'a pas de point au nombre d'experts du fichier : sans lui, rien
/// ne dit ce que le réglage d'origine donne.
pub fn choisir(points: &[Point], natif: u32, marge: f64) -> Result<Choix, String> {
    if !(0.0..=MARGE_MAX).contains(&marge) {
        return Err(format!(
            "La marge doit être comprise entre 0 et {MARGE_MAX} points de justesse."
        ));
    }
    let Some(origine) = points.iter().find(|p| p.experts == natif) else {
        return Err(format!(
            "La courbe n'a pas de point à {natif} experts, le réglage d'origine du fichier : refais la série avec ce \
             nombre pour pouvoir comparer."
        ));
    };

    let plancher = origine.justesse - marge;
    let mut ecartes = Vec::new();
    let mut meilleur: Option<&Point> = None;
    for p in points
        .iter()
        .filter(|p| p.experts < natif && p.vitesse > origine.vitesse)
    {
        if p.justesse < plancher {
            continue;
        }
        if p.vitesse_etendue.is_some() {
            ecartes.push(p.experts);
            continue;
        }
        let mieux = meilleur
            .is_none_or(|m| p.vitesse > m.vitesse || (p.vitesse == m.vitesse && p.experts > m.experts));
        if mieux {
            meilleur = Some(p);
        }
    }
    ecartes.sort_unstable();

    let retenu = meilleur.unwrap_or(origine);
    let mut raison = if retenu.experts == natif {
        format!(
            "Garder les {natif} experts d'origine : aucun autre réglage n'est plus rapide en gardant la justesse à \
             moins de {} points de l'origine.",
            nombre(marge, 0)
        )
    } else {
        format!(
            "{} experts au lieu de {natif} : {} fois la vitesse ({} contre {} jetons par seconde), justesse {} % \
             contre {} % ({} points, marge de {}).",
            retenu.experts,
            nombre(retenu.vitesse / origine.vitesse, 2),
            nombre(retenu.vitesse, 1),
            nombre(origine.vitesse, 1),
            nombre(retenu.justesse, 0),
            nombre(origine.justesse, 0),
            nombre(retenu.justesse - origine.justesse, 0),
            nombre(marge, 0),
        )
    };
    if !ecartes.is_empty() {
        let liste: Vec<String> = ecartes.iter().map(u32::to_string).collect();
        raison.push_str(&format!(
            " Écarté pour une vitesse instable (répétitions qui divergent) : {} experts.",
            liste.join(", ")
        ));
    }
    if origine.vitesse_etendue.is_some() {
        raison.push_str(" La vitesse du réglage d'origine est elle-même instable : le gain est incertain.");
    }

    Ok(Choix {
        experts: retenu.experts,
        natif,
        vitesse: retenu.vitesse,
        vitesse_natif: origine.vitesse,
        justesse: retenu.justesse,
        justesse_natif: origine.justesse,
        marge,
        ecartes,
        raison,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(experts: u32, vitesse: f64, justesse: f64) -> Point {
        Point {
            experts,
            vitesse,
            vitesse_bas: vitesse - 1.0,
            vitesse_haut: vitesse + 1.0,
            vitesse_etendue: None,
            justesse,
            justesse_bas: justesse - 5.0,
            justesse_haut: justesse + 5.0,
        }
    }

    fn instable(experts: u32, vitesse: f64, justesse: f64) -> Point {
        Point {
            vitesse_etendue: Some((vitesse / 2.0, vitesse * 1.5)),
            ..point(experts, vitesse, justesse)
        }
    }

    #[test]
    fn retient_le_plus_rapide_dont_la_justesse_tient_dans_la_marge() {
        let points = [
            point(2, 120.0, 60.0),
            point(4, 100.0, 87.0),
            point(6, 85.0, 89.0),
            point(8, 70.0, 90.0),
        ];
        let choix = choisir(&points, 8, 5.0).unwrap();
        assert_eq!(choix.experts, 4);
        assert_eq!(choix.natif, 8);
        assert!((choix.vitesse - 100.0).abs() < f64::EPSILON);
        assert!((choix.justesse_natif - 90.0).abs() < f64::EPSILON);
    }

    #[test]
    fn une_marge_plus_serree_retient_un_point_plus_proche_de_l_origine() {
        let points = [point(4, 100.0, 87.0), point(6, 85.0, 89.0), point(8, 70.0, 90.0)];
        assert_eq!(choisir(&points, 8, 2.0).unwrap().experts, 6);
        assert_eq!(choisir(&points, 8, 0.0).unwrap().experts, 8);
    }

    #[test]
    fn la_justesse_exactement_a_la_marge_est_acceptee() {
        let points = [point(4, 100.0, 85.0), point(8, 70.0, 90.0)];
        assert_eq!(choisir(&points, 8, 5.0).unwrap().experts, 4);
    }

    #[test]
    fn garde_l_origine_quand_rien_n_est_plus_rapide_dans_la_marge() {
        let points = [point(2, 130.0, 40.0), point(8, 70.0, 90.0)];
        let choix = choisir(&points, 8, 5.0).unwrap();
        assert_eq!(choix.experts, 8);
        assert!(choix.raison.starts_with("Garder les 8 experts d'origine"));
    }

    #[test]
    fn ecarte_un_point_instable_et_le_dit() {
        let points = [
            instable(4, 140.0, 88.0),
            point(6, 85.0, 89.0),
            point(8, 70.0, 90.0),
        ];
        let choix = choisir(&points, 8, 5.0).unwrap();
        assert_eq!(choix.experts, 6);
        assert_eq!(choix.ecartes, [4]);
        assert!(choix.raison.contains("Écarté pour une vitesse instable"));
        assert!(choix.raison.contains("4 experts"));
    }

    #[test]
    fn un_point_instable_hors_de_la_marge_n_est_pas_signale() {
        let points = [instable(2, 140.0, 40.0), point(8, 70.0, 90.0)];
        assert!(choisir(&points, 8, 5.0).unwrap().ecartes.is_empty());
    }

    #[test]
    fn ne_retient_jamais_plus_d_experts_que_le_fichier() {
        let points = [point(8, 70.0, 90.0), point(12, 140.0, 91.0)];
        assert_eq!(choisir(&points, 8, 5.0).unwrap().experts, 8);
    }

    #[test]
    fn a_vitesse_egale_garde_le_plus_d_experts() {
        let points = [point(4, 100.0, 88.0), point(6, 100.0, 89.0), point(8, 70.0, 90.0)];
        assert_eq!(choisir(&points, 8, 5.0).unwrap().experts, 6);
    }

    #[test]
    fn sans_point_d_origine_la_courbe_ne_dit_rien() {
        let points = [point(4, 100.0, 88.0), point(6, 85.0, 89.0)];
        let refus = choisir(&points, 8, 5.0).unwrap_err();
        assert!(refus.contains("8 experts"), "{refus}");
    }

    #[test]
    fn refuse_une_marge_hors_limites() {
        let points = [point(8, 70.0, 90.0)];
        for marge in [-1.0, 50.5, f64::NAN, f64::INFINITY] {
            assert!(choisir(&points, 8, marge).is_err(), "marge {marge}");
        }
        assert!(choisir(&points, 8, 50.0).is_ok());
    }

    #[test]
    fn la_raison_donne_les_chiffres_en_francais() {
        let points = [point(6, 85.0, 86.0), point(8, 70.0, 90.0)];
        let raison = choisir(&points, 8, 5.0).unwrap().raison;
        assert_eq!(
            raison,
            "6 experts au lieu de 8 : 1,21 fois la vitesse (85,0 contre 70,0 jetons par seconde), justesse 86 % \
             contre 90 % (-4 points, marge de 5)."
        );
    }

    #[test]
    fn signale_une_vitesse_d_origine_instable() {
        let points = [point(6, 85.0, 86.0), instable(8, 70.0, 90.0)];
        assert!(
            choisir(&points, 8, 5.0)
                .unwrap()
                .raison
                .contains("elle-même instable")
        );
    }
}

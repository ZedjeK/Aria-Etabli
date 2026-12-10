//! Les courbes qualité contre vitesse, bâties des séries gardées dans `mesures\`.
//!
//! Une courbe n'associe qu'une série de vitesse et une série de qualité du même modèle, faites avec le même moteur sur
//! la même machine ; seuls les nombres d'experts présents dans les deux sont tracés. La recette qu'elle porte suffit à
//! la rejouer. Un fichier illisible ou d'une autre forme est ignoré : il ne bloque pas les autres.

use serde::Serialize;
use serde_json::Value;

use crate::mesure::Vitesse;
use crate::qualite::Mode;

/// Ce qui identifie le modèle mesuré, sans le relire en entier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Modele {
    pub fichier: String,
    pub taille_octets: u64,
    pub parametres: u64,
}

/// Le moteur et la machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Moteur {
    pub nom: String,
    pub version: String,
    pub build_info: Option<String>,
    pub carte_graphique: Option<String>,
}

/// Les réglages d'une série de vitesse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecetteVitesse {
    pub repetitions: u32,
    pub prompt: u32,
    pub generation: u32,
    pub couches_gpu: Option<u32>,
    pub experts_cpu: Option<u32>,
}

/// Les réglages d'une série de qualité.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecetteQualite {
    pub questions: u32,
    pub mode: Mode,
}

/// Une valeur mesurée pour un nombre d'experts, avec les bornes de son incertitude.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Valeur {
    experts: u32,
    valeur: f64,
    bas: f64,
    haut: f64,
    /// Répétitions la plus lente et la plus rapide d'une vitesse, quand elles divergent.
    etendue: Option<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
enum Genre {
    Vitesse(RecetteVitesse),
    Qualite(RecetteQualite),
}

/// Une série gardée, réduite à ce que les courbes utilisent.
#[derive(Debug, Clone, PartialEq)]
pub struct Serie {
    date: String,
    modele: Modele,
    moteur: Moteur,
    genre: Genre,
    valeurs: Vec<Valeur>,
}

fn texte(v: &Value, chemin: &str) -> Option<String> {
    v.pointer(chemin).and_then(Value::as_str).map(str::to_owned)
}

fn entier(v: &Value, chemin: &str) -> Option<u64> {
    v.pointer(chemin).and_then(Value::as_u64)
}

fn court(v: &Value, chemin: &str) -> Option<u32> {
    entier(v, chemin).and_then(|n| u32::try_from(n).ok())
}

fn reel(v: &Value, chemin: &str) -> Option<f64> {
    v.pointer(chemin)
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
}

/// L'étendue des répétitions d'une génération, si elle rend sa moyenne douteuse. Les séries gardées par la 0.1.0 ont
/// leurs répétitions : elles sont signalées comme les nouvelles.
fn etendue(resultat: &Value) -> Option<(f64, f64)> {
    let echantillons = resultat.pointer("/generation/echantillons")?.as_array()?;
    Vitesse::de(echantillons.iter().filter_map(Value::as_f64).collect()).divergence()
}

/// Lit une série gardée. `None` si le fichier n'en est pas une, ou s'il n'a rien à tracer (modèle dense).
#[must_use]
pub fn lire_serie(contenu: &str) -> Option<Serie> {
    let json: Value = serde_json::from_str(contenu).ok()?;
    let resultats = json.get("resultats")?.as_array()?;
    let premier = resultats.first()?;
    let c = premier.get("configuration")?;
    let modele = Modele {
        fichier: texte(c, "/modele/fichier")?,
        taille_octets: entier(c, "/modele/taille_octets")?,
        parametres: entier(c, "/modele/parametres")?,
    };
    let moteur = Moteur {
        nom: texte(c, "/moteur/nom")?,
        version: texte(c, "/moteur/version")?,
        build_info: texte(c, "/moteur/build_info"),
        carte_graphique: texte(c, "/moteur/carte_graphique"),
    };
    let genre = if premier.get("strict").is_some() {
        Genre::Qualite(RecetteQualite {
            questions: court(c, "/questions")?,
            mode: serde_json::from_value(c.pointer("/protocole/mode")?.clone()).ok()?,
        })
    } else {
        Genre::Vitesse(RecetteVitesse {
            repetitions: court(c, "/reglages/repetitions")?,
            prompt: court(c, "/reglages/prompt_jetons")?,
            generation: court(c, "/reglages/generation_jetons")?,
            couches_gpu: court(c, "/reglages/n_gpu_layers"),
            experts_cpu: court(c, "/reglages/n_cpu_moe"),
        })
    };
    let valeurs: Vec<Valeur> = resultats
        .iter()
        .filter_map(|r| {
            let experts = court(r, "/configuration/reglages/experts_actifs")?;
            let (valeur, bas, haut, etendue) = match genre {
                Genre::Qualite(_) => (
                    reel(r, "/strict/proportion")? * 100.0,
                    reel(r, "/strict/wilson_bas")? * 100.0,
                    reel(r, "/strict/wilson_haut")? * 100.0,
                    None,
                ),
                Genre::Vitesse(_) => {
                    let moyenne = reel(r, "/generation/moyenne")?;
                    let ecart = reel(r, "/generation/ecart_type")?;
                    (moyenne, moyenne - ecart, moyenne + ecart, etendue(r))
                }
            };
            Some(Valeur {
                experts,
                valeur,
                bas,
                haut,
                etendue,
            })
        })
        .collect();
    if valeurs.is_empty() {
        return None;
    }
    Some(Serie {
        date: texte(premier, "/date")?,
        modele,
        moteur,
        genre,
        valeurs,
    })
}

/// Un point de la courbe.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Point {
    pub experts: u32,
    /// Génération, en jetons par seconde.
    pub vitesse: f64,
    pub vitesse_bas: f64,
    pub vitesse_haut: f64,
    /// Répétitions la plus lente et la plus rapide, quand elles divergent trop pour que `vitesse` soit fiable.
    pub vitesse_etendue: Option<(f64, f64)>,
    /// Réponses justes, en %.
    pub justesse: f64,
    pub justesse_bas: f64,
    pub justesse_haut: f64,
}

/// Une courbe qualité contre vitesse, avec la recette qui la rejoue.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Courbe {
    /// Date de la série de qualité.
    pub date: String,
    pub date_vitesse: String,
    pub modele: Modele,
    pub moteur: Moteur,
    pub points: Vec<Point>,
    /// Les nombres d'experts tracés, dans l'ordre de la mesure de vitesse.
    pub valeurs: Vec<u32>,
    pub vitesse: RecetteVitesse,
    pub qualite: RecetteQualite,
}

fn associer(qualite: &Serie, vitesse: &Serie) -> Option<Courbe> {
    let (Genre::Qualite(recette_qualite), Genre::Vitesse(recette_vitesse)) = (&qualite.genre, &vitesse.genre)
    else {
        return None;
    };
    if qualite.modele != vitesse.modele || qualite.moteur != vitesse.moteur {
        return None;
    }
    let mut points: Vec<Point> = vitesse
        .valeurs
        .iter()
        .filter_map(|v| {
            let q = qualite.valeurs.iter().find(|q| q.experts == v.experts)?;
            Some(Point {
                experts: v.experts,
                vitesse: v.valeur,
                vitesse_bas: v.bas,
                vitesse_haut: v.haut,
                vitesse_etendue: v.etendue,
                justesse: q.valeur,
                justesse_bas: q.bas,
                justesse_haut: q.haut,
            })
        })
        .collect();
    if points.is_empty() {
        return None;
    }
    let valeurs = points.iter().map(|p| p.experts).collect();
    points.sort_by_key(|p| p.experts);
    Some(Courbe {
        date: qualite.date.clone(),
        date_vitesse: vitesse.date.clone(),
        modele: qualite.modele.clone(),
        moteur: qualite.moteur.clone(),
        points,
        valeurs,
        vitesse: recette_vitesse.clone(),
        qualite: recette_qualite.clone(),
    })
}

/// Une courbe par série de qualité, la plus récente d'abord, avec la série de vitesse compatible la plus proche avant
/// elle (ou, à défaut, la plus récente).
#[must_use]
pub fn courbes(mut series: Vec<Serie>) -> Vec<Courbe> {
    series.sort_by(|a, b| b.date.cmp(&a.date));
    let vitesses = |q: &Serie| {
        let avant = series.iter().filter(|v| v.date <= q.date);
        let apres = series.iter().filter(|v| v.date > q.date);
        avant.chain(apres).find_map(|v| associer(q, v))
    };
    series
        .iter()
        .filter(|s| matches!(s.genre, Genre::Qualite(_)))
        .filter_map(vitesses)
        .collect()
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use serde_json::json;

    use super::*;

    fn configuration(experts: u32, moteur: &str, fichier: &str) -> Value {
        json!({
            "modele": { "fichier": fichier, "taille_octets": 10, "parametres": 5 },
            "moteur": { "nom": moteur, "version": "1.0.0", "build_info": "b1", "carte_graphique": "c" },
            "reglages": { "experts_actifs": experts, "repetitions": 3, "prompt_jetons": 512,
                          "generation_jetons": 128, "n_gpu_layers": null, "n_cpu_moe": null },
            "questions": 20, "protocole": { "mode": "chat" }
        })
    }

    fn vitesse(date: &str, experts: &[u32], moteur: &str, fichier: &str) -> Serie {
        let resultats: Vec<Value> = experts
            .iter()
            .map(|&n| {
                json!({ "date": date, "configuration": configuration(n, moteur, fichier),
                        "generation": { "moyenne": 100.0 + f64::from(n), "ecart_type": 2.0 } })
            })
            .collect();
        lire_serie(&json!({ "resultats": resultats }).to_string()).unwrap()
    }

    fn qualite(date: &str, experts: &[u32], moteur: &str, fichier: &str) -> Serie {
        let resultats: Vec<Value> = experts
            .iter()
            .map(|&n| {
                json!({ "date": date, "configuration": configuration(n, moteur, fichier),
                        "strict": { "proportion": 0.5, "wilson_bas": 0.3, "wilson_haut": 0.7 } })
            })
            .collect();
        lire_serie(&json!({ "resultats": resultats }).to_string()).unwrap()
    }

    #[test]
    fn une_courbe_joint_les_experts_communs_avec_leur_recette() {
        let series = vec![
            vitesse("2026-01-01", &[8, 4, 2], "llama-cpp", "m.gguf"),
            qualite("2026-01-02", &[4, 8, 12], "llama-cpp", "m.gguf"),
        ];
        let c = &courbes(series)[0];
        assert_eq!(c.valeurs, [8, 4]);
        assert_eq!(c.points.iter().map(|p| p.experts).collect::<Vec<_>>(), [4, 8]);
        let p = &c.points[0];
        assert!((p.vitesse - 104.0).abs() < 1e-9 && (p.vitesse_bas - 102.0).abs() < 1e-9);
        assert!((p.justesse - 50.0).abs() < 1e-9 && (p.justesse_haut - 70.0).abs() < 1e-9);
        assert_eq!((c.vitesse.repetitions, c.qualite.questions), (3, 20));
        assert_eq!(c.qualite.mode, Mode::Chat);
    }

    #[test]
    fn une_vitesse_aux_repetitions_effondrees_porte_son_etendue() {
        let serie = |experts: u32, echantillons: Value| {
            json!({ "date": "d", "configuration": configuration(experts, "llama-cpp", "m.gguf"),
                    "generation": { "moyenne": 55.8, "ecart_type": 31.6, "echantillons": echantillons } })
        };
        let vitesse = lire_serie(
            &json!({ "resultats": [serie(8, json!([83.0, 84.0, 82.0])), serie(12, json!([74.7, 73.5, 19.3]))] })
                .to_string(),
        )
        .unwrap();
        let c = &courbes(vec![vitesse, qualite("e", &[8, 12], "llama-cpp", "m.gguf")])[0];
        assert_eq!(c.points[0].vitesse_etendue, None);
        assert_eq!(c.points[1].vitesse_etendue, Some((19.3, 74.7)));
    }

    #[test]
    fn on_n_associe_ni_un_autre_modele_ni_un_autre_moteur() {
        let series = vec![
            vitesse("2026-01-01", &[8], "llama-prism", "m.gguf"),
            vitesse("2026-01-01", &[8], "llama-cpp", "autre.gguf"),
            qualite("2026-01-02", &[8], "llama-cpp", "m.gguf"),
        ];
        assert!(courbes(series).is_empty());
    }

    #[test]
    fn la_vitesse_choisie_est_la_plus_proche_avant_la_qualite() {
        let series = vec![
            vitesse("2026-01-01", &[8], "llama-cpp", "m.gguf"),
            vitesse("2026-01-03", &[8], "llama-cpp", "m.gguf"),
            qualite("2026-01-02", &[8], "llama-cpp", "m.gguf"),
            qualite("2026-01-04", &[8], "llama-cpp", "m.gguf"),
        ];
        let c = courbes(series);
        assert_eq!(c.len(), 2);
        assert_eq!(
            (c[0].date.as_str(), c[0].date_vitesse.as_str()),
            ("2026-01-04", "2026-01-03")
        );
        assert_eq!(c[1].date_vitesse, "2026-01-01");
    }

    #[test]
    fn un_fichier_etranger_ou_sans_experts_est_ignore() {
        assert!(lire_serie("pas du json").is_none());
        assert!(lire_serie(r#"{"resultats": []}"#).is_none());
        assert!(lire_serie(r#"{"resultats": [{"configuration": {}}]}"#).is_none());
        let mut dense = configuration(1, "llama-cpp", "m.gguf");
        dense["reglages"]["experts_actifs"] = Value::Null;
        let serie = json!({ "resultats": [{ "date": "d", "configuration": dense,
                            "generation": { "moyenne": 1.0, "ecart_type": 0.0 } }] });
        assert!(lire_serie(&serie.to_string()).is_none());
    }
}

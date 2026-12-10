//! Ce qu'est une mesure : ses réglages, sa configuration complète, ses résultats, et la règle qui interdit de comparer
//! l'incomparable. Une vitesse en jetons par seconde ne veut rien dire seule : elle dépend de la quantification, des
//! couches sur la carte, du contexte, du moteur et du matériel.

use serde::{Deserialize, Serialize};

/// Nombre de valeurs d'experts mesurées en une fois, au plus.
pub const MAX_VALEURS: usize = 32;
/// Graine envoyée à chaque requête.
pub const GRAINE: u32 = 1;
const FLASH_ATTN: [&str; 3] = ["on", "off", "auto"];
/// Écart entre la répétition la plus lente et la plus rapide, rapporté à la plus rapide, au-delà duquel la moyenne ne
/// dit plus rien. Les répétitions saines relevées s'écartent de 17 % au plus, les effondrées de 74 % et plus.
const ECART_SUSPECT: f64 = 0.25;

/// Les réglages d'une mesure. Un champ absent laisse le moteur choisir.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// Couches sur la carte graphique (`-ngl`).
    pub couches_gpu: Option<u32>,
    /// Couches dont les experts restent sur le processeur (`-ncmoe`).
    pub experts_cpu: Option<u32>,
    /// Taille du contexte, qui doit contenir le prompt et la génération.
    pub contexte: u32,
    /// Jetons de prompt de chaque requête.
    pub prompt: u32,
    /// Jetons générés par requête.
    pub generation: u32,
    /// Requêtes mesurées.
    pub repetitions: u32,
    /// Requêtes faites avant, et ignorées.
    pub echauffement: u32,
    /// « on », « off » ou « auto ».
    pub flash_attn: Option<String>,
    /// Fils du processeur.
    pub threads: Option<u32>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            couches_gpu: None,
            experts_cpu: None,
            contexte: 4096,
            prompt: 512,
            generation: 128,
            repetitions: 3,
            echauffement: 1,
            flash_attn: None,
            threads: None,
        }
    }
}

fn borne(nom: &str, valeur: u32, bas: u32, haut: u32) -> Result<(), String> {
    if (bas..=haut).contains(&valeur) {
        return Ok(());
    }
    Err(format!(
        "{nom} doit être entre {bas} et {haut} (reçu : {valeur})."
    ))
}

impl Options {
    /// Vérifie tout avant de lancer le moindre serveur.
    ///
    /// # Errors
    /// Une valeur hors bornes, ou un contexte trop petit pour le prompt et la génération.
    pub fn verifier(&self) -> Result<(), String> {
        borne(
            "Les couches sur la carte",
            self.couches_gpu.unwrap_or(0),
            0,
            10_000,
        )?;
        borne(
            "Les experts sur le processeur",
            self.experts_cpu.unwrap_or(0),
            0,
            10_000,
        )?;
        borne("Le contexte", self.contexte, 64, 1_000_000)?;
        borne("Le nombre de jetons de prompt", self.prompt, 1, 500_000)?;
        borne("Le nombre de jetons à générer", self.generation, 1, 100_000)?;
        borne("Le nombre de répétitions", self.repetitions, 1, 100)?;
        borne("Le nombre de requêtes d'échauffement", self.echauffement, 0, 10)?;
        borne("Le nombre de fils", self.threads.unwrap_or(1), 1, 1024)?;
        let minimum = self.prompt + self.generation + 16;
        if self.contexte < minimum {
            return Err(format!(
                "Le contexte ({}) doit contenir le prompt et la génération : au moins {minimum}.",
                self.contexte
            ));
        }
        if let Some(flash) = &self.flash_attn
            && !FLASH_ATTN.contains(&flash.as_str())
        {
            return Err("La flash attention vaut « on », « off » ou « auto ».".to_owned());
        }
        Ok(())
    }
}

/// Les valeurs d'experts actifs demandées, sans doublon, dans l'ordre donné.
///
/// # Errors
/// Aucune valeur, trop de valeurs, ou une valeur hors de 1 à `totaux`.
pub fn valeurs_valides(valeurs: &[u32], totaux: i64) -> Result<Vec<u32>, String> {
    if valeurs.is_empty() {
        return Err("Donne au moins un nombre d'experts actifs.".to_owned());
    }
    if valeurs.len() > MAX_VALEURS {
        return Err(format!("Au plus {MAX_VALEURS} valeurs à la fois."));
    }
    let mut gardees = Vec::new();
    for &valeur in valeurs {
        if valeur == 0 || i64::from(valeur) > totaux {
            return Err(format!(
                "Un nombre d'experts actifs va de 1 à {totaux}, le nombre d'experts du fichier (reçu : {valeur})."
            ));
        }
        if !gardees.contains(&valeur) {
            gardees.push(valeur);
        }
    }
    Ok(gardees)
}

/// Ce que la configuration retient du modèle, d'après l'inspecteur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModeleDecrit {
    pub fichier: String,
    pub taille_octets: u64,
    pub architecture: Option<String>,
    pub quantification: Option<String>,
    pub types_de_tenseurs: Vec<String>,
    pub parametres: u64,
}

/// Le moteur et la machine qui ont mesuré.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MoteurDecrit {
    pub nom: String,
    pub version: String,
    pub build_info: Option<String>,
    pub carte_graphique: Option<String>,
    pub systeme: String,
}

/// Les réglages réellement employés.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReglagesEmployes {
    /// Absent pour un modèle dense : rien n'est surchargé.
    pub experts_actifs: Option<u32>,
    pub experts_actifs_fichier: Option<i64>,
    pub experts_totaux: Option<i64>,
    pub cle_experts: Option<String>,
    pub n_gpu_layers: Option<u32>,
    pub n_cpu_moe: Option<u32>,
    pub contexte: u32,
    pub prompt_jetons: u32,
    pub generation_jetons: u32,
    pub repetitions: u32,
    pub echauffement: u32,
    pub flash_attn: Option<String>,
    pub threads: Option<u32>,
    pub temperature: u32,
    pub graine: u32,
    pub cache_prompt: bool,
    pub ignore_eos: bool,
    pub emplacements: u32,
}

/// Tout ce qui doit être identique pour que deux vitesses se comparent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Configuration {
    pub modele: ModeleDecrit,
    pub moteur: MoteurDecrit,
    pub reglages: ReglagesEmployes,
}

/// Une vitesse, en jetons par seconde.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Vitesse {
    pub moyenne: f64,
    /// Écart-type d'échantillon ; nul avec une seule requête.
    pub ecart_type: f64,
    pub echantillons: Vec<f64>,
}

impl Vitesse {
    /// La moyenne et l'écart-type de ces échantillons.
    #[must_use]
    pub fn de(echantillons: Vec<f64>) -> Self {
        let nombre = echantillons.len() as f64;
        let moyenne = if echantillons.is_empty() {
            0.0
        } else {
            echantillons.iter().sum::<f64>() / nombre
        };
        let ecart_type = if echantillons.len() < 2 {
            0.0
        } else {
            let carres: f64 = echantillons.iter().map(|x| (x - moyenne).powi(2)).sum();
            (carres / (nombre - 1.0)).sqrt()
        };
        Self {
            moyenne,
            ecart_type,
            echantillons,
        }
    }

    /// La répétition la plus lente et la plus rapide, si elles s'écartent trop pour que la moyenne les représente.
    #[must_use]
    pub fn divergence(&self) -> Option<(f64, f64)> {
        let bas = self.echantillons.iter().copied().reduce(f64::min)?;
        let haut = self.echantillons.iter().copied().reduce(f64::max)?;
        (haut - bas > haut * ECART_SUSPECT).then_some((bas, haut))
    }
}

/// La mesure d'une valeur d'experts actifs.
#[derive(Debug, Clone, Serialize)]
pub struct Resultat {
    pub date: String,
    pub configuration: Configuration,
    /// Lecture du prompt.
    pub lecture: Vitesse,
    pub generation: Vitesse,
    /// Jetons de prompt que le serveur dit avoir lus.
    pub jetons_lus: u64,
    /// Utilisation de la carte graphique avant de charger le modèle, en %.
    pub occupation_gpu_avant: Option<u32>,
    pub avertissements: Vec<String>,
}

/// Refuse de mettre côte à côte des mesures qui diffèrent par autre chose que le nombre d'experts actifs.
///
/// # Errors
/// La configuration qui diffère, avec le champ en cause.
pub fn verifier_comparables(resultats: &[Resultat]) -> Result<(), String> {
    let sans_experts = |r: &Resultat| {
        let mut c = r.configuration.clone();
        c.reglages.experts_actifs = None;
        c
    };
    let Some(reference) = resultats.first().map(sans_experts) else {
        return Ok(());
    };
    for autre in resultats.iter().skip(1).map(sans_experts) {
        if autre != reference {
            let champ = if autre.modele != reference.modele {
                "le modèle"
            } else if autre.moteur != reference.moteur {
                "le moteur ou la machine"
            } else {
                "les réglages"
            };
            return Err(format!(
                "Ces mesures ne sont pas comparables : {champ} a changé entre deux d'entre elles."
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod essais {
    use super::*;

    /// Un résultat de test, pour une valeur d'experts actifs.
    pub fn resultat(experts: u32) -> Resultat {
        Resultat {
            date: "2026-01-01T00:00:00Z".to_owned(),
            configuration: Configuration {
                modele: ModeleDecrit {
                    fichier: "m.gguf".to_owned(),
                    taille_octets: 1,
                    architecture: Some("zzz".to_owned()),
                    quantification: None,
                    types_de_tenseurs: vec!["F32".to_owned()],
                    parametres: 1,
                },
                moteur: MoteurDecrit {
                    nom: "llama-cpp".to_owned(),
                    version: "1.0.0".to_owned(),
                    build_info: None,
                    carte_graphique: None,
                    systeme: "essai".to_owned(),
                },
                reglages: ReglagesEmployes {
                    experts_actifs: Some(experts),
                    experts_actifs_fichier: Some(8),
                    experts_totaux: Some(128),
                    cle_experts: Some("zzz.expert_used_count".to_owned()),
                    n_gpu_layers: None,
                    n_cpu_moe: None,
                    contexte: 4096,
                    prompt_jetons: 512,
                    generation_jetons: 128,
                    repetitions: 3,
                    echauffement: 1,
                    flash_attn: None,
                    threads: None,
                    temperature: 0,
                    graine: GRAINE,
                    cache_prompt: false,
                    ignore_eos: true,
                    emplacements: 1,
                },
            },
            lecture: Vitesse::de(vec![100.0]),
            generation: Vitesse::de(vec![50.0]),
            jetons_lus: 512,
            occupation_gpu_avant: None,
            avertissements: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_valeurs_hors_bornes_sont_refusees_avant_tout_lancement() {
        assert!(Options::default().verifier().is_ok());
        let petit = Options {
            contexte: 600,
            ..Options::default()
        };
        assert!(petit.verifier().unwrap_err().contains("au moins 656"));
        let flash = Options {
            flash_attn: Some("peut-être".to_owned()),
            ..Options::default()
        };
        assert!(flash.verifier().is_err());
        let zero = Options {
            repetitions: 0,
            ..Options::default()
        };
        assert!(zero.verifier().is_err());
    }

    #[test]
    fn les_experts_demandes_restent_dans_ceux_du_fichier() {
        assert_eq!(valeurs_valides(&[8, 4, 8], 128).unwrap(), [8, 4]);
        assert!(valeurs_valides(&[], 128).is_err());
        assert!(valeurs_valides(&[0], 128).is_err());
        assert!(valeurs_valides(&[129], 128).unwrap_err().contains("128"));
        assert!(valeurs_valides(&[1; 33], 128).is_err());
    }

    #[test]
    fn la_moyenne_et_l_ecart_type_sont_ceux_d_un_echantillon() {
        let v = Vitesse::de(vec![2.0, 4.0, 6.0]);
        assert!((v.moyenne - 4.0).abs() < 1e-9 && (v.ecart_type - 2.0).abs() < 1e-9);
        assert!(Vitesse::de(vec![5.0]).ecart_type.abs() < 1e-9);
    }

    #[test]
    fn des_repetitions_qui_s_ecartent_de_plus_d_un_quart_sont_signalees() {
        // Relevés réels : un effondrement parmi trois, puis deux.
        assert_eq!(
            Vitesse::de(vec![74.7, 73.5, 19.3]).divergence(),
            Some((19.3, 74.7))
        );
        assert_eq!(Vitesse::de(vec![3.4, 3.4, 61.8]).divergence(), Some((3.4, 61.8)));
        // Relevés sains, dont la lecture la plus dispersée.
        assert_eq!(Vitesse::de(vec![79.4, 72.3, 74.3]).divergence(), None);
        assert_eq!(Vitesse::de(vec![2052.5, 2090.9, 1728.3]).divergence(), None);
        assert_eq!(Vitesse::de(vec![5.0]).divergence(), None);
        assert_eq!(Vitesse::de(Vec::new()).divergence(), None);
    }

    #[test]
    fn seules_les_mesures_de_meme_configuration_se_comparent() {
        let (a, b) = (essais::resultat(4), essais::resultat(8));
        assert!(verifier_comparables(&[a.clone(), b.clone()]).is_ok());
        let mut autre = b;
        autre.configuration.reglages.contexte = 8192;
        let erreur = verifier_comparables(&[a.clone(), autre]).unwrap_err();
        assert!(erreur.contains("réglages"));
        let mut moteur = essais::resultat(8);
        moteur.configuration.moteur.version = "2.0.0".to_owned();
        assert!(verifier_comparables(&[a, moteur]).unwrap_err().contains("moteur"));
    }
}

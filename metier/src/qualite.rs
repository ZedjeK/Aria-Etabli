//! La qualité des réponses : le jeu GSM8K et le protocole de la tâche `gsm8k` de lm-evaluation-harness (5 exemples,
//! filtres `strict-match` et `flexible-extract`, intervalle de Wilson à 95 %), reproduits sans ses dépendances.
//!
//! Deux façons de poser les questions : en conversation, avec le gabarit de chat du modèle (les exemples en tours
//! précédents, comme `--apply_chat_template --fewshot_as_multiturn` de lm-eval), ou en complétion brute.
//!
//! Une différence assumée : lm-eval tire ses 5 exemples au hasard, Etabli prend les 5 premiers pour que la mesure se
//! rejoue à l'identique. Les scores d'Etabli ne se comparent donc pas aux scores publiés.
//!
//! Ce module ne fait ni réseau ni appel au serveur : il décrit le jeu, bâtit les prompts, note et chiffre l'incertitude.

use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::mesure::{ModeleDecrit, MoteurDecrit};

const NB_EXEMPLES: usize = 5;
/// Questions du jeu de test.
pub const QUESTIONS_MAX: u32 = 1319;
/// La génération s'arrête sur l'une de ces chaînes.
pub const ARRETS: [&str; 3] = ["Question:", "</s>", "<|im_end|>"];
/// Défaut de lm-eval pour une génération.
pub const MAX_JETONS: u32 = 256;
/// En conversation, un modèle d'instruction développe davantage : coupé à 256, il perdrait sa réponse finale.
pub const MAX_JETONS_CHAT: u32 = 512;
/// Graine envoyée à chaque question.
pub const GRAINE: u32 = 1234;
const INVALIDE: &str = "[invalid]";
/// Quantile de la loi normale pour un intervalle de confiance à 95 %.
const Z_95: f64 = 1.959_963_984_540_054;
/// Taille maximale d'un fichier du jeu lu en mémoire.
const TAILLE_MAX_JEU: u64 = 16 * 1024 * 1024;

/// Le dépôt d'origine d'OpenAI (licence MIT, archivé), figé à son dernier commit.
pub const COMMIT: &str = "3101c7d5072418e28b9008a6636bde82a006892c";

/// Un fichier du jeu : d'où il vient, et à quoi on le reconnaît.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FichierJeu {
    pub nom: &'static str,
    pub taille: u64,
    pub sha256: &'static str,
    pub adresse: &'static str,
}

/// Les questions de test et les exemples d'entraînement de GSM8K.
pub const FICHIERS: [FichierJeu; 2] = [
    FichierJeu {
        nom: "test.jsonl",
        taille: 749_738,
        sha256: "3730d312f6e3440559ace48831e51066acaca737f6eabec99bccb9e4b3c39d14",
        adresse: "https://raw.githubusercontent.com/openai/grade-school-math/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data/test.jsonl",
    },
    FichierJeu {
        nom: "train.jsonl",
        taille: 4_166_206,
        sha256: "17f347dc51477c50d4efb83959dbb7c56297aba886e5544ee2aaed3024813465",
        adresse: "https://raw.githubusercontent.com/openai/grade-school-math/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data/train.jsonl",
    },
];

/// La façon de poser les questions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Avec le gabarit de chat du modèle, réflexion coupée.
    Chat,
    /// Le texte tel quel, sans gabarit, comme lm-evaluation-harness par défaut.
    Brut,
}

/// Le protocole, gardé avec chaque mesure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Protocole {
    pub jeu: &'static str,
    pub commit: &'static str,
    pub empreintes: [&'static str; 2],
    pub mode: Mode,
    pub exemples: &'static str,
    pub format: &'static str,
    pub arrets: &'static [&'static str],
    pub jetons_max: u32,
    pub temperature: u32,
    pub graine: u32,
}

/// Le protocole d'Etabli pour cette façon de questionner.
#[must_use]
pub fn protocole(mode: Mode) -> Protocole {
    let (arrets, jetons_max): (&'static [&'static str], u32) = match mode {
        Mode::Chat => (&[], MAX_JETONS_CHAT),
        Mode::Brut => (&ARRETS, MAX_JETONS),
    };
    Protocole {
        jeu: "gsm8k",
        commit: COMMIT,
        empreintes: [FICHIERS[0].sha256, FICHIERS[1].sha256],
        mode,
        exemples: "les 5 premiers de train.jsonl",
        format: "Question: {question}\nAnswer:",
        arrets,
        jetons_max,
        temperature: 0,
        graine: GRAINE,
    }
}

/// Les messages d'une question en conversation : chaque exemple est un tour déjà joué, puis vient la question.
#[must_use]
pub fn messages(exemples: &[Question], question: &str) -> serde_json::Value {
    let demande =
        |q: &str| serde_json::json!({ "role": "user", "content": format!("Question: {q}\nAnswer:") });
    let mut tours = Vec::new();
    for e in exemples {
        tours.push(demande(&e.question));
        tours.push(serde_json::json!({ "role": "assistant", "content": e.answer }));
    }
    tours.push(demande(question));
    serde_json::Value::Array(tours)
}
/// Une question du jeu.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Question {
    pub question: String,
    /// Le raisonnement complet, qui se termine par « #### nombre ».
    pub answer: String,
}

/// Lit des questions, une ligne JSON par question, au plus `nombre`.
///
/// # Errors
/// Une ligne qui n'a pas la forme attendue, avec son numéro.
pub fn lire_jsonl(texte: &str, nombre: usize) -> Result<Vec<Question>, String> {
    texte
        .lines()
        .take(nombre)
        .enumerate()
        .map(|(rang, ligne)| {
            serde_json::from_str::<Question>(ligne)
                .ok()
                .filter(|q| q.answer.contains("#### "))
                .ok_or_else(|| {
                    format!(
                        "Ligne {} : ce n'est pas une question avec sa réponse « … #### nombre ».",
                        rang + 1
                    )
                })
        })
        .collect()
}

fn lire_fichier(chemin: &Path) -> Result<String, String> {
    let nom = chemin
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let taille = fs::metadata(chemin)
        .map_err(|_| format!("Le fichier {nom} du jeu n'est pas là : télécharge GSM8K d'abord."))?
        .len();
    if taille > TAILLE_MAX_JEU {
        return Err(format!(
            "Le fichier {nom} est bien trop gros pour être celui du jeu."
        ));
    }
    fs::read_to_string(chemin).map_err(|e| format!("Impossible de lire {nom} : {e}."))
}

/// Les 5 exemples et les `nombre` premières questions de test, lus dans le dossier du jeu. L'empreinte des fichiers se
/// vérifie avant (`FICHIERS`).
///
/// # Errors
/// Un nombre de questions hors de 1 à 1319, un fichier absent, abîmé ou trop court.
pub fn charger(dossier: &Path, nombre: u32) -> Result<(Vec<Question>, Vec<Question>), String> {
    if !(1..=QUESTIONS_MAX).contains(&nombre) {
        return Err(format!(
            "Le nombre de questions va de 1 à {QUESTIONS_MAX} (reçu : {nombre})."
        ));
    }
    let [test, train] = FICHIERS;
    let exemples = lire_jsonl(&lire_fichier(&dossier.join(train.nom))?, NB_EXEMPLES)?;
    let questions = lire_jsonl(&lire_fichier(&dossier.join(test.nom))?, nombre as usize)?;
    if exemples.len() < NB_EXEMPLES || questions.len() < nombre as usize {
        return Err("Le jeu GSM8K est plus court que prévu : fichier incomplet.".to_owned());
    }
    Ok((exemples, questions))
}

/// Les exemples (question, « Answer: », raisonnement complet) séparés par une ligne vide, puis la question posée.
#[must_use]
pub fn construire_prompt(exemples: &[Question], question: &str) -> String {
    let mut prompt = String::new();
    for e in exemples {
        prompt.push_str(&format!("Question: {}\nAnswer: {}\n\n", e.question, e.answer));
    }
    prompt.push_str(&format!("Question: {question}\nAnswer:"));
    prompt
}

// Des motifs constants : leur compilation est vérifiée par les tests.
static STRICT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"#### (\-?[0-9\.\,]+)").ok());
static FLEXIBLE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(-?[$0-9.,]{2,})|(-?[0-9]+)").ok());
/// Retirés de la réponse extraite comme de la bonne réponse.
static A_IGNORER: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [r",", r"\$", r"(?s).*#### ", r"\.$"]
        .iter()
        .filter_map(|motif| Regex::new(motif).ok())
        .collect()
});

/// Le nombre qui suit le premier « #### », ou « [invalid] ».
#[must_use]
pub fn extraire_strict(texte: &str) -> String {
    STRICT
        .as_ref()
        .and_then(|r| r.captures(texte))
        .and_then(|c| c.get(1))
        .map_or_else(|| INVALIDE.to_owned(), |m| m.as_str().trim().to_owned())
}

/// Le dernier nombre du texte, ou « [invalid] ».
#[must_use]
pub fn extraire_flexible(texte: &str) -> String {
    FLEXIBLE
        .as_ref()
        .and_then(|r| r.find_iter(texte).last())
        .map_or_else(|| INVALIDE.to_owned(), |m| m.as_str().trim().to_owned())
}

fn normaliser(texte: &str) -> String {
    A_IGNORER
        .iter()
        .fold(texte.to_owned(), |t, motif| {
            motif.replace_all(&t, "").into_owned()
        })
        .to_lowercase()
}

/// La note d'une génération par les deux filtres.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Note {
    pub strict: bool,
    pub flexible: bool,
    pub extrait_strict: String,
    pub extrait_flexible: String,
    pub attendu: String,
}

/// Note une génération ; `reponse_attendue` est le raisonnement complet du jeu.
#[must_use]
pub fn noter(texte: &str, reponse_attendue: &str) -> Note {
    let attendu = normaliser(reponse_attendue);
    let (strict, flexible) = (extraire_strict(texte), extraire_flexible(texte));
    Note {
        strict: normaliser(&strict) == attendu,
        flexible: normaliser(&flexible) == attendu,
        extrait_strict: strict,
        extrait_flexible: flexible,
        attendu,
    }
}

/// Une proportion de bonnes réponses, avec son intervalle de Wilson à 95 %.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Score {
    pub bonnes: u32,
    pub total: u32,
    pub proportion: f64,
    pub wilson_bas: f64,
    pub wilson_haut: f64,
}

/// Le score de `bonnes` réponses sur `total`. `None` pour une proportion qui n'existe pas.
#[must_use]
pub fn score(bonnes: u32, total: u32) -> Option<Score> {
    if total == 0 || bonnes > total {
        return None;
    }
    let (n, z) = (f64::from(total), Z_95);
    let p = f64::from(bonnes) / n;
    let denominateur = 1.0 + z * z / n;
    let centre = (p + z * z / (2.0 * n)) / denominateur;
    let demi = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / denominateur;
    Some(Score {
        bonnes,
        total,
        proportion: p,
        wilson_bas: (centre - demi).max(0.0),
        wilson_haut: (centre + demi).min(1.0),
    })
}

/// Une question posée, sa réponse et sa note.
#[derive(Debug, Clone, Serialize)]
pub struct Reponse {
    /// Rang dans le fichier de test, à partir de 1.
    pub numero: u32,
    #[serde(flatten)]
    pub note: Note,
    pub texte: String,
}

/// Les réglages réellement employés pour une évaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReglagesQualite {
    /// Absent pour un modèle dense : rien n'est surchargé.
    pub experts_actifs: Option<u32>,
    pub experts_actifs_fichier: Option<i64>,
    pub experts_totaux: Option<i64>,
    pub cle_experts: Option<String>,
    pub n_gpu_layers: Option<u32>,
    pub n_cpu_moe: Option<u32>,
    pub contexte: u32,
    pub flash_attn: Option<String>,
    pub threads: Option<u32>,
    pub cache_prompt: bool,
    pub emplacements: u32,
}

/// Tout ce qui doit être identique pour que deux scores se comparent, hors le nombre d'experts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConfigurationQualite {
    pub modele: ModeleDecrit,
    pub moteur: MoteurDecrit,
    pub reglages: ReglagesQualite,
    pub protocole: Protocole,
    pub questions: u32,
}

/// La qualité mesurée pour un nombre d'experts actifs.
#[derive(Debug, Clone, Serialize)]
pub struct ResultatQualite {
    pub date: String,
    pub configuration: ConfigurationQualite,
    pub strict: Score,
    pub flexible: Score,
    pub reponses: Vec<Reponse>,
    /// Le modèle a produit une réflexion alors qu'elle était coupée.
    pub reflexion: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    const BONNE: &str = "Il en reste 9 chez lui. Donc 9 x 2 = 18. #### 18";

    #[test]
    fn les_deux_filtres_extraient_comme_lm_eval() {
        let cas = [
            (" Il reste 9. 9 x 2 = 18. #### 18", "18", "18"),
            (" #### 70,000", "70,000", "70,000"),
            (" donc #### -5", "-5", "-5"),
            (" #### 18 et ensuite 20", "18", "20"),
            (" le total est 50 puis 12 puis 7", INVALIDE, "7"),
            (" la réponse est $50.", INVALIDE, "$50."),
            (" aucune réponse chiffrée ici", INVALIDE, INVALIDE),
            ("", INVALIDE, INVALIDE),
            (" #### abc", INVALIDE, INVALIDE),
            (" ####18", INVALIDE, "18"),
            (" a #### 3.5 b #### 4", "3.5", "4"),
        ];
        for (texte, strict, flexible) in cas {
            assert_eq!(extraire_strict(texte), strict, "strict : {texte}");
            assert_eq!(extraire_flexible(texte), flexible, "flexible : {texte}");
        }
    }

    #[test]
    fn la_note_compare_apres_normalisation() {
        let cas = [
            (" #### 18", true, true),
            (" donc 18.", false, true),
            (" #### 18 et le reste 20", true, false),
            (" #### 20", false, false),
            (" 18,000", false, false),
        ];
        for (texte, strict, flexible) in cas {
            let note = noter(texte, BONNE);
            assert_eq!((note.strict, note.flexible), (strict, flexible), "{texte}");
            assert_eq!(note.attendu, "18");
        }
        let grand = "Beaucoup de calcul. #### 70000";
        assert!(noter(" #### 70,000", grand).strict);
        assert!(noter(" cela fait $70,000.", grand).flexible);
    }

    #[test]
    fn le_prompt_a_le_format_de_lm_eval() {
        let exemple = Question {
            question: "Combien font 1 et 1 ?".to_owned(),
            answer: "1 + 1 = 2. #### 2".to_owned(),
        };
        assert_eq!(
            construire_prompt(&[exemple], "Et 3 et 3 ?"),
            "Question: Combien font 1 et 1 ?\nAnswer: 1 + 1 = 2. #### 2\n\nQuestion: Et 3 et 3 ?\nAnswer:"
        );
    }

    #[test]
    fn en_conversation_les_exemples_sont_des_tours_deja_joues() {
        let exemple = Question {
            question: "1 et 1 ?".to_owned(),
            answer: "2. #### 2".to_owned(),
        };
        let m = messages(&[exemple], "3 et 3 ?");
        assert_eq!(m.as_array().map(Vec::len), Some(3));
        assert_eq!(m[1]["role"], "assistant");
        assert_eq!(m[1]["content"], "2. #### 2");
        assert_eq!(m[2]["content"], "Question: 3 et 3 ?\nAnswer:");
        assert_ne!(protocole(Mode::Chat), protocole(Mode::Brut));
        assert!(protocole(Mode::Chat).arrets.is_empty());
    }

    #[test]
    fn une_ligne_mal_formee_est_refusee_avec_son_numero() {
        let bonne = r##"{"question": "q", "answer": "a #### 1"}"##;
        assert_eq!(lire_jsonl(&format!("{bonne}\n{bonne}"), 9).unwrap().len(), 2);
        assert_eq!(lire_jsonl(&format!("{bonne}\n{bonne}"), 1).unwrap().len(), 1);
        for mauvaise in [
            "pas du json",
            r#"{"question": "q"}"#,
            r#"{"question": "q", "answer": "sans"}"#,
            "",
        ] {
            let erreur = lire_jsonl(&format!("{bonne}\n{mauvaise}\n{bonne}"), 9).unwrap_err();
            assert!(erreur.starts_with("Ligne 2"), "{erreur}");
        }
    }

    #[test]
    fn charger_prend_les_premiers_et_refuse_le_reste() {
        let dossier = std::env::temp_dir().join(format!("etabli-jeu-{}", std::process::id()));
        fs::create_dir_all(&dossier).unwrap();
        let lignes = |n: usize| {
            (1..=n)
                .map(|i| format!("{{\"question\": \"{i} ?\", \"answer\": \"x #### {i}\"}}\n"))
                .collect::<String>()
        };
        assert!(charger(&dossier, 3).unwrap_err().contains("télécharge"));
        fs::write(dossier.join("train.jsonl"), lignes(7)).unwrap();
        fs::write(dossier.join("test.jsonl"), lignes(4)).unwrap();
        let (exemples, questions) = charger(&dossier, 3).unwrap();
        assert_eq!((exemples.len(), questions.len()), (5, 3));
        assert_eq!(questions[0].question, "1 ?");
        assert!(charger(&dossier, 5).unwrap_err().contains("plus court"));
        assert!(charger(&dossier, 0).is_err() && charger(&dossier, 1320).is_err());
        fs::remove_dir_all(&dossier).unwrap();
    }

    #[test]
    fn wilson_donne_les_valeurs_de_reference() {
        let arrondi = |x: f64| (x * 1000.0).round() / 1000.0;
        let s = score(10, 20).unwrap();
        assert_eq!((arrondi(s.wilson_bas), arrondi(s.wilson_haut)), (0.299, 0.701));
        let s = score(1, 20).unwrap();
        assert_eq!((arrondi(s.wilson_bas), arrondi(s.wilson_haut)), (0.009, 0.236));
        assert!(score(0, 20).unwrap().wilson_bas.abs() < 1e-12);
        assert!((score(20, 20).unwrap().wilson_haut - 1.0).abs() < 1e-12);
        assert!(score(0, 0).is_none() && score(11, 10).is_none());
    }

    #[test]
    fn le_jeu_est_fige_sur_un_commit_et_ses_empreintes() {
        for f in FICHIERS {
            assert!(
                f.adresse
                    .starts_with("https://raw.githubusercontent.com/openai/grade-school-math/")
            );
            assert!(f.adresse.contains(COMMIT) && f.adresse.ends_with(f.nom));
            assert_eq!(f.sha256.len(), 64);
        }
        assert!(A_IGNORER.len() == 4 && STRICT.is_some() && FLEXIBLE.is_some());
    }
}

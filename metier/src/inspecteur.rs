//! La synthèse d'un fichier GGUF : ce que le fichier dit, rien de deviné.
//!
//! Les clés propres à une architecture (blocs, experts, contexte) portent son nom en préfixe, par exemple
//! `qwen35.block_count` : ce préfixe est lu dans `general.architecture`, et chaque valeur donne la clé d'où elle vient.

use std::cmp::Reverse;
use std::collections::BTreeSet;

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use crate::gguf::{Fichier, Tenseur, Valeur};

/// Tout ce que l'inspecteur dit d'un fichier.
#[derive(Debug, Serialize)]
pub struct Resume {
    pub fichier: InfosFichier,
    pub general: General,
    pub architecture: Architecture,
    pub experts: Experts,
    pub tokenizer: Tokenizer,
    pub tenseurs: Tenseurs,
    pub blocs: Blocs,
    /// Toutes les clés, dans l'ordre du fichier.
    pub metadonnees: Metadonnees,
    /// Ce qu'il faut savoir avant de croire les chiffres.
    pub avertissements: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub liste_tenseurs: Option<Vec<UnTenseur>>,
}

#[derive(Debug, Serialize)]
pub struct InfosFichier {
    /// Le fichier ouvert ; pour un modèle découpé réuni, sa première partie.
    pub chemin: String,
    /// Tous les fichiers lus, la première partie d'abord ; un seul hors modèle découpé réuni.
    pub parties: Vec<String>,
    pub taille_octets: u64,
    pub version_gguf: u32,
    pub alignement: u64,
    pub debut_donnees: u64,
}

#[derive(Debug, Serialize)]
pub struct General {
    pub nom: Option<Valeur>,
    pub architecture: Option<String>,
    pub prefixe_des_cles: Option<String>,
    pub etiquette_de_taille: Option<Valeur>,
    pub type_de_fichier: Option<TypeDeFichier>,
}

/// La quantification annoncée par `general.file_type`.
#[derive(Debug, Serialize)]
pub struct TypeDeFichier {
    pub id: i64,
    pub nom: String,
}

/// Un nombre lu dans le fichier, avec la clé d'où il vient.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Indique {
    pub valeur: Option<i64>,
    pub cle: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Architecture {
    pub blocs: Indique,
    pub contexte: Indique,
    pub dimension_embedding: Indique,
}

#[derive(Debug, Serialize)]
pub struct Experts {
    /// Mélange d'experts : le fichier annonce des experts.
    pub moe: bool,
    pub totaux: Indique,
    pub actifs: Indique,
    pub partages: Indique,
}

#[derive(Debug, Serialize)]
pub struct Tokenizer {
    pub modele: Option<String>,
    pub taille_vocabulaire: Option<u64>,
    pub template_de_chat: Template,
}

#[derive(Debug, Serialize)]
pub struct Template {
    pub present: bool,
    pub caracteres: usize,
    pub autres_modeles: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Tenseurs {
    pub nombre: usize,
    pub parametres: u64,
    pub octets: u64,
    pub octets_exacts: bool,
    pub bits_par_poids: Option<f64>,
    pub par_type: Vec<LigneType>,
}

#[derive(Debug, Serialize)]
pub struct LigneType {
    #[serde(rename = "type")]
    pub nom: String,
    pub id: u32,
    pub nombre: usize,
    pub parametres: u64,
    pub octets: u64,
    pub exacts: bool,
    pub bits_par_poids: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Blocs {
    pub nombre_dans_les_tenseurs: usize,
    /// Les blocs regroupés par ensemble de tenseurs identique.
    pub classes: Vec<Classe>,
    pub hors_blocs: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Classe {
    pub blocs: String,
    pub nombre: usize,
    pub tenseurs: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct UnTenseur {
    pub nom: String,
    #[serde(rename = "type")]
    pub type_nom: String,
    pub dimensions: Vec<u64>,
    pub octets: u64,
    pub octets_exacts: bool,
}

/// Les clés et leurs valeurs, rendues en objet JSON dans l'ordre du fichier.
#[derive(Debug)]
pub struct Metadonnees(pub Vec<(String, Valeur)>);

impl Serialize for Metadonnees {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut objet = s.serialize_map(Some(self.0.len()))?;
        for (cle, valeur) in &self.0 {
            objet.serialize_entry(cle, valeur)?;
        }
        objet.end()
    }
}

/// Les noms de `general.file_type` : table du paquet officiel gguf 0.19.0, sans les préfixes `MOSTLY_` et `ALL_`.
fn nom_du_type_de_fichier(id: i64) -> String {
    let nom = match id {
        0 => "F32",
        1 => "F16",
        2 => "Q4_0",
        3 => "Q4_1",
        7 => "Q8_0",
        8 => "Q5_0",
        9 => "Q5_1",
        10 => "Q2_K",
        11 => "Q3_K_S",
        12 => "Q3_K_M",
        13 => "Q3_K_L",
        14 => "Q4_K_S",
        15 => "Q4_K_M",
        16 => "Q5_K_S",
        17 => "Q5_K_M",
        18 => "Q6_K",
        19 => "IQ2_XXS",
        20 => "IQ2_XS",
        21 => "Q2_K_S",
        22 => "IQ3_XS",
        23 => "IQ3_XXS",
        24 => "IQ1_S",
        25 => "IQ4_NL",
        26 => "IQ3_S",
        27 => "IQ3_M",
        28 => "IQ2_S",
        29 => "IQ2_M",
        30 => "IQ4_XS",
        31 => "IQ1_M",
        32 => "BF16",
        36 => "TQ1_0",
        37 => "TQ2_0",
        38 => "MXFP4_MOE",
        39 => "NVFP4",
        40 => "Q1_0",
        1024 => "GUESSED",
        _ => return format!("inconnu({id})"),
    };
    nom.to_owned()
}

/// Trois décimales, la moitié allant au chiffre pair (3,0625 donne 3,062) ; rien sans paramètres.
fn bits_par_poids(octets: u64, parametres: u64) -> Option<f64> {
    if parametres == 0 {
        return None;
    }
    // Perte de précision sans effet sur un rapport arrondi à trois décimales.
    let rapport = octets as f64 * 8.0 / parametres as f64;
    // Le formatage arrondit sur la valeur exacte, ce qu'un « fois mille, arrondi » ne fait pas.
    format!("{rapport:.3}").parse().ok()
}

fn par_type(tenseurs: &[Tenseur]) -> Vec<LigneType> {
    let mut lignes: Vec<LigneType> = Vec::new();
    for t in tenseurs {
        let rang = lignes.iter().position(|l| l.id == t.type_tenseur);
        let rang = rang.unwrap_or_else(|| {
            lignes.push(LigneType {
                nom: t.type_nom(),
                id: t.type_tenseur,
                nombre: 0,
                parametres: 0,
                octets: 0,
                exacts: true,
                bits_par_poids: None,
            });
            lignes.len() - 1
        });
        if let Some(ligne) = lignes.get_mut(rang) {
            ligne.nombre += 1;
            ligne.parametres = ligne.parametres.saturating_add(t.elements);
            ligne.octets = ligne.octets.saturating_add(t.octets);
            ligne.exacts &= t.octets_exacts;
        }
    }
    for ligne in &mut lignes {
        ligne.bits_par_poids = bits_par_poids(ligne.octets, ligne.parametres);
    }
    lignes.sort_by_key(|l| Reverse(l.octets));
    lignes
}

fn sans_suffixe(nom: &str) -> &str {
    nom.strip_suffix(".weight")
        .or_else(|| nom.strip_suffix(".bias"))
        .unwrap_or(nom)
}

/// `blk.12.attn_q.weight` donne (12, `attn_q.weight`).
fn bloc(nom: &str) -> Option<(u64, &str)> {
    let (numero, reste) = nom.strip_prefix("blk.")?.split_once('.')?;
    if reste.is_empty() || !numero.bytes().all(|o| o.is_ascii_digit()) {
        return None;
    }
    Some((numero.parse().ok()?, reste))
}

/// [0, 1, 2, 4, 5, 7] devient « 0-2, 4-5, 7 ». Les numéros arrivent triés et sans doublon.
fn plages(numeros: &[u64]) -> String {
    let mut morceaux: Vec<(u64, u64)> = Vec::new();
    for &n in numeros {
        match morceaux.last_mut() {
            Some((_, fin)) if fin.checked_add(1) == Some(n) => *fin = n,
            _ => morceaux.push((n, n)),
        }
    }
    morceaux
        .iter()
        .map(|&(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") })
        .collect::<Vec<_>>()
        .join(", ")
}

fn blocs(tenseurs: &[Tenseur]) -> Blocs {
    let mut par_bloc = std::collections::BTreeMap::<u64, BTreeSet<&str>>::new();
    let mut hors_blocs = BTreeSet::new();
    for t in tenseurs {
        match bloc(&t.nom) {
            Some((numero, reste)) => {
                par_bloc.entry(numero).or_default().insert(sans_suffixe(reste));
            }
            None => {
                hors_blocs.insert(sans_suffixe(&t.nom));
            }
        }
    }
    // Dans l'ordre du premier bloc de chaque classe : les numéros sont parcourus dans l'ordre.
    let mut classes: Vec<(&BTreeSet<&str>, Vec<u64>)> = Vec::new();
    for (&numero, noms) in &par_bloc {
        match classes.iter_mut().find(|(signature, _)| *signature == noms) {
            Some((_, numeros)) => numeros.push(numero),
            None => classes.push((noms, vec![numero])),
        }
    }
    Blocs {
        nombre_dans_les_tenseurs: par_bloc.len(),
        classes: classes
            .into_iter()
            .map(|(noms, numeros)| Classe {
                blocs: plages(&numeros),
                nombre: numeros.len(),
                tenseurs: noms.iter().map(|&n| n.to_owned()).collect(),
            })
            .collect(),
        hors_blocs: hors_blocs.into_iter().map(str::to_owned).collect(),
    }
}

/// Le nombre de parties annoncé, quand seul un fichier d'un modèle découpé a été lu : rien sinon, ni quand toutes les
/// parties ont été réunies par [`crate::parties`].
pub(crate) fn partie_isolee(fichier: &Fichier) -> Option<i64> {
    fichier
        .valeur("split.count")
        .and_then(Valeur::entier)
        .filter(|&n| n > 1 && fichier.parties == 1)
}

/// Une partie isolée d'un modèle découpé (`split.count` > 1) : ses totaux ne sont pas ceux du modèle.
/// llama.cpp met les métadonnées dans la première partie ; les suivantes n'ont que leurs tenseurs.
fn decoupage(fichier: &Fichier) -> Option<String> {
    let parties = partie_isolee(fichier)?;
    let entier = |cle: &str| fichier.valeur(cle).and_then(Valeur::entier);
    // `split.no` compte à partir de zéro.
    let numero = entier("split.no").filter(|n| (0..parties).contains(n));
    let partie = numero.map_or_else(String::new, |n| format!(" (la partie {})", n + 1));
    let decrits = fichier.tenseurs.len();
    let tenseurs = entier("split.tensors.count")
        .filter(|&total| usize::try_from(total).is_ok_and(|total| total >= decrits))
        .map_or_else(String::new, |total| {
            format!(" Il décrit {decrits} tenseurs sur {total}.")
        });
    let renvoi = if numero.is_some_and(|n| n > 0) {
        " L'architecture, les experts et le template sont dans la première partie : ouvre-la pour les voir."
    } else {
        ""
    };
    Some(format!(
        "Modèle découpé en {parties} fichiers : seul celui que tu as ouvert{partie} est lu. Les paramètres, le poids, \
         les types de tenseurs et les blocs ne comptent que lui, pas le modèle entier.{tenseurs} Pour les totaux du modèle \
         entier, sélectionne ou dépose toutes ses parties ensemble.{renvoi}"
    ))
}

/// La synthèse d'un fichier lu. `chemin` est repris tel quel dans le résultat.
#[must_use]
pub fn resumer(fichier: Fichier, chemin: &str, avec_tenseurs: bool) -> Resume {
    let decoupe = decoupage(&fichier);
    let est_decoupe = decoupe.is_some();
    // En tête : il change la lecture de tout ce qui suit.
    let mut avertissements: Vec<String> = decoupe.into_iter().collect();

    let architecture = fichier
        .valeur("general.architecture")
        .and_then(Valeur::texte)
        .filter(|a| !a.is_empty())
        .map(str::to_owned);
    if architecture.is_none() {
        avertissements.push(
            "La clé general.architecture est absente : les clés propres à l'architecture sont introuvables."
                .to_owned(),
        );
    }
    let indique = |suffixe: &str| {
        let trouvee = architecture.as_ref().and_then(|a| {
            let cle = format!("{a}.{suffixe}");
            fichier.valeur(&cle).map(|v| (cle, v.entier()))
        });
        match trouvee {
            Some((cle, valeur)) => Indique {
                valeur,
                cle: Some(cle),
            },
            None => Indique {
                valeur: None,
                cle: None,
            },
        }
    };
    let archi = Architecture {
        blocs: indique("block_count"),
        contexte: indique("context_length"),
        dimension_embedding: indique("embedding_length"),
    };
    let totaux = indique("expert_count");
    let experts = Experts {
        moe: totaux.valeur.is_some_and(|n| n != 0),
        totaux,
        actifs: indique("expert_used_count"),
        partages: indique("expert_shared_count"),
    };

    let template = fichier.valeur("tokenizer.chat_template").and_then(Valeur::texte);
    let mut autres_modeles: Vec<String> = fichier
        .metadonnees
        .iter()
        .filter_map(|(cle, _)| cle.strip_prefix("tokenizer.chat_template."))
        .map(str::to_owned)
        .collect();
    autres_modeles.sort();
    let tokenizer = Tokenizer {
        modele: fichier
            .valeur("tokenizer.ggml.model")
            .and_then(Valeur::texte)
            .map(str::to_owned),
        taille_vocabulaire: match fichier.valeur("tokenizer.ggml.tokens") {
            Some(Valeur::Tableau(t)) => Some(t.nombre),
            _ => None,
        },
        template_de_chat: Template {
            present: template.is_some(),
            caracteres: template.map_or(0, |t| t.chars().count()),
            autres_modeles,
        },
    };

    let total =
        |champ: fn(&Tenseur) -> u64| fichier.tenseurs.iter().map(champ).fold(0u64, u64::saturating_add);
    let parametres = total(|t| t.elements);
    let octets = total(|t| t.octets);
    let tenseurs = Tenseurs {
        nombre: fichier.tenseurs.len(),
        parametres,
        octets,
        octets_exacts: fichier.tenseurs.iter().all(|t| t.octets_exacts),
        bits_par_poids: bits_par_poids(octets, parametres),
        par_type: par_type(&fichier.tenseurs),
    };
    let inconnus = fichier.tenseurs.iter().filter(|t| !t.type_est_connu()).count();
    if inconnus > 0 {
        avertissements.push(format!(
            "{inconnus} tenseur(s) d'un type inconnu de ce lecteur : leur taille est déduite des décalages (à \
             l'alignement près), pas calculée."
        ));
    }

    let blocs = blocs(&fichier.tenseurs);
    // Dans une partie d'un modèle découpé, des blocs manquent forcément : c'est déjà dit.
    if !est_decoupe && let (Some(annonces), Some(cle)) = (archi.blocs.valeur, archi.blocs.cle.as_ref()) {
        let decrits = blocs.nombre_dans_les_tenseurs;
        if decrits > 0 && usize::try_from(annonces) != Ok(decrits) {
            avertissements.push(format!(
                "La clé {cle} annonce {annonces} blocs, les tenseurs en décrivent {decrits} : des blocs en plus ou en \
                 moins (une couche de prédiction multi-jetons, par exemple)."
            ));
        }
    }

    let general = General {
        nom: fichier.valeur("general.name").cloned(),
        prefixe_des_cles: architecture.as_ref().map(|a| format!("{a}.")),
        architecture,
        etiquette_de_taille: fichier.valeur("general.size_label").cloned(),
        type_de_fichier: fichier
            .valeur("general.file_type")
            .and_then(Valeur::entier)
            .map(|id| TypeDeFichier {
                id,
                nom: nom_du_type_de_fichier(id),
            }),
    };
    let liste_tenseurs = avec_tenseurs.then(|| {
        fichier
            .tenseurs
            .iter()
            .map(|t| UnTenseur {
                nom: t.nom.clone(),
                type_nom: t.type_nom(),
                dimensions: t.dimensions.clone(),
                octets: t.octets,
                octets_exacts: t.octets_exacts,
            })
            .collect()
    });

    Resume {
        fichier: InfosFichier {
            chemin: chemin.to_owned(),
            parties: vec![chemin.to_owned()],
            taille_octets: fichier.taille,
            version_gguf: fichier.version,
            alignement: fichier.alignement,
            debut_donnees: fichier.debut_donnees,
        },
        general,
        architecture: archi,
        experts,
        tokenizer,
        tenseurs,
        blocs,
        metadonnees: Metadonnees(fichier.metadonnees),
        avertissements,
        liste_tenseurs,
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::essai::*;
    use crate::gguf::lire;

    const GABARIT: &str = "{% for m in messages %}{{ m.content }} ✓ 😀{% endfor %}";

    /// Écrit le contenu dans un fichier temporaire propre au test, l'inspecte, puis le retire.
    fn inspecter(nom: &str, contenu: &[u8], avec_tenseurs: bool) -> Resume {
        let chemin: PathBuf = std::env::temp_dir().join(format!("etabli-{}-{nom}.gguf", std::process::id()));
        fs::write(&chemin, contenu).unwrap();
        let fichier = lire(&chemin);
        let apres = fs::read(&chemin).unwrap();
        fs::remove_file(&chemin).unwrap();
        assert_eq!(apres, contenu, "la lecture ne modifie pas le fichier");
        resumer(fichier.unwrap(), "essai.gguf", avec_tenseurs)
    }

    fn moe(blocs_annonces: u32) -> Vec<u8> {
        let jetons: Vec<Vec<u8>> = (0..10).map(|i| chaine_gguf(&format!("t{i}"))).collect();
        let cles = [
            cle_texte("general.architecture", "qwen35moe"),
            cle_texte("general.name", "Essai MoE"),
            cle_u32("general.file_type", 15),
            cle_u32("qwen35moe.block_count", blocs_annonces),
            cle_u32("qwen35moe.context_length", 4096),
            cle_u32("qwen35moe.embedding_length", 64),
            cle_u32("qwen35moe.expert_count", 128),
            cle_u32("qwen35moe.expert_used_count", 8),
            cle_u32("qwen35moe.expert_shared_count", 1),
            cle_texte("tokenizer.ggml.model", "gpt2"),
            ("tokenizer.ggml.tokens", TABLEAU, tableau_gguf(CHAINE, &jetons)),
            cle_texte("tokenizer.chat_template", GABARIT),
        ];
        let mut tenseurs: Vec<Poids<'_>> = vec![("token_embd.weight", &[4, 2], TENSEUR_F32, 32)];
        let noms = [
            "blk.0.attn_q.weight",
            "blk.0.ffn_gate_exps.weight",
            "blk.1.attn_q.weight",
            "blk.1.ffn_gate_exps.weight",
            "blk.2.attn_q.weight",
            "blk.2.ffn_gate_exps.weight",
            "blk.4.attn_q.weight",
            "blk.4.ffn_gate_exps.weight",
            "blk.3.ssm_a",
        ];
        tenseurs.extend(noms.map(|n| (n, &[2u64, 2][..], TENSEUR_F32, 16)));
        tenseurs.push(("output_norm.weight", &[2], TENSEUR_F32, 8));
        gguf(&cles, &tenseurs)
    }

    fn indique(valeur: i64, cle: &str) -> Indique {
        Indique {
            valeur: Some(valeur),
            cle: Some(cle.to_owned()),
        }
    }

    #[test]
    fn la_synthese_donne_les_experts_avec_leurs_cles() {
        let r = inspecter("experts", &moe(5), false);
        assert_eq!(r.general.architecture.as_deref(), Some("qwen35moe"));
        assert_eq!(r.general.prefixe_des_cles.as_deref(), Some("qwen35moe."));
        assert_eq!(r.general.type_de_fichier.unwrap().nom, "Q4_K_M");
        assert_eq!(r.architecture.blocs, indique(5, "qwen35moe.block_count"));
        assert!(r.experts.moe);
        assert_eq!(r.experts.totaux, indique(128, "qwen35moe.expert_count"));
        assert_eq!(r.experts.actifs, indique(8, "qwen35moe.expert_used_count"));
        assert_eq!(r.tokenizer.modele.as_deref(), Some("gpt2"));
        assert_eq!(r.tokenizer.taille_vocabulaire, Some(10));
        assert_eq!(r.tokenizer.template_de_chat.caracteres, GABARIT.chars().count());
        assert!(r.avertissements.is_empty());
        assert!(r.liste_tenseurs.is_none());
    }

    #[test]
    fn le_prefixe_vient_du_fichier_jamais_d_une_supposition() {
        let contenu = gguf(
            &[
                cle_texte("general.architecture", "zzz"),
                cle_u32("zzz.expert_count", 16),
                cle_u32("qwen3moe.expert_used_count", 99),
            ],
            &[],
        );
        let r = inspecter("prefixe", &contenu, false);
        assert_eq!(r.experts.totaux, indique(16, "zzz.expert_count"));
        assert_eq!(
            r.experts.actifs,
            Indique {
                valeur: None,
                cle: None
            }
        );
    }

    #[test]
    fn sans_architecture_la_synthese_le_dit() {
        let contenu = gguf(&[cle_u32("qwen3moe.expert_count", 8)], &[]);
        let r = inspecter("sans", &contenu, false);
        assert!(r.general.architecture.is_none() && !r.experts.moe);
        assert!(r.avertissements[0].contains("general.architecture"));
    }

    #[test]
    fn les_blocs_se_regroupent_et_les_tenseurs_se_totalisent() {
        let r = inspecter("blocs", &moe(5), true);
        let classes: Vec<(&str, usize, Vec<String>)> = r
            .blocs
            .classes
            .iter()
            .map(|c| (c.blocs.as_str(), c.nombre, c.tenseurs.clone()))
            .collect();
        assert_eq!(
            classes,
            [
                ("0-2, 4", 4, vec!["attn_q".to_owned(), "ffn_gate_exps".to_owned()]),
                ("3", 1, vec!["ssm_a".to_owned()]),
            ]
        );
        assert_eq!(r.blocs.hors_blocs, ["output_norm", "token_embd"]);
        assert_eq!(
            (r.tenseurs.nombre, r.tenseurs.parametres),
            (11, 8 + 4 * 4 * 2 + 4 + 2)
        );
        assert_eq!(r.tenseurs.bits_par_poids, Some(32.0));
        assert_eq!(r.liste_tenseurs.unwrap().len(), 11);
    }

    #[test]
    fn un_nombre_de_blocs_different_de_la_cle_est_signale() {
        let r = inspecter("ecart", &moe(4), false);
        let a = &r.avertissements[0];
        assert!(
            a.contains("annonce 4 blocs") && a.contains("en décrivent 5"),
            "{a}"
        );
    }

    #[test]
    fn un_type_inconnu_est_signale() {
        let contenu = gguf(
            &[cle_texte("general.architecture", "llama")],
            &[("w", &[256], TENSEUR_INCONNU, 64), ("x", &[2], TENSEUR_F32, 8)],
        );
        let r = inspecter("inconnu", &contenu, false);
        assert!(!r.tenseurs.octets_exacts);
        assert!(r.avertissements[0].contains("type inconnu"));
        assert_eq!(r.tenseurs.par_type[0].nom, "inconnu(142)");
        assert!(!r.tenseurs.par_type[0].exacts);
    }

    #[test]
    fn le_json_garde_l_ordre_des_cles_et_le_template_complet() {
        let json = serde_json::to_string(&inspecter("json", &moe(5), false)).unwrap();
        let architecture = json.find("\"general.architecture\":").unwrap();
        let nom = json.find("\"general.name\":").unwrap();
        assert!(architecture < nom);
        let valeur: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(valeur["metadonnees"]["tokenizer.chat_template"], GABARIT);
        assert_eq!(valeur["metadonnees"]["tokenizer.ggml.tokens"]["nombre"], 10);
        assert!(valeur.get("liste_tenseurs").is_none());
    }

    #[test]
    fn un_modele_reuni_de_ses_parties_n_a_plus_d_avertissement() {
        let entete = [
            cle_texte("general.architecture", "llama"),
            cle_u32("llama.block_count", 2),
        ];
        let chemin = std::env::temp_dir().join(format!("etabli-{}-reuni.gguf", std::process::id()));
        fs::write(&chemin, partie(0, 2, 2, &entete)).unwrap();
        let mut fichier = lire(&chemin).unwrap();
        fs::remove_file(&chemin).unwrap();
        fichier.parties = 2;
        let r = resumer(fichier, "essai.gguf", false);
        assert!(r.avertissements.is_empty(), "{:?}", r.avertissements);
    }

    /// Une partie d'un modèle découpé, avec les clés `split.*` telles que llama.cpp les écrit.
    fn partie(numero: u16, parties: u16, total: i32, entete: &[Cle<'_>]) -> Vec<u8> {
        let mut cles = entete.to_vec();
        cles.extend([
            ("split.no", U16, numero.to_le_bytes().to_vec()),
            ("split.count", U16, parties.to_le_bytes().to_vec()),
            ("split.tensors.count", I32, total.to_le_bytes().to_vec()),
        ]);
        gguf(
            &cles,
            &[
                ("blk.0.attn_q.weight", &[2, 2], TENSEUR_F32, 16),
                ("blk.1.attn_q.weight", &[2, 2], TENSEUR_F32, 16),
            ],
        )
    }

    #[test]
    fn un_modele_decoupe_dit_que_ses_totaux_sont_ceux_d_un_seul_fichier() {
        let entete = [
            cle_texte("general.architecture", "llama"),
            cle_u32("llama.block_count", 4),
        ];
        let r = inspecter("decoupe", &partie(0, 2, 5, &entete), false);
        // Un seul avertissement : l'écart de blocs vient du découpage, pas d'un bloc en moins.
        assert_eq!(r.avertissements.len(), 1, "{:?}", r.avertissements);
        let a = &r.avertissements[0];
        assert!(
            a.contains("découpé en 2 fichiers") && a.contains("partie 1"),
            "{a}"
        );
        assert!(a.contains("2 tenseurs sur 5"), "{a}");
        assert!(a.contains("toutes ses parties"), "{a}");
        assert!(!a.contains("première partie"), "{a}");
        assert_eq!(r.tenseurs.parametres, 8);
    }

    #[test]
    fn une_partie_suivante_renvoie_vers_la_premiere() {
        let r = inspecter("suite", &partie(1, 2, 5, &[]), false);
        let a = &r.avertissements[0];
        assert!(a.contains("partie 2") && a.contains("première partie"), "{a}");
        assert!(r.avertissements[1].contains("general.architecture"));
    }

    #[test]
    fn des_numeros_impossibles_ne_sont_pas_repris() {
        // Partie 8 sur 2, et moins de tenseurs au total que dans ce seul fichier.
        for (rang, total) in [-5, 1].into_iter().enumerate() {
            let r = inspecter(&format!("numero{rang}"), &partie(7, 2, total, &[]), false);
            let a = &r.avertissements[0];
            assert!(a.contains("découpé en 2 fichiers"), "{a}");
            assert!(!a.contains("partie 8") && !a.contains("tenseurs sur"), "{a}");
        }
    }

    #[test]
    fn un_modele_en_un_seul_fichier_n_est_pas_dit_decoupe() {
        let entete = [cle_texte("general.architecture", "llama")];
        let r = inspecter("entier", &partie(0, 1, 5, &entete), false);
        assert!(r.avertissements.is_empty(), "{:?}", r.avertissements);
    }

    #[test]
    fn les_bits_par_poids_s_arrondissent_au_pair() {
        // 49 octets pour 128 paramètres : 3,0625 bits exactement.
        assert_eq!(bits_par_poids(49, 128), Some(3.062));
        assert_eq!(bits_par_poids(51, 128), Some(3.188));
        assert_eq!(bits_par_poids(1, 0), None);
    }

    #[test]
    fn les_plages_de_blocs_se_resument() {
        assert_eq!(plages(&[0, 1, 2, 4, 5, 7]), "0-2, 4-5, 7");
        assert_eq!(plages(&[]), "");
        assert_eq!(plages(&[u64::MAX]), u64::MAX.to_string());
    }
}

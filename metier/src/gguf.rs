//! Lecteur GGUF en lecture seule.
//!
//! Un fichier GGUF commence par un en-tête (signature, version, nombres de tenseurs et de clés), puis les métadonnées,
//! puis la description de chaque tenseur. Les poids viennent après. Ce module lit seulement ce début et saute ce qu'il
//! ne garde pas : un fichier de 20 Go s'ouvre en une fraction de seconde, sans jamais charger les poids.
//!
//! Le fichier est traité comme non fiable : signature, version, comptes et longueurs sont vérifiés avant d'être suivis,
//! et le texte gardé en mémoire est plafonné. Un type de tenseur inconnu (une quantification propre à un fork de
//! llama.cpp) ne fait pas échouer la lecture : sa taille se déduit de l'écart avec le tenseur suivant.
//!
//! Il n'écrit rien, nulle part.

use std::collections::HashSet;
use std::fmt;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek};
use std::path::Path;

use serde::ser::{Serialize, SerializeStruct, Serializer};

const VERSIONS: [u32; 2] = [2, 3];
const ALIGNEMENT_DEFAUT: u64 = 32;
const MAX_DIMENSIONS: u32 = 8;
const LONGUEUR_MAX_NOM: u64 = 65_535;
const LONGUEUR_MAX_TEXTE: u64 = 16 * 1024 * 1024;
/// Éléments gardés d'un tableau : le reste est compté, pas gardé.
const APERCU: u64 = 8;
/// Octets au minimum d'une clé et d'une description de tenseur : borne les comptes annoncés par un fichier.
const OCTETS_MIN_CLE: u64 = 12;
const OCTETS_MIN_TENSEUR: u64 = 24;
/// Clés ou tenseurs au plus : dans un fichier, et dans un modèle réuni de ses parties.
pub(crate) const ENTREES_MAX: usize = 100_000;
/// Octets de texte gardés au plus : dans un fichier, et pour les noms de tenseurs d'un modèle réuni.
pub(crate) const TEXTE_GARDE_MAX: usize = 64 * 1024 * 1024;

const TYPE_CHAINE: u32 = 8;
const TYPE_TABLEAU: u32 = 9;

/// Plafonds de lecture : un modèle réel en reste très loin.
#[derive(Clone, Copy, Debug)]
struct Limites {
    /// Clés, ou tenseurs.
    entrees: u64,
    /// Éléments d'un tableau de textes : chacun se parcourt, même quand il n'est pas gardé.
    textes_par_tableau: u64,
    /// Octets de texte gardés en mémoire, tous textes confondus.
    texte_garde: u64,
}

impl Default for Limites {
    fn default() -> Self {
        Self {
            entrees: ENTREES_MAX as u64,
            textes_par_tableau: 10_000_000,
            texte_garde: TEXTE_GARDE_MAX as u64,
        }
    }
}

/// Pourquoi un fichier n'a pas été lu. Le message, en français, se montre tel quel.
#[derive(Debug)]
pub enum Erreur {
    /// Le contenu n'est pas un GGUF lisible : faux, tronqué ou corrompu.
    Format(String),
    /// Le fichier ne s'ouvre ou ne se lit pas.
    Lecture(io::Error),
}

impl fmt::Display for Erreur {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format(message) => f.write_str(message),
            Self::Lecture(e) => write!(f, "Impossible de lire le fichier : {e}"),
        }
    }
}

impl std::error::Error for Erreur {}

impl From<io::Error> for Erreur {
    fn from(e: io::Error) -> Self {
        Self::Lecture(e)
    }
}

fn format<T>(message: impl Into<String>) -> Result<T, Erreur> {
    Err(Erreur::Format(message.into()))
}

/// Un nom venu du fichier, coupé avant d'entrer dans un message ou au journal.
pub(crate) fn abrege(nom: &str) -> String {
    match nom.char_indices().nth(80) {
        Some((fin, _)) => format!("{}…", &nom[..fin]),
        None => nom.to_owned(),
    }
}

/// La valeur d'une clé de métadonnées.
#[derive(Clone, Debug, PartialEq)]
pub enum Valeur {
    /// Entier signé.
    Entier(i64),
    /// Entier non signé.
    Naturel(u64),
    /// Nombre à virgule, simple ou double précision.
    Flottant(f64),
    /// Vrai ou faux.
    Booleen(bool),
    /// Texte UTF-8 ; les octets invalides sont remplacés.
    Texte(String),
    /// Tableau : son aperçu et son nombre d'éléments.
    Tableau(Tableau),
}

impl Valeur {
    /// La valeur si c'est un entier qui tient sur 64 bits signés.
    #[must_use]
    pub fn entier(&self) -> Option<i64> {
        match self {
            Self::Entier(n) => Some(*n),
            Self::Naturel(n) => i64::try_from(*n).ok(),
            _ => None,
        }
    }

    /// La valeur si c'est un texte.
    #[must_use]
    pub fn texte(&self) -> Option<&str> {
        match self {
            Self::Texte(t) => Some(t),
            _ => None,
        }
    }
}

/// Un tableau de métadonnées : le type de ses éléments, leur nombre, et les premiers seulement.
#[derive(Clone, Debug, PartialEq)]
pub struct Tableau {
    /// Numéro du type des éléments.
    pub type_element: u32,
    /// Nombre d'éléments dans le fichier.
    pub nombre: u64,
    /// Les premiers éléments.
    pub apercu: Vec<Valeur>,
}

impl Serialize for Valeur {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Entier(n) => s.serialize_i64(*n),
            Self::Naturel(n) => s.serialize_u64(*n),
            // JSON n'a ni « nan » ni « inf » : ils s'écrivent en toutes lettres.
            Self::Flottant(x) if x.is_nan() => s.serialize_str("nan"),
            Self::Flottant(x) if x.is_infinite() => s.serialize_str(if *x > 0.0 { "inf" } else { "-inf" }),
            Self::Flottant(x) => s.serialize_f64(*x),
            Self::Booleen(b) => s.serialize_bool(*b),
            Self::Texte(t) => s.serialize_str(t),
            Self::Tableau(t) => {
                let mut objet = s.serialize_struct("tableau", 3)?;
                objet.serialize_field("tableau", &nom_du_type_de_valeur(t.type_element))?;
                objet.serialize_field("nombre", &t.nombre)?;
                objet.serialize_field("apercu", &t.apercu)?;
                objet.end()
            }
        }
    }
}

fn nom_du_type_de_valeur(numero: u32) -> String {
    const NOMS: [&str; 13] = [
        "UINT8", "INT8", "UINT16", "INT16", "UINT32", "INT32", "FLOAT32", "BOOL", "STRING", "ARRAY",
        "UINT64", "INT64", "FLOAT64",
    ];
    usize::try_from(numero)
        .ok()
        .and_then(|i| NOMS.get(i))
        .map_or_else(|| format!("inconnu({numero})"), |nom| (*nom).to_owned())
}

/// Un type de tenseur connu : nom, éléments par bloc, octets par bloc. Table du paquet officiel gguf 0.19.0.
const fn type_connu(numero: u32) -> Option<(&'static str, u64, u64)> {
    Some(match numero {
        0 => ("F32", 1, 4),
        1 => ("F16", 1, 2),
        2 => ("Q4_0", 32, 18),
        3 => ("Q4_1", 32, 20),
        6 => ("Q5_0", 32, 22),
        7 => ("Q5_1", 32, 24),
        8 => ("Q8_0", 32, 34),
        9 => ("Q8_1", 32, 40),
        10 => ("Q2_K", 256, 84),
        11 => ("Q3_K", 256, 110),
        12 => ("Q4_K", 256, 144),
        13 => ("Q5_K", 256, 176),
        14 => ("Q6_K", 256, 210),
        15 => ("Q8_K", 256, 292),
        16 => ("IQ2_XXS", 256, 66),
        17 => ("IQ2_XS", 256, 74),
        18 => ("IQ3_XXS", 256, 98),
        19 => ("IQ1_S", 256, 50),
        20 => ("IQ4_NL", 32, 18),
        21 => ("IQ3_S", 256, 110),
        22 => ("IQ2_S", 256, 82),
        23 => ("IQ4_XS", 256, 136),
        24 => ("I8", 1, 1),
        25 => ("I16", 1, 2),
        26 => ("I32", 1, 4),
        27 => ("I64", 1, 8),
        28 => ("F64", 1, 8),
        29 => ("IQ1_M", 256, 56),
        30 => ("BF16", 1, 2),
        34 => ("TQ1_0", 256, 54),
        35 => ("TQ2_0", 256, 66),
        39 => ("MXFP4", 32, 17),
        40 => ("NVFP4", 64, 36),
        41 => ("Q1_0", 128, 18),
        _ => return None,
    })
}

/// La description d'un tenseur ; ses poids ne sont jamais lus.
#[derive(Clone, Debug)]
pub struct Tenseur {
    /// Nom, par exemple `blk.0.attn_q.weight`.
    pub nom: String,
    /// Dimensions.
    pub dimensions: Vec<u64>,
    /// Numéro du type.
    pub type_tenseur: u32,
    /// Nombre d'éléments (produit des dimensions).
    pub elements: u64,
    /// Taille des poids, en octets.
    pub octets: u64,
    /// Faux quand le type est inconnu : la taille vient de l'écart avec le tenseur suivant.
    pub octets_exacts: bool,
}

impl Tenseur {
    /// Le nom du type, ou `inconnu(N)`.
    #[must_use]
    pub fn type_nom(&self) -> String {
        type_connu(self.type_tenseur).map_or_else(
            || format!("inconnu({})", self.type_tenseur),
            |(nom, _, _)| nom.to_owned(),
        )
    }

    /// Le type est-il dans la table de ce lecteur ?
    #[must_use]
    pub fn type_est_connu(&self) -> bool {
        type_connu(self.type_tenseur).is_some()
    }
}

/// Où une valeur de métadonnée commence dans le fichier, et de quel type elle est.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emplacement {
    /// Position du premier octet de la valeur.
    pub decalage: u64,
    /// Numéro du type de la valeur.
    pub type_valeur: u32,
}

impl Emplacement {
    /// Le nombre d'octets d'un entier de ce type, ou rien pour un autre type (texte, tableau, nombre à virgule,
    /// booléen).
    #[must_use]
    pub const fn largeur_entiere(self) -> Option<u64> {
        match self.type_valeur {
            0 | 1 => Some(1),
            2 | 3 => Some(2),
            4 | 5 => Some(4),
            10 | 11 => Some(8),
            _ => None,
        }
    }

    /// L'entier est-il signé ?
    #[must_use]
    pub const fn signe(self) -> bool {
        matches!(self.type_valeur, 1 | 3 | 5 | 11)
    }
}

/// Ce que dit l'en-tête d'un fichier GGUF.
#[derive(Debug)]
pub struct Fichier {
    /// Taille du fichier, en octets.
    pub taille: u64,
    /// Version du format.
    pub version: u32,
    /// Alignement des données.
    pub alignement: u64,
    /// Position du premier octet des poids.
    pub debut_donnees: u64,
    /// Les clés et leurs valeurs, dans l'ordre du fichier.
    pub metadonnees: Vec<(String, Valeur)>,
    /// Où chaque valeur commence dans le fichier, dans le même ordre que `metadonnees`.
    pub emplacements: Vec<Emplacement>,
    /// Les tenseurs, dans l'ordre du fichier.
    pub tenseurs: Vec<Tenseur>,
    /// Nombre de fichiers réunis dans cette lecture : 1, sauf pour un modèle découpé réuni par [`crate::parties`].
    pub parties: usize,
}

impl Fichier {
    /// La valeur d'une clé de métadonnées.
    #[must_use]
    pub fn valeur(&self, cle: &str) -> Option<&Valeur> {
        self.metadonnees
            .iter()
            .find(|(nom, _)| nom == cle)
            .map(|(_, valeur)| valeur)
    }

    /// Où commence la valeur d'une clé de métadonnées dans le fichier. Rien pour un fichier réuni de plusieurs parties
    /// dont la clé n'est pas dans la première.
    #[must_use]
    pub fn emplacement(&self, cle: &str) -> Option<Emplacement> {
        let rang = self.metadonnees.iter().position(|(nom, _)| nom == cle)?;
        self.emplacements.get(rang).copied()
    }
}

/// Lecture dans l'ordre, avec une vérification avant chaque pas.
struct Curseur<R> {
    source: R,
    taille: u64,
    position: u64,
    texte_restant: u64,
    textes_par_tableau: u64,
}

impl<R: Read + Seek> Curseur<R> {
    const fn restant(&self) -> u64 {
        self.taille.saturating_sub(self.position)
    }

    fn verifier(&self, octets: u64, quoi: &str) -> Result<(), Erreur> {
        if octets > self.restant() {
            return format(format!(
                "Le fichier s'arrête au milieu de {quoi} : il est tronqué ou corrompu."
            ));
        }
        Ok(())
    }

    fn octets<const N: usize>(&mut self, quoi: &str) -> Result<[u8; N], Erreur> {
        self.verifier(N as u64, quoi)?;
        let mut tampon = [0u8; N];
        self.source.read_exact(&mut tampon)?;
        self.position += N as u64;
        Ok(tampon)
    }

    fn u32(&mut self, quoi: &str) -> Result<u32, Erreur> {
        Ok(u32::from_le_bytes(self.octets(quoi)?))
    }

    fn u64(&mut self, quoi: &str) -> Result<u64, Erreur> {
        Ok(u64::from_le_bytes(self.octets(quoi)?))
    }

    fn sauter(&mut self, octets: u64, quoi: &str) -> Result<(), Erreur> {
        self.verifier(octets, quoi)?;
        let pas =
            i64::try_from(octets).map_err(|_| Erreur::Format(format!("Longueur impossible dans {quoi}.")))?;
        self.source.seek_relative(pas)?;
        self.position += octets;
        Ok(())
    }

    /// La longueur annoncée d'un texte, vérifiée avant d'être suivie.
    fn longueur(&mut self, maximum: u64, quoi: &str) -> Result<u64, Erreur> {
        let longueur = self.u64(quoi)?;
        if longueur > maximum {
            return format(format!(
                "Un texte de {quoi} annonce {longueur} octets, au-delà de la limite de {maximum} : fichier corrompu ?"
            ));
        }
        self.verifier(longueur, quoi)?;
        Ok(longueur)
    }

    fn texte(&mut self, maximum: u64, quoi: &str) -> Result<String, Erreur> {
        let longueur = self.longueur(maximum, quoi)?;
        let Some(reste) = self.texte_restant.checked_sub(longueur) else {
            return format("Les textes de l'en-tête dépassent la mémoire accordée : fichier refusé.");
        };
        self.texte_restant = reste;
        let mut tampon = vec![
            0u8;
            usize::try_from(longueur)
                .map_err(|_| Erreur::Format("Texte trop long pour ce PC.".to_owned()))?
        ];
        self.source.read_exact(&mut tampon)?;
        self.position += longueur;
        Ok(String::from_utf8(tampon).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
    }

    /// Refuse un compte que le reste du fichier ne peut pas contenir.
    fn verifier_compte(
        &self,
        compte: u64,
        octets_minimum: u64,
        quoi: &str,
        maximum: u64,
    ) -> Result<(), Erreur> {
        let tient = compte
            .checked_mul(octets_minimum)
            .is_some_and(|total| total <= self.restant());
        if !tient || compte > maximum {
            return format(format!(
                "Le fichier annonce {compte} {quoi}, plus qu'il ne peut en contenir : corrompu ?"
            ));
        }
        Ok(())
    }
}

/// La taille d'une valeur simple, ou rien pour un texte, un tableau ou un type inconnu.
const fn taille_scalaire(type_valeur: u32) -> Option<u64> {
    match type_valeur {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4..=6 => Some(4),
        10..=12 => Some(8),
        _ => None,
    }
}

fn scalaire<R: Read + Seek>(c: &mut Curseur<R>, type_valeur: u32, quoi: &str) -> Result<Valeur, Erreur> {
    Ok(match type_valeur {
        0 => Valeur::Naturel(u8::from_le_bytes(c.octets(quoi)?).into()),
        1 => Valeur::Entier(i8::from_le_bytes(c.octets(quoi)?).into()),
        2 => Valeur::Naturel(u16::from_le_bytes(c.octets(quoi)?).into()),
        3 => Valeur::Entier(i16::from_le_bytes(c.octets(quoi)?).into()),
        4 => Valeur::Naturel(c.u32(quoi)?.into()),
        5 => Valeur::Entier(i32::from_le_bytes(c.octets(quoi)?).into()),
        6 => Valeur::Flottant(f32::from_le_bytes(c.octets(quoi)?).into()),
        7 => Valeur::Booleen(c.octets::<1>(quoi)? != [0]),
        10 => Valeur::Naturel(c.u64(quoi)?),
        11 => Valeur::Entier(i64::from_le_bytes(c.octets(quoi)?)),
        12 => Valeur::Flottant(f64::from_le_bytes(c.octets(quoi)?)),
        _ => {
            return format(format!("{quoi} a un type de valeur inconnu ({type_valeur})."));
        }
    })
}

fn tableau<R: Read + Seek>(c: &mut Curseur<R>, quoi: &str) -> Result<Tableau, Erreur> {
    let type_element = c.u32(quoi)?;
    let nombre = c.u64(quoi)?;
    if type_element == TYPE_TABLEAU {
        return format(format!(
            "{quoi} est un tableau de tableaux : ce cas n'est pas géré."
        ));
    }
    let mut apercu = Vec::new();
    if let Some(octets) = taille_scalaire(type_element) {
        c.verifier_compte(nombre, octets, &format!("éléments pour {quoi}"), u64::MAX)?;
        let gardes = nombre.min(APERCU);
        for _ in 0..gardes {
            apercu.push(scalaire(c, type_element, quoi)?);
        }
        // Le compte vient d'être vérifié : ce produit tient dans le fichier.
        c.sauter((nombre - gardes) * octets, quoi)?;
    } else if type_element == TYPE_CHAINE {
        let maximum = c.textes_par_tableau;
        c.verifier_compte(nombre, 8, &format!("éléments pour {quoi}"), maximum)?;
        for i in 0..nombre {
            if i < APERCU {
                apercu.push(Valeur::Texte(c.texte(LONGUEUR_MAX_TEXTE, quoi)?));
            } else {
                let longueur = c.longueur(LONGUEUR_MAX_TEXTE, quoi)?;
                c.sauter(longueur, quoi)?;
            }
        }
    } else {
        return format(format!(
            "{quoi} est un tableau d'un type inconnu ({type_element})."
        ));
    }
    Ok(Tableau {
        type_element,
        nombre,
        apercu,
    })
}

fn valeur<R: Read + Seek>(c: &mut Curseur<R>, type_valeur: u32, quoi: &str) -> Result<Valeur, Erreur> {
    match type_valeur {
        TYPE_CHAINE => Ok(Valeur::Texte(c.texte(LONGUEUR_MAX_TEXTE, quoi)?)),
        TYPE_TABLEAU => Ok(Valeur::Tableau(tableau(c, quoi)?)),
        _ => scalaire(c, type_valeur, quoi),
    }
}

/// Un tenseur tel que l'en-tête le décrit, avant le calcul de sa taille.
struct Brut {
    nom: String,
    dimensions: Vec<u64>,
    type_tenseur: u32,
    decalage: u64,
}

fn description<R: Read + Seek>(c: &mut Curseur<R>) -> Result<Brut, Erreur> {
    let nom = c.texte(LONGUEUR_MAX_NOM, "un nom de tenseur")?;
    let court = abrege(&nom);
    let quoi = format!("le tenseur {court}");
    let nombre = c.u32(&quoi)?;
    if nombre > MAX_DIMENSIONS {
        return format(format!(
            "Le tenseur {court} annonce {nombre} dimensions : fichier corrompu ?"
        ));
    }
    let dimensions = (0..nombre).map(|_| c.u64(&quoi)).collect::<Result<Vec<_>, _>>()?;
    let type_tenseur = c.u32(&quoi)?;
    let decalage = c.u64(&quoi)?;
    Ok(Brut {
        nom,
        dimensions,
        type_tenseur,
        decalage,
    })
}

/// Calcule la taille de chaque tenseur, et vérifie que le fichier les contient.
fn mesurer(bruts: Vec<Brut>, taille: u64, debut: u64) -> Result<Vec<Tenseur>, Erreur> {
    // Écart jusqu'au tenseur suivant (ou la fin du fichier) : la taille des types inconnus.
    let mut ordre: Vec<(usize, u64)> = bruts.iter().map(|b| b.decalage).enumerate().collect();
    ordre.sort_by_key(|&(_, decalage)| decalage);
    let donnees = taille.saturating_sub(debut);
    let mut ecarts = vec![0u64; bruts.len()];
    for (rang, &(i, decalage)) in ordre.iter().enumerate() {
        let suivant = ordre.get(rang + 1).map_or(donnees, |&(_, d)| d);
        if let Some(ecart) = ecarts.get_mut(i) {
            *ecart = suivant.saturating_sub(decalage);
        }
    }

    bruts
        .into_iter()
        .zip(ecarts)
        .map(|(b, ecart)| {
            let nom = b.nom;
            let court = abrege(&nom);
            if debut
                .checked_add(b.decalage)
                .is_none_or(|position| position > taille)
            {
                return format(format!(
                    "Le fichier est tronqué : le tenseur {court} commence après la fin du fichier."
                ));
            }
            let trop_grand = || {
                Erreur::Format(format!(
                    "le tenseur {court} annonce des dimensions impossibles : fichier corrompu ?"
                ))
            };
            let elements = b
                .dimensions
                .iter()
                .try_fold(1u64, |produit, &d| produit.checked_mul(d))
                .ok_or_else(trop_grand)?;
            let (octets, octets_exacts) = match type_connu(b.type_tenseur) {
                Some((_, par_bloc, octets_du_bloc)) if elements % par_bloc == 0 => {
                    let octets = (elements / par_bloc)
                        .checked_mul(octets_du_bloc)
                        .ok_or_else(trop_grand)?;
                    if octets > ecart {
                        return format(format!(
                            "Le fichier est tronqué ou corrompu : le tenseur {court} demande {octets} octets, il n'en \
                             reste que {ecart}."
                        ));
                    }
                    (octets, true)
                }
                _ => (ecart, false),
            };
            Ok(Tenseur {
                nom,
                dimensions: b.dimensions,
                type_tenseur: b.type_tenseur,
                elements,
                octets,
                octets_exacts,
            })
        })
        .collect()
}

fn analyser<R: Read + Seek>(source: R, taille: u64, limites: Limites) -> Result<Fichier, Erreur> {
    if taille < 24 {
        return format("Ce fichier est trop court pour être un GGUF.");
    }
    let mut c = Curseur {
        source,
        taille,
        position: 0,
        texte_restant: limites.texte_garde,
        textes_par_tableau: limites.textes_par_tableau,
    };
    if &c.octets::<4>("l'en-tête")? != b"GGUF" {
        return format("Ce n'est pas un fichier GGUF : la signature « GGUF » manque au début.");
    }
    let version = c.u32("l'en-tête")?;
    if !VERSIONS.contains(&version) {
        if VERSIONS.contains(&version.swap_bytes()) {
            return format(
                "Ce fichier GGUF est écrit en gros-boutiste (big-endian) : ce cas n'est pas géré.",
            );
        }
        return format(format!(
            "Version GGUF {version} non gérée (versions lues : 2 et 3)."
        ));
    }
    let nombre_tenseurs = c.u64("l'en-tête")?;
    let nombre_cles = c.u64("l'en-tête")?;
    c.verifier_compte(nombre_cles, OCTETS_MIN_CLE, "clés", limites.entrees)?;
    c.verifier_compte(nombre_tenseurs, OCTETS_MIN_TENSEUR, "tenseurs", limites.entrees)?;

    let mut metadonnees = Vec::new();
    let mut emplacements = Vec::new();
    let mut cles = HashSet::new();
    for _ in 0..nombre_cles {
        let cle = c.texte(LONGUEUR_MAX_NOM, "une clé")?;
        if !cles.insert(cle.clone()) {
            return format(format!("La clé {} apparaît deux fois.", abrege(&cle)));
        }
        let quoi = format!("la clé {}", abrege(&cle));
        let type_valeur = c.u32(&quoi)?;
        emplacements.push(Emplacement {
            decalage: c.position,
            type_valeur,
        });
        let lue = valeur(&mut c, type_valeur, &quoi)?;
        metadonnees.push((cle, lue));
    }

    let annonce = metadonnees
        .iter()
        .find(|(cle, _)| cle == "general.alignment")
        .map(|(_, v)| v);
    let alignement = match annonce {
        None => ALIGNEMENT_DEFAUT,
        Some(v) => match v.entier().and_then(|n| u64::try_from(n).ok()) {
            Some(n) if n.is_power_of_two() => n,
            _ => {
                return format(
                    "La clé general.alignment n'est pas une puissance de deux : fichier corrompu ?",
                );
            }
        },
    };

    let mut bruts = Vec::new();
    let mut noms = HashSet::new();
    for _ in 0..nombre_tenseurs {
        let brut = description(&mut c)?;
        if !noms.insert(brut.nom.clone()) {
            return format(format!("Le tenseur {} apparaît deux fois.", abrege(&brut.nom)));
        }
        bruts.push(brut);
    }

    let Some(debut_donnees) = c.position.checked_next_multiple_of(alignement) else {
        return format("L'alignement des données est impossible : fichier corrompu ?");
    };
    if !bruts.is_empty() && debut_donnees > taille {
        return format("Le fichier s'arrête avant ses données : il est tronqué.");
    }
    let tenseurs = mesurer(bruts, taille, debut_donnees)?;
    Ok(Fichier {
        taille,
        version,
        alignement,
        debut_donnees,
        metadonnees,
        emplacements,
        tenseurs,
        parties: 1,
    })
}

/// Lit l'en-tête d'un fichier GGUF, ouvert en lecture seule.
///
/// # Errors
/// Un fichier absent ou illisible, un dossier, ou un contenu qui n'est pas un GGUF lisible.
pub fn lire(chemin: &Path) -> Result<Fichier, Erreur> {
    if chemin.is_dir() {
        return format("C'est un dossier, pas un fichier GGUF.");
    }
    let fichier = File::open(chemin)?;
    let infos = fichier.metadata()?;
    if !infos.is_file() {
        return format("Ce n'est pas un fichier ordinaire.");
    }
    analyser(BufReader::new(fichier), infos.len(), Limites::default())
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::essai::*;

    fn lire_octets(contenu: &[u8]) -> Result<Fichier, Erreur> {
        analyser(Cursor::new(contenu), contenu.len() as u64, Limites::default())
    }

    fn refus(contenu: &[u8]) -> String {
        lire_octets(contenu).unwrap_err().to_string()
    }

    #[test]
    fn lit_tous_les_types_de_valeurs() {
        let cles = [
            ("a.u8", U8, vec![200]),
            ("a.i8", I8, (-5i8).to_le_bytes().to_vec()),
            ("a.u16", U16, 65_000u16.to_le_bytes().to_vec()),
            ("a.i16", I16, (-300i16).to_le_bytes().to_vec()),
            ("a.u32", U32, 4_000_000_000u32.to_le_bytes().to_vec()),
            ("a.i32", I32, (-7i32).to_le_bytes().to_vec()),
            ("a.f32", F32, 1.5f32.to_le_bytes().to_vec()),
            ("a.bool", BOOL, vec![1]),
            ("a.texte", CHAINE, chaine_gguf("héllo ✓")),
            ("a.u64", U64, (u64::MAX - 2).to_le_bytes().to_vec()),
            ("a.i64", I64, (-(1i64 << 40)).to_le_bytes().to_vec()),
            ("a.f64", F64, 0.1f64.to_le_bytes().to_vec()),
        ];
        let fichier = lire_octets(&gguf(&cles, &[])).unwrap();
        let lues: Vec<Valeur> = fichier.metadonnees.into_iter().map(|(_, v)| v).collect();
        assert_eq!(
            lues,
            [
                Valeur::Naturel(200),
                Valeur::Entier(-5),
                Valeur::Naturel(65_000),
                Valeur::Entier(-300),
                Valeur::Naturel(4_000_000_000),
                Valeur::Entier(-7),
                Valeur::Flottant(1.5),
                Valeur::Booleen(true),
                Valeur::Texte("héllo ✓".to_owned()),
                Valeur::Naturel(u64::MAX - 2),
                Valeur::Entier(-(1 << 40)),
                Valeur::Flottant(0.1),
            ]
        );
    }

    #[test]
    fn l_emplacement_d_une_valeur_pointe_sur_ses_octets() {
        let nombres: Vec<Vec<u8>> = (0..3u32).map(|n| n.to_le_bytes().to_vec()).collect();
        let cles = [
            cle_texte("general.architecture", "llama"),
            ("t.nombres", TABLEAU, tableau_gguf(U32, &nombres)),
            cle_u32("llama.expert_used_count", 0xAABB_CCDD),
            ("a.i16", I16, (-300i16).to_le_bytes().to_vec()),
            cle_u32("apres", 7),
        ];
        let contenu = gguf(&cles, &[]);
        let fichier = lire_octets(&contenu).unwrap();

        let place = fichier.emplacement("llama.expert_used_count").unwrap();
        assert_eq!(place.type_valeur, U32);
        assert_eq!(place.largeur_entiere(), Some(4));
        assert!(!place.signe());
        let debut = usize::try_from(place.decalage).unwrap();
        assert_eq!(contenu[debut..debut + 4], 0xAABB_CCDDu32.to_le_bytes());

        let signe = fichier.emplacement("a.i16").unwrap();
        assert_eq!((signe.largeur_entiere(), signe.signe()), (Some(2), true));
        assert_eq!(
            fichier
                .emplacement("general.architecture")
                .unwrap()
                .largeur_entiere(),
            None
        );
        assert_eq!(fichier.emplacement("t.nombres").unwrap().largeur_entiere(), None);
        assert!(fichier.emplacement("absente").is_none());
    }

    #[test]
    fn les_tableaux_gardent_un_apercu_et_le_vrai_nombre() {
        let nombres: Vec<Vec<u8>> = (0..20u32).map(|n| n.to_le_bytes().to_vec()).collect();
        let textes: Vec<Vec<u8>> = (0..12).map(|i| chaine_gguf(&format!("jeton{i}"))).collect();
        let cles = [
            ("t.nombres", TABLEAU, tableau_gguf(U32, &nombres)),
            ("t.textes", TABLEAU, tableau_gguf(CHAINE, &textes)),
            ("t.vide", TABLEAU, tableau_gguf(U32, &[])),
            cle_u32("apres", 7),
        ];
        let fichier = lire_octets(&gguf(&cles, &[])).unwrap();
        let apercu: Vec<Valeur> = (0..8).map(Valeur::Naturel).collect();
        assert_eq!(
            fichier.valeur("t.nombres"),
            Some(&Valeur::Tableau(Tableau {
                type_element: U32,
                nombre: 20,
                apercu
            }))
        );
        let Some(Valeur::Tableau(t)) = fichier.valeur("t.textes") else {
            panic!("tableau attendu");
        };
        assert_eq!((t.nombre, t.apercu.len()), (12, 8));
        assert_eq!(t.apercu[7], Valeur::Texte("jeton7".to_owned()));
        // Ce qui suit les tableaux sautés est lu au bon endroit.
        assert_eq!(fichier.valeur("apres"), Some(&Valeur::Naturel(7)));
    }

    #[test]
    fn tailles_exactes_pour_les_types_connus() {
        let tenseurs: [Poids<'_>; 2] = [
            ("blk.0.attn_q.weight", &[4, 3], TENSEUR_F32, 48),
            ("token_embd.weight", &[64, 2], TENSEUR_Q8_0, 136),
        ];
        let contenu = gguf(&[], &tenseurs);
        let fichier = lire_octets(&contenu).unwrap();
        let [premier, second] = &fichier.tenseurs[..] else {
            panic!("deux tenseurs attendus");
        };
        assert_eq!(
            (premier.type_nom().as_str(), premier.elements, premier.octets),
            ("F32", 12, 48)
        );
        assert_eq!(
            (second.type_nom().as_str(), second.elements, second.octets),
            ("Q8_0", 128, 136)
        );
        assert!(premier.octets_exacts && second.octets_exacts);
        assert_eq!(fichier.debut_donnees % 32, 0);
        assert_eq!(fichier.taille, fichier.debut_donnees + 64 + 160);
    }

    #[test]
    fn un_type_inconnu_se_deduit_de_l_ecart_ou_de_la_fin() {
        let tenseurs: [Poids<'_>; 2] = [("w", &[10], TENSEUR_INCONNU, 100), ("x", &[2], TENSEUR_F32, 8)];
        let fichier = lire_octets(&gguf(&[], &tenseurs)).unwrap();
        let inconnu = &fichier.tenseurs[0];
        assert_eq!(inconnu.type_nom(), "inconnu(142)");
        assert_eq!((inconnu.octets, inconnu.octets_exacts), (128, false));
        let seul = lire_octets(&gguf(&[], &tenseurs[..1])).unwrap();
        assert!((100..132).contains(&seul.tenseurs[0].octets));
    }

    #[test]
    fn l_alignement_personnalise_et_la_version_2_se_lisent() {
        let tenseurs: [Poids<'_>; 2] = [("a", &[2], TENSEUR_F32, 8), ("b", &[2], TENSEUR_F32, 8)];
        let fichier = lire_octets(&ecrire(&[cle_u32("general.alignment", 64)], &tenseurs, 2, 64)).unwrap();
        assert_eq!((fichier.version, fichier.alignement), (2, 64));
        assert_eq!(fichier.debut_donnees % 64, 0);
    }

    #[test]
    fn un_fichier_qui_n_est_pas_un_gguf_est_refuse_en_clair() {
        let mut faux = b"GGML".to_vec();
        faux.resize(100, 0);
        assert!(refus(&faux).contains("signature"));
        let mut version = b"GGUF".to_vec();
        version.extend_from_slice(&9u32.to_le_bytes());
        version.resize(100, 0);
        assert!(refus(&version).contains("Version GGUF 9"));
        let mut envers = b"GGUF".to_vec();
        envers.extend_from_slice(&3u32.to_be_bytes());
        envers.resize(100, 0);
        assert!(refus(&envers).contains("gros-boutiste"));
        assert!(refus(b"GGUF").contains("trop court"));
        assert!(refus(b"").contains("trop court"));
    }

    #[test]
    fn un_fichier_coupe_est_refuse_ou_qu_on_le_coupe() {
        let tenseurs: [Poids<'_>; 1] = [("w", &[64, 2], TENSEUR_Q8_0, 136)];
        let complet = gguf(&[cle_texte("general.architecture", "llama")], &tenseurs);
        // Toutes les coupures, sauf celles qui ne rognent que le bourrage de la fin.
        for fin in 0..complet.len() - 24 {
            assert!(lire_octets(&complet[..fin]).is_err(), "coupé à {fin} octets");
        }
        assert!(refus(&complet[..complet.len() - 40]).contains("tronqué"));
    }

    #[test]
    fn des_comptes_absurdes_sont_refuses_sans_boucler() {
        let mut entete = b"GGUF".to_vec();
        entete.extend_from_slice(&3u32.to_le_bytes());
        let avec = |tenseurs: u64, cles: u64| {
            let mut contenu = entete.clone();
            contenu.extend_from_slice(&tenseurs.to_le_bytes());
            contenu.extend_from_slice(&cles.to_le_bytes());
            contenu.resize(100, 0);
            contenu
        };
        assert!(refus(&avec(1 << 62, 0)).contains("tenseurs"));
        assert!(refus(&avec(0, u64::MAX)).contains("clés"));
    }

    #[test]
    fn les_plafonds_d_entrees_et_de_memoire_s_appliquent() {
        let contenu = gguf(
            &[
                cle_u32("a", 1),
                cle_u32("b", 2),
                cle_texte("c", "un texte assez long"),
            ],
            &[],
        );
        let borne = |limites| {
            analyser(Cursor::new(&contenu[..]), contenu.len() as u64, limites)
                .unwrap_err()
                .to_string()
        };
        assert!(
            borne(Limites {
                entrees: 2,
                texte_garde: 1000,
                ..Limites::default()
            })
            .contains("clés")
        );
        assert!(
            borne(Limites {
                entrees: 10,
                texte_garde: 8,
                ..Limites::default()
            })
            .contains("mémoire")
        );
    }

    #[test]
    fn un_tableau_de_textes_demesure_est_refuse() {
        let textes: Vec<Vec<u8>> = (0..5).map(|_| chaine_gguf("a")).collect();
        let contenu = gguf(&[("t", TABLEAU, tableau_gguf(CHAINE, &textes))], &[]);
        let limites = Limites {
            textes_par_tableau: 4,
            ..Limites::default()
        };
        let erreur = analyser(Cursor::new(&contenu[..]), contenu.len() as u64, limites);
        assert!(erreur.unwrap_err().to_string().contains("éléments"));
    }

    #[test]
    fn un_nom_demesure_est_coupe_dans_le_message() {
        let nom = "é".repeat(30_000);
        let message = refus(&gguf(&[cle_u32(&nom, 1), cle_u32(&nom, 2)], &[]));
        assert!(message.contains("deux fois") && message.chars().count() < 120);
    }

    #[test]
    fn un_texte_d_une_longueur_absurde_est_refuse() {
        let mut contenu = b"GGUF".to_vec();
        contenu.extend_from_slice(&3u32.to_le_bytes());
        contenu.extend_from_slice(&0u64.to_le_bytes());
        contenu.extend_from_slice(&1u64.to_le_bytes());
        contenu.extend_from_slice(&(1u64 << 40).to_le_bytes());
        contenu.resize(100, 0);
        assert!(refus(&contenu).contains("limite"));
    }

    #[test]
    fn les_descriptions_incoherentes_sont_refusees() {
        let dimensions = [1u64; 9];
        assert!(refus(&gguf(&[], &[("w", &dimensions, TENSEUR_F32, 4)])).contains("dimensions"));
        let immenses = [u64::MAX, 4];
        assert!(refus(&gguf(&[], &[("w", &immenses, TENSEUR_F32, 4)])).contains("impossibles"));
        assert!(refus(&gguf(&[cle_u32("k", 1), cle_u32("k", 2)], &[])).contains("deux fois"));
        let double: [Poids<'_>; 2] = [("w", &[1], TENSEUR_F32, 4), ("w", &[1], TENSEUR_F32, 4)];
        assert!(refus(&gguf(&[], &double)).contains("deux fois"));
        for alignement in [0, 33] {
            assert!(refus(&gguf(&[cle_u32("general.alignment", alignement)], &[])).contains("alignment"));
        }
        assert!(refus(&gguf(&[("k", 13, vec![0; 4])], &[])).contains("type de valeur inconnu"));
        let imbrique = [("k", TABLEAU, tableau_gguf(TABLEAU, &[]))];
        assert!(refus(&gguf(&imbrique, &[])).contains("tableau de tableaux"));
    }

    #[test]
    fn un_dossier_ou_un_fichier_absent_sont_refuses() {
        let dossier = std::env::temp_dir();
        assert!(lire(&dossier).unwrap_err().to_string().contains("dossier"));
        let absent = dossier.join("etabli-absent-4b1d.gguf");
        assert!(matches!(lire(&absent), Err(Erreur::Lecture(_))));
    }
}

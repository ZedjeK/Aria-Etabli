//! Écrit de petits fichiers GGUF pour les tests, octet par octet, sans passer par le lecteur qu'on teste.

use std::fs;
use std::path::PathBuf;

pub const U8: u32 = 0;
pub const I8: u32 = 1;
pub const U16: u32 = 2;
pub const I16: u32 = 3;
pub const U32: u32 = 4;
pub const I32: u32 = 5;
pub const F32: u32 = 6;
pub const BOOL: u32 = 7;
pub const CHAINE: u32 = 8;
pub const TABLEAU: u32 = 9;
pub const U64: u32 = 10;
pub const I64: u32 = 11;
pub const F64: u32 = 12;

/// Types de tenseurs des tests, avec leurs numéros écrits ici en dur (pas lus dans le lecteur).
pub const TENSEUR_F32: u32 = 0;
pub const TENSEUR_Q8_0: u32 = 8;
pub const TENSEUR_INCONNU: u32 = 142;

/// Un texte au format GGUF : sa longueur sur 8 octets, puis ses octets.
pub fn chaine_gguf(valeur: &str) -> Vec<u8> {
    let mut octets = (valeur.len() as u64).to_le_bytes().to_vec();
    octets.extend_from_slice(valeur.as_bytes());
    octets
}

/// Un tableau de métadonnées : le type de ses éléments, leur nombre, puis chacun.
pub fn tableau_gguf(type_element: u32, elements: &[Vec<u8>]) -> Vec<u8> {
    let mut octets = type_element.to_le_bytes().to_vec();
    octets.extend_from_slice(&(elements.len() as u64).to_le_bytes());
    octets.extend(elements.iter().flatten());
    octets
}

/// Une métadonnée : clé, type de la valeur, octets de la valeur.
pub type Cle<'a> = (&'a str, u32, Vec<u8>);
/// Un tenseur : nom, dimensions, type, octets de ses poids.
pub type Poids<'a> = (&'a str, &'a [u64], u32, usize);

pub fn cle_u32(cle: &str, valeur: u32) -> Cle<'_> {
    (cle, U32, valeur.to_le_bytes().to_vec())
}

pub fn cle_texte<'a>(cle: &'a str, valeur: &str) -> Cle<'a> {
    (cle, CHAINE, chaine_gguf(valeur))
}

/// Le contenu d'un fichier GGUF complet, poids à zéro.
pub fn ecrire(cles: &[Cle<'_>], tenseurs: &[Poids<'_>], version: u32, alignement: usize) -> Vec<u8> {
    let mut contenu = b"GGUF".to_vec();
    contenu.extend_from_slice(&version.to_le_bytes());
    contenu.extend_from_slice(&(tenseurs.len() as u64).to_le_bytes());
    contenu.extend_from_slice(&(cles.len() as u64).to_le_bytes());
    for (cle, type_valeur, valeur) in cles {
        contenu.extend(chaine_gguf(cle));
        contenu.extend_from_slice(&type_valeur.to_le_bytes());
        contenu.extend_from_slice(valeur);
    }
    let mut decalage = 0usize;
    for (nom, dimensions, type_tenseur, octets) in tenseurs {
        contenu.extend(chaine_gguf(nom));
        contenu.extend_from_slice(&(dimensions.len() as u32).to_le_bytes());
        for d in *dimensions {
            contenu.extend_from_slice(&d.to_le_bytes());
        }
        contenu.extend_from_slice(&type_tenseur.to_le_bytes());
        contenu.extend_from_slice(&(decalage as u64).to_le_bytes());
        decalage = (decalage + octets).next_multiple_of(alignement);
    }
    contenu.resize(contenu.len().next_multiple_of(alignement), 0);
    for (_, _, _, octets) in tenseurs {
        contenu.resize(contenu.len() + octets.next_multiple_of(alignement), 0);
    }
    contenu
}

/// Un fichier ordinaire : version 3, alignement 32.
pub fn gguf(cles: &[Cle<'_>], tenseurs: &[Poids<'_>]) -> Vec<u8> {
    ecrire(cles, tenseurs, 3, 32)
}

/// Un dossier temporaire propre au test, retiré à la fin.
pub struct Dossier(PathBuf);

impl Dossier {
    pub fn nouveau(nom: &str) -> Self {
        let chemin = std::env::temp_dir().join(format!("etabli-parties-{}-{nom}", std::process::id()));
        fs::create_dir_all(&chemin).unwrap();
        Self(chemin)
    }

    pub fn poser(&self, nom: &str, contenu: &[u8]) -> PathBuf {
        let chemin = self.0.join(nom);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(&chemin, contenu).unwrap();
        chemin
    }
}

impl Drop for Dossier {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// La partie `no` (à partir de zéro) d'un modèle en `parties` fichiers, avec un tenseur de quatre paramètres. La
/// première porte l'architecture.
pub fn partie_gguf(no: u16, parties: u16, total: i32, tenseur: &str) -> Vec<u8> {
    let mut cles = vec![
        ("split.no", U16, no.to_le_bytes().to_vec()),
        ("split.count", U16, parties.to_le_bytes().to_vec()),
        ("split.tensors.count", I32, total.to_le_bytes().to_vec()),
    ];
    if no == 0 {
        cles.push(cle_texte("general.architecture", "llama"));
    }
    gguf(&cles, &[(tenseur, &[2, 2], TENSEUR_F32, 16)])
}

/// Le nom que llama.cpp donne à une partie.
pub fn nom_de_partie(prefixe: &str, no: u16, parties: u16) -> String {
    format!("{prefixe}-{:05}-of-{parties:05}.gguf", no + 1)
}

//! Écrit de petits fichiers GGUF pour les tests, octet par octet, sans passer par le lecteur qu'on teste.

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

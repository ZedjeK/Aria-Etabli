//! Un modèle découpé : réunit les fichiers que l'utilisateur a désignés en une seule lecture.
//!
//! llama.cpp découpe un modèle en `<préfixe>-00001-of-00003.gguf`, etc. : les métadonnées sont dans la première partie,
//! chaque partie porte ses tenseurs. Pour servir le modèle, llama-server part de la première et ouvre les autres
//! d'après leur nom, dans le même dossier. Ce module exige la même chose, pour que les totaux affichés soient ceux de
//! ce qui sera chargé.
//!
//! Il ne cherche aucun fichier : il ne lit que ceux qu'on lui donne, et n'écrit rien.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::gguf::{self, Erreur, Fichier, Valeur};

/// Fichiers au plus en une fois : un découpage réel en compte quelques dizaines.
const PARTIES_MAX: usize = 1_000;

/// Un modèle lu : en un fichier, ou réuni depuis toutes ses parties.
#[derive(Debug)]
pub struct Modele {
    /// L'en-tête de la première partie, avec la taille et les tenseurs de toutes.
    pub fichier: Fichier,
    /// Les fichiers lus, la première partie d'abord.
    pub chemins: Vec<PathBuf>,
}

/// Lit un modèle depuis les fichiers désignés : un seul fichier (même une partie isolée), ou toutes les parties d'un
/// modèle découpé, dans n'importe quel ordre.
///
/// # Errors
/// Aucun fichier, un fichier illisible, ou plusieurs fichiers qui ne sont pas exactement les parties d'un même modèle.
pub fn lire(chemins: &[PathBuf]) -> Result<Modele, Erreur> {
    match chemins {
        [] => refus("Aucun fichier à lire."),
        [chemin] => Ok(Modele {
            fichier: gguf::lire(chemin)?,
            chemins: vec![chemin.clone()],
        }),
        _ => reunir(chemins, gguf::TEXTE_GARDE_MAX),
    }
}

fn refus<T>(message: impl Into<String>) -> Result<T, Erreur> {
    Err(Erreur::Format(message.into()))
}

/// Ce qu'une partie dit de sa place dans le découpage.
struct Place {
    /// À partir de zéro, toujours inférieur à `parties`.
    no: usize,
    parties: usize,
    /// Tenseurs du modèle entier.
    tenseurs: usize,
}

fn place(fichier: &Fichier) -> Option<Place> {
    let entier = |cle: &str| {
        fichier
            .valeur(cle)
            .and_then(Valeur::entier)
            .and_then(|n| usize::try_from(n).ok())
    };
    let parties = entier("split.count").filter(|&n| n > 1)?;
    Some(Place {
        no: entier("split.no").filter(|&n| n < parties)?,
        parties,
        tenseurs: entier("split.tensors.count")?,
    })
}

/// Ce que toutes les parties doivent avoir en commun avec la première lue.
struct Commun<'a> {
    nom: String,
    prefixe: String,
    dossier: Option<&'a Path>,
    parties: usize,
    tenseurs: usize,
}

/// `noms_max` borne les noms de tenseurs gardés, toutes parties confondues : le plafond d'un fichier ne suffit pas quand
/// ils se cumulent.
fn reunir(chemins: &[PathBuf], noms_max: usize) -> Result<Modele, Erreur> {
    if chemins.len() > PARTIES_MAX {
        return refus(format!(
            "Trop de fichiers à la fois ({}) : désigne les parties d'un seul modèle.",
            chemins.len()
        ));
    }
    let mut commun: Option<Commun<'_>> = None;
    let mut lues: Vec<(usize, &PathBuf, Fichier)> = Vec::new();
    let mut tenseurs_lus = 0usize;
    let mut noms_lus = 0usize;
    for chemin in chemins {
        let nom = chemin
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let court = gguf::abrege(&nom);
        let mut fichier = gguf::lire(chemin).map_err(|e| Erreur::Format(format!("{court} : {e}")))?;
        let Some(place) = place(&fichier) else {
            return refus(format!(
                "{court} n'est pas une partie d'un modèle découpé : désigne un seul modèle à la fois, ou toutes les \
                 parties du même."
            ));
        };
        let rang = place.no + 1;
        // Le nom que llama.cpp écrit, et qu'il reconstruit pour trouver les autres parties.
        let suffixe = format!("-{rang:05}-of-{:05}.gguf", place.parties);
        let Some(prefixe) = nom.strip_suffix(&suffixe) else {
            return refus(format!(
                "{court} est la partie {rang} sur {}, mais son nom ne le dit pas : il doit finir par « {suffixe} » \
                 pour que llama.cpp la retrouve.",
                place.parties
            ));
        };
        match &commun {
            None => {
                commun = Some(Commun {
                    prefixe: prefixe.to_owned(),
                    dossier: chemin.parent(),
                    parties: place.parties,
                    tenseurs: place.tenseurs,
                    nom: court,
                });
            }
            Some(c) if (place.parties, place.tenseurs) != (c.parties, c.tenseurs) => {
                return refus(format!(
                    "{court} et {} ne viennent pas du même découpage : leurs nombres de parties ou de tenseurs \
                     diffèrent.",
                    c.nom
                ));
            }
            Some(c) if prefixe != c.prefixe => {
                return refus(format!(
                    "{court} et {} ne sont pas des parties du même modèle : leurs noms commencent différemment.",
                    c.nom
                ));
            }
            Some(c) if chemin.parent() != c.dossier => {
                return refus(
                    "Les parties d'un modèle doivent être dans le même dossier : llama-server les cherche à côté de \
                     la première.",
                );
            }
            Some(_) => {}
        }
        if lues.iter().any(|&(no, _, _)| no == place.no) {
            return refus(format!("La partie {rang} est là deux fois."));
        }
        tenseurs_lus = tenseurs_lus.saturating_add(fichier.tenseurs.len());
        noms_lus = fichier
            .tenseurs
            .iter()
            .fold(noms_lus, |total, t| total.saturating_add(t.nom.len()));
        if noms_lus > noms_max {
            return refus(
                "Les noms de tenseurs de ces parties dépassent la mémoire accordée : fichiers refusés.",
            );
        }
        if tenseurs_lus > gguf::ENTREES_MAX {
            return refus("Ces parties annoncent plus de tenseurs qu'un modèle n'en porte : corrompues ?");
        }
        // Seules les métadonnées de la première partie servent : les autres ne restent pas en mémoire.
        if place.no != 0 {
            fichier.metadonnees = Vec::new();
            fichier.emplacements = Vec::new();
        }
        lues.push((place.no, chemin, fichier));
    }
    let Some(commun) = commun else {
        return refus("Aucun fichier à lire.");
    };
    lues.sort_by_key(|&(no, _, _)| no);
    if lues.len() < commun.parties {
        return Err(manque(&lues, commun.parties));
    }

    let mut lues = lues.into_iter();
    let Some((_, premier, mut fichier)) = lues.next() else {
        return refus("Aucun fichier à lire.");
    };
    let mut chemins = vec![premier.clone()];
    for (_, chemin, partie) in lues {
        fichier.taille = fichier.taille.saturating_add(partie.taille);
        fichier.tenseurs.extend(partie.tenseurs);
        chemins.push(chemin.clone());
    }
    fichier.parties = chemins.len();

    let mut noms = HashSet::new();
    if let Some(double) = fichier.tenseurs.iter().find(|t| !noms.insert(t.nom.as_str())) {
        return refus(format!(
            "Le tenseur {} est dans deux parties : ces fichiers ne vont pas ensemble.",
            gguf::abrege(&double.nom)
        ));
    }
    if fichier.tenseurs.len() != commun.tenseurs {
        return refus(format!(
            "Les parties décrivent {} tenseurs au lieu de {} : ces fichiers ne vont pas ensemble.",
            fichier.tenseurs.len(),
            commun.tenseurs
        ));
    }
    Ok(Modele { fichier, chemins })
}

/// Le refus qui nomme les parties absentes ; `lues` est triée et sans doublon.
fn manque(lues: &[(usize, &PathBuf, Fichier)], parties: usize) -> Erreur {
    // Les premières suffisent à comprendre ce qu'il faut ajouter.
    let absentes: Vec<String> = (0..parties)
        .filter(|no| lues.binary_search_by_key(no, |&(n, _, _)| n).is_err())
        .take(6)
        .map(|no| (no + 1).to_string())
        .collect();
    let liste = match absentes.as_slice() {
        [seule] => format!("la partie {seule}"),
        [debut @ .., _] if absentes.len() > 5 => format!("les parties {}…", debut.join(", ")),
        _ => format!("les parties {}", absentes.join(", ")),
    };
    Erreur::Format(format!(
        "Il manque {liste} sur {parties} : sélectionne ou dépose toutes les parties ensemble."
    ))
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use std::fs;

    use super::*;
    use crate::essai::*;

    /// Pose les trois parties d'un modèle de trois tenseurs.
    fn trois(dossier: &Dossier) -> Vec<PathBuf> {
        (0..3)
            .map(|no| {
                dossier.poser(
                    &nom_de_partie("m", no, 3),
                    &partie_gguf(no, 3, 3, &format!("blk.{no}.w")),
                )
            })
            .collect()
    }

    fn refus(chemins: &[PathBuf]) -> String {
        lire(chemins).unwrap_err().to_string()
    }

    #[test]
    fn toutes_les_parties_font_un_seul_modele_dans_l_ordre() {
        let d = Dossier::nouveau("reunies");
        let [a, b, c] = trois(&d).try_into().unwrap();
        let tailles: u64 = [&a, &b, &c].iter().map(|p| fs::metadata(p).unwrap().len()).sum();
        let modele = lire(&[c.clone(), a.clone(), b.clone()]).unwrap();
        assert_eq!(modele.chemins, [a, b, c]);
        assert_eq!(modele.fichier.parties, 3);
        assert_eq!(modele.fichier.taille, tailles);
        let noms: Vec<&str> = modele.fichier.tenseurs.iter().map(|t| t.nom.as_str()).collect();
        assert_eq!(noms, ["blk.0.w", "blk.1.w", "blk.2.w"]);
        assert!(modele.fichier.valeur("general.architecture").is_some());
    }

    #[test]
    fn une_partie_seule_se_lit_comme_un_fichier() {
        let d = Dossier::nouveau("seule");
        let b = d.poser("renommee.gguf", &partie_gguf(1, 3, 3, "w"));
        let modele = lire(std::slice::from_ref(&b)).unwrap();
        assert_eq!((modele.fichier.parties, modele.chemins), (1, vec![b]));
    }

    #[test]
    fn une_partie_manquante_est_nommee() {
        let d = Dossier::nouveau("manque");
        let [a, _, c] = trois(&d).try_into().unwrap();
        let message = refus(&[a, c]);
        assert!(message.contains("Il manque la partie 2 sur 3"), "{message}");
    }

    #[test]
    fn un_fichier_donne_deux_fois_est_refuse() {
        let d = Dossier::nouveau("double");
        let [a, b, _] = trois(&d).try_into().unwrap();
        let message = refus(&[a.clone(), b, a]);
        assert!(
            message.contains("partie 1") && message.contains("deux fois"),
            "{message}"
        );
    }

    #[test]
    fn deux_modeles_a_la_fois_sont_refuses() {
        let d = Dossier::nouveau("deux");
        let seul = d.poser("seul.gguf", &gguf(&[], &[("w", &[2], TENSEUR_F32, 8)]));
        let autre = d.poser("autre.gguf", &gguf(&[], &[("x", &[2], TENSEUR_F32, 8)]));
        let message = refus(&[seul, autre]);
        assert!(
            message.contains("seul.gguf") && message.contains("un seul modèle"),
            "{message}"
        );
    }

    #[test]
    fn des_parties_de_deux_decoupages_sont_refusees() {
        let d = Dossier::nouveau("melange");
        let a = d.poser(&nom_de_partie("m", 0, 2), &partie_gguf(0, 2, 2, "a"));
        // Même préfixe, mais un total de tenseurs différent.
        let b = d.poser(&nom_de_partie("m", 1, 2), &partie_gguf(1, 2, 9, "b"));
        assert!(refus(&[a.clone(), b]).contains("même découpage"));
        // Un autre préfixe : une autre quantification, par exemple.
        let autre = d.poser(&nom_de_partie("autre", 1, 2), &partie_gguf(1, 2, 2, "b"));
        let message = refus(&[a.clone(), autre]);
        assert!(message.contains("même modèle"), "{message}");
        // Le même nom, dans un autre dossier : llama-server n'irait pas le chercher là.
        let ailleurs = d.poser(
            &format!("ailleurs/{}", nom_de_partie("m", 1, 2)),
            &partie_gguf(1, 2, 2, "b"),
        );
        assert!(refus(&[a, ailleurs]).contains("même dossier"));
    }

    #[test]
    fn un_nom_qui_ne_dit_pas_sa_partie_est_refuse() {
        let d = Dossier::nouveau("renommee");
        let a = d.poser(&nom_de_partie("m", 0, 2), &partie_gguf(0, 2, 2, "a"));
        let b = d.poser("m-suite.gguf", &partie_gguf(1, 2, 2, "b"));
        let message = refus(&[a, b]);
        assert!(
            message.contains("m-suite.gguf") && message.contains("-00002-of-00002.gguf"),
            "{message}"
        );
    }

    #[test]
    fn des_tenseurs_qui_ne_font_pas_le_compte_sont_refuses() {
        let d = Dossier::nouveau("compte");
        let a = d.poser(&nom_de_partie("m", 0, 2), &partie_gguf(0, 2, 3, "a"));
        let b = d.poser(&nom_de_partie("m", 1, 2), &partie_gguf(1, 2, 3, "b"));
        let message = refus(&[a, b]);
        assert!(message.contains("2 tenseurs au lieu de 3"), "{message}");
        let c = d.poser(&nom_de_partie("n", 0, 2), &partie_gguf(0, 2, 2, "pareil"));
        let e = d.poser(&nom_de_partie("n", 1, 2), &partie_gguf(1, 2, 2, "pareil"));
        assert!(refus(&[c, e]).contains("deux parties"));
    }

    #[test]
    fn une_partie_illisible_est_nommee() {
        let d = Dossier::nouveau("illisible");
        let a = d.poser(&nom_de_partie("m", 0, 2), &partie_gguf(0, 2, 2, "a"));
        let b = d.poser(
            &nom_de_partie("m", 1, 2),
            b"pas un gguf, mais assez long pour la signature",
        );
        let message = refus(&[a, b]);
        assert!(
            message.contains("m-00002-of-00002.gguf") && message.contains("signature"),
            "{message}"
        );
    }

    #[test]
    fn les_noms_de_tenseurs_cumules_sont_bornes() {
        let d = Dossier::nouveau("noms");
        let fichiers = trois(&d);
        // Trois noms de sept octets : chacun tient seul, pas leur somme.
        assert!(reunir(&fichiers, 21).is_ok());
        let message = reunir(&fichiers, 20).unwrap_err().to_string();
        assert!(message.contains("mémoire"), "{message}");
    }

    #[test]
    fn rien_a_lire_ou_trop_de_fichiers_sont_refuses() {
        assert!(refus(&[]).contains("Aucun fichier"));
        let beaucoup = vec![PathBuf::from("absent.gguf"); PARTIES_MAX + 1];
        assert!(refus(&beaucoup).contains("Trop de fichiers"));
    }
}

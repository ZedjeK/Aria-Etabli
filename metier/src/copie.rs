//! Ressortir un modèle : une copie où le nombre d'experts actifs est changé, tout le reste étant identique.
//!
//! Le nombre d'experts actifs est une métadonnée de l'en-tête GGUF, un entier de quelques octets. La copie recopie donc
//! le fichier d'origine octet pour octet, en ne remplaçant que ces octets : les poids ne sont pas touchés, et la copie
//! se comporte comme un lancement avec `--override-kv`. Un modèle découpé est copié en entier, sous des noms qui gardent
//! le motif `-0000k-of-0000n` que llama.cpp reconstruit pour retrouver les parties.
//!
//! Ce module est le seul du métier qui écrit. Il ne touche jamais au modèle d'origine (ouvert en lecture seule), ne
//! remplace aucun fichier, refuse un disque trop juste, et ne laisse rien à moitié écrit : la copie se fait dans un
//! dossier caché du dossier choisi, se relit et se compare à l'origine, et ses fichiers ne prennent leur nom final
//! qu'ensuite. Annulée ou ratée, elle est effacée ; si l'appli est tuée en route, il ne reste que ce dossier caché, qui
//! ne ressemble à aucun modèle. La fenêtre choisit le dossier ; ici, on ne sait pas le chercher.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::gguf::{Emplacement, Valeur};
use crate::parties;

/// Taille des morceaux recopiés d'un coup.
const TAMPON: usize = 4 << 20;

/// Place gardée libre sur le disque en plus de la copie : Windows et les autres programmes en ont besoin aussi.
const MARGE_DISQUE: u64 = 256 << 20;

/// Ce que la fenêtre apporte à une copie : la progression et l'annulation.
pub trait Suivi {
    /// La part faite, de 0 à 1, et ce qui se fait.
    fn avancer(&mut self, part: f64, detail: &str);
    /// L'utilisateur a-t-il demandé l'arrêt ?
    fn annulee(&self) -> bool;
}

/// Un fichier à recopier.
#[derive(Debug, Clone)]
pub struct Partie {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub octets: u64,
}

/// Ce que la copie fera, vérifié avant d'écrire quoi que ce soit.
#[derive(Debug, Clone)]
pub struct Prevu {
    /// La clé de métadonnées changée, par exemple `qwen35moe.expert_used_count`.
    pub cle: String,
    /// Le nombre d'experts du fichier d'origine.
    pub natif: u32,
    /// Le nombre d'experts de la copie.
    pub experts: u32,
    /// Les fichiers, la première partie d'abord.
    pub parties: Vec<Partie>,
    /// La taille de tous les fichiers du modèle.
    pub octets: u64,
    /// Le dossier choisi.
    pub dossier: PathBuf,
    /// La fiche qui dit d'où vient la copie, à côté d'elle.
    pub fiche: PathBuf,
    emplacement: Emplacement,
    ancien: Vec<u8>,
    nouveau: Vec<u8>,
}

/// D'où vient la copie, écrit dans la fiche voisine. Que des noms de fichiers : aucun chemin du poste.
#[derive(Debug, Clone)]
pub struct Provenance {
    /// L'instant de la copie, au format ISO 8601.
    pub date: String,
    /// La date de la courbe qui a justifié le choix, s'il y en a une.
    pub courbe: Option<String>,
    /// La phrase qui explique le choix, s'il y en a une.
    pub raison: Option<String>,
    /// Le nom et la version de l'appli.
    pub appli: String,
}

/// Ce qu'une copie réussie a écrit.
#[derive(Debug, Clone, Serialize)]
pub struct Resultat {
    /// Les fichiers du modèle, la première partie d'abord.
    pub fichiers: Vec<PathBuf>,
    /// La fiche voisine.
    pub fiche: PathBuf,
    pub octets: u64,
}

impl Prevu {
    /// La place libre qu'il faut sur le disque : la copie, plus la marge que Windows et les autres programmes gardent.
    #[must_use]
    pub const fn besoin(&self) -> u64 {
        self.octets.saturating_add(MARGE_DISQUE)
    }
}

/// Un nombre d'octets en Go, avec la virgule française.
fn go(octets: u64) -> String {
    // Une valeur de l'ordre du Go : la perte de précision d'un flottant ne compte pas à une décimale.
    #[allow(clippy::cast_precision_loss)]
    let valeur = octets as f64 / 1e9;
    format!("{valeur:.1} Go").replace('.', ",")
}

fn lire_octets(chemin: &Path, decalage: u64, longueur: u64) -> Result<Vec<u8>, String> {
    let echec = |e: std::io::Error| format!("Lecture de {} impossible : {e}.", nom(chemin));
    let mut fichier = File::open(chemin).map_err(echec)?;
    fichier.seek(SeekFrom::Start(decalage)).map_err(echec)?;
    let mut octets = vec![0u8; usize::try_from(longueur).map_err(|_| "Longueur impossible.".to_owned())?];
    fichier.read_exact(&mut octets).map_err(echec)?;
    Ok(octets)
}

fn nom(chemin: &Path) -> String {
    chemin
        .file_name()
        .map_or_else(|| "fichier".to_owned(), |n| n.to_string_lossy().into_owned())
}

/// La valeur écrite à la place de l'ancienne, dans la largeur et le signe du type du fichier.
fn encoder(valeur: u32, place: Emplacement) -> Option<Vec<u8>> {
    let largeur = place.largeur_entiere()?;
    let bits = largeur * 8;
    // Un entier signé perd un bit pour le signe : la valeur doit tenir dans ce qui reste.
    let utiles = if place.signe() { bits - 1 } else { bits };
    if utiles < 32 && u64::from(valeur) >= 1u64 << utiles {
        return None;
    }
    let brut = u64::from(valeur).to_le_bytes();
    brut.get(..usize::try_from(largeur).ok()?).map(<[u8]>::to_vec)
}

/// Les noms des copies : `<préfixe>-experts-<n>` pour un fichier, avec le motif des parties gardé pour un modèle découpé.
fn noms_des_copies(sources: &[PathBuf], experts: u32) -> Result<Vec<String>, String> {
    let marque = format!("experts-{experts}");
    if let [seul] = sources {
        let n = nom(seul);
        let base = n.strip_suffix(".gguf").unwrap_or(&n);
        return Ok(vec![format!("{base}-{marque}.gguf")]);
    }
    let parties = sources.len();
    sources
        .iter()
        .enumerate()
        .map(|(rang, source)| {
            let n = nom(source);
            let suffixe = format!("-{:05}-of-{parties:05}.gguf", rang + 1);
            let prefixe = n.strip_suffix(&suffixe).ok_or_else(|| {
                format!("{n} ne finit pas par « {suffixe} » : llama.cpp ne retrouverait pas la copie de cette partie.")
            })?;
            Ok(format!("{prefixe}-{marque}{suffixe}"))
        })
        .collect()
}

/// Vérifie la demande et dit ce qui sera écrit, sans rien écrire.
///
/// `sources` : les fichiers du modèle, tous. `dossier` : un dossier qui existe, choisi par l'utilisateur.
///
/// # Errors
/// Un modèle illisible, qui n'est pas à experts, dont la clé est absente ou n'est pas un entier, un nombre d'experts qui
/// ne change rien ou que le fichier ne permet pas, un dossier absent, ou un fichier de même nom déjà là.
pub fn preparer(sources: &[PathBuf], dossier: &Path, experts: u32) -> Result<Prevu, String> {
    let modele = parties::lire(sources).map_err(|e| e.to_string())?;
    let fichier = &modele.fichier;
    if modele.chemins.len() == 1
        && fichier
            .valeur("split.count")
            .and_then(Valeur::entier)
            .is_some_and(|n| n > 1)
    {
        return Err(
            "C'est une partie d'un modèle découpé : ouvre toutes ses parties ensemble pour en ressortir une copie."
                .to_owned(),
        );
    }
    let architecture = fichier
        .valeur("general.architecture")
        .and_then(Valeur::texte)
        .filter(|a| !a.is_empty())
        .ok_or("L'architecture du modèle n'est pas dite : impossible de trouver son nombre d'experts.")?;
    let totaux = fichier
        .valeur(&format!("{architecture}.expert_count"))
        .and_then(Valeur::entier)
        .unwrap_or(0);
    if totaux <= 0 {
        return Err("Ce modèle n'a pas d'experts : il n'y a rien à ressortir.".to_owned());
    }
    let cle = format!("{architecture}.expert_used_count");
    let (Some(valeur), Some(place)) = (fichier.valeur(&cle), fichier.emplacement(&cle)) else {
        return Err(format!(
            "La clé {cle} est absente du fichier : l'appli ne la devine pas."
        ));
    };
    let Some(natif) = valeur.entier().and_then(|n| u32::try_from(n).ok()) else {
        return Err(format!(
            "La clé {cle} n'est pas un entier lisible : fichier laissé tel quel."
        ));
    };
    if experts == 0 {
        return Err("Au moins un expert doit rester actif.".to_owned());
    }
    if experts == natif {
        return Err(format!(
            "Le modèle a déjà {natif} experts actifs : il n'y a rien à changer."
        ));
    }
    if experts > natif {
        return Err(format!(
            "Plus d'experts actifs que les {natif} du fichier : le routeur n'a pas été entraîné pour cela, la copie \
             est refusée."
        ));
    }
    let nouveau = encoder(experts, place)
        .ok_or_else(|| format!("La valeur {experts} ne tient pas dans le type de {cle} : copie refusée."))?;
    let ancien = lire_octets(
        modele.chemins.first().ok_or("Aucun fichier à lire.")?,
        place.decalage,
        nouveau.len() as u64,
    )?;

    match fs::metadata(dossier) {
        Ok(infos) if infos.is_dir() => {}
        Ok(_) => return Err("La destination n'est pas un dossier.".to_owned()),
        Err(e) => return Err(format!("Le dossier de destination ne s'ouvre pas : {e}.")),
    }
    let noms = noms_des_copies(&modele.chemins, experts)?;
    let mut parties_prevues = Vec::new();
    let mut octets = 0u64;
    for (source, nom_copie) in modele.chemins.iter().zip(&noms) {
        let taille = fs::metadata(source)
            .map_err(|e| format!("{} ne se lit pas : {e}.", nom(source)))?
            .len();
        octets = octets.saturating_add(taille);
        parties_prevues.push(Partie {
            source: source.clone(),
            destination: dossier.join(nom_copie),
            octets: taille,
        });
    }
    let premiere = noms.first().ok_or("Aucun fichier à copier.")?;
    let fiche = dossier.join(format!(
        "{}.etabli.json",
        premiere.strip_suffix(".gguf").unwrap_or(premiere)
    ));
    for chemin in parties_prevues.iter().map(|p| &p.destination).chain([&fiche]) {
        if chemin.symlink_metadata().is_ok() {
            return Err(format!(
                "{} existe déjà dans ce dossier : rien n'est remplacé. Choisis un autre dossier.",
                nom(chemin)
            ));
        }
    }
    Ok(Prevu {
        cle,
        natif,
        experts,
        parties: parties_prevues,
        octets,
        dossier: dossier.to_path_buf(),
        fiche,
        emplacement: place,
        ancien,
        nouveau,
    })
}

/// Ce qu'une copie a écrit jusque-là : son dossier caché, et les fichiers déjà placés sous leur nom final. Tout s'efface
/// si elle ne va pas jusqu'au bout ; seul le dossier caché s'efface quand elle réussit.
struct Brouillon {
    cache: PathBuf,
    places: Vec<PathBuf>,
    garder: bool,
}

impl Drop for Brouillon {
    fn drop(&mut self) {
        if !self.garder {
            for chemin in &self.places {
                let _ = fs::remove_file(chemin);
            }
        }
        let _ = fs::remove_dir_all(&self.cache);
    }
}

/// Un nom de dossier caché propre à cette copie.
fn nom_du_cache() -> String {
    let instant = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(".etabli-copie-{}-{instant}", std::process::id())
}

/// Donne son nom final à un fichier écrit en cache, sans jamais en remplacer un : un lien dur échoue si le nom existe
/// déjà ; sur un disque qui n'en a pas (FAT, exFAT), on vérifie puis on renomme.
fn placer(depuis: &Path, vers: &Path) -> Result<(), String> {
    let existe = || {
        format!(
            "{} existe déjà dans ce dossier : rien n'est remplacé. Choisis un autre dossier.",
            nom(vers)
        )
    };
    match fs::hard_link(depuis, vers) {
        Ok(()) => fs::remove_file(depuis).map_err(|e| format!("{} ne se range pas : {e}.", nom(vers))),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(existe()),
        Err(_) => {
            if vers.symlink_metadata().is_ok() {
                return Err(existe());
            }
            fs::rename(depuis, vers).map_err(|e| format!("{} ne se range pas : {e}.", nom(vers)))
        }
    }
}

/// Le remplacement à faire dans la première partie, suivi pendant la recopie.
struct Remplacement<'a> {
    decalage: u64,
    ancien: &'a [u8],
    nouveau: &'a [u8],
    faits: usize,
}

impl Remplacement<'_> {
    /// Remplace, dans un morceau lu à partir de `position`, les octets qui sont dans la zone. Les octets d'origine
    /// doivent être ceux qui ont été lus : sinon le fichier a changé entre-temps.
    fn appliquer(&mut self, morceau: &mut [u8], position: u64) -> Result<(), String> {
        let fin = position.saturating_add(morceau.len() as u64);
        let zone_fin = self.decalage.saturating_add(self.nouveau.len() as u64);
        let debut_commun = position.max(self.decalage);
        let fin_commune = fin.min(zone_fin);
        if debut_commun >= fin_commune {
            return Ok(());
        }
        for p in debut_commun..fin_commune {
            let (Ok(i), Ok(j)) = (usize::try_from(p - position), usize::try_from(p - self.decalage)) else {
                return Err("Position impossible dans le fichier.".to_owned());
            };
            let (Some(octet), Some(ancien), Some(nouveau)) =
                (morceau.get_mut(i), self.ancien.get(j), self.nouveau.get(j))
            else {
                return Err("Position impossible dans le fichier.".to_owned());
            };
            if octet != ancien {
                return Err("Le fichier d'origine a changé depuis sa lecture : copie arrêtée.".to_owned());
            }
            *octet = *nouveau;
            self.faits += 1;
        }
        Ok(())
    }
}

/// Recopie un fichier dans `ecrit`. `false` si l'utilisateur annule.
fn copier_fichier(
    partie: &Partie,
    ecrit: &Path,
    mut remplacement: Option<&mut Remplacement<'_>>,
    fait: &mut u64,
    total: u64,
    suivi: &mut dyn Suivi,
) -> Result<bool, String> {
    let mut source =
        File::open(&partie.source).map_err(|e| format!("{} ne s'ouvre pas : {e}.", nom(&partie.source)))?;
    let mut destination = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(ecrit)
        .map_err(|e| format!("{} ne se crée pas : {e}.", nom(&partie.destination)))?;
    let ecriture = |e: std::io::Error| {
        format!(
            "L'écriture de {} a échoué : {e}. Le disque est peut-être plein.",
            nom(&partie.destination)
        )
    };

    let mut tampon = vec![0u8; TAMPON];
    let mut position = 0u64;
    loop {
        if suivi.annulee() {
            return Ok(false);
        }
        let lus = source
            .read(&mut tampon)
            .map_err(|e| format!("Lecture de {} impossible : {e}.", nom(&partie.source)))?;
        if lus == 0 {
            break;
        }
        let Some(morceau) = tampon.get_mut(..lus) else {
            return Err("Lecture impossible.".to_owned());
        };
        if let Some(r) = remplacement.as_deref_mut() {
            r.appliquer(morceau, position)?;
        }
        destination.write_all(morceau).map_err(ecriture)?;
        position += lus as u64;
        *fait += lus as u64;
        // Une part de tout l'ouvrage : la perte de précision d'un flottant ne se voit pas sur une barre.
        #[allow(clippy::cast_precision_loss)]
        let part = *fait as f64 / total.max(1) as f64;
        suivi.avancer(part, &format!("{} sur {}", go(*fait), go(total)));
    }
    destination.sync_all().map_err(ecriture)?;
    if position != partie.octets {
        return Err(format!(
            "{} a changé de taille pendant la copie : copie arrêtée.",
            nom(&partie.source)
        ));
    }
    Ok(true)
}

/// Relit l'en-tête de la copie et le compare à celui de l'origine : même taille, mêmes tenseurs, mêmes métadonnées, sauf
/// la valeur changée. `copies` : les fichiers écrits, dans l'ordre des parties.
fn controler(prevu: &Prevu, copies: &[PathBuf]) -> Result<(), String> {
    let sources: Vec<PathBuf> = prevu.parties.iter().map(|p| p.source.clone()).collect();
    let origine = parties::lire(&sources).map_err(|e| e.to_string())?;
    let copie = parties::lire(copies).map_err(|e| format!("La copie ne se relit pas : {e}"))?;
    let (a, b) = (&origine.fichier, &copie.fichier);
    let faux = |quoi: &str| {
        Err(format!(
            "La copie ne ressemble pas à l'origine ({quoi}) : elle est effacée."
        ))
    };
    if a.taille != b.taille || a.alignement != b.alignement || a.debut_donnees != b.debut_donnees {
        return faux("taille ou alignement");
    }
    if a.tenseurs.len() != b.tenseurs.len()
        || a.tenseurs.iter().zip(&b.tenseurs).any(|(x, y)| {
            x.nom != y.nom
                || x.dimensions != y.dimensions
                || x.type_tenseur != y.type_tenseur
                || x.octets != y.octets
        })
    {
        return faux("tenseurs");
    }
    if a.metadonnees.len() != b.metadonnees.len() {
        return faux("métadonnées");
    }
    for ((cle_a, val_a), (cle_b, val_b)) in a.metadonnees.iter().zip(&b.metadonnees) {
        if cle_a != cle_b {
            return faux("clés");
        }
        if *cle_a == prevu.cle {
            if val_b.entier() != Some(i64::from(prevu.experts)) {
                return faux("valeur changée");
            }
        } else if format!("{val_a:?}") != format!("{val_b:?}") {
            return faux(&format!("clé {}", crate::gguf::abrege(cle_a)));
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct Fiche<'a> {
    genere_par: &'a str,
    date: &'a str,
    origine: Vec<String>,
    cle: &'a str,
    experts_origine: u32,
    experts_copie: u32,
    courbe: Option<&'a str>,
    choix: Option<&'a str>,
}

fn ecrire_fiche(prevu: &Prevu, provenance: &Provenance, ecrit: &Path) -> Result<(), String> {
    let fiche = Fiche {
        genere_par: &provenance.appli,
        date: &provenance.date,
        origine: prevu.parties.iter().map(|p| nom(&p.source)).collect(),
        cle: &prevu.cle,
        experts_origine: prevu.natif,
        experts_copie: prevu.experts,
        courbe: provenance.courbe.as_deref(),
        choix: provenance.raison.as_deref(),
    };
    let texte = serde_json::to_vec_pretty(&fiche).map_err(|e| format!("Fiche non écrite : {e}."))?;
    let mut fichier = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(ecrit)
        .map_err(|e| format!("{} ne se crée pas : {e}.", nom(&prevu.fiche)))?;
    fichier
        .write_all(&texte)
        .and_then(|()| fichier.sync_all())
        .map_err(|e| format!("{} ne s'écrit pas : {e}.", nom(&prevu.fiche)))
}

/// Écrit la copie : tous les fichiers, relus et comparés à l'origine, puis la fiche. `Ok(None)` si l'utilisateur annule ;
/// dans ce cas, comme dans tout échec, rien ne reste d'écrit.
///
/// `place_libre` est la place libre du disque de destination, en octets : la copie est refusée si elle ne tient pas.
///
/// # Errors
/// Une place insuffisante, un fichier d'origine qui change pendant la copie, une écriture qui échoue, ou une copie qui
/// ne ressemble pas à l'origine une fois relue.
pub fn copier(
    prevu: &Prevu,
    place_libre: u64,
    provenance: &Provenance,
    suivi: &mut dyn Suivi,
) -> Result<Option<Resultat>, String> {
    let besoin = prevu.besoin();
    if place_libre < besoin {
        return Err(format!(
            "Pas assez de place sur ce disque : la copie prend {} et il en faut {} avec la marge de Windows, il en reste \
             {}. Choisis un autre dossier.",
            go(prevu.octets),
            go(besoin),
            go(place_libre)
        ));
    }
    let cache = prevu.dossier.join(nom_du_cache());
    fs::create_dir(&cache).map_err(|e| format!("Le dossier de destination n'est pas inscriptible : {e}."))?;
    let mut brouillon = Brouillon {
        cache: cache.clone(),
        places: Vec::new(),
        garder: false,
    };
    let en_cache = |chemin: &Path| cache.join(nom(chemin));
    let mut remplacement = Remplacement {
        decalage: prevu.emplacement.decalage,
        ancien: &prevu.ancien,
        nouveau: &prevu.nouveau,
        faits: 0,
    };
    let mut fait = 0u64;
    for (rang, partie) in prevu.parties.iter().enumerate() {
        // Seule la première partie porte les métadonnées.
        let r = if rang == 0 { Some(&mut remplacement) } else { None };
        if !copier_fichier(
            partie,
            &en_cache(&partie.destination),
            r,
            &mut fait,
            prevu.octets,
            suivi,
        )? {
            return Ok(None);
        }
    }
    if remplacement.faits != prevu.nouveau.len() {
        return Err("La valeur n'a pas pu être remplacée dans la copie : elle est effacée.".to_owned());
    }
    suivi.avancer(1.0, "Vérification de la copie");
    let ecrites: Vec<PathBuf> = prevu.parties.iter().map(|p| en_cache(&p.destination)).collect();
    controler(prevu, &ecrites)?;
    ecrire_fiche(prevu, provenance, &en_cache(&prevu.fiche))?;
    // Les fichiers prennent leur nom final, le modèle d'abord et la fiche en dernier.
    for chemin in prevu.parties.iter().map(|p| &p.destination).chain([&prevu.fiche]) {
        placer(&en_cache(chemin), chemin)?;
        brouillon.places.push(chemin.clone());
    }
    brouillon.garder = true;
    Ok(Some(Resultat {
        fichiers: prevu.parties.iter().map(|p| p.destination.clone()).collect(),
        fiche: prevu.fiche.clone(),
        octets: prevu.octets,
    }))
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::essai::*;

    struct Calme {
        annule_apres: Option<usize>,
        appels: usize,
    }

    impl Calme {
        const fn tranquille() -> Self {
            Self {
                annule_apres: None,
                appels: 0,
            }
        }
    }

    impl Suivi for Calme {
        fn avancer(&mut self, _part: f64, _detail: &str) {
            self.appels += 1;
        }
        fn annulee(&self) -> bool {
            self.annule_apres.is_some_and(|n| self.appels >= n)
        }
    }

    fn provenance() -> Provenance {
        Provenance {
            date: "2026-12-11T12:00:00+01:00".to_owned(),
            courbe: Some("2026-12-11T10:00:00+01:00".to_owned()),
            raison: Some("6 experts au lieu de 8.".to_owned()),
            appli: "Aria Etabli test".to_owned(),
        }
    }

    const PLACE: u64 = 1 << 40;

    /// Un modèle à experts : architecture, nombre d'experts, et la valeur testée dans le type voulu.
    fn modele(type_valeur: u32, valeur: Vec<u8>) -> Vec<u8> {
        let cles = [
            cle_texte("general.architecture", "zzz"),
            cle_u32("zzz.expert_count", 16),
            ("zzz.expert_used_count", type_valeur, valeur),
            cle_u32("zzz.block_count", 2),
        ];
        let mut contenu = gguf(&cles, &[("blk.0.w", &[2, 2], TENSEUR_F32, 16)]);
        // Des poids qui ne sont pas des zéros : une copie qui les abîmerait se verrait.
        for (i, octet) in contenu.iter_mut().rev().take(32).enumerate() {
            *octet = u8::try_from(i).unwrap() + 1;
        }
        contenu
    }

    fn octets_differents(a: &[u8], b: &[u8]) -> Vec<usize> {
        assert_eq!(a.len(), b.len());
        (0..a.len()).filter(|&i| a[i] != b[i]).collect()
    }

    #[test]
    fn la_copie_ne_change_que_les_octets_du_nombre_d_experts() {
        let dossier = Dossier::nouveau("copie-simple");
        let origine = modele(U32, 8u32.to_le_bytes().to_vec());
        let source = dossier.poser("origine/m.gguf", &origine);
        let sortie = dossier.poser("sortie/.garde", b"");
        let sortie = sortie.parent().unwrap();

        let prevu = preparer(std::slice::from_ref(&source), sortie, 6).unwrap();
        assert_eq!((prevu.natif, prevu.experts), (8, 6));
        assert_eq!(prevu.cle, "zzz.expert_used_count");
        let resultat = copier(&prevu, PLACE, &provenance(), &mut Calme::tranquille())
            .unwrap()
            .unwrap();

        let copie = fs::read(&resultat.fichiers[0]).unwrap();
        assert_eq!(nom(&resultat.fichiers[0]), "m-experts-6.gguf");
        let differents = octets_differents(&origine, &copie);
        assert_eq!(
            differents.len(),
            1,
            "8 devient 6 : un seul octet change (le reste de l'entier est nul)"
        );
        let debut = usize::try_from(prevu.emplacement.decalage).unwrap();
        assert_eq!(copie[debut..debut + 4], 6u32.to_le_bytes());
        assert_eq!(fs::read(&source).unwrap(), origine, "l'origine n'a pas bougé");
        // Et le lecteur relit la valeur.
        let relue = crate::gguf::lire(&resultat.fichiers[0]).unwrap();
        assert_eq!(relue.valeur("zzz.expert_used_count").unwrap().entier(), Some(6));
    }

    #[test]
    fn la_fiche_dit_d_ou_vient_la_copie_sans_chemin_du_poste() {
        let dossier = Dossier::nouveau("copie-fiche");
        let source = dossier.poser("origine/m.gguf", &modele(U32, 8u32.to_le_bytes().to_vec()));
        let sortie = dossier.poser("sortie/.garde", b"");
        let sortie = sortie.parent().unwrap();
        let prevu = preparer(&[source], sortie, 4).unwrap();
        let resultat = copier(&prevu, PLACE, &provenance(), &mut Calme::tranquille())
            .unwrap()
            .unwrap();

        let texte = fs::read_to_string(&resultat.fiche).unwrap();
        assert_eq!(nom(&resultat.fiche), "m-experts-4.etabli.json");
        assert!(
            texte.contains("\"experts_origine\": 8") && texte.contains("\"experts_copie\": 4"),
            "{texte}"
        );
        assert!(texte.contains("\"m.gguf\""), "{texte}");
        assert!(
            !texte.contains("origine/") && !texte.contains("origine\\\\"),
            "aucun chemin : {texte}"
        );
    }

    #[test]
    fn les_types_entiers_de_toutes_largeurs_sont_remplaces_en_gardant_leur_taille() {
        for (type_valeur, valeur) in [
            (U8, vec![8u8]),
            (U16, 8u16.to_le_bytes().to_vec()),
            (I32, 8i32.to_le_bytes().to_vec()),
            (U64, 8u64.to_le_bytes().to_vec()),
            (I64, 8i64.to_le_bytes().to_vec()),
        ] {
            let dossier = Dossier::nouveau(&format!("copie-type-{type_valeur}"));
            let origine = modele(type_valeur, valeur);
            let source = dossier.poser("o/m.gguf", &origine);
            let sortie = dossier.poser("s/.garde", b"");
            let prevu = preparer(&[source], sortie.parent().unwrap(), 3).unwrap();
            let resultat = copier(&prevu, PLACE, &provenance(), &mut Calme::tranquille())
                .unwrap()
                .unwrap();
            let copie = fs::read(&resultat.fichiers[0]).unwrap();
            assert_eq!(copie.len(), origine.len(), "type {type_valeur}");
            let relue = crate::gguf::lire(&resultat.fichiers[0]).unwrap();
            assert_eq!(
                relue.valeur("zzz.expert_used_count").unwrap().entier(),
                Some(3),
                "type {type_valeur}"
            );
        }
    }

    /// Un modèle en deux parties : métadonnées dans la première, un tenseur par partie.
    fn deux_parties(dossier: &Dossier) -> Vec<PathBuf> {
        let cles = |no: u16| {
            let mut c = vec![
                ("split.no", U16, no.to_le_bytes().to_vec()),
                ("split.count", U16, 2u16.to_le_bytes().to_vec()),
                ("split.tensors.count", I32, 2i32.to_le_bytes().to_vec()),
            ];
            if no == 0 {
                c.push(cle_texte("general.architecture", "zzz"));
                c.push(cle_u32("zzz.expert_count", 16));
                c.push(cle_u32("zzz.expert_used_count", 8));
            }
            c
        };
        let p0 = gguf(&cles(0), &[("a.w", &[2, 2], TENSEUR_F32, 16)]);
        let p1 = gguf(&cles(1), &[("b.w", &[2, 2], TENSEUR_F32, 16)]);
        vec![
            dossier.poser(&format!("o/{}", nom_de_partie("m", 0, 2)), &p0),
            dossier.poser(&format!("o/{}", nom_de_partie("m", 1, 2)), &p1),
        ]
    }

    #[test]
    fn un_modele_decoupe_est_copie_en_entier_sous_des_noms_qui_gardent_le_motif() {
        let dossier = Dossier::nouveau("copie-decoupe");
        let sources = deux_parties(&dossier);
        let originaux: Vec<Vec<u8>> = sources.iter().map(|s| fs::read(s).unwrap()).collect();
        let sortie = dossier.poser("s/.garde", b"");
        let prevu = preparer(&sources, sortie.parent().unwrap(), 5).unwrap();
        let resultat = copier(&prevu, PLACE, &provenance(), &mut Calme::tranquille())
            .unwrap()
            .unwrap();

        let noms: Vec<String> = resultat.fichiers.iter().map(|f| nom(f)).collect();
        assert_eq!(
            noms,
            [
                "m-experts-5-00001-of-00002.gguf",
                "m-experts-5-00002-of-00002.gguf"
            ]
        );
        assert_eq!(
            fs::read(&resultat.fichiers[1]).unwrap(),
            originaux[1],
            "la seconde partie est identique"
        );
        assert_eq!(
            octets_differents(&originaux[0], &fs::read(&resultat.fichiers[0]).unwrap()).len(),
            1
        );
        // llama.cpp la retrouverait : le modèle copié se relit comme un modèle découpé complet.
        let relu = parties::lire(&resultat.fichiers).unwrap();
        assert_eq!(relu.fichier.parties, 2);
        assert_eq!(
            relu.fichier.valeur("zzz.expert_used_count").unwrap().entier(),
            Some(5)
        );
        assert_eq!(
            resultat.octets,
            originaux.iter().map(|o| o.len() as u64).sum::<u64>()
        );
    }

    #[test]
    fn une_partie_seule_d_un_modele_decoupe_est_refusee() {
        let dossier = Dossier::nouveau("copie-partie-seule");
        let sources = deux_parties(&dossier);
        let sortie = dossier.poser("s/.garde", b"");
        let refus = preparer(&sources[..1], sortie.parent().unwrap(), 5).unwrap_err();
        assert!(refus.contains("toutes ses parties"), "{refus}");
    }

    fn refus(contenu: &[u8], experts: u32) -> String {
        let dossier = Dossier::nouveau(&format!("copie-refus-{experts}-{}", contenu.len()));
        let source = dossier.poser("o/m.gguf", contenu);
        let sortie = dossier.poser("s/.garde", b"");
        preparer(&[source], sortie.parent().unwrap(), experts).unwrap_err()
    }

    #[test]
    fn refuse_ce_qui_ne_change_rien_ou_que_le_fichier_ne_permet_pas() {
        let origine = modele(U32, 8u32.to_le_bytes().to_vec());
        assert!(refus(&origine, 8).contains("rien à changer"));
        assert!(refus(&origine, 9).contains("pas été entraîné"));
        assert!(refus(&origine, 0).contains("Au moins un expert"));
    }

    #[test]
    fn refuse_un_modele_sans_experts_ou_sans_la_cle_ou_au_mauvais_type() {
        let dense = gguf(&[cle_texte("general.architecture", "zzz")], &[]);
        assert!(refus(&dense, 2).contains("pas d'experts"));

        let sans_cle = gguf(
            &[
                cle_texte("general.architecture", "zzz"),
                cle_u32("zzz.expert_count", 16),
            ],
            &[],
        );
        assert!(refus(&sans_cle, 2).contains("est absente"));

        let flottant = modele(F32, 8f32.to_le_bytes().to_vec());
        assert!(refus(&flottant, 2).contains("pas un entier"));
    }

    #[test]
    fn refuse_une_valeur_qui_ne_tient_pas_dans_le_type() {
        // Un entier signé de 8 bits va jusqu'à 127 : 200 experts d'un fichier qui en annonce 250 ne tiennent pas.
        let cles = [
            cle_texte("general.architecture", "zzz"),
            cle_u32("zzz.expert_count", 300),
            ("zzz.expert_used_count", I8, vec![100]),
        ];
        let contenu = gguf(&cles, &[]);
        // 100 est le natif ; 99 tient. Le cas qui ne tient pas est exercé sur la fonction d'encodage.
        assert!(refus(&contenu, 100).contains("rien à changer"));
        let place = Emplacement {
            decalage: 0,
            type_valeur: I8,
        };
        assert!(encoder(127, place).is_some());
        assert!(encoder(128, place).is_none());
    }

    #[test]
    fn ne_remplace_aucun_fichier_existant() {
        let dossier = Dossier::nouveau("copie-existant");
        let source = dossier.poser("o/m.gguf", &modele(U32, 8u32.to_le_bytes().to_vec()));
        let existant = dossier.poser("s/m-experts-4.gguf", b"a moi");
        let refus = preparer(&[source], existant.parent().unwrap(), 4).unwrap_err();
        assert!(refus.contains("existe déjà"), "{refus}");
        assert_eq!(fs::read(&existant).unwrap(), b"a moi");
    }

    fn contenu_du_dossier(dossier: &Path) -> Vec<String> {
        let mut noms: Vec<String> = fs::read_dir(dossier)
            .unwrap()
            .map(|e| nom(&e.unwrap().path()))
            .collect();
        noms.sort();
        noms
    }

    #[test]
    fn apres_une_copie_reussie_le_dossier_ne_garde_que_le_modele_et_sa_fiche() {
        let dossier = Dossier::nouveau("copie-propre");
        let source = dossier.poser("o/m.gguf", &modele(U32, 8u32.to_le_bytes().to_vec()));
        let sortie = dossier.poser("s/.garde", b"");
        let sortie = sortie.parent().unwrap();
        let prevu = preparer(&[source], sortie, 4).unwrap();
        copier(&prevu, PLACE, &provenance(), &mut Calme::tranquille())
            .unwrap()
            .unwrap();
        assert_eq!(
            contenu_du_dossier(sortie),
            [".garde", "m-experts-4.etabli.json", "m-experts-4.gguf"]
        );
    }

    #[test]
    fn un_fichier_apparu_entre_temps_n_est_pas_remplace_et_la_copie_s_efface() {
        let dossier = Dossier::nouveau("copie-course");
        let sources = deux_parties(&dossier);
        let sortie = dossier.poser("s/.garde", b"");
        let sortie = sortie.parent().unwrap();
        let prevu = preparer(&sources, sortie, 4).unwrap();
        // Entre la préparation et la copie, quelqu'un pose un fichier du même nom que la seconde partie.
        let intrus = prevu.parties[1].destination.clone();
        fs::write(&intrus, b"a moi").unwrap();
        let refus = copier(&prevu, PLACE, &provenance(), &mut Calme::tranquille()).unwrap_err();
        assert!(refus.contains("existe déjà"), "{refus}");
        assert_eq!(fs::read(&intrus).unwrap(), b"a moi");
        assert_eq!(
            contenu_du_dossier(sortie),
            [".garde", "m-experts-4-00002-of-00002.gguf"]
        );
    }

    #[test]
    fn refuse_un_dossier_absent_ou_un_fichier() {
        let dossier = Dossier::nouveau("copie-dossier");
        let source = dossier.poser("o/m.gguf", &modele(U32, 8u32.to_le_bytes().to_vec()));
        let fichier = dossier.poser("un-fichier", b"x");
        assert!(
            preparer(std::slice::from_ref(&source), &fichier, 4)
                .unwrap_err()
                .contains("pas un dossier")
        );
        let absent = fichier.parent().unwrap().join("absent");
        assert!(
            preparer(&[source], &absent, 4)
                .unwrap_err()
                .contains("ne s'ouvre pas")
        );
    }

    #[test]
    fn refuse_un_disque_trop_juste_sans_rien_ecrire() {
        let dossier = Dossier::nouveau("copie-place");
        let source = dossier.poser("o/m.gguf", &modele(U32, 8u32.to_le_bytes().to_vec()));
        let sortie = dossier.poser("s/.garde", b"");
        let sortie = sortie.parent().unwrap();
        let prevu = preparer(&[source], sortie, 4).unwrap();
        let refus = copier(&prevu, MARGE_DISQUE, &provenance(), &mut Calme::tranquille()).unwrap_err();
        assert!(refus.contains("Pas assez de place"), "{refus}");
        assert!(!prevu.parties[0].destination.exists());
    }

    #[test]
    fn une_copie_annulee_ne_laisse_rien() {
        let dossier = Dossier::nouveau("copie-annulee");
        let sources = deux_parties(&dossier);
        let sortie = dossier.poser("s/.garde", b"");
        let sortie = sortie.parent().unwrap();
        let prevu = preparer(&sources, sortie, 4).unwrap();
        // Annulée après la première partie : elle est déjà écrite, et doit disparaître.
        let mut suivi = Calme {
            annule_apres: Some(1),
            appels: 0,
        };
        assert!(
            copier(&prevu, PLACE, &provenance(), &mut suivi)
                .unwrap()
                .is_none()
        );
        let reste: Vec<_> = fs::read_dir(sortie)
            .unwrap()
            .map(|e| nom(&e.unwrap().path()))
            .collect();
        assert_eq!(reste, [".garde"], "rien de la copie ne reste");
    }

    #[test]
    fn une_origine_qui_change_pendant_la_copie_arrete_et_efface() {
        let dossier = Dossier::nouveau("copie-change");
        let source = dossier.poser("o/m.gguf", &modele(U32, 8u32.to_le_bytes().to_vec()));
        let sortie = dossier.poser("s/.garde", b"");
        let sortie = sortie.parent().unwrap();
        let prevu = preparer(std::slice::from_ref(&source), sortie, 4).unwrap();
        // Quelqu'un réécrit la valeur d'origine entre la préparation et la copie.
        let mut contenu = fs::read(&source).unwrap();
        let debut = usize::try_from(prevu.emplacement.decalage).unwrap();
        contenu[debut] = 7;
        fs::write(&source, contenu).unwrap();
        let refus = copier(&prevu, PLACE, &provenance(), &mut Calme::tranquille()).unwrap_err();
        assert!(refus.contains("a changé"), "{refus}");
        assert!(
            !prevu.parties[0].destination.exists(),
            "la copie à moitié écrite est effacée"
        );
    }

    #[test]
    fn le_controle_voit_une_copie_qui_ne_ressemble_pas_a_l_origine() {
        let dossier = Dossier::nouveau("copie-controle");
        let source = dossier.poser("o/m.gguf", &modele(U32, 8u32.to_le_bytes().to_vec()));
        let sortie = dossier.poser("s/.garde", b"");
        let sortie = sortie.parent().unwrap();
        let prevu = preparer(std::slice::from_ref(&source), sortie, 4).unwrap();
        // Une « copie » qui est en fait l'origine : la valeur n'a pas été changée.
        let copie = [prevu.parties[0].destination.clone()];
        fs::copy(&source, &copie[0]).unwrap();
        assert!(controler(&prevu, &copie).unwrap_err().contains("valeur changée"));
        // Une copie dont une autre clé diffère.
        let mut autre = modele(U32, 4u32.to_le_bytes().to_vec());
        let place = prevu.emplacement;
        let debut = usize::try_from(place.decalage).unwrap();
        autre[debut..debut + 4].copy_from_slice(&4u32.to_le_bytes());
        // block_count passe de 2 à 3, juste après.
        autre[debut + 4 + 8 + "zzz.block_count".len() + 4] = 3;
        fs::write(&copie[0], autre).unwrap();
        assert!(
            controler(&prevu, &copie)
                .unwrap_err()
                .contains("clé zzz.block_count")
        );
    }
}

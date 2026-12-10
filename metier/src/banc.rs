//! Le banc : pour chaque nombre d'experts actifs, un serveur est lancé avec le réglage, mesuré, puis arrêté. Le modèle n'est jamais écrit : le réglage vit dans les arguments de lancement.
//!
//! Pour la vitesse, la requête donne le prompt en jetons (taille exacte), interdit de s'arrêter avant la fin (`ignore_eos`), à
//! température 0 et sans cache de prompt. Les vitesses sont celles que le serveur déclare dans `timings`.

use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::inspecteur::{self, Resume};
use crate::mesure::{
    Configuration, GRAINE, ModeleDecrit, MoteurDecrit, Options, ReglagesEmployes, Resultat, Vitesse,
    valeurs_valides,
};
use crate::parties;
use crate::qualite::{self, ConfigurationQualite, Mode, Question, ReglagesQualite, Reponse, ResultatQualite};
use crate::serveur::{self, Client, Serveur};

const TEXTE_BASE: &str = "Le chat dort sur le canapé pendant que la pluie tombe doucement sur la ville. ";
/// Pour que le modèle soit chargé.
const DELAI_DEMARRAGE: Duration = Duration::from_secs(600);
const DELAI_REQUETE: Duration = Duration::from_secs(900);
/// Au-delà, la carte sert à autre chose : les vitesses sont faussées.
const SEUIL_CARTE_OCCUPEE: u32 = 10;
const RESERVE_PARTIE_ISOLEE: &str = "Modèle découpé dont un seul fichier a été désigné : la taille et le nombre de paramètres notés dans \
    cette série ne sont que les siens. Ouvre toutes ses parties ensemble dans « Inspecter » pour noter ceux du modèle \
    entier.";

/// Ce que la fenêtre apporte à une mesure : la progression, l'annulation, et ce qu'elle sait de la machine.
pub trait Suivi {
    /// La part faite, de 0 à 1, et ce qui se fait.
    fn avancer(&mut self, part: f64, detail: &str);
    /// L'utilisateur a-t-il demandé l'arrêt ?
    fn annulee(&self) -> bool;
    /// Attache le serveur à la vie de l'appli.
    ///
    /// # Errors
    /// Le processus n'a pas pu être attaché : il est alors arrêté.
    fn confier(&mut self, enfant: &Child) -> Result<(), String>;
    /// L'utilisation de la carte graphique en ce moment, en %.
    fn occupation_carte(&self) -> Option<u32>;
    /// L'heure, au format ISO 8601.
    fn maintenant(&self) -> String;
}

/// Ce qu'on mesure.
pub struct Demande<'a> {
    pub executable: &'a Path,
    /// Les fichiers désignés du modèle : un seul, ou toutes les parties d'un modèle découpé.
    pub modele: &'a [PathBuf],
    pub moteur_nom: &'a str,
    pub moteur_version: &'a str,
    pub carte_graphique: Option<String>,
    pub options: Options,
    /// Les nombres d'experts actifs ; vide pour un modèle dense, mesuré tel quel.
    pub valeurs: Vec<u32>,
}

/// Une série de mesures. Une panne ou une annulation garde ce qui a déjà été mesuré.
#[derive(Debug, Serialize)]
pub struct Serie<R> {
    pub resultats: Vec<R>,
    pub erreur: Option<String>,
    pub annulee: bool,
    /// Ce qui vaut pour toute la série.
    pub avertissements: Vec<String>,
}

/// Ce que la série tire du fichier avant de lancer quoi que ce soit.
struct Modele {
    /// Ce que llama-server reçoit : le fichier, ou la première partie.
    chemin: PathBuf,
    /// Ce que la série ne peut pas dire de ce modèle.
    reserve: Option<&'static str>,
    decrit: ModeleDecrit,
    experts: Option<(String, Option<i64>, i64)>,
    types_inconnus: bool,
    /// Le fichier porte un gabarit de chat.
    gabarit: bool,
}

fn decrire(resume: Resume, fichier: String, chemin: PathBuf) -> Modele {
    let experts = match (
        resume.experts.moe,
        resume.experts.actifs.cle,
        resume.experts.totaux.valeur,
    ) {
        (true, Some(cle), Some(totaux)) => Some((cle, resume.experts.actifs.valeur, totaux)),
        _ => None,
    };
    Modele {
        chemin,
        reserve: None,
        types_inconnus: !resume.tenseurs.octets_exacts,
        gabarit: resume.tokenizer.template_de_chat.present,
        experts,
        decrit: ModeleDecrit {
            fichier,
            taille_octets: resume.fichier.taille_octets,
            architecture: resume.general.architecture,
            quantification: resume.general.type_de_fichier.map(|t| t.nom),
            types_de_tenseurs: resume.tenseurs.par_type.into_iter().map(|l| l.nom).collect(),
            parametres: resume.tenseurs.parametres,
        },
    }
}

/// La clé vient du fichier, et `--override-kv` sépare ses réglages par des virgules : un nom d'architecture piégé en
/// glisserait d'autres. Seuls les caractères d'un nom de clé ordinaire passent.
fn cle_sure(cle: &str) -> bool {
    cle.len() <= 128
        && cle
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}

/// Les deux vitesses et le nombre de jetons lus d'un serveur prêt. `None` si l'annulation arrive entre deux requêtes.
fn chronometrer(
    client: &Client,
    options: &Options,
    experts: Option<u32>,
    suivi: &mut dyn Suivi,
    part: (f64, f64),
) -> Result<Option<(Vitesse, Vitesse, u64)>, String> {
    let court = Duration::from_secs(60);
    let jetons = client.appeler("/tokenize", Some(&json!({ "content": TEXTE_BASE })), court)?;
    let base: Vec<u64> = jetons
        .get("tokens")
        .and_then(Value::as_array)
        .map(|t| t.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default();
    if base.is_empty() {
        return Err("llama-server n'a pas rendu de jetons pour /tokenize.".to_owned());
    }
    let prompt: Vec<u64> = base
        .iter()
        .copied()
        .cycle()
        .take(options.prompt as usize)
        .collect();
    let corps = json!({
        "prompt": prompt, "n_predict": options.generation, "temperature": 0, "seed": GRAINE,
        "cache_prompt": false, "ignore_eos": true, "stream": false,
    });

    let total = options.echauffement + options.repetitions;
    let nom = experts.map_or_else(String::new, |n| format!("{n} experts actifs, "));
    let (mut lecture, mut generation, mut jetons_lus) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..total {
        if suivi.annulee() {
            return Ok(None);
        }
        let echauffement = i < options.echauffement;
        let detail = if echauffement {
            format!("{nom}échauffement")
        } else {
            format!(
                "{nom}mesure {} sur {}",
                i - options.echauffement + 1,
                options.repetitions
            )
        };
        // Le chargement du modèle compte pour une moitié de la part de cette valeur.
        let fait = 0.5 + 0.5 * f64::from(i) / f64::from(total);
        suivi.avancer(part.0 + part.1 * fait, &detail);
        let reponse = client.appeler("/completion", Some(&corps), DELAI_REQUETE)?;
        if echauffement {
            continue;
        }
        let (pp, tg, lus) = timings(&reponse, options.generation)?;
        lecture.push(pp);
        generation.push(tg);
        jetons_lus.push(lus);
    }
    let lus = jetons_lus.first().copied().unwrap_or(0);
    if jetons_lus.iter().any(|&n| n != lus) {
        return Err("Le nombre de jetons de prompt lus a changé d'une requête à l'autre.".to_owned());
    }
    Ok(Some((Vitesse::de(lecture), Vitesse::de(generation), lus)))
}

/// Vitesse de lecture, vitesse de génération et jetons lus d'une réponse de `/completion`.
fn timings(reponse: &Value, generation: u32) -> Result<(f64, f64, u64), String> {
    let nombre = |cle: &str| {
        reponse
            .get("timings")
            .and_then(|t| t.get(cle))
            .and_then(Value::as_f64)
            .filter(|n| n.is_finite())
            .ok_or_else(|| {
                format!("Le champ timings.{cle} de llama-server manque : version du moteur non gérée ?")
            })
    };
    let (pp, tg) = (nombre("prompt_per_second")?, nombre("predicted_per_second")?);
    let produits = reponse.pointer("/timings/predicted_n").and_then(Value::as_u64);
    if produits != Some(u64::from(generation)) {
        return Err(format!(
            "llama-server n'a pas généré les {generation} jetons demandés : la vitesse ne serait pas comparable."
        ));
    }
    if pp <= 0.0 || tg <= 0.0 {
        return Err("llama-server a rendu une vitesse nulle ou négative.".to_owned());
    }
    let lus = reponse
        .pointer("/timings/prompt_n")
        .and_then(Value::as_u64)
        .ok_or("Le champ timings.prompt_n de llama-server manque.")?;
    Ok((pp, tg, lus))
}

fn avertissements(
    occupation: Option<u32>,
    options: &Options,
    natif: Option<i64>,
    experts: Option<u32>,
) -> Vec<String> {
    let mut liste = Vec::new();
    if let Some(taux) = occupation
        && taux >= SEUIL_CARTE_OCCUPEE
        && options.couches_gpu != Some(0)
    {
        liste.push(format!(
            "La carte graphique était utilisée à {taux} % avant la mesure : les vitesses sont probablement faussées."
        ));
    }
    if options.repetitions < 3 {
        liste.push("Moins de 3 répétitions : l'écart-type est peu significatif.".to_owned());
    }
    if let (Some(natif), Some(experts)) = (natif, experts) {
        let demandes = i64::from(experts);
        if demandes > natif {
            liste.push(format!(
                "Plus d'experts actifs que les {natif} du fichier : le routeur n'a pas été entraîné pour cela, la \
                 qualité n'est pas garantie."
            ));
        } else if demandes < natif {
            liste.push(format!(
                "Moins d'experts actifs que les {natif} du fichier : la qualité peut baisser, vérifie-la dans la page « Qualité »."
            ));
        }
    }
    liste
}

/// Les vitesses dont les répétitions divergent : la moyenne affichée ne correspond alors à aucune mesure.
fn divergences(experts: Option<u32>, lecture: &Vitesse, generation: &Vitesse) -> Vec<String> {
    let qui = match experts {
        None => "Modèle tel quel".to_owned(),
        Some(1) => "À 1 expert actif".to_owned(),
        Some(n) => format!("À {n} experts actifs"),
    };
    let chiffre = |v: f64| format!("{v:.1}").replace('.', ",");
    [
        ("de la lecture du prompt", lecture),
        ("de la génération", generation),
    ]
    .into_iter()
    .filter_map(|(quoi, vitesse)| {
        let (bas, haut) = vitesse.divergence()?;
        Some(format!(
            "{qui}, les répétitions {quoi} vont de {} à {} jetons par seconde : la moyenne n'est pas fiable. \
                 Ferme les autres programmes et refais la mesure.",
            chiffre(bas),
            chiffre(haut)
        ))
    })
    .collect()
}

/// Un serveur chargé avec ce réglage d'experts, qui exige sa clé, et ce qu'on sait de lui.
struct Pret {
    /// Arrêté quand cette valeur est lâchée.
    _serveur: Serveur,
    client: Client,
    build_info: Option<String>,
    /// Utilisation de la carte avant de charger le modèle : après, elle dirait notre propre charge.
    occupation: Option<u32>,
}

/// Lance le serveur et attend qu'il soit prêt. `None` si l'utilisateur annule pendant le chargement.
fn lancer(
    demande: &Demande<'_>,
    modele: &Modele,
    experts: Option<u32>,
    suivi: &mut dyn Suivi,
    part: f64,
) -> Result<Option<Pret>, String> {
    let occupation = suivi.occupation_carte();
    let port = serveur::port_libre()?;
    let cle = serveur::cle_aleatoire()?;
    let surcharge = modele
        .experts
        .as_ref()
        .zip(experts)
        .map(|((nom, _, _), n)| (nom.as_str(), n));
    let args = serveur::arguments(&modele.chemin, port, &demande.options, surcharge);
    let libelle = experts.map_or_else(String::new, |n| format!("{n} experts actifs, "));
    suivi.avancer(part, &format!("{libelle}chargement du modèle"));
    let mut lance = Serveur::lancer(demande.executable, &args, &cle, |enfant| suivi.confier(enfant))?;
    let client = Client::new(port, &cle);
    let pret = lance
        .attendre_pret(&client, DELAI_DEMARRAGE, || suivi.annulee())
        .map_err(|erreur| {
            if modele.types_inconnus {
                format!(
                    "{erreur} Indice : ce modèle a des tenseurs d'un type que seul un fork de llama.cpp (llama-prism) \
                     sait lire ; essaie un autre moteur."
                )
            } else {
                erreur
            }
        })?;
    if !pret {
        return Ok(None);
    }
    client.exiger_la_cle()?;
    let build_info = client
        .appeler("/props", None, Duration::from_secs(60))?
        .get("build_info")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok(Some(Pret {
        _serveur: lance,
        client,
        build_info,
        occupation,
    }))
}

fn moteur_decrit(demande: &Demande<'_>, build_info: Option<String>) -> MoteurDecrit {
    MoteurDecrit {
        nom: demande.moteur_nom.to_owned(),
        version: demande.moteur_version.to_owned(),
        build_info,
        carte_graphique: demande.carte_graphique.clone(),
        systeme: std::env::consts::OS.to_owned(),
    }
}

/// La clé surchargée, la valeur du fichier et le nombre total d'experts.
fn experts_du(modele: &Modele) -> (Option<String>, Option<i64>, Option<i64>) {
    modele
        .experts
        .as_ref()
        .map_or((None, None, None), |(c, n, t)| (Some(c.clone()), *n, Some(*t)))
}

/// Mesure la vitesse pour un nombre d'experts (ou le modèle tel quel). `None` si l'utilisateur annule.
fn mesurer_une(
    demande: &Demande<'_>,
    modele: &Modele,
    experts: Option<u32>,
    suivi: &mut dyn Suivi,
    part: (f64, f64),
) -> Result<Option<Resultat>, String> {
    let Some(pret) = lancer(demande, modele, experts, suivi, part.0)? else {
        return Ok(None);
    };
    let Some((lecture, generation, jetons_lus)) =
        chronometrer(&pret.client, &demande.options, experts, suivi, part)?
    else {
        return Ok(None);
    };

    let options = &demande.options;
    let (cle_experts, natif, totaux) = experts_du(modele);
    let mut a_noter = avertissements(pret.occupation, options, natif, experts);
    a_noter.extend(divergences(experts, &lecture, &generation));
    Ok(Some(Resultat {
        date: suivi.maintenant(),
        configuration: Configuration {
            modele: modele.decrit.clone(),
            moteur: moteur_decrit(demande, pret.build_info),
            reglages: ReglagesEmployes {
                experts_actifs: experts,
                experts_actifs_fichier: natif,
                experts_totaux: totaux,
                cle_experts,
                n_gpu_layers: options.couches_gpu,
                n_cpu_moe: options.experts_cpu,
                contexte: options.contexte,
                prompt_jetons: options.prompt,
                generation_jetons: options.generation,
                repetitions: options.repetitions,
                echauffement: options.echauffement,
                flash_attn: options.flash_attn.clone(),
                threads: options.threads,
                temperature: 0,
                graine: GRAINE,
                cache_prompt: false,
                ignore_eos: true,
                emplacements: 1,
            },
        },
        lecture,
        generation,
        jetons_lus,
        occupation_gpu_avant: pret.occupation,
        avertissements: a_noter,
    }))
}

/// La réponse du modèle à une question, et s'il a réfléchi malgré la consigne.
fn poser(
    client: &Client,
    mode: Mode,
    exemples: &[Question],
    question: &str,
) -> Result<(String, bool), String> {
    let protocole = qualite::protocole(mode);
    let (chemin, corps) = match mode {
        Mode::Chat => (
            "/v1/chat/completions",
            json!({
                "messages": qualite::messages(exemples, question), "max_tokens": protocole.jetons_max,
                "temperature": 0, "seed": protocole.graine, "cache_prompt": false, "stream": false,
                "chat_template_kwargs": { "enable_thinking": false },
            }),
        ),
        Mode::Brut => (
            "/completion",
            json!({
                "prompt": qualite::construire_prompt(exemples, question), "n_predict": protocole.jetons_max,
                "temperature": 0, "seed": protocole.graine, "stop": protocole.arrets,
                "cache_prompt": false, "stream": false,
            }),
        ),
    };
    let rendu = client.appeler(chemin, Some(&corps), DELAI_REQUETE)?;
    let (texte, reflexion) = match mode {
        Mode::Chat => (
            rendu.pointer("/choices/0/message/content"),
            rendu
                .pointer("/choices/0/message/reasoning_content")
                .and_then(Value::as_str)
                .is_some_and(|r| !r.trim().is_empty()),
        ),
        Mode::Brut => (rendu.get("content"), false),
    };
    // Un modèle qui a tout dépensé à réfléchir peut ne rien répondre : c'est une réponse fausse, pas une panne.
    let texte = match texte {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Null) => String::new(),
        _ => return Err("llama-server n'a pas rendu de texte : version du moteur non gérée ?".to_owned()),
    };
    Ok((texte, reflexion))
}

/// Pose les questions à un serveur prêt. `None` si l'annulation arrive entre deux questions : une valeur incomplète ne
/// se compare pas aux autres.
fn interroger(
    client: &Client,
    mode: Mode,
    exemples: &[Question],
    questions: &[Question],
    experts: Option<u32>,
    suivi: &mut dyn Suivi,
    part: (f64, f64),
) -> Result<Option<(Vec<Reponse>, bool)>, String> {
    let nom = experts.map_or_else(String::new, |n| format!("{n} experts actifs, "));
    let total = questions.len();
    let mut reponses: Vec<Reponse> = Vec::with_capacity(total);
    let mut reflexion = false;
    for (rang, question) in questions.iter().enumerate() {
        if suivi.annulee() {
            return Ok(None);
        }
        let justes = reponses.iter().filter(|r| r.note.strict).count();
        let fait = 0.1 + 0.9 * rang as f64 / total as f64;
        suivi.avancer(
            part.0 + part.1 * fait,
            &format!("{nom}question {} sur {total}, {justes} juste(s)", rang + 1),
        );
        let (texte, a_reflechi) = poser(client, mode, exemples, &question.question)?;
        reflexion |= a_reflechi;
        reponses.push(Reponse {
            numero: rang as u32 + 1,
            note: qualite::noter(&texte, &question.answer),
            texte,
        });
    }
    Ok(Some((reponses, reflexion)))
}

/// Évalue la qualité pour un nombre d'experts. `None` si l'utilisateur annule.
fn evaluer_une(
    demande: &Demande<'_>,
    modele: &Modele,
    jeu: (&[Question], &[Question]),
    mode: Mode,
    experts: Option<u32>,
    suivi: &mut dyn Suivi,
    part: (f64, f64),
) -> Result<Option<ResultatQualite>, String> {
    let Some(pret) = lancer(demande, modele, experts, suivi, part.0)? else {
        return Ok(None);
    };
    let Some((reponses, reflexion)) = interroger(&pret.client, mode, jeu.0, jeu.1, experts, suivi, part)?
    else {
        return Ok(None);
    };
    let total = reponses.len() as u32;
    let compter = |juste: fn(&Reponse) -> bool| reponses.iter().filter(|r| juste(r)).count() as u32;
    let (Some(strict), Some(flexible)) = (
        qualite::score(compter(|r| r.note.strict), total),
        qualite::score(compter(|r| r.note.flexible), total),
    ) else {
        return Err("Aucune question n'a été posée.".to_owned());
    };
    let options = &demande.options;
    let (cle_experts, natif, totaux) = experts_du(modele);
    Ok(Some(ResultatQualite {
        date: suivi.maintenant(),
        configuration: ConfigurationQualite {
            modele: modele.decrit.clone(),
            moteur: moteur_decrit(demande, pret.build_info),
            reglages: ReglagesQualite {
                experts_actifs: experts,
                experts_actifs_fichier: natif,
                experts_totaux: totaux,
                cle_experts,
                n_gpu_layers: options.couches_gpu,
                n_cpu_moe: options.experts_cpu,
                contexte: options.contexte,
                flash_attn: options.flash_attn.clone(),
                threads: options.threads,
                cache_prompt: false,
                emplacements: 1,
            },
            protocole: qualite::protocole(mode),
            questions: total,
        },
        strict,
        flexible,
        reponses,
        reflexion,
    }))
}

/// Ce que la série vise : le modèle, et les nombres d'experts à mesurer. Tout est vérifié ici, avant le premier
/// serveur.
fn preparer(demande: &Demande<'_>) -> Result<(Modele, Vec<Option<u32>>), String> {
    demande.options.verifier()?;
    let lu = parties::lire(demande.modele).map_err(|e| e.to_string())?;
    let chemin = lu.chemins.first().cloned().ok_or("Aucun fichier à mesurer.")?;
    let nom = chemin
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let reserve = inspecteur::partie_isolee(&lu.fichier).map(|_| RESERVE_PARTIE_ISOLEE);
    let mut modele = decrire(inspecteur::resumer(lu.fichier, "", false), nom, chemin);
    modele.reserve = reserve;
    if modele.experts.as_ref().is_some_and(|(cle, _, _)| !cle_sure(cle)) {
        return Err(
            "Le nom d'architecture de ce fichier contient des caractères inattendus : il n'est pas mesuré."
                .to_owned(),
        );
    }
    let valeurs: Vec<Option<u32>> = match &modele.experts {
        Some((_, _, totaux)) => valeurs_valides(&demande.valeurs, *totaux)?
            .into_iter()
            .map(Some)
            .collect(),
        None if demande.valeurs.is_empty() => vec![None],
        None => {
            return Err(
                "Ce modèle n'est pas un mélange d'experts : il n'y a pas de nombre d'experts à faire varier."
                    .to_owned(),
            );
        }
    };
    Ok((modele, valeurs))
}

/// Une valeur après l'autre ; une panne ou une annulation garde ce qui est déjà mesuré.
fn en_serie<R>(
    valeurs: Vec<Option<u32>>,
    suivi: &mut dyn Suivi,
    mut une: impl FnMut(Option<u32>, &mut dyn Suivi, (f64, f64)) -> Result<Option<R>, String>,
) -> Serie<R> {
    let mut serie = Serie {
        resultats: Vec::new(),
        erreur: None,
        annulee: false,
        avertissements: Vec::new(),
    };
    let pas = 1.0 / valeurs.len() as f64;
    for (rang, experts) in valeurs.into_iter().enumerate() {
        if suivi.annulee() {
            serie.annulee = true;
            break;
        }
        match une(experts, suivi, (rang as f64 * pas, pas)) {
            Ok(Some(resultat)) => serie.resultats.push(resultat),
            Ok(None) => {
                serie.annulee = true;
                break;
            }
            Err(erreur) => {
                serie.erreur = Some(erreur);
                break;
            }
        }
    }
    serie
}

/// Mène la série de vitesses.
///
/// # Errors
/// Réglages hors bornes, modèle illisible, ou valeurs d'experts qui ne conviennent pas à ce modèle.
pub fn mesurer(demande: &Demande<'_>, suivi: &mut dyn Suivi) -> Result<Serie<Resultat>, String> {
    let (modele, valeurs) = preparer(demande)?;
    let mut serie = en_serie(valeurs, suivi, |experts, suivi, part| {
        mesurer_une(demande, &modele, experts, suivi, part)
    });
    serie.avertissements.extend(modele.reserve.map(str::to_owned));
    Ok(serie)
}

/// Mène la série de qualité, sur les mêmes questions pour chaque valeur.
///
/// # Errors
/// Réglages hors bornes, modèle illisible, ou valeurs d'experts qui ne conviennent pas à ce modèle.
pub fn evaluer(
    demande: &Demande<'_>,
    exemples: &[Question],
    questions: &[Question],
    mode: Mode,
    suivi: &mut dyn Suivi,
) -> Result<Serie<ResultatQualite>, String> {
    let (modele, valeurs) = preparer(demande)?;
    if mode == Mode::Chat && !modele.gabarit {
        return Err("Ce modèle n'a pas de gabarit de chat : évalue-le en complétion brute.".to_owned());
    }
    let mut serie = en_serie(valeurs, suivi, |experts, suivi, part| {
        evaluer_une(
            demande,
            &modele,
            (exemples, questions),
            mode,
            experts,
            suivi,
            part,
        )
    });
    if serie.resultats.iter().any(|r| r.reflexion) {
        serie.avertissements.push(
            "Le modèle a réfléchi malgré la consigne : des réponses ont pu être coupées avant la fin."
                .to_owned(),
        );
    }
    serie.avertissements.extend(modele.reserve.map(str::to_owned));
    Ok(serie)
}
#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use super::*;
    use crate::essai::{Dossier, nom_de_partie, partie_gguf};

    /// Un faux llama-server : répond comme le vrai aux quatre chemins, et exige la clé sauf si `ouvert`.
    fn faux_serveur(ouvert: bool, generation: u32) -> u16 {
        let ecoute = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = ecoute.local_addr().unwrap().port();
        thread::spawn(move || {
            for flux in ecoute.incoming() {
                let Ok(mut flux) = flux else { return };
                let mut lecteur = BufReader::new(flux.try_clone().unwrap());
                let mut premiere = String::new();
                lecteur.read_line(&mut premiere).unwrap();
                let (mut longueur, mut cle) = (0usize, false);
                loop {
                    let mut ligne = String::new();
                    lecteur.read_line(&mut ligne).unwrap();
                    let basse = ligne.to_ascii_lowercase();
                    if let Some(n) = basse.strip_prefix("content-length:") {
                        longueur = n.trim().parse().unwrap();
                    }
                    cle |= basse.trim() == "authorization: bearer secret";
                    if ligne.trim().is_empty() {
                        break;
                    }
                }
                let mut corps = vec![0; longueur];
                lecteur.read_exact(&mut corps).unwrap();
                let chemin = premiere.split_whitespace().nth(1).unwrap_or("");
                let (code, reponse) = if !cle && !ouvert && chemin != "/health" {
                    (401, json!({}))
                } else {
                    (
                        200,
                        match chemin {
                            "/health" => json!({ "status": "ok" }),
                            "/tokenize" => json!({ "tokens": [1, 2, 3] }),
                            "/v1/chat/completions" => json!({ "choices": [{ "message": {
                                "content": "#### 42", "reasoning_content": "" } }] }),
                            "/completion" => json!({ "content": " 6 x 7 = 42. #### 42", "timings": {
                                "prompt_n": 512, "prompt_per_second": 900.0,
                                "predicted_n": generation, "predicted_per_second": 100.0 } }),
                            _ => json!({ "build_info": "b1-abc" }),
                        },
                    )
                };
                let texte = reponse.to_string();
                let _ = write!(
                    flux,
                    "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{texte}",
                    texte.len()
                );
            }
        });
        port
    }

    struct SansFenetre {
        annulee: bool,
        parts: Vec<f64>,
    }

    impl Suivi for SansFenetre {
        fn avancer(&mut self, part: f64, _detail: &str) {
            self.parts.push(part);
        }
        fn annulee(&self) -> bool {
            self.annulee
        }
        fn confier(&mut self, _enfant: &Child) -> Result<(), String> {
            Ok(())
        }
        fn occupation_carte(&self) -> Option<u32> {
            None
        }
        fn maintenant(&self) -> String {
            "2026-01-01T00:00:00Z".to_owned()
        }
    }

    fn suivi() -> SansFenetre {
        SansFenetre {
            annulee: false,
            parts: Vec::new(),
        }
    }

    #[test]
    fn le_protocole_rend_les_deux_vitesses_et_avance_jusqu_au_bout() {
        let client = Client::new(faux_serveur(false, 128), "secret");
        assert!(client.pret());
        client.exiger_la_cle().unwrap();
        let mut s = suivi();
        let (pp, tg, lus) = chronometrer(&client, &Options::default(), Some(8), &mut s, (0.0, 1.0))
            .unwrap()
            .unwrap();
        assert_eq!(lus, 512);
        assert!((pp.moyenne - 900.0).abs() < 1e-9 && (tg.moyenne - 100.0).abs() < 1e-9);
        assert_eq!(tg.echantillons.len(), 3);
        assert!(s.parts.windows(2).all(|w| w[0] < w[1]) && s.parts.last() < Some(&1.0));
    }

    #[test]
    fn un_serveur_qui_ignore_la_cle_est_refuse() {
        let client = Client::new(faux_serveur(true, 128), "secret");
        assert!(client.exiger_la_cle().unwrap_err().contains("clé"));
    }

    #[test]
    fn une_generation_ecourtee_ne_se_compare_pas() {
        let client = Client::new(faux_serveur(false, 12), "secret");
        let erreur = chronometrer(&client, &Options::default(), None, &mut suivi(), (0.0, 1.0));
        assert!(erreur.unwrap_err().contains("128"));
    }

    #[test]
    fn l_annulation_arrete_avant_la_requete_suivante() {
        let client = Client::new(faux_serveur(false, 128), "secret");
        let mut s = suivi();
        s.annulee = true;
        let rendu = chronometrer(&client, &Options::default(), None, &mut s, (0.0, 1.0)).unwrap();
        assert!(rendu.is_none() && s.parts.is_empty());
    }

    #[test]
    fn une_cle_piegee_ne_passe_pas_au_serveur() {
        assert!(cle_sure("qwen3-moe.expert_used_count"));
        assert!(!cle_sure("x=int:1,general.alignment.expert_used_count"));
        assert!(!cle_sure("a b"));
    }

    #[test]
    fn chaque_question_est_posee_et_notee() {
        let client = Client::new(faux_serveur(false, 128), "secret");
        let question = |reponse: &str| Question {
            question: "6 x 7 ?".to_owned(),
            answer: reponse.to_owned(),
        };
        let questions = [question("#### 42"), question("#### 43")];
        let mut s = suivi();
        let (reponses, reflexion) =
            interroger(&client, Mode::Brut, &[], &questions, Some(8), &mut s, (0.0, 1.0))
                .unwrap()
                .unwrap();
        assert!(!reflexion);
        let en_chat = poser(&client, Mode::Chat, &[], "6 x 7 ?").unwrap();
        assert_eq!(en_chat, ("#### 42".to_owned(), false));
        assert_eq!(reponses.len(), 2);
        assert!(reponses[0].note.strict && !reponses[1].note.strict);
        assert_eq!((reponses[1].numero, s.parts.len()), (2, 2));
        s.annulee = true;
        let rendu = interroger(&client, Mode::Chat, &[], &questions, None, &mut s, (0.0, 1.0)).unwrap();
        assert!(rendu.is_none());
    }

    fn demande(modele: &[PathBuf]) -> Demande<'_> {
        Demande {
            executable: Path::new("llama-server.exe"),
            modele,
            moteur_nom: "llama-cpp",
            moteur_version: "1.0.0",
            carte_graphique: None,
            options: Options::default(),
            valeurs: Vec::new(),
        }
    }

    #[test]
    fn un_modele_decoupe_se_mesure_et_se_decrit_en_entier() {
        let d = Dossier::nouveau("banc-entier");
        let a = d.poser(&nom_de_partie("m", 0, 2), &partie_gguf(0, 2, 2, "a"));
        let b = d.poser(&nom_de_partie("m", 1, 2), &partie_gguf(1, 2, 2, "b"));
        let taille = std::fs::metadata(&a).unwrap().len() + std::fs::metadata(&b).unwrap().len();
        let fichiers = [b, a.clone()];
        let (modele, _) = preparer(&demande(&fichiers)).unwrap();
        assert_eq!(modele.chemin, a);
        assert_eq!(modele.decrit.fichier, "m-00001-of-00002.gguf");
        assert_eq!(
            (modele.decrit.taille_octets, modele.decrit.parametres),
            (taille, 8)
        );
        assert!(modele.reserve.is_none());
    }

    #[test]
    fn une_partie_seule_met_une_reserve_sur_la_serie() {
        let d = Dossier::nouveau("banc-isolee");
        let fichiers = [d.poser(&nom_de_partie("m", 0, 2), &partie_gguf(0, 2, 2, "a"))];
        let (modele, _) = preparer(&demande(&fichiers)).unwrap();
        assert_eq!(modele.decrit.parametres, 4);
        assert!(modele.reserve.is_some_and(|r| r.contains("un seul fichier")));
    }

    #[test]
    fn des_repetitions_effondrees_sont_dites_avec_leur_valeur_d_experts() {
        let saine = Vitesse::de(vec![83.0, 84.0, 82.0]);
        let effondree = Vitesse::de(vec![74.7, 73.5, 19.3]);
        assert!(divergences(Some(8), &saine, &saine).is_empty());
        let liste = divergences(Some(12), &saine, &effondree);
        assert_eq!(liste.len(), 1);
        assert!(liste[0].starts_with("À 12 experts actifs"), "{}", liste[0]);
        assert!(
            liste[0].contains("de la génération vont de 19,3 à 74,7"),
            "{}",
            liste[0]
        );
        assert_eq!(divergences(Some(1), &effondree, &effondree).len(), 2);
        assert!(divergences(Some(1), &effondree, &saine)[0].starts_with("À 1 expert actif,"));
        assert!(divergences(None, &saine, &effondree)[0].starts_with("Modèle tel quel,"));
    }

    #[test]
    fn les_avertissements_disent_ce_qui_fausse_ou_degrade() {
        let options = Options {
            repetitions: 1,
            ..Options::default()
        };
        let liste = avertissements(Some(40), &options, Some(8), Some(4));
        assert!(liste.iter().any(|a| a.contains("40 %")));
        assert!(liste.iter().any(|a| a.contains("Moins de 3")));
        assert!(liste.iter().any(|a| a.contains("Moins d'experts")));
        assert!(avertissements(Some(5), &Options::default(), Some(8), Some(8)).is_empty());
    }
}

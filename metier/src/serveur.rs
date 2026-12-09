//! Un `llama-server` en processus enfant, et le petit client qui lui parle.
//!
//! Il n'écoute que sur `127.0.0.1`, sur un port libre, avec une clé tirée au hasard pour ce seul lancement, passée par
//! son environnement et écrite nulle part. Les requêtes ne passent par aucun proxy et ne suivent aucune redirection. Il
//! est arrêté dès qu'on le lâche. Sa sortie est lue en continu (un tuyau qu'on ne vide pas finit par bloquer un serveur
//! bavard) : seules ses dernières lignes sont gardées, pour expliquer une panne.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::mesure::Options;

const HOTE: &str = "127.0.0.1";
const LIGNES_GARDEES: usize = 200;
const TAILLE_MAX_REPONSE: u64 = 8 * 1024 * 1024;
/// Entre deux demandes « le serveur est-il prêt ? ».
const SONDAGE: Duration = Duration::from_millis(500);

/// Un port libre sur la boucle locale.
///
/// # Errors
/// Aucun port ne s'ouvre.
pub fn port_libre() -> Result<u16, String> {
    TcpListener::bind((HOTE, 0))
        .and_then(|ecoute| ecoute.local_addr())
        .map(|adresse| adresse.port())
        .map_err(|e| format!("Aucun port local libre : {e}."))
}

/// Une clé d'API tirée au hasard par le système.
///
/// # Errors
/// Le système ne fournit pas d'aléa.
pub fn cle_aleatoire() -> Result<String, String> {
    let mut octets = [0u8; 24];
    getrandom::fill(&mut octets).map_err(|e| format!("Pas d'aléa disponible : {e}."))?;
    Ok(octets.iter().map(|o| format!("{o:02x}")).collect())
}

/// Les arguments du serveur. `surcharge` règle le nombre d'experts actifs sans écrire le modèle.
#[must_use]
pub fn arguments(
    modele: &Path,
    port: u16,
    options: &Options,
    surcharge: Option<(&str, u32)>,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["-m".into(), modele.into()];
    let mut ajouter = |nom: &str, valeur: String| {
        args.push(nom.into());
        args.push(valeur.into());
    };
    ajouter("--host", HOTE.to_owned());
    ajouter("--port", port.to_string());
    ajouter("-np", "1".to_owned());
    ajouter("-c", options.contexte.to_string());
    if let Some((cle, experts)) = surcharge {
        ajouter("--override-kv", format!("{cle}=int:{experts}"));
    }
    for (nom, valeur) in [
        ("-ngl", options.couches_gpu),
        ("-ncmoe", options.experts_cpu),
        ("-t", options.threads),
    ] {
        if let Some(valeur) = valeur {
            ajouter(nom, valeur.to_string());
        }
    }
    if let Some(flash) = &options.flash_attn {
        ajouter("-fa", flash.clone());
    }
    args.push("--no-webui".into());
    args
}

/// Le client d'un serveur : une adresse locale et sa clé.
pub struct Client {
    base: String,
    cle: String,
}

impl Client {
    /// Le client du serveur qui écoute sur ce port.
    #[must_use]
    pub fn new(port: u16, cle: &str) -> Self {
        Self {
            base: format!("http://{HOTE}:{port}"),
            cle: cle.to_owned(),
        }
    }

    // Exception à la règle « clients HTTP par le socle » : elle évite un TLS manquant en HTTPS. Ici tout est en HTTP,
    // vers 127.0.0.1 seulement (adresse bâtie par `new`, aucune redirection) ; le client du socle impose HTTPS et le
    // proxy de Windows, dont ni l'un ni l'autre n'a sa place sur la boucle locale.
    #[allow(clippy::disallowed_methods)]
    fn agent(delai: Duration) -> ureq::Agent {
        // Jamais de proxy : la requête ne va que vers cette machine.
        ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(delai))
            .build()
            .into()
    }

    /// Le code de réponse et le corps. `corps` fait un `POST`.
    fn requete(
        &self,
        chemin: &str,
        corps: Option<&Value>,
        avec_cle: bool,
        delai: Duration,
    ) -> Result<(u16, String), String> {
        let url = format!("{}{chemin}", self.base);
        let autorisation = format!("Bearer {}", self.cle);
        let agent = Self::agent(delai);
        let reponse = match corps {
            Some(corps) => {
                let mut demande = agent.post(&url).header("Content-Type", "application/json");
                if avec_cle {
                    demande = demande.header("Authorization", &autorisation);
                }
                demande.send(corps.to_string())
            }
            None => {
                let mut demande = agent.get(&url);
                if avec_cle {
                    demande = demande.header("Authorization", &autorisation);
                }
                demande.call()
            }
        };
        let mut reponse = reponse.map_err(|e| format!("Pas de réponse de llama-server à {chemin} ({e})."))?;
        let code = reponse.status().as_u16();
        let texte = reponse
            .body_mut()
            .with_config()
            .limit(TAILLE_MAX_REPONSE)
            .read_to_string()
            .map_err(|e| format!("Réponse illisible de llama-server à {chemin} ({e})."))?;
        Ok((code, texte))
    }

    /// Une requête authentifiée qui attend du JSON et un code 200.
    ///
    /// # Errors
    /// Pas de réponse, un autre code, ou un corps qui n'est pas du JSON.
    pub fn appeler(&self, chemin: &str, corps: Option<&Value>, delai: Duration) -> Result<Value, String> {
        let (code, texte) = self.requete(chemin, corps, true, delai)?;
        if code != 200 {
            return Err(format!("llama-server a répondu {code} à {chemin}."));
        }
        serde_json::from_str(&texte).map_err(|_| format!("llama-server n'a pas répondu en JSON à {chemin}."))
    }

    /// Le modèle est-il chargé ?
    #[must_use]
    pub fn pret(&self) -> bool {
        self.requete("/health", None, false, Duration::from_secs(5))
            .ok()
            .filter(|(code, _)| *code == 200)
            .and_then(|(_, texte)| serde_json::from_str::<Value>(&texte).ok())
            .is_some_and(|v| v.get("status").and_then(Value::as_str) == Some("ok"))
    }

    /// Vérifie que le serveur refuse une requête sans la clé : un moteur qui l'ignorerait laisserait n'importe quel
    /// programme de la machine s'en servir.
    ///
    /// # Errors
    /// Le serveur répond à une requête sans clé.
    pub fn exiger_la_cle(&self) -> Result<(), String> {
        let corps = serde_json::json!({ "content": "a" });
        let (code, _) = self.requete("/tokenize", Some(&corps), false, Duration::from_secs(30))?;
        if code == 401 {
            return Ok(());
        }
        Err("Ce moteur n'applique pas la clé d'accès : la mesure est abandonnée.".to_owned())
    }
}

/// Le serveur lancé. Il est arrêté quand cette valeur est lâchée.
pub struct Serveur {
    enfant: Child,
    journal: Arc<Mutex<VecDeque<String>>>,
}

fn lire_en_continu(flux: impl Read + Send + 'static, journal: Arc<Mutex<VecDeque<String>>>) {
    thread::spawn(move || {
        let mut lecteur = BufReader::new(flux);
        let mut ligne = Vec::new();
        while lecteur.read_until(b'\n', &mut ligne).is_ok_and(|n| n > 0) {
            let texte = String::from_utf8_lossy(&ligne).trim().to_owned();
            ligne.clear();
            if texte.is_empty() {
                continue;
            }
            let mut garde = journal.lock().unwrap_or_else(PoisonError::into_inner);
            if garde.len() == LIGNES_GARDEES {
                garde.pop_front();
            }
            garde.push_back(texte);
        }
    });
}

impl Serveur {
    /// Lance `executable`. `confier` reçoit le processus aussitôt, pour l'attacher à la vie de l'appli.
    ///
    /// # Errors
    /// L'exécutable ne se lance pas, ou `confier` le refuse (le processus est alors arrêté).
    pub fn lancer(
        executable: &Path,
        args: &[OsString],
        cle: &str,
        confier: impl FnOnce(&Child) -> Result<(), String>,
    ) -> Result<Self, String> {
        let mut commande = Command::new(executable);
        commande
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(dossier) = executable.parent() {
            commande.current_dir(dossier);
        }
        // Des variables LLAMA_… changeraient les réglages sans qu'ils figurent dans la configuration.
        for (nom, _) in std::env::vars_os() {
            if nom.to_string_lossy().to_ascii_uppercase().starts_with("LLAMA_") {
                commande.env_remove(nom);
            }
        }
        commande.env("LLAMA_API_KEY", cle);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            /// Pas de fenêtre de console derrière l'appli.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            commande.creation_flags(CREATE_NO_WINDOW);
        }
        let enfant = commande
            .spawn()
            .map_err(|e| format!("Impossible de lancer llama-server : {e}."))?;
        let mut serveur = Self {
            enfant,
            journal: Arc::new(Mutex::new(VecDeque::new())),
        };
        confier(&serveur.enfant)?;
        if let Some(flux) = serveur.enfant.stdout.take() {
            lire_en_continu(flux, Arc::clone(&serveur.journal));
        }
        if let Some(flux) = serveur.enfant.stderr.take() {
            lire_en_continu(flux, Arc::clone(&serveur.journal));
        }
        Ok(serveur)
    }

    /// Les dernières lignes de sa sortie, pour expliquer une panne.
    #[must_use]
    pub fn fin_du_journal(&self) -> String {
        let garde = self.journal.lock().unwrap_or_else(PoisonError::into_inner);
        let debut = garde.len().saturating_sub(3);
        let lignes: Vec<&str> = garde.iter().skip(debut).map(String::as_str).collect();
        if lignes.is_empty() {
            "aucun message".to_owned()
        } else {
            lignes.join(" | ")
        }
    }

    /// Attend que le modèle soit chargé. `Ok(false)` si l'annulation est demandée entre-temps.
    ///
    /// # Errors
    /// Le serveur s'arrête, ou n'est pas prêt dans le délai.
    pub fn attendre_pret(
        &mut self,
        client: &Client,
        delai: Duration,
        annulee: impl Fn() -> bool,
    ) -> Result<bool, String> {
        let debut = Instant::now();
        loop {
            if let Ok(Some(statut)) = self.enfant.try_wait() {
                // Le temps que les lecteurs ramassent les dernières lignes.
                thread::sleep(Duration::from_millis(200));
                return Err(format!(
                    "llama-server s'est arrêté ({statut}) avant d'être prêt : {}",
                    self.fin_du_journal()
                ));
            }
            if annulee() {
                return Ok(false);
            }
            if client.pret() {
                return Ok(true);
            }
            if debut.elapsed() >= delai {
                return Err(format!(
                    "llama-server n'était pas prêt après {} s : il a été arrêté.",
                    delai.as_secs()
                ));
            }
            thread::sleep(SONDAGE);
        }
    }
}

impl Drop for Serveur {
    fn drop(&mut self) {
        // Un serveur déjà fini fait échouer `kill` : il n'y a alors rien à arrêter.
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn textes(args: &[OsString]) -> Vec<String> {
        args.iter().map(|a| a.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn le_serveur_n_ecoute_que_sur_la_boucle_locale_et_la_cle_n_est_pas_un_argument() {
        let args = textes(&arguments(
            Path::new("m.gguf"),
            1234,
            &Options::default(),
            Some(("zzz.expert_used_count", 4)),
        ));
        assert!(args.windows(2).any(|w| w == ["--host", "127.0.0.1"]));
        assert!(
            args.windows(2)
                .any(|w| w == ["--override-kv", "zzz.expert_used_count=int:4"])
        );
        assert!(!args.iter().any(|a| a == "--api-key" || a == "-ngl"));
    }

    #[test]
    fn les_reglages_choisis_deviennent_des_arguments() {
        let options = Options {
            couches_gpu: Some(0),
            experts_cpu: Some(3),
            threads: Some(8),
            flash_attn: Some("off".to_owned()),
            ..Options::default()
        };
        let args = textes(&arguments(Path::new("m.gguf"), 1, &options, None));
        for paire in [["-ngl", "0"], ["-ncmoe", "3"], ["-t", "8"], ["-fa", "off"]] {
            assert!(args.windows(2).any(|w| w == paire), "{paire:?}");
        }
        assert!(!args.iter().any(|a| a == "--override-kv"));
    }

    #[test]
    fn la_cle_et_le_port_sont_neufs_a_chaque_fois() {
        let (a, b) = (cle_aleatoire().unwrap(), cle_aleatoire().unwrap());
        assert!(a.len() == 48 && a != b);
        assert!(port_libre().unwrap() > 0);
    }

    #[test]
    fn un_executable_absent_donne_un_message_clair() {
        let absent = std::env::temp_dir().join("etabli-moteur-absent-9f2.exe");
        let erreur = Serveur::lancer(&absent, &[], "c", |_| Ok(())).err().unwrap();
        assert!(erreur.contains("Impossible de lancer"));
    }
}

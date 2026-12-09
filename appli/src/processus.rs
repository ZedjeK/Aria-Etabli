//! Attache les serveurs lancés à la vie de l'appli, par un « job » de Windows : quand l'appli s'arrête, même sans
//! prévenir, Windows ferme le job et tue les processus qu'il contient. Aucun serveur ne reste derrière.

use std::os::windows::io::AsRawHandle;
use std::process::Child;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
};

/// Un job dont la fermeture tue tout ce qu'il contient.
pub struct Attache(HANDLE);

impl Attache {
    /// Crée le job.
    ///
    /// # Errors
    /// Windows refuse de le créer ou de le régler.
    #[allow(unsafe_code)]
    pub fn nouvelle() -> Result<Self, String> {
        let echec = |e: windows::core::Error| format!("Impossible de préparer l'arrêt du serveur : {e}.");
        // SAFETY : aucun pointeur n'est passé ; la poignée rendue est fermée par `Drop`.
        let job = unsafe { CreateJobObjectW(None, None) }.map_err(echec)?;
        let attache = Self(job);
        let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let taille =
            u32::try_from(size_of_val(&limites)).map_err(|_| "Réglage du job impossible.".to_owned())?;
        // SAFETY : `limites` vit pendant l'appel, et `taille` est sa taille exacte pour cette classe d'information.
        unsafe {
            SetInformationJobObject(
                attache.0,
                JobObjectExtendedLimitInformation,
                (&raw const limites).cast(),
                taille,
            )
        }
        .map_err(echec)?;
        Ok(attache)
    }

    /// Place le processus dans le job.
    ///
    /// # Errors
    /// Windows refuse : le processus ne serait pas arrêté avec l'appli.
    #[allow(unsafe_code)]
    pub fn confier(&self, enfant: &Child) -> Result<(), String> {
        let processus = HANDLE(enfant.as_raw_handle());
        // SAFETY : les deux poignées sont valides pendant l'appel (`enfant` est emprunté).
        unsafe { AssignProcessToJobObject(self.0, processus) }
            .map_err(|e| format!("Impossible d'attacher le serveur à l'appli : {e}."))
    }
}

impl Drop for Attache {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY : la poignée vient de `CreateJobObjectW` et n'est fermée qu'ici. Un échec ne se rattrape pas.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

//! Verrou de fichier (F-03) : un seul PC écrit dans un fichier `.pointo` à la fois.
//!
//! Le verrou est un petit fichier `Nom.pointo.lock` posé à côté du fichier de comptes
//! (donc synchronisé avec lui par OneDrive ou Google Drive, ce qui protège aussi un second PC).
//! Il contient le nom du PC et l'heure d'ouverture. Si le verrou existe déjà, l'ouverture se
//! fait en lecture seule avec un avertissement qui nomme l'occupant. Après un plantage, le
//! verrou peut rester : l'utilisateur peut alors le reprendre (`Fichier::ouvrir_en_forcant`).

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Qui a ouvert le fichier, et quand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Occupant {
    pub machine: String,
    pub processus: u32,
    /// Horodatage ISO 8601 en UTC.
    pub depuis: String,
}

impl Occupant {
    /// L'occupant, c'est ce processus-ci.
    pub fn actuel() -> Self {
        Occupant {
            machine: nom_machine(),
            processus: std::process::id(),
            depuis: jiff::Timestamp::now().to_string(),
        }
    }
}

fn nom_machine() -> String {
    ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "PC inconnu".to_owned())
}

/// Le verrou est-il abandonné ? Posé par ce PC, par un Pointo qui ne tourne plus (fermé
/// brutalement, ou remplacé par une mise à jour) : il peut être repris sans rien demander.
/// Dans le doute (autre PC, processus vivant, vérification impossible), il ne l'est pas.
pub fn abandonne(occupant: &Occupant) -> bool {
    occupant.machine.eq_ignore_ascii_case(&nom_machine())
        && occupant.processus != std::process::id()
        && occupant.processus != 0
        && processus_vivant(occupant.processus) == Some(false)
}

/// `Some(true)` si un Pointo tourne sous ce numéro de processus, `None` si on ne sait pas.
#[cfg(windows)]
fn processus_vivant(pid: u32) -> Option<bool> {
    use std::os::windows::process::CommandExt;
    const SANS_FENETRE: u32 = 0x0800_0000;
    let sortie = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .creation_flags(SANS_FENETRE)
        .output()
        .ok()?;
    if !sortie.status.success() {
        return None;
    }
    let texte = String::from_utf8_lossy(&sortie.stdout).to_lowercase();
    // Un autre programme a pu reprendre le même numéro : seul un Pointo compte.
    Some(texte.contains(&format!("\"{pid}\"")) && texte.contains("pointo"))
}

#[cfg(target_os = "linux")]
fn processus_vivant(pid: u32) -> Option<bool> {
    Some(Path::new(&format!("/proc/{pid}")).exists())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn processus_vivant(_pid: u32) -> Option<bool> {
    None
}

/// Chemin du fichier verrou d'un fichier de comptes.
pub fn chemin_verrou(fichier: &Path) -> PathBuf {
    let mut nom = fichier.as_os_str().to_owned();
    nom.push(".lock");
    PathBuf::from(nom)
}

/// Verrou tenu par ce processus ; supprimé à la fermeture (`Drop`).
#[derive(Debug)]
pub struct Verrou {
    chemin: PathBuf,
}

/// Résultat d'une tentative de prise de verrou.
#[derive(Debug)]
pub enum Prise {
    Obtenu(Verrou),
    /// Déjà pris : l'occupant lu dans le fichier verrou (ou `None` s'il est illisible).
    Occupe(Option<Occupant>),
}

impl Verrou {
    /// Tente de poser le verrou, de façon atomique (`create_new`).
    pub fn prendre(fichier: &Path) -> std::io::Result<Prise> {
        let chemin = chemin_verrou(fichier);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&chemin)
        {
            Ok(mut f) => {
                let json = serde_json::to_string(&Occupant::actuel()).unwrap_or_default();
                f.write_all(json.as_bytes())?;
                Ok(Prise::Obtenu(Verrou { chemin }))
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let occupant = std::fs::read_to_string(&chemin)
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok());
                Ok(Prise::Occupe(occupant))
            }
            Err(e) => Err(e),
        }
    }

    /// Reprend un verrou resté après un plantage : l'ancien est écrasé.
    pub fn reprendre(fichier: &Path) -> std::io::Result<Verrou> {
        let chemin = chemin_verrou(fichier);
        let json = serde_json::to_string(&Occupant::actuel()).unwrap_or_default();
        std::fs::write(&chemin, json)?;
        Ok(Verrou { chemin })
    }
}

impl Drop for Verrou {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.chemin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verrou_d_un_pointo_arrete_abandonne() {
        let ici = Occupant::actuel();
        // Ce processus-ci : pas abandonné.
        assert!(!abandonne(&ici));
        // Un autre PC : jamais repris sans demander.
        let ailleurs = Occupant {
            machine: "AUTRE-PC-INEXISTANT".into(),
            ..ici.clone()
        };
        assert!(!abandonne(&ailleurs));
        // Ce PC, processus disparu.
        #[cfg(target_os = "linux")]
        {
            let mort = Occupant {
                processus: u32::MAX - 7,
                ..ici
            };
            assert!(abandonne(&mort));
        }
    }
}

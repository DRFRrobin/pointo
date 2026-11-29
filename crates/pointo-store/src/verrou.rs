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

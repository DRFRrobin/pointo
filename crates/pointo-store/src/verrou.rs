//! Verrou de fichier (F-03) : un seul PC écrit dans un fichier `.pointo` à la fois.
//!
//! Le verrou est un petit fichier `Nom.pointo.lock` posé à côté du fichier de comptes
//! (donc synchronisé avec lui par OneDrive ou Google Drive, ce qui protège aussi un second PC).
//! Il contient le nom du PC et l'heure d'ouverture. Si le verrou existe déjà, l'ouverture se
//! fait en lecture seule avec un avertissement qui nomme l'occupant. Après un plantage, le
//! verrou peut rester : l'utilisateur peut alors le reprendre (`Fichier::ouvrir_en_forcant`).
//!
//! Tant que le fichier est ouvert, Pointo donne régulièrement signe de vie dans le verrou
//! (`vu`, voir [`Verrou::rafraichir`]) : un verrou qui n'a plus bougé depuis
//! [`DELAI_PERIME_MINUTES`] vient sans doute d'un Pointo arrêté brutalement sur un autre PC.
//! Un verrou n'est jamais supprimé, ni rafraîchi, s'il n'est plus le nôtre (repris ailleurs
//! par « Reprendre la main ») : le Pointo qui l'a perdu passe alors en lecture seule.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Qui a ouvert le fichier, et quand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Occupant {
    pub machine: String,
    pub processus: u32,
    /// Horodatage ISO 8601 en UTC.
    pub depuis: String,
    /// Dernier signe de vie (ISO 8601, UTC), absent dans les verrous des versions avant 0.1.86.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vu: Option<String>,
}

/// Un verrou sans signe de vie depuis ce délai est présenté comme sans doute abandonné.
pub const DELAI_PERIME_MINUTES: i64 = 30;

/// Intervalle entre deux signes de vie dans le verrou.
pub const INTERVALLE_SIGNE_DE_VIE_SECONDES: u64 = 120;

impl Occupant {
    /// L'occupant, c'est ce processus-ci.
    pub fn actuel() -> Self {
        Occupant {
            machine: nom_machine(),
            processus: std::process::id(),
            depuis: jiff::Timestamp::now().to_string(),
            vu: None,
        }
    }

    /// Même session de Pointo (même PC, même processus, même ouverture) : `vu` est ignoré.
    pub fn meme_session(&self, autre: &Occupant) -> bool {
        self.machine == autre.machine
            && self.processus == autre.processus
            && self.depuis == autre.depuis
    }

    /// Minutes écoulées depuis le dernier signe de vie (ou depuis l'ouverture), si connues.
    pub fn minutes_sans_signe_de_vie(&self) -> Option<i64> {
        let dernier = self.vu.as_deref().unwrap_or(&self.depuis);
        let t: jiff::Timestamp = dernier.parse().ok()?;
        let ecart = jiff::Timestamp::now().as_second() - t.as_second();
        Some((ecart / 60).max(0))
    }

    /// Le verrou n'a plus donné signe de vie depuis longtemps (Pointo arrêté brutalement).
    pub fn perime(&self) -> bool {
        self.minutes_sans_signe_de_vie()
            .is_some_and(|m| m >= DELAI_PERIME_MINUTES)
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
    let sortie = std::process::Command::new(pointo_core::programmes::outil_windows("tasklist.exe"))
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

/// Verrou tenu par ce processus ; supprimé à la fermeture (`Drop`), s'il est encore le nôtre.
#[derive(Debug)]
pub struct Verrou {
    chemin: PathBuf,
    occupant: Occupant,
}

/// Lit l'occupant d'un fichier verrou (`None` si absent ou illisible).
pub fn lire(fichier: &Path) -> Option<Occupant> {
    std::fs::read_to_string(chemin_verrou(fichier))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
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
                let occupant = Occupant::actuel();
                let json = serde_json::to_string(&occupant).unwrap_or_default();
                f.write_all(json.as_bytes())?;
                Ok(Prise::Obtenu(Verrou { chemin, occupant }))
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
        let occupant = Occupant::actuel();
        let json = serde_json::to_string(&occupant).unwrap_or_default();
        std::fs::write(&chemin, json)?;
        Ok(Verrou { chemin, occupant })
    }

    /// Vrai si le fichier verrou est toujours le nôtre (pas repris par un autre PC). Un
    /// verrou disparu (supprimé à la main, pas encore resynchronisé) compte comme le nôtre :
    /// seul un verrou posé par quelqu'un d'autre prouve qu'on l'a perdu.
    pub fn encore_a_nous(&self) -> bool {
        match std::fs::read_to_string(&self.chemin) {
            Ok(t) => serde_json::from_str::<Occupant>(&t)
                .map(|o| o.meme_session(&self.occupant))
                .unwrap_or(true),
            Err(_) => true,
        }
    }

    /// Donne signe de vie : réécrit le verrou avec l'heure actuelle dans `vu`. Retourne
    /// `false`, sans rien écrire, si le verrou a été repris par quelqu'un d'autre.
    pub fn rafraichir(&mut self) -> std::io::Result<bool> {
        if !self.encore_a_nous() {
            return Ok(false);
        }
        self.occupant.vu = Some(jiff::Timestamp::now().to_string());
        let json = serde_json::to_string(&self.occupant).unwrap_or_default();
        std::fs::write(&self.chemin, json)?;
        Ok(true)
    }
}

impl Drop for Verrou {
    /// Libère le verrou, sauf s'il a été repris entre-temps par un autre PC : le supprimer
    /// laisserait un troisième Pointo ouvrir le fichier en écriture pendant que l'autre écrit.
    fn drop(&mut self) {
        if self.encore_a_nous() {
            let _ = std::fs::remove_file(&self.chemin);
        }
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
        assert!(!ailleurs.perime(), "verrou tout juste posé");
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

    #[test]
    fn verrou_repris_ailleurs_ni_supprime_ni_rafraichi() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("F.pointo");
        let Prise::Obtenu(mut a) = Verrou::prendre(&f).unwrap() else {
            panic!("verrou libre")
        };
        assert!(a.rafraichir().unwrap());
        assert!(lire(&f).unwrap().vu.is_some());
        // Un autre PC reprend la main.
        let autre = Occupant {
            machine: "AUTRE-PC".into(),
            processus: 7,
            depuis: "2026-12-05T20:00:00Z".into(),
            vu: None,
        };
        std::fs::write(chemin_verrou(&f), serde_json::to_string(&autre).unwrap()).unwrap();
        assert!(!a.encore_a_nous());
        assert!(!a.rafraichir().unwrap());
        drop(a);
        assert_eq!(
            lire(&f),
            Some(autre),
            "le verrou de l'autre PC reste en place"
        );
    }

    #[test]
    fn verrou_sans_signe_de_vie_perime() {
        let vieux = Occupant {
            machine: "AUTRE-PC".into(),
            processus: 7,
            depuis: "2026-01-01T08:00:00Z".into(),
            vu: Some("2026-01-01T09:00:00Z".into()),
        };
        assert!(vieux.perime());
        let illisible = Occupant {
            depuis: "pas une date".into(),
            vu: None,
            ..vieux
        };
        assert!(!illisible.perime(), "dans le doute, pas périmé");
    }
}

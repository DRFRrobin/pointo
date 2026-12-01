//! Le module téléchargeable : quels fichiers, où les prendre, où les ranger, comment les vérifier.
//!
//! Les fichiers sont publiés dans une release dédiée du dépôt (`module-ocr-v1`), construite par
//! le workflow « Module OCR ». Leur taille et leur empreinte SHA-256 sont écrites ici, dans le
//! programme : un fichier abîmé ou modifié est refusé. Le téléchargement lui-même est fait par
//! l'application (avec reprise), ce crate ne touche pas au réseau.
//!
//! Le module est rangé dans le dossier de données de l'utilisateur, sous `modules/ocr-v1/`.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ErreurOcr;

/// Version du module, qui change quand les modèles changent.
pub const VERSION: &str = "1";

/// Dossier de la release qui héberge le module.
pub const ADRESSE_RELEASE: &str =
    "https://github.com/DRFRrobin/pointo/releases/download/module-ocr-v1/";

/// Nom du moteur ONNX Runtime pour Windows (x64), seul système visé par Pointo.
pub const BIBLIOTHEQUE: &str = "onnxruntime.dll";
pub const DETECTION: &str = "detection.onnx";
pub const RECONNAISSANCE: &str = "reconnaissance.onnx";
pub const DICTIONNAIRE: &str = "dictionnaire.txt";
pub const LICENCES: &str = "LICENCES.txt";

/// Suffixe d'un fichier en cours de téléchargement (gardé pour reprendre après une coupure).
pub const SUFFIXE_PARTIEL: &str = ".part";
/// Fichier témoin : la suppression n'a pas pu finir (moteur encore chargé), à reprendre au démarrage.
const TEMOIN_SUPPRESSION: &str = "a-supprimer";

/// Un fichier du module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FichierModule {
    pub nom: &'static str,
    pub taille: u64,
    /// Empreinte SHA-256, en hexadécimal minuscule.
    pub sha256: &'static str,
}

impl FichierModule {
    pub fn adresse(&self) -> String {
        format!("{ADRESSE_RELEASE}{}", self.nom)
    }
}

/// Fichiers publiés par le workflow « Module OCR » (voir le résumé de son exécution) :
/// 25 Mo en tout.
pub const FICHIERS: &[FichierModule] = &[
    FichierModule {
        nom: BIBLIOTHEQUE,
        taille: 12_418_080,
        sha256: "579b636403983254346a5c1d80bd28f1519cd1e284cd204f8d4ff41f8d711559",
    },
    FichierModule {
        nom: DETECTION,
        taille: 4_826_518,
        sha256: "a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d",
    },
    FichierModule {
        nom: RECONNAISSANCE,
        taille: 8_024_488,
        sha256: "ee6df5874d9ec7ff1a0b01e44b081e01b2c28ed60ffa42c3943fa9fd16b96fd3",
    },
    FichierModule {
        nom: DICTIONNAIRE,
        taille: 2_616,
        sha256: "ccbcc45730b3fbbd9050c5bc74db6a99067141ef1035e3d14889a84a6b9b1aff",
    },
    FichierModule {
        nom: LICENCES,
        taille: 335_150,
        sha256: "da029e514dc91817a9c72d21a43f59d445f6d66cdc3434224700c16a2cabe9eb",
    },
];

/// Taille totale à télécharger, en octets.
pub fn taille_totale() -> u64 {
    FICHIERS.iter().map(|f| f.taille).sum()
}

/// Dossier du module dans le dossier de données de l'application.
pub fn dossier(donnees: &Path) -> PathBuf {
    donnees.join("modules").join(format!("ocr-v{VERSION}"))
}

/// Où en est l'installation, d'après la taille des fichiers (rapide, sans calcul d'empreinte).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "etat", rename_all = "snake_case")]
pub enum EtatModule {
    Absent,
    /// Téléchargement commencé puis interrompu : on pourra reprendre.
    Partiel {
        presents: u64,
        total: u64,
    },
    Installe,
}

fn taille(chemin: &Path) -> u64 {
    std::fs::metadata(chemin).map(|m| m.len()).unwrap_or(0)
}

/// Octets déjà présents pour un fichier (complet ou en cours).
pub fn octets_presents(dossier: &Path, f: &FichierModule) -> u64 {
    let complet = dossier.join(f.nom);
    if complet.is_file() {
        return taille(&complet);
    }
    taille(&dossier.join(format!("{}{SUFFIXE_PARTIEL}", f.nom))).min(f.taille)
}

pub fn etat(dossier: &Path) -> EtatModule {
    if dossier.join(TEMOIN_SUPPRESSION).exists() {
        return EtatModule::Absent;
    }
    let complets = FICHIERS
        .iter()
        .all(|f| taille(&dossier.join(f.nom)) == f.taille && dossier.join(f.nom).is_file());
    if complets {
        return EtatModule::Installe;
    }
    let presents: u64 = FICHIERS.iter().map(|f| octets_presents(dossier, f)).sum();
    if presents == 0 {
        EtatModule::Absent
    } else {
        EtatModule::Partiel {
            presents,
            total: taille_totale(),
        }
    }
}

/// Empreinte SHA-256 d'un fichier, en hexadécimal minuscule.
pub fn empreinte(chemin: &Path) -> std::io::Result<String> {
    let mut fichier = std::fs::File::open(chemin)?;
    let mut hacheur = Sha256::new();
    let mut tampon = vec![0u8; 1 << 16];
    loop {
        let n = fichier.read(&mut tampon)?;
        if n == 0 {
            break;
        }
        hacheur.update(&tampon[..n]);
    }
    Ok(hacheur
        .finalize()
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect())
}

/// Vérifie la taille et l'empreinte d'un fichier téléchargé.
pub fn verifier_fichier(chemin: &Path, attendu: &FichierModule) -> Result<(), ErreurOcr> {
    let lu = taille(chemin);
    if lu != attendu.taille {
        return Err(ErreurOcr::Abime(format!(
            "{} fait {lu} octets au lieu de {}",
            attendu.nom, attendu.taille
        )));
    }
    if empreinte(chemin)? != attendu.sha256 {
        return Err(ErreurOcr::Abime(format!(
            "l'empreinte de {} ne correspond pas",
            attendu.nom
        )));
    }
    Ok(())
}

/// Vérifie tout le module (taille et empreinte de chaque fichier), avant de le charger.
pub fn verifier(dossier: &Path) -> Result<(), ErreurOcr> {
    if etat(dossier) != EtatModule::Installe {
        return Err(ErreurOcr::NonInstalle);
    }
    FICHIERS
        .iter()
        .try_for_each(|f| verifier_fichier(&dossier.join(f.nom), f))
}

/// Supprime le module. Renvoie `false` si un fichier est encore utilisé (moteur chargé sous
/// Windows) : il sera effacé au prochain démarrage, et le module est déjà considéré absent.
pub fn supprimer(dossier: &Path) -> std::io::Result<bool> {
    if !dossier.exists() {
        return Ok(true);
    }
    match std::fs::remove_dir_all(dossier) {
        Ok(()) => Ok(true),
        Err(_) if dossier.exists() => {
            std::fs::write(dossier.join(TEMOIN_SUPPRESSION), b"")?;
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

/// Au démarrage : termine une suppression restée en attente.
pub fn nettoyer(dossier: &Path) {
    if dossier.join(TEMOIN_SUPPRESSION).exists() {
        let _ = std::fs::remove_dir_all(dossier);
    }
}

/// Réglage de l'utilisateur, mémorisé sur ce PC (`ocr.json`). Désactivé par défaut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReglagesOcr {
    pub actif: bool,
}

pub fn lire_reglages(chemin: &Path) -> ReglagesOcr {
    std::fs::read_to_string(chemin)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn ecrire_reglages(chemin: &Path, r: ReglagesOcr) -> std::io::Result<()> {
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(
        chemin,
        serde_json::to_string(&r).map_err(std::io::Error::other)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifeste_complet() {
        let noms: Vec<_> = FICHIERS.iter().map(|f| f.nom).collect();
        for n in [
            BIBLIOTHEQUE,
            DETECTION,
            RECONNAISSANCE,
            DICTIONNAIRE,
            LICENCES,
        ] {
            assert!(noms.contains(&n), "{n} manque");
        }
        for f in FICHIERS {
            assert!(f.taille > 0, "{} : taille à remplir", f.nom);
            assert_eq!(f.sha256.len(), 64, "{} : empreinte à remplir", f.nom);
            assert!(f
                .sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
            assert!(f
                .adresse()
                .starts_with("https://github.com/DRFRrobin/pointo/releases/"));
        }
        // Quelques centaines de Mo au plus (en pratique 25).
        assert!(taille_totale() < 100_000_000);
    }

    #[test]
    fn empreinte_connue() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("abc");
        std::fs::write(&c, b"abc").unwrap();
        assert_eq!(
            empreinte(&c).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let attendu = FichierModule {
            nom: "abc",
            taille: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        verifier_fichier(&c, &attendu).unwrap();
        std::fs::write(&c, b"abd").unwrap();
        assert!(matches!(
            verifier_fichier(&c, &attendu),
            Err(ErreurOcr::Abime(_))
        ));
    }

    #[test]
    fn etat_selon_les_fichiers_presents() {
        let d = tempfile::tempdir().unwrap();
        let m = dossier(d.path());
        assert_eq!(m, d.path().join("modules").join("ocr-v1"));
        assert_eq!(etat(&m), EtatModule::Absent);
        std::fs::create_dir_all(&m).unwrap();
        std::fs::write(m.join(format!("{DETECTION}{SUFFIXE_PARTIEL}")), [0u8; 10]).unwrap();
        assert!(matches!(etat(&m), EtatModule::Partiel { presents: 10, .. }));
        assert!(supprimer(&m).unwrap());
        assert_eq!(etat(&m), EtatModule::Absent);
        assert!(matches!(verifier(&m), Err(ErreurOcr::NonInstalle)));
    }

    #[test]
    fn reglages_desactives_par_defaut() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("x").join("ocr.json");
        assert!(!lire_reglages(&c).actif);
        ecrire_reglages(&c, ReglagesOcr { actif: true }).unwrap();
        assert!(lire_reglages(&c).actif);
        std::fs::write(&c, "illisible").unwrap();
        assert!(!lire_reglages(&c).actif);
    }
}

//! Le module téléchargeable : quels fichiers, où les prendre, où les ranger, comment les vérifier.
//!
//! Chaque version du module est publiée dans sa propre release du dépôt (`module-ocr-v1`,
//! `module-ocr-v2`…), construite par le workflow « Module OCR ». Le **manifeste** d'une version
//! donne la taille et l'empreinte SHA-256 de chaque fichier : un fichier abîmé ou modifié est
//! refusé.
//!
//! - La version 1 est écrite dans le programme ([`Manifeste::integre`]).
//! - La dernière version est décrite par `module-ocr.json`, dans la release fixe `module-ocr`,
//!   **signé** avec la clé de la mise à jour de Pointo (la même que pour l'application) :
//!   un manifeste mal signé est ignoré. C'est ainsi que Pointo trouve une mise à jour du module.
//!
//! Le téléchargement lui-même est fait par l'application (avec reprise) : ce crate ne touche pas
//! au réseau. Chaque version est rangée à part dans le dossier de données, sous
//! `modules/ocr-v<version>/` : une mise à jour qui échoue laisse l'ancienne version intacte.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ErreurOcr;

/// Début obligatoire de l'adresse des fichiers d'une version : les releases du dépôt.
pub const PREFIXE_RELEASE: &str =
    "https://github.com/DRFRrobin/pointo/releases/download/module-ocr-v";
/// Manifeste signé de la dernière version, et sa signature (`.sig`).
pub const ADRESSE_MANIFESTE: &str =
    "https://github.com/DRFRrobin/pointo/releases/download/module-ocr/module-ocr.json";

/// Nom du moteur ONNX Runtime pour Windows (x64), seul système visé par Pointo.
pub const BIBLIOTHEQUE: &str = "onnxruntime.dll";
pub const DETECTION: &str = "detection.onnx";
pub const RECONNAISSANCE: &str = "reconnaissance.onnx";
pub const DICTIONNAIRE: &str = "dictionnaire.txt";
pub const LICENCES: &str = "LICENCES.txt";
/// Les seuls noms de fichier acceptés dans un manifeste (jamais de chemin).
const NOMS: [&str; 5] = [
    BIBLIOTHEQUE,
    DETECTION,
    RECONNAISSANCE,
    DICTIONNAIRE,
    LICENCES,
];
/// Taille maximale d'une version (quelques centaines de Mo au plus).
const TAILLE_MAX: u64 = 400_000_000;

/// Suffixe d'un fichier en cours de téléchargement (gardé pour reprendre après une coupure).
pub const SUFFIXE_PARTIEL: &str = ".part";
/// Fichier témoin : la suppression n'a pas pu finir (moteur encore chargé), à reprendre au démarrage.
const TEMOIN_SUPPRESSION: &str = "a-supprimer";
/// Copie du manifeste de la version installée, rangée avec ses fichiers.
const MANIFESTE_INSTALLE: &str = "manifeste.json";

/// Un fichier du module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FichierModule {
    pub nom: String,
    pub taille: u64,
    /// Empreinte SHA-256, en hexadécimal minuscule.
    pub sha256: String,
}

/// Description d'une version du module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifeste {
    pub version: u32,
    /// Dossier de la release qui héberge les fichiers, terminé par « / ».
    pub adresse: String,
    pub fichiers: Vec<FichierModule>,
}

/// Version 1, publiée par le workflow « Module OCR » : 25 Mo en tout.
const V1: [(&str, u64, &str); 5] = [
    (
        BIBLIOTHEQUE,
        12_418_080,
        "579b636403983254346a5c1d80bd28f1519cd1e284cd204f8d4ff41f8d711559",
    ),
    (
        DETECTION,
        4_826_518,
        "a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d",
    ),
    (
        RECONNAISSANCE,
        8_024_488,
        "ee6df5874d9ec7ff1a0b01e44b081e01b2c28ed60ffa42c3943fa9fd16b96fd3",
    ),
    (
        DICTIONNAIRE,
        2_616,
        "ccbcc45730b3fbbd9050c5bc74db6a99067141ef1035e3d14889a84a6b9b1aff",
    ),
    (
        LICENCES,
        335_150,
        "da029e514dc91817a9c72d21a43f59d445f6d66cdc3434224700c16a2cabe9eb",
    ),
];

impl Manifeste {
    /// La version 1, écrite dans le programme : sert quand la dernière version ne peut pas être
    /// lue (hors ligne, version de développement sans clé de mise à jour).
    pub fn integre() -> Manifeste {
        Manifeste {
            version: 1,
            adresse: format!("{PREFIXE_RELEASE}1/"),
            fichiers: V1
                .iter()
                .map(|(nom, taille, sha256)| FichierModule {
                    nom: (*nom).to_owned(),
                    taille: *taille,
                    sha256: (*sha256).to_owned(),
                })
                .collect(),
        }
    }

    /// Taille totale à télécharger, en octets.
    pub fn taille_totale(&self) -> u64 {
        self.fichiers.iter().map(|f| f.taille).sum()
    }

    pub fn adresse(&self, f: &FichierModule) -> String {
        format!("{}{}", self.adresse, f.nom)
    }

    /// Un manifeste reçu n'est accepté que s'il décrit exactement les fichiers attendus, rangés
    /// dans une release du dépôt, avec des empreintes bien formées.
    pub fn valider(&self) -> Result<(), ErreurOcr> {
        let invalide = |m: &str| Err(ErreurOcr::Abime(format!("manifeste invalide : {m}")));
        if self.version == 0 {
            return invalide("version");
        }
        if self.adresse != format!("{PREFIXE_RELEASE}{}/", self.version) {
            return invalide("adresse");
        }
        let mut noms: Vec<&str> = self.fichiers.iter().map(|f| f.nom.as_str()).collect();
        noms.sort_unstable();
        let mut attendus = NOMS;
        attendus.sort_unstable();
        if noms != attendus {
            return invalide("fichiers");
        }
        let bonne_empreinte = |h: &str| {
            h.len() == 64
                && h.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        };
        if !self
            .fichiers
            .iter()
            .all(|f| f.taille > 0 && bonne_empreinte(&f.sha256))
        {
            return invalide("empreintes");
        }
        if self.taille_totale() > TAILLE_MAX {
            return invalide("taille");
        }
        Ok(())
    }

    fn fichier(&self, nom: &str) -> Option<&FichierModule> {
        self.fichiers.iter().find(|f| f.nom == nom)
    }
}

fn decoder_base64(texte: &str) -> Result<String, ErreurOcr> {
    use base64::Engine;
    let octets = base64::engine::general_purpose::STANDARD
        .decode(texte.trim())
        .map_err(|e| ErreurOcr::Abime(format!("signature illisible : {e}")))?;
    String::from_utf8(octets).map_err(|e| ErreurOcr::Abime(format!("signature illisible : {e}")))
}

/// Vérifie la signature (format de `tauri signer sign`, clé publique de la mise à jour de
/// Pointo, toutes deux en base64), puis lit et valide le manifeste.
pub fn manifeste_signe(
    json: &[u8],
    signature: &str,
    cle_publique: &str,
) -> Result<Manifeste, ErreurOcr> {
    let cle = minisign_verify::PublicKey::decode(&decoder_base64(cle_publique)?)
        .map_err(|e| ErreurOcr::Abime(format!("clé publique illisible : {e}")))?;
    let sig = minisign_verify::Signature::decode(&decoder_base64(signature)?)
        .map_err(|e| ErreurOcr::Abime(format!("signature illisible : {e}")))?;
    cle.verify(json, &sig, true)
        .map_err(|_| ErreurOcr::Abime("la signature du manifeste ne correspond pas".into()))?;
    let m: Manifeste = serde_json::from_slice(json)
        .map_err(|e| ErreurOcr::Abime(format!("manifeste illisible : {e}")))?;
    m.valider()?;
    Ok(m)
}

/// Dossier d'une version du module dans le dossier de données de l'application.
pub fn dossier(donnees: &Path, version: u32) -> PathBuf {
    donnees.join("modules").join(format!("ocr-v{version}"))
}

/// Manifeste de la version installée dans ce dossier (la version 1 n'en garde pas de copie).
pub fn manifeste_installe(dossier: &Path, version: u32) -> Option<Manifeste> {
    let lu = std::fs::read(dossier.join(MANIFESTE_INSTALLE))
        .ok()
        .and_then(|o| serde_json::from_slice::<Manifeste>(&o).ok())
        .filter(|m| m.version == version && m.valider().is_ok());
    lu.or_else(|| (version == 1).then(Manifeste::integre))
}

/// Range la copie du manifeste avec les fichiers, une fois tout téléchargé et vérifié.
pub fn ecrire_manifeste(dossier: &Path, m: &Manifeste) -> std::io::Result<()> {
    std::fs::write(
        dossier.join(MANIFESTE_INSTALLE),
        serde_json::to_vec_pretty(m).map_err(std::io::Error::other)?,
    )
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
    let complet = dossier.join(&f.nom);
    if complet.is_file() {
        return taille(&complet);
    }
    taille(&dossier.join(format!("{}{SUFFIXE_PARTIEL}", f.nom))).min(f.taille)
}

pub fn etat(dossier: &Path, m: &Manifeste) -> EtatModule {
    if dossier.join(TEMOIN_SUPPRESSION).exists() {
        return EtatModule::Absent;
    }
    let complets = m.fichiers.iter().all(|f| {
        let c = dossier.join(&f.nom);
        c.is_file() && taille(&c) == f.taille
    });
    if complets {
        return EtatModule::Installe;
    }
    let presents: u64 = m.fichiers.iter().map(|f| octets_presents(dossier, f)).sum();
    if presents == 0 {
        EtatModule::Absent
    } else {
        EtatModule::Partiel {
            presents,
            total: m.taille_totale(),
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
pub fn verifier(dossier: &Path, m: &Manifeste) -> Result<(), ErreurOcr> {
    if etat(dossier, m) != EtatModule::Installe {
        return Err(ErreurOcr::NonInstalle);
    }
    for nom in NOMS {
        let f = m.fichier(nom).ok_or(ErreurOcr::NonInstalle)?;
        verifier_fichier(&dossier.join(&f.nom), f)?;
    }
    Ok(())
}

/// Supprime une version du module. Renvoie `false` si un fichier est encore utilisé (moteur
/// chargé sous Windows) : il sera effacé au prochain démarrage, et la version est déjà
/// considérée absente.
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

/// Supprime toutes les versions du module. Renvoie `false` si une version est encore utilisée
/// (elle sera effacée au prochain démarrage).
pub fn supprimer_tout(donnees: &Path) -> std::io::Result<bool> {
    let mut tout = true;
    if let Ok(entrees) = std::fs::read_dir(donnees.join("modules")) {
        for e in entrees.flatten() {
            if e.file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("ocr-v"))
            {
                tout &= supprimer(&e.path())?;
            }
        }
    }
    Ok(tout)
}

/// Au démarrage : termine les suppressions restées en attente, et efface les anciennes
/// versions remplacées par une mise à jour (tout dossier `ocr-v*` plus ancien que `garder`).
pub fn nettoyer(donnees: &Path, garder: u32) {
    let Ok(entrees) = std::fs::read_dir(donnees.join("modules")) else {
        return;
    };
    for e in entrees.flatten() {
        let chemin = e.path();
        let version = e
            .file_name()
            .to_str()
            .and_then(|n| n.strip_prefix("ocr-v"))
            .and_then(|v| v.parse::<u32>().ok());
        let Some(version) = version else { continue };
        if chemin.join(TEMOIN_SUPPRESSION).exists() || version < garder {
            let _ = std::fs::remove_dir_all(&chemin);
        }
    }
}

fn un() -> u32 {
    1
}

/// Réglages mémorisés sur ce PC (`ocr.json`). Module désactivé par défaut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReglagesOcr {
    pub actif: bool,
    /// Version installée (ou en cours d'installation pour la première fois).
    #[serde(default = "un")]
    pub version: u32,
    /// Dernière recherche de mise à jour (AAAA-MM-JJ), pour n'en faire qu'une par jour.
    #[serde(default)]
    pub derniere_recherche: Option<String>,
}

impl Default for ReglagesOcr {
    fn default() -> Self {
        ReglagesOcr {
            actif: false,
            version: 1,
            derniere_recherche: None,
        }
    }
}

pub fn lire_reglages(chemin: &Path) -> ReglagesOcr {
    std::fs::read_to_string(chemin)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn ecrire_reglages(chemin: &Path, r: &ReglagesOcr) -> std::io::Result<()> {
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(
        chemin,
        serde_json::to_string(r).map_err(std::io::Error::other)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clé et signature d'essai produites par `tauri signer` (pas la vraie clé de Pointo).
    const CLE_ESSAI: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDI0OUQxQTlCNDFCREFCQkQKUldTOXE3MUJteHFkSkcxQXoyWTRGdnhINWNod3VqSjVxV2NJZUNVWGRFZWNmSERldWgzbzVqK0IK";
    const SIGNATURE_ESSAI: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTOXE3MUJteHFkSk1RTitmdS9kZVZrM2R6OTNiNENGT3lacUw3VVA4OWFVQS9wanFQMGY2RkFLWHUwYm9pcC9LNWlwVXZOT2tmWXhvTThQZ2NzL1BsNDh4K0JVZkc5R1FNPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk2MTIxNzQ3CWZpbGU6bS5qc29uClRNcGUzSWtlN05Qc2FkRFUySXUwU010d2NKKzdCK0hwMTgyeHU3YWJkOXlPb1Rna21xZzhxSm1NaWRwM1dSVUc4SzJGRE5Rc1dCZjFCcGtVSExRRERnPT0K";

    #[test]
    fn manifeste_integre_valide() {
        let m = Manifeste::integre();
        m.valider().unwrap();
        assert_eq!(m.version, 1);
        assert_eq!(
            m.adresse(&m.fichiers[0]),
            "https://github.com/DRFRrobin/pointo/releases/download/module-ocr-v1/onnxruntime.dll"
        );
        // Quelques centaines de Mo au plus (en pratique 25).
        assert!(m.taille_totale() < 30_000_000);
    }

    #[test]
    fn manifeste_douteux_refuse() {
        let mut m = Manifeste::integre();
        m.fichiers[0].nom = "../../evil.dll".into();
        assert!(m.valider().is_err());
        let mut m = Manifeste::integre();
        m.adresse = "https://example.com/module-ocr-v1/".into();
        assert!(m.valider().is_err());
        let mut m = Manifeste::integre();
        m.fichiers.pop();
        assert!(m.valider().is_err());
        let mut m = Manifeste::integre();
        m.fichiers[1].sha256 = "ABC".into();
        assert!(m.valider().is_err());
    }

    #[test]
    fn signature_verifiee() {
        let donnees = br#"{"version":1}"#;
        // Bonne signature, mais pas un manifeste complet : refusé à la validation, pas avant.
        match manifeste_signe(donnees, SIGNATURE_ESSAI, CLE_ESSAI) {
            Err(ErreurOcr::Abime(m)) => assert!(m.contains("manifeste illisible"), "{m}"),
            autre => panic!("{autre:?}"),
        }
        // Données modifiées : la signature ne correspond plus.
        match manifeste_signe(br#"{"version":2}"#, SIGNATURE_ESSAI, CLE_ESSAI) {
            Err(ErreurOcr::Abime(m)) => assert!(m.contains("signature"), "{m}"),
            autre => panic!("{autre:?}"),
        }
        assert!(manifeste_signe(donnees, "pas du base64 !", CLE_ESSAI).is_err());
    }

    #[test]
    fn empreinte_connue() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("abc");
        std::fs::write(&c, b"abc").unwrap();
        let h = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(empreinte(&c).unwrap(), h);
        let attendu = FichierModule {
            nom: "abc".into(),
            taille: 3,
            sha256: h.into(),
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
        let m = Manifeste::integre();
        let v1 = dossier(d.path(), 1);
        assert_eq!(v1, d.path().join("modules").join("ocr-v1"));
        assert_eq!(etat(&v1, &m), EtatModule::Absent);
        std::fs::create_dir_all(&v1).unwrap();
        std::fs::write(v1.join(format!("{DETECTION}{SUFFIXE_PARTIEL}")), [0u8; 10]).unwrap();
        assert!(matches!(
            etat(&v1, &m),
            EtatModule::Partiel { presents: 10, .. }
        ));
        assert!(supprimer(&v1).unwrap());
        assert_eq!(etat(&v1, &m), EtatModule::Absent);
        assert!(matches!(verifier(&v1, &m), Err(ErreurOcr::NonInstalle)));
    }

    #[test]
    fn manifeste_installe_et_anciennes_versions_effacees() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(
            manifeste_installe(&dossier(d.path(), 1), 1),
            Some(Manifeste::integre())
        );
        let mut v2 = Manifeste::integre();
        v2.version = 2;
        v2.adresse = format!("{PREFIXE_RELEASE}2/");
        let d2 = dossier(d.path(), 2);
        assert_eq!(manifeste_installe(&d2, 2), None);
        std::fs::create_dir_all(&d2).unwrap();
        ecrire_manifeste(&d2, &v2).unwrap();
        assert_eq!(manifeste_installe(&d2, 2), Some(v2));
        std::fs::create_dir_all(dossier(d.path(), 1)).unwrap();
        nettoyer(d.path(), 2);
        assert!(!dossier(d.path(), 1).exists());
        assert!(d2.exists());
    }

    #[test]
    fn reglages_desactives_par_defaut() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("x").join("ocr.json");
        assert_eq!(lire_reglages(&c), ReglagesOcr::default());
        // Ancien format (avant les mises à jour du module) : version 1.
        std::fs::create_dir_all(c.parent().unwrap()).unwrap();
        std::fs::write(&c, r#"{"actif":true}"#).unwrap();
        let r = lire_reglages(&c);
        assert!(r.actif);
        assert_eq!(r.version, 1);
        let r = ReglagesOcr {
            actif: true,
            version: 3,
            derniere_recherche: Some("2026-12-01".into()),
        };
        ecrire_reglages(&c, &r).unwrap();
        assert_eq!(lire_reglages(&c), r);
        std::fs::write(&c, "illisible").unwrap();
        assert!(!lire_reglages(&c).actif);
    }
}

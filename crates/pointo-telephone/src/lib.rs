//! Envoi de photos de tickets et de PDF (factures…) depuis un téléphone, par QR code ou par code
//! à taper.
//!
//! Pointo affiche un QR code et un code de 16 caractères (`K7QM-2XPA-9FDT-H4NC`). Le QR code
//! ouvre la page « Envoyer des tickets » du site de Pointo (GitHub Pages) ; sans QR code, on y
//! tape le code. Le téléphone peut être sur n'importe quel réseau (4G, autre Wi-Fi) : la fenêtre
//! de Pointo et la page du téléphone se retrouvent grâce au service public de mise en relation
//! PeerJS, puis ouvrent une **liaison directe WebRTC** (chiffrée DTLS ; si la 4G l'empêche, elle
//! passe par un relais TURN qui ne peut pas la lire). Aucune photo n'est stockée en chemin.
//!
//! Sécurité :
//! - **photos chiffrées avec le code** : du code (80 bits aléatoires) sont dérivés, par
//!   HKDF-SHA256, la clé AES-256-GCM et l'identifiant de mise en relation. Le téléphone chiffre
//!   chaque photo ; Pointo refuse tout ce qui ne se déchiffre pas avec la clé de la session
//!   (quelqu'un qui devinerait l'identifiant ne peut rien déposer). Le code est dans la partie
//!   `#…` de l'adresse du QR code, que le navigateur n'envoie jamais au site ;
//! - **session éphémère** : nouveau code à chaque fois, durée et nombre de photos limités,
//!   bouton Arrêter ; aucun port du PC n'est ouvert ;
//! - chaque fichier reçu est authentifié, puis vérifié (JPEG ou PNG lisible aux dimensions
//!   raisonnables, ou PDF complet) avant d'entrer dans la file des tickets à traiter.

pub mod chiffrement;
pub mod file;
pub mod photo;
pub mod qr;

use std::fmt;
use std::path::{Path, PathBuf};

/// Durée d'une session d'envoi.
pub const DUREE_SECONDES: u64 = 60 * 60;
/// Nombre maximal de photos par session.
pub const PHOTOS_MAX: u32 = 200;
/// Taille maximale d'une photo chiffrée. Le téléphone réduit la photo (~1 à 3 Mo) sauf si l'on
/// demande l'original ; elle passe par morceaux, donc la taille ne gêne pas la liaison.
pub const TAILLE_MAX: u64 = 25 * 1024 * 1024;
/// Page « Envoyer des tickets » du site de Pointo.
pub const PAGE_DEFAUT: &str = "https://drfrrobin.github.io/pointo/envoi/";

/// Alphabet du code (base 32 de Crockford : ni I, L, O ni U, faciles à confondre).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Longueur du code : 16 caractères de 5 bits, soit 80 bits.
pub const LONGUEUR_CODE: usize = 16;

/// Raison pour laquelle une session ne peut pas démarrer ou une photo est refusée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    AdresseInvalide(String),
    Hasard,
    TropGrande,
    Indechiffrable,
    PasUneImage,
    ImageIllisible,
    ImageTropPetite,
    ImageTropGrande,
    PdfIncomplet,
    Enregistrement(String),
}

impl fmt::Display for Refus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refus::AdresseInvalide(a) => {
                write!(
                    f,
                    "Adresse invalide : « {a} ». Elle doit commencer par https://"
                )
            }
            Refus::Hasard => write!(f, "Impossible de tirer un code aléatoire."),
            Refus::TropGrande => write!(f, "Fichier trop volumineux (25 Mo au plus)."),
            Refus::Indechiffrable => write!(
                f,
                "Fichier indéchiffrable : il ne vient pas du téléphone de cette session."
            ),
            Refus::PasUneImage => {
                write!(f, "Ce fichier n'est ni une photo JPEG ou PNG, ni un PDF.")
            }
            Refus::ImageIllisible => write!(f, "Photo illisible ou abîmée."),
            Refus::ImageTropPetite => write!(f, "Image trop petite pour être un ticket."),
            Refus::ImageTropGrande => write!(
                f,
                "Image trop grande (100 millions de pixels au plus) : envoyez-la réduite."
            ),
            Refus::PdfIncomplet => write!(f, "PDF incomplet ou abîmé : renvoyez-le."),
            Refus::Enregistrement(e) => write!(f, "Enregistrement du fichier impossible : {e}"),
        }
    }
}

impl std::error::Error for Refus {}

pub(crate) fn aleatoire<const N: usize>() -> Result<[u8; N], Refus> {
    use ring::rand::SecureRandom;
    let mut octets = [0u8; N];
    ring::rand::SystemRandom::new()
        .fill(&mut octets)
        .map_err(|_| Refus::Hasard)?;
    Ok(octets)
}

/// Vérifie et normalise une adresse : `https://…` sans `/` final. `http://` n'est permis que vers
/// ce PC (essais).
pub fn normaliser_adresse(adresse: &str) -> Result<String, Refus> {
    let a = adresse.trim().trim_end_matches('/');
    let invalide = || Refus::AdresseInvalide(adresse.trim().to_owned());
    let reste = if let Some(r) = a.strip_prefix("https://") {
        r
    } else if let Some(r) = a.strip_prefix("http://") {
        let hote = r.split([':', '/']).next().unwrap_or("");
        if !matches!(hote, "localhost" | "127.0.0.1") {
            return Err(invalide());
        }
        r
    } else {
        return Err(invalide());
    };
    let valide = |c: char| c.is_ascii_alphanumeric() || "-._~:/".contains(c);
    if reste.is_empty() || reste.starts_with('/') || !reste.chars().all(valide) {
        return Err(invalide());
    }
    Ok(a.to_owned())
}

/// Code tapé par l'utilisateur, remis en forme : majuscules, sans tirets ni espaces, et les
/// lettres ambiguës lues comme des chiffres (O → 0, I et L → 1). `None` s'il n'est pas valide.
pub fn normaliser_code(saisi: &str) -> Option<String> {
    let code: String = saisi
        .chars()
        .filter(|c| !matches!(c, '-' | ' '))
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect();
    (code.len() == LONGUEUR_CODE && code.bytes().all(|b| ALPHABET.contains(&b))).then_some(code)
}

/// Session d'envoi : code (affiché, et dans le `#` de l'adresse du QR code), clé et
/// identifiant de mise en relation qui en sont dérivés.
#[derive(Clone)]
pub struct Session {
    page: String,
    code: String,
    cle: [u8; 32],
    pair: String,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Ni le code ni la clé dans les journaux.
        f.debug_struct("Session")
            .field("page", &self.page)
            .finish_non_exhaustive()
    }
}

impl Session {
    /// Nouvelle session avec un code tiré au hasard.
    pub fn nouvelle(page: &str) -> Result<Session, Refus> {
        let octets: [u8; 10] = aleatoire()?;
        // 10 octets = 80 bits = 16 caractères de 5 bits.
        let mut bits: u128 = 0;
        for o in octets {
            bits = (bits << 8) | u128::from(o);
        }
        let code: String = (0..LONGUEUR_CODE)
            .rev()
            .map(|i| ALPHABET[((bits >> (5 * i)) & 31) as usize] as char)
            .collect();
        Session::avec_code(page, &code)
    }

    /// Session pour un code donné (essais ; en vrai, le code est tiré au hasard).
    pub fn avec_code(page: &str, code: &str) -> Result<Session, Refus> {
        let code = normaliser_code(code).ok_or(Refus::Hasard)?;
        let (cle, pair) = chiffrement::deriver(&code);
        Ok(Session {
            page: normaliser_adresse(page)?,
            code,
            cle,
            pair,
        })
    }

    /// Code brut (16 caractères), pour reprendre la session après un redémarrage de Pointo.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Code affiché, par groupes de quatre : `K7QM-2XPA-9FDT-H4NC`.
    pub fn code_affiche(&self) -> String {
        self.code
            .as_bytes()
            .chunks(4)
            .map(|g| std::str::from_utf8(g).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("-")
    }

    /// Adresse ouverte par le téléphone (celle du QR code).
    pub fn url_telephone(&self) -> String {
        format!("{}/#{}", self.page, self.code)
    }

    /// Identifiant sous lequel la fenêtre de Pointo s'enregistre auprès du service de mise en
    /// relation ; le téléphone le recalcule à partir du code.
    pub fn id_pair(&self) -> &str {
        &self.pair
    }

    /// Déchiffre une photo ou un PDF reçu, le vérifie et le range dans la file des tickets.
    pub fn recevoir(&self, chiffree: &[u8], dossier: &Path) -> Result<PathBuf, Refus> {
        if chiffree.len() as u64 > TAILLE_MAX {
            return Err(Refus::TropGrande);
        }
        let claire = chiffrement::dechiffrer(&self.cle, chiffree).ok_or(Refus::Indechiffrable)?;
        let format = photo::verifier(&claire)?;
        file::enregistrer(dossier, &claire, format)
            .map_err(|e| Refus::Enregistrement(e.to_string()))
    }

    #[cfg(test)]
    fn cle(&self) -> &[u8; 32] {
        &self.cle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: &str = "https://drfrrobin.github.io/pointo/envoi/";

    #[test]
    fn adresses() {
        assert_eq!(
            normaliser_adresse(" https://exemple.github.io/pointo/envoi/ ").unwrap(),
            "https://exemple.github.io/pointo/envoi"
        );
        assert!(normaliser_adresse("http://127.0.0.1:8080").is_ok());
        assert!(normaliser_adresse("http://exemple.fr").is_err());
        assert!(normaliser_adresse("ftp://x").is_err());
        assert!(normaliser_adresse("https://").is_err());
        assert!(normaliser_adresse("https://a.fr/\"><script>").is_err());
    }

    #[test]
    fn code_tape_remis_en_forme() {
        assert_eq!(
            normaliser_code("k7qm-2xpa 9fdt-h4nc").as_deref(),
            Some("K7QM2XPA9FDTH4NC")
        );
        assert_eq!(
            normaliser_code("O0IL-0000-0000-0000").as_deref(),
            Some("0011000000000000")
        );
        assert!(normaliser_code("K7QM-2XPA-9FDT").is_none());
        assert!(normaliser_code("K7QM-2XPA-9FDT-H4NU").is_none());
    }

    #[test]
    fn code_aleatoire_et_adresse_du_qr() {
        let s = Session::nouvelle(P).unwrap();
        let code = s.code_affiche();
        assert_eq!(code.len(), 19);
        assert_eq!(code.matches('-').count(), 3);
        assert_eq!(
            s.url_telephone(),
            format!(
                "https://drfrrobin.github.io/pointo/envoi/#{}",
                code.replace('-', "")
            )
        );
        // Le code n'apparaît pas dans ce qui part vers le service de mise en relation.
        assert!(!s.id_pair().contains(&code.replace('-', "")));
        assert!(s.id_pair().starts_with("pointo-v1-"));
        assert!(!format!("{s:?}").contains(&code.replace('-', "")));
        let autre = Session::nouvelle(P).unwrap();
        assert_ne!(s.code_affiche(), autre.code_affiche());
        assert_ne!(s.id_pair(), autre.id_pair());
    }

    #[test]
    fn photo_recue_dechiffree_et_rangee() {
        let dossier = tempfile::tempdir().unwrap();
        let s = Session::nouvelle(P).unwrap();
        let jpeg = photo::tests::jpeg(300, 500);
        let chemin = s
            .recevoir(
                &chiffrement::chiffrer(s.cle(), &jpeg).unwrap(),
                dossier.path(),
            )
            .unwrap();
        assert_eq!(std::fs::read(&chemin).unwrap(), jpeg);
        assert_eq!(file::en_attente(dossier.path()), vec![chemin]);
    }

    #[test]
    fn pdf_recu_dechiffre_et_range() {
        let dossier = tempfile::tempdir().unwrap();
        let s = Session::nouvelle(P).unwrap();
        let pdf = b"%PDF-1.4\nfacture\n%%EOF\n".to_vec();
        let chemin = s
            .recevoir(
                &chiffrement::chiffrer(s.cle(), &pdf).unwrap(),
                dossier.path(),
            )
            .unwrap();
        assert_eq!(chemin.extension().unwrap(), "pdf");
        assert_eq!(std::fs::read(&chemin).unwrap(), pdf);
        assert_eq!(file::en_attente(dossier.path()), vec![chemin]);
    }

    #[test]
    fn photo_d_une_autre_session_refusee() {
        let dossier = tempfile::tempdir().unwrap();
        let s = Session::nouvelle(P).unwrap();
        let autre = Session::nouvelle(P).unwrap();
        let chiffree = chiffrement::chiffrer(autre.cle(), &photo::tests::jpeg(300, 500)).unwrap();
        assert_eq!(
            s.recevoir(&chiffree, dossier.path()),
            Err(Refus::Indechiffrable)
        );
        assert!(file::en_attente(dossier.path()).is_empty());
    }

    #[test]
    fn fichier_non_image_refuse() {
        let dossier = tempfile::tempdir().unwrap();
        let s = Session::nouvelle(P).unwrap();
        let chiffree = chiffrement::chiffrer(s.cle(), b"MZ\x90\x00 programme").unwrap();
        assert_eq!(
            s.recevoir(&chiffree, dossier.path()),
            Err(Refus::PasUneImage)
        );
        assert_eq!(
            s.recevoir(&vec![0; TAILLE_MAX as usize + 1], dossier.path()),
            Err(Refus::TropGrande)
        );
        assert!(file::en_attente(dossier.path()).is_empty());
    }
}

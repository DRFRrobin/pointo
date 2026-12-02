//! Envoi de photos de tickets depuis un téléphone, par QR code ou par code à taper.
//!
//! Pointo affiche un QR code et un code de 16 caractères (`K7QM-2XPA-9FDT-H4NC`). Le QR code
//! ouvre la page « Envoyer des tickets » du site de Pointo (GitHub Pages) ; sans QR code, on y
//! tape le code. Le téléphone peut être sur n'importe quel réseau (4G, autre Wi-Fi) : il ne parle
//! jamais au PC. Les photos passent par une **boîte aux lettres** (un serveur ntfy, ntfy.sh par
//! défaut) qui ne garde que quelques heures des octets illisibles.
//!
//! Sécurité :
//! - **chiffrement de bout en bout** : du code (80 bits aléatoires) sont dérivés, par HKDF-SHA256,
//!   la clé AES-256-GCM et le nom de la boîte. Le téléphone chiffre chaque photo avant l'envoi ;
//!   seul ce PC peut la déchiffrer. Le code est dans la partie `#…` de l'adresse du QR code, que
//!   le navigateur n'envoie jamais au site ;
//! - **session éphémère** : nouveau code à chaque fois, durée et nombre de photos limités,
//!   bouton Arrêter ; aucun port du PC n'est ouvert ;
//! - chaque photo reçue est authentifiée, puis vérifiée (JPEG ou PNG lisible, dimensions
//!   raisonnables) avant d'entrer dans la file des tickets à traiter.

pub mod chiffrement;
pub mod file;
pub mod ntfy;
pub mod photo;
pub mod qr;

use std::fmt;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;

/// Durée d'une session d'envoi.
pub const DUREE_SECONDES: u64 = 30 * 60;
/// Nombre maximal de photos par session.
pub const PHOTOS_MAX: u32 = 50;
/// Taille maximale d'une photo chiffrée (le téléphone réduit d'abord la photo : ~0,5 Mo en général).
pub const TAILLE_MAX: u64 = 10 * 1024 * 1024;
/// Boîte aux lettres par défaut.
pub const SERVEUR_DEFAUT: &str = "https://ntfy.sh";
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
            Refus::TropGrande => write!(f, "Photo trop volumineuse."),
            Refus::Indechiffrable => write!(
                f,
                "Photo indéchiffrable : elle ne vient pas du téléphone de cette session."
            ),
            Refus::PasUneImage => write!(f, "Ce fichier n'est pas une photo JPEG ou PNG."),
            Refus::ImageIllisible => write!(f, "Photo illisible ou abîmée."),
            Refus::ImageTropPetite => write!(f, "Image trop petite pour être un ticket."),
            Refus::ImageTropGrande => write!(f, "Image aux dimensions démesurées."),
            Refus::Enregistrement(e) => write!(f, "Enregistrement de la photo impossible : {e}"),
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
/// ce PC (essais, serveur ntfy local).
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

/// Session d'envoi : code (affiché, et dans le `#` de l'adresse du QR code), clé et boîte aux
/// lettres qui en sont dérivées.
#[derive(Clone)]
pub struct Session {
    serveur: String,
    page: String,
    code: String,
    cle: [u8; 32],
    sujet: String,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Ni le code ni la clé dans les journaux.
        f.debug_struct("Session")
            .field("serveur", &self.serveur)
            .finish_non_exhaustive()
    }
}

impl Session {
    /// Nouvelle session avec un code tiré au hasard.
    pub fn nouvelle(serveur: &str, page: &str) -> Result<Session, Refus> {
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
        Session::avec_code(serveur, page, &code)
    }

    /// Session pour un code donné (essais ; en vrai, le code est tiré au hasard).
    pub fn avec_code(serveur: &str, page: &str, code: &str) -> Result<Session, Refus> {
        let code = normaliser_code(code).ok_or(Refus::Hasard)?;
        let (cle, sujet) = chiffrement::deriver(&code);
        Ok(Session {
            serveur: normaliser_adresse(serveur)?,
            page: normaliser_adresse(page)?,
            code,
            cle,
            sujet,
        })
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

    /// Adresse ouverte par le téléphone (celle du QR code). Le serveur n'est précisé que s'il
    /// n'est pas celui par défaut.
    pub fn url_telephone(&self) -> String {
        let mut url = format!("{}/#{}", self.page, self.code);
        if self.serveur != SERVEUR_DEFAUT {
            url.push_str("&s=");
            url.push_str(&self.serveur);
        }
        url
    }

    pub fn serveur(&self) -> &str {
        &self.serveur
    }

    /// Adresse d'abonnement à la boîte aux lettres (flux JSON, une ligne par message).
    pub fn url_abonnement(&self, depuis: Option<&str>) -> String {
        format!(
            "{}/{}/json?since={}",
            self.serveur,
            self.sujet,
            depuis.unwrap_or("all")
        )
    }

    /// Adresse où publier dans la boîte aux lettres (annonces de Pointo).
    pub fn url_publication(&self) -> String {
        format!("{}/{}", self.serveur, self.sujet)
    }

    /// Annonce chiffrée publiée dans la boîte : la page du téléphone y vérifie que le code est
    /// bon et que la session est ouverte (`ouverte`), ou qu'elle est terminée.
    pub fn annonce(&self, ouverte: bool, expire_unix: i64) -> Option<String> {
        let texte = format!(
            "{{\"type\":\"{}\",\"expire\":{expire_unix}}}",
            if ouverte { "session" } else { "fin" }
        );
        let chiffre = chiffrement::chiffrer(&self.cle, texte.as_bytes())?;
        Some(URL_SAFE_NO_PAD.encode(chiffre))
    }

    /// Déchiffre une photo reçue, la vérifie et la range dans la file des tickets.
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

    #[cfg(test)]
    fn sujet(&self) -> &str {
        &self.sujet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = "https://ntfy.sh";
    const P: &str = "https://drfrrobin.github.io/pointo/envoi/";

    #[test]
    fn adresses() {
        assert_eq!(
            normaliser_adresse(" https://ntfy.exemple.fr/ ").unwrap(),
            "https://ntfy.exemple.fr"
        );
        assert!(normaliser_adresse("http://127.0.0.1:8080").is_ok());
        assert!(normaliser_adresse("http://ntfy.exemple.fr").is_err());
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
        let s = Session::nouvelle(S, P).unwrap();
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
        // Le code n'apparaît pas dans ce qui part vers la boîte aux lettres.
        assert!(!s.url_abonnement(None).contains(&code.replace('-', "")));
        assert!(!format!("{s:?}").contains(&code.replace('-', "")));
        let autre = Session::nouvelle(S, P).unwrap();
        assert_ne!(s.code_affiche(), autre.code_affiche());
        assert_ne!(s.sujet(), autre.sujet());
    }

    #[test]
    fn serveur_personnel_dans_l_adresse() {
        let s = Session::avec_code("https://ntfy.maison.fr", P, "K7QM2XPA9FDTH4NC").unwrap();
        assert_eq!(
            s.url_telephone(),
            "https://drfrrobin.github.io/pointo/envoi/#K7QM2XPA9FDTH4NC&s=https://ntfy.maison.fr"
        );
        assert!(s
            .url_abonnement(Some("abc"))
            .starts_with("https://ntfy.maison.fr/pointo-"));
        assert!(s.url_abonnement(Some("abc")).ends_with("/json?since=abc"));
    }

    #[test]
    fn annonce_lisible_avec_la_cle() {
        let s = Session::nouvelle(S, P).unwrap();
        let a = s.annonce(true, 1_700_000_000).unwrap();
        assert!(a
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        let clair = chiffrement::dechiffrer(s.cle(), &URL_SAFE_NO_PAD.decode(&a).unwrap()).unwrap();
        assert_eq!(clair, br#"{"type":"session","expire":1700000000}"#);
        let fin = s.annonce(false, 5).unwrap();
        let clair =
            chiffrement::dechiffrer(s.cle(), &URL_SAFE_NO_PAD.decode(&fin).unwrap()).unwrap();
        assert_eq!(clair, br#"{"type":"fin","expire":5}"#);
        assert!(s.url_publication().starts_with("https://ntfy.sh/pointo-"));
    }

    #[test]
    fn photo_recue_dechiffree_et_rangee() {
        let dossier = tempfile::tempdir().unwrap();
        let s = Session::nouvelle(S, P).unwrap();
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
    fn photo_d_une_autre_session_refusee() {
        let dossier = tempfile::tempdir().unwrap();
        let s = Session::nouvelle(S, P).unwrap();
        let autre = Session::nouvelle(S, P).unwrap();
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
        let s = Session::nouvelle(S, P).unwrap();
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

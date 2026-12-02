//! AES-256-GCM, comme `crypto.subtle` sur le téléphone : nonce de 12 octets en tête, puis le
//! texte chiffré suivi de l'étiquette d'authentification (16 octets).

use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use ring::hkdf::{KeyType, Salt, HKDF_SHA256};

/// Données associées : une photo chiffrée pour autre chose ne peut pas passer pour un ticket.
pub const AAD: &[u8] = b"pointo-ticket-v1";

/// Sel de la dérivation (le même dans la page du téléphone).
pub const SEL: &[u8] = b"pointo-ticket-v1";

struct Longueur(usize);
impl KeyType for Longueur {
    fn len(&self) -> usize {
        self.0
    }
}

fn hkdf<const N: usize>(code: &str, info: &[u8]) -> [u8; N] {
    let mut sortie = [0u8; N];
    Salt::new(HKDF_SHA256, SEL)
        .extract(code.as_bytes())
        .expand(&[info], Longueur(N))
        .and_then(|okm| okm.fill(&mut sortie))
        .expect("longueur HKDF valide");
    sortie
}

/// Clé AES-256 et identifiant de mise en relation dérivés du code (HKDF-SHA256, informations
/// « cle » et « sujet »). Connaître l'identifiant n'aide pas à retrouver la clé.
pub fn deriver(code: &str) -> ([u8; 32], String) {
    let sujet: [u8; 15] = hkdf(code, b"sujet");
    let hex: String = sujet.iter().map(|o| format!("{o:02x}")).collect();
    (hkdf(code, b"cle"), format!("pointo-v1-{hex}"))
}

fn cle(octets: &[u8; 32]) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, octets).expect("clé de 32 octets"))
}

/// Chiffre (sert aux essais : en vrai, c'est le téléphone qui chiffre).
pub fn chiffrer(octets_cle: &[u8; 32], clair: &[u8]) -> Option<Vec<u8>> {
    let nonce: [u8; NONCE_LEN] = super::aleatoire().ok()?;
    let mut tampon = clair.to_vec();
    cle(octets_cle)
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(AAD),
            &mut tampon,
        )
        .ok()?;
    let mut sortie = nonce.to_vec();
    sortie.extend_from_slice(&tampon);
    Some(sortie)
}

/// Déchiffre et authentifie ; `None` si la clé est mauvaise ou les octets modifiés.
pub fn dechiffrer(octets_cle: &[u8; 32], chiffre: &[u8]) -> Option<Vec<u8>> {
    if chiffre.len() < NONCE_LEN + AES_256_GCM.tag_len() {
        return None;
    }
    let (nonce, reste) = chiffre.split_at(NONCE_LEN);
    let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
    let mut tampon = reste.to_vec();
    let clair = cle(octets_cle)
        .open_in_place(nonce, Aad::from(AAD), &mut tampon)
        .ok()?;
    Some(clair.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLE_WEBCRYPTO: &str = "1ea3d589c6d3828f500c439e90397567a8dc449f86a9388fa6a7648db0d329db";
    const SUJET_WEBCRYPTO: &str = "pointo-v1-a90c4aeb42f107489cc36863eed6b5";

    #[test]
    fn aller_retour() {
        let k = [7u8; 32];
        let c = chiffrer(&k, b"ticket").unwrap();
        assert_eq!(c.len(), 12 + 6 + 16);
        assert_eq!(dechiffrer(&k, &c).unwrap(), b"ticket");
    }

    #[test]
    fn octet_modifie_ou_mauvaise_cle() {
        let k = [7u8; 32];
        let mut c = chiffrer(&k, b"ticket").unwrap();
        assert!(dechiffrer(&[8u8; 32], &c).is_none());
        c[14] ^= 1;
        assert!(dechiffrer(&k, &c).is_none());
        assert!(dechiffrer(&k, &[0; 10]).is_none());
    }

    /// Mêmes valeurs que `crypto.subtle.deriveBits({name: "HKDF", …})` dans la page du téléphone.
    #[test]
    fn derivation_compatible_avec_webcrypto() {
        let (cle, sujet) = deriver("K7QM2XPA9FDTH4NC");
        let hex: String = cle.iter().map(|o| format!("{o:02x}")).collect();
        assert_eq!(hex, CLE_WEBCRYPTO);
        assert_eq!(sujet, SUJET_WEBCRYPTO);
    }

    /// Vecteur produit par `crypto.subtle.encrypt({name: "AES-GCM", iv, additionalData}, …)` :
    /// la page du téléphone et Pointo parlent le même format.
    #[test]
    fn compatible_avec_webcrypto() {
        let k: [u8; 32] = core::array::from_fn(|i| i as u8);
        let iv: [u8; 12] = core::array::from_fn(|i| 100 + i as u8);
        let chiffre: &[u8] = &[
            0x0a, 0x74, 0xb0, 0x0c, 0x16, 0x9c, 0x24, 0xbe, 0x6e, 0x0d, 0x36, 0x86, 0xae, 0x0a,
            0xcb, 0x5e, 0x9e, 0x50, 0xa5, 0x2e, 0x19, 0x97, 0x01, 0xed, 0xe0, 0x40, 0x95, 0x56,
            0x0d, 0x9b,
        ];
        let mut entree = iv.to_vec();
        entree.extend_from_slice(chiffre);
        assert_eq!(dechiffrer(&k, &entree).unwrap(), b"Bonjour Pointo");
    }
}

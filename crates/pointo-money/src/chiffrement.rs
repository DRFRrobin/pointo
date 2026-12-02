//! Déchiffrement d'un fichier Money (base MSISAM).
//!
//! - L'en-tête de la page 0 (octets 0x18 à 0x98) est chiffré par RC4 avec une clé fixe, comme
//!   dans toute base Jet 4.
//! - Le mot de passe (en majuscules, UTF-16, 40 octets au plus) est condensé par MD5, ou SHA-1
//!   selon un drapeau de l'en-tête ; les 16 premiers octets du condensé et le sel de l'en-tête
//!   forment la clé RC4 de chaque page, où le numéro de page est mêlé au sel.
//! - Quatre octets de contrôle permettent de vérifier le mot de passe sans rien déchiffrer.
//! - Seules les pages 1 à 14 sont chiffrées (catalogue et premières tables) ; les suivantes
//!   sont en clair.

use md5::{Digest, Md5};
use sha1::Sha1;

use crate::ErreurMoney;

/// Clé fixe de l'en-tête Jet 4.
const CLE_ENTETE: [u8; 4] = [0xC7, 0xDA, 0x39, 0x6B];
/// Zone chiffrée de l'en-tête.
const DEBUT_ENTETE: usize = 0x18;
const LONGUEUR_ENTETE: usize = 128;
const POSITION_SEL: usize = 0x72;
const POSITION_DRAPEAUX: usize = 0x298;
const DEBUT_CONTROLE: usize = 0x2e9;
/// Chiffrement « moderne » (condensé du mot de passe) : sinon, ancien format non pris en charge.
const CHIFFREMENT_MODERNE: u8 = 0x06;
const CONDENSE_SHA1: u8 = 0x20;
const LONGUEUR_MOT_DE_PASSE: usize = 40;
/// Dernière page chiffrée.
pub(crate) const DERNIERE_PAGE_CHIFFREE: u32 = 14;

/// RC4, appliqué sur place (chiffrer et déchiffrer sont la même opération).
pub(crate) fn rc4(cle: &[u8], donnees: &mut [u8]) {
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j: u8 = 0;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(cle[i % cle.len()]);
        s.swap(i, usize::from(j));
    }
    let (mut i, mut j) = (0u8, 0u8);
    for octet in donnees.iter_mut() {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[usize::from(i)]);
        s.swap(usize::from(i), usize::from(j));
        let k = s[usize::from(i)].wrapping_add(s[usize::from(j)]);
        *octet ^= s[usize::from(k)];
    }
}

/// En-tête (page 0) avec sa zone chiffrée remise en clair.
pub(crate) fn entete_en_clair(page0: &[u8]) -> Result<Vec<u8>, ErreurMoney> {
    if page0.len() < DEBUT_CONTROLE + 256 + 4 {
        return Err(ErreurMoney::Tronque);
    }
    let mut entete = page0.to_vec();
    rc4(
        &CLE_ENTETE,
        &mut entete[DEBUT_ENTETE..DEBUT_ENTETE + LONGUEUR_ENTETE],
    );
    Ok(entete)
}

/// Clé de base des pages : condensé du mot de passe (16 octets) puis les 4 premiers octets
/// du sel. Vérifie le mot de passe au passage.
pub(crate) fn cle_de_base(
    entete: &[u8],
    mot_de_passe: Option<&str>,
) -> Result<[u8; 20], ErreurMoney> {
    let drapeaux = entete[POSITION_DRAPEAUX];
    if drapeaux & CHIFFREMENT_MODERNE == 0 {
        return Err(ErreurMoney::AncienChiffrement);
    }
    let sel = &entete[POSITION_SEL..POSITION_SEL + 8];
    let position_controle = DEBUT_CONTROLE + usize::from(sel[0]);
    let controle = &entete[position_controle..position_controle + 4];
    // Sans octets de contrôle, le fichier n'a pas de mot de passe.
    let sans_controle = controle.iter().all(|&o| o == 0);

    let essayer = |mdp: &str| -> Option<[u8; 16]> {
        // Sans mot de passe, les pages sont chiffrées avec le condensé d'un mot de passe vide,
        // quoi qu'on ait saisi.
        let mdp = if sans_controle { "" } else { mdp };
        let condense = condenser(mdp, drapeaux & CONDENSE_SHA1 != 0);
        if sans_controle {
            return Some(condense);
        }
        let mut cle = [0u8; 24];
        cle[..16].copy_from_slice(&condense);
        cle[16..].copy_from_slice(sel);
        let mut essai = [0u8; 4];
        essai.copy_from_slice(controle);
        rc4(&cle, &mut essai);
        (essai == sel[..4]).then_some(condense)
    };

    let condense = match mot_de_passe {
        Some(mdp) => essayer(mdp).ok_or(if mdp.is_empty() {
            ErreurMoney::MotDePasseRequis
        } else {
            ErreurMoney::MotDePasseIncorrect
        })?,
        None => essayer("").ok_or(ErreurMoney::MotDePasseRequis)?,
    };
    let mut base = [0u8; 20];
    base[..16].copy_from_slice(&condense);
    base[16..].copy_from_slice(&sel[..4]);
    Ok(base)
}

fn condenser(mot_de_passe: &str, sha1: bool) -> [u8; 16] {
    let mut octets = [0u8; LONGUEUR_MOT_DE_PASSE];
    let majuscules = mot_de_passe.to_uppercase();
    let utf16 = majuscules.encode_utf16().flat_map(u16::to_le_bytes);
    for (place, octet) in octets.iter_mut().zip(utf16) {
        *place = octet;
    }
    let mut condense = [0u8; 16];
    if sha1 {
        condense.copy_from_slice(&Sha1::digest(octets)[..16]);
    } else {
        condense.copy_from_slice(&Md5::digest(octets)[..16]);
    }
    condense
}

/// Déchiffre une page (1 à 14) sur place.
pub(crate) fn dechiffrer_page(base: &[u8; 20], numero: u32, page: &mut [u8]) {
    let mut cle = *base;
    for (i, octet) in numero.to_le_bytes().iter().enumerate() {
        cle[16 + i] ^= octet;
    }
    rc4(&cle, page);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rc4_vecteur_de_reference() {
        // RFC 6229 n'a pas de clé de 3 octets ; vecteur classique « Key » / « Plaintext ».
        let mut donnees = *b"Plaintext";
        rc4(b"Key", &mut donnees);
        assert_eq!(
            donnees,
            [0xBB, 0xF3, 0x16, 0xE8, 0xD9, 0x40, 0xAF, 0x0A, 0xD3]
        );
        rc4(b"Key", &mut donnees);
        assert_eq!(&donnees, b"Plaintext");
    }

    #[test]
    fn mot_de_passe_insensible_a_la_casse() {
        assert_eq!(condenser("Secret", false), condenser("SECRET", false));
        assert_ne!(condenser("secret", false), condenser("", false));
        assert_ne!(condenser("secret", false), condenser("secret", true));
    }
}

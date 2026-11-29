//! Taux de change saisis à la main (F-09 à F-11) et conversion vers la devise de référence.
//!
//! Un taux est exprimé en **millionièmes** de devise de référence pour une unité de devise
//! étrangère : 1 USD = 0,92 EUR s'écrit `920_000`. Aucun flottant n'intervient.
//!
//! **Arrondi** : au centime le plus proche, et à l'entier **pair** en cas d'égalité exacte
//! (« arrondi bancaire »), pour qu'une série de conversions ne dérive pas systématiquement.

use crate::erreur::{Erreur, Resultat};
use crate::montant::Montant;

/// Un million : l'échelle des taux.
pub const ECHELLE_TAUX: i64 = 1_000_000;

/// Convertit `montant` (dans la devise étrangère) avec `taux_micro` (référence par unité).
pub fn convertir(montant: Montant, taux_micro: i64) -> Resultat<Montant> {
    if taux_micro <= 0 {
        return Err(Erreur::MontantInvalide(
            "le taux de change doit être positif".into(),
        ));
    }
    let produit = i128::from(montant.en_centimes()) * i128::from(taux_micro);
    let echelle = i128::from(ECHELLE_TAUX);
    let mut quotient = produit.div_euclid(echelle);
    let reste = produit.rem_euclid(echelle);
    let double = reste * 2;
    if double > echelle || (double == echelle && quotient % 2 != 0) {
        quotient += 1;
    }
    i64::try_from(quotient)
        .map(Montant::centimes)
        .map_err(|_| Erreur::Depassement)
}

/// Lit un taux saisi (« 0,92 » ou « 0.921350 ») en millionièmes. Six décimales au plus.
pub fn analyser_taux(texte: &str) -> Resultat<i64> {
    let invalide = || Erreur::MontantInvalide(format!("taux invalide : « {texte} »"));
    let propre = texte.trim().replace(',', ".");
    let (entier, decimales) = propre.split_once('.').unwrap_or((propre.as_str(), ""));
    if entier.is_empty() && decimales.is_empty() {
        return Err(invalide());
    }
    if decimales.len() > 6
        || !entier.chars().all(|c| c.is_ascii_digit())
        || !decimales.chars().all(|c| c.is_ascii_digit())
    {
        return Err(invalide());
    }
    let entier: i64 = if entier.is_empty() {
        0
    } else {
        entier.parse().map_err(|_| invalide())?
    };
    let mut dec = decimales.to_owned();
    while dec.len() < 6 {
        dec.push('0');
    }
    let dec: i64 = dec.parse().map_err(|_| invalide())?;
    let taux = entier
        .checked_mul(ECHELLE_TAUX)
        .and_then(|v| v.checked_add(dec))
        .ok_or(Erreur::Depassement)?;
    if taux <= 0 {
        return Err(invalide());
    }
    Ok(taux)
}

/// Affiche un taux (`920_000` → « 0,92 »), sans zéros inutiles.
pub fn formater_taux(taux_micro: i64) -> String {
    let entier = taux_micro / ECHELLE_TAUX;
    let dec = format!("{:06}", taux_micro % ECHELLE_TAUX);
    let dec = dec.trim_end_matches('0');
    if dec.len() < 2 {
        format!("{entier},{:0<2}", dec)
    } else {
        format!("{entier},{dec}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cent_dollars_a_0_92() {
        let r = convertir(Montant::centimes(10_000), analyser_taux("0,92").unwrap()).unwrap();
        assert_eq!(r, Montant::centimes(9_200));
    }

    #[test]
    fn arrondi_bancaire_a_l_egalite() {
        // 0,50 centime exactement : on arrondit au pair.
        assert_eq!(
            convertir(Montant::centimes(1), 500_000).unwrap(),
            Montant::centimes(0)
        );
        assert_eq!(
            convertir(Montant::centimes(3), 500_000).unwrap(),
            Montant::centimes(2)
        );
        assert_eq!(
            convertir(Montant::centimes(-3), 500_000).unwrap(),
            Montant::centimes(-2)
        );
        // Hors égalité : au plus proche.
        assert_eq!(
            convertir(Montant::centimes(1), 600_000).unwrap(),
            Montant::centimes(1)
        );
    }

    #[test]
    fn taux_invalides_refuses() {
        assert!(convertir(Montant::centimes(1), 0).is_err());
        assert!(analyser_taux("abc").is_err());
        assert!(analyser_taux("0,1234567").is_err());
        assert_eq!(analyser_taux("0.921350").unwrap(), 921_350);
    }

    #[test]
    fn affichage_du_taux() {
        assert_eq!(formater_taux(920_000), "0,92");
        assert_eq!(formater_taux(921_350), "0,92135");
        assert_eq!(formater_taux(1_000_000), "1,00");
    }
}

//! Montants et devises.
//!
//! Un [`Montant`] est un entier signé exprimé dans la plus petite unité de la devise
//! (centimes pour EUR, USD, CHF… ; unités pour JPY). La devise n'est pas portée par le
//! montant mais par le compte (F-09) ; une opération en devise étrangère garde en plus
//! son montant d'origine (F-10).
//!
//! Convention de signe : **négatif = débit (sortie d'argent), positif = crédit**.

use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::erreur::{Erreur, Resultat};

/// Code devise ISO 4217 (EUR, USD, CHF, GBP…).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Devise([u8; 3]);

impl Devise {
    pub const EUR: Devise = Devise(*b"EUR");
    pub const USD: Devise = Devise(*b"USD");
    pub const CHF: Devise = Devise(*b"CHF");
    pub const GBP: Devise = Devise(*b"GBP");

    /// Crée une devise à partir de son code ISO (insensible à la casse).
    pub fn nouvelle(code: &str) -> Resultat<Self> {
        let code = code.trim().to_ascii_uppercase();
        let octets = code.as_bytes();
        if octets.len() != 3 || !octets.iter().all(u8::is_ascii_uppercase) {
            return Err(Erreur::DeviseInvalide(code));
        }
        Ok(Devise([octets[0], octets[1], octets[2]]))
    }

    /// Code ISO, par exemple `"EUR"`.
    pub fn code(&self) -> &str {
        // Toujours de l'ASCII majuscule par construction.
        std::str::from_utf8(&self.0).unwrap_or("???")
    }

    /// Nombre de décimales de la devise (ISO 4217). Liste à compléter au besoin.
    pub fn decimales(&self) -> u32 {
        match self.code() {
            "JPY" | "KRW" | "ISK" | "CLP" | "VND" | "XOF" | "XAF" | "XPF" => 0,
            "KWD" | "BHD" | "OMR" | "JOD" | "TND" | "LYD" | "IQD" => 3,
            _ => 2,
        }
    }

    /// Symbole usuel pour l'affichage (le code ISO à défaut).
    pub fn symbole(&self) -> &str {
        match self.code() {
            "EUR" => "€",
            "USD" => "$",
            "GBP" => "£",
            "JPY" => "¥",
            autre => autre,
        }
    }
}

impl fmt::Display for Devise {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl TryFrom<String> for Devise {
    type Error = Erreur;
    fn try_from(s: String) -> Resultat<Self> {
        Devise::nouvelle(&s)
    }
}

impl From<Devise> for String {
    fn from(d: Devise) -> String {
        d.code().to_owned()
    }
}

/// Montant en plus petite unité de la devise (centimes pour l'euro).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Montant(i64);

impl Montant {
    pub const ZERO: Montant = Montant(0);

    /// Montant à partir d'unités mineures : `Montant::centimes(1999)` = 19,99 €.
    pub const fn centimes(valeur: i64) -> Self {
        Montant(valeur)
    }

    /// Valeur brute en unités mineures.
    pub const fn en_centimes(self) -> i64 {
        self.0
    }

    pub const fn est_nul(self) -> bool {
        self.0 == 0
    }

    /// Vrai pour un débit (sortie d'argent).
    pub const fn est_debit(self) -> bool {
        self.0 < 0
    }

    pub const fn est_credit(self) -> bool {
        self.0 > 0
    }

    pub const fn abs(self) -> Self {
        Montant(self.0.abs())
    }

    /// Addition sans risque de dépassement silencieux.
    pub fn ajouter(self, autre: Montant) -> Resultat<Montant> {
        self.0
            .checked_add(autre.0)
            .map(Montant)
            .ok_or(Erreur::Depassement)
    }

    /// Lit un montant saisi à la française ou à l'anglaise :
    /// `"1 234,56"`, `"-12,5"`, `"12.50"`, `"1234"`, `"+3,00 €"`.
    pub fn analyser(texte: &str, devise: Devise) -> Resultat<Montant> {
        let invalide = || Erreur::MontantInvalide(texte.to_owned());
        let nettoye: String = texte
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '\u{202f}' && *c != '\u{a0}')
            .filter(|c| !matches!(c, '€' | '$' | '£' | '¥'))
            .collect();
        let (negatif, chiffres) = match nettoye.strip_prefix('-') {
            Some(reste) => (true, reste),
            None => (false, nettoye.strip_prefix('+').unwrap_or(&nettoye)),
        };
        let chiffres = chiffres.replace(',', ".");
        let (entier, fraction) = match chiffres.split_once('.') {
            Some((e, f)) => (e, f),
            None => (chiffres.as_str(), ""),
        };
        let decimales = devise.decimales() as usize;
        if entier.is_empty() && fraction.is_empty()
            || !entier.chars().all(|c| c.is_ascii_digit())
            || !fraction.chars().all(|c| c.is_ascii_digit())
            || fraction.len() > decimales
        {
            return Err(invalide());
        }
        let facteur = 10_i64.pow(decimales as u32);
        let partie_entiere: i64 = if entier.is_empty() {
            0
        } else {
            entier.parse().map_err(|_| invalide())?
        };
        let partie_fraction: i64 = if fraction.is_empty() {
            0
        } else {
            format!("{fraction:0<decimales$}")
                .parse()
                .map_err(|_| invalide())?
        };
        let valeur = partie_entiere
            .checked_mul(facteur)
            .and_then(|v| v.checked_add(partie_fraction))
            .ok_or(Erreur::Depassement)?;
        Ok(Montant(if negatif { -valeur } else { valeur }))
    }

    /// Format français (§ 9) : `-1 234,56 €` — espace fine insécable pour les milliers,
    /// virgule décimale, symbole après le montant.
    pub fn formater(self, devise: Devise) -> String {
        format!("{} {}", self.formater_nombre(devise), devise.symbole())
    }

    /// Format français sans symbole : `-1 234,56`.
    pub fn formater_nombre(self, devise: Devise) -> String {
        let decimales = devise.decimales();
        let facteur = 10_u64.pow(decimales);
        let absolu = self.0.unsigned_abs();
        let entier = (absolu / facteur).to_string();
        let mut groupe = String::new();
        for (i, c) in entier.chars().enumerate() {
            if i > 0 && (entier.len() - i).is_multiple_of(3) {
                groupe.push('\u{202f}');
            }
            groupe.push(c);
        }
        let signe = if self.0 < 0 { "-" } else { "" };
        if decimales == 0 {
            format!("{signe}{groupe}")
        } else {
            let fraction = absolu % facteur;
            format!(
                "{signe}{groupe},{fraction:0width$}",
                width = decimales as usize
            )
        }
    }
}

impl fmt::Display for Montant {
    /// Affichage neutre (2 décimales). Pour l'interface, utiliser [`Montant::formater`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.formater(Devise::EUR))
    }
}

impl FromStr for Montant {
    type Err = Erreur;
    /// Analyse en supposant une devise à 2 décimales.
    fn from_str(s: &str) -> Resultat<Self> {
        Montant::analyser(s, Devise::EUR)
    }
}

impl Add for Montant {
    type Output = Montant;
    fn add(self, autre: Montant) -> Montant {
        Montant(self.0 + autre.0)
    }
}

impl AddAssign for Montant {
    fn add_assign(&mut self, autre: Montant) {
        self.0 += autre.0;
    }
}

impl Sub for Montant {
    type Output = Montant;
    fn sub(self, autre: Montant) -> Montant {
        Montant(self.0 - autre.0)
    }
}

impl SubAssign for Montant {
    fn sub_assign(&mut self, autre: Montant) {
        self.0 -= autre.0;
    }
}

impl Neg for Montant {
    type Output = Montant;
    fn neg(self) -> Montant {
        Montant(-self.0)
    }
}

impl Sum for Montant {
    fn sum<I: Iterator<Item = Montant>>(iter: I) -> Montant {
        iter.fold(Montant::ZERO, Add::add)
    }
}

impl<'a> Sum<&'a Montant> for Montant {
    fn sum<I: Iterator<Item = &'a Montant>>(iter: I) -> Montant {
        iter.copied().sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyse_formats_courants() {
        let eur = Devise::EUR;
        assert_eq!(Montant::analyser("19,99", eur), Ok(Montant::centimes(1999)));
        assert_eq!(Montant::analyser("19.99", eur), Ok(Montant::centimes(1999)));
        assert_eq!(
            Montant::analyser("-12,5", eur),
            Ok(Montant::centimes(-1250))
        );
        assert_eq!(
            Montant::analyser("1 234,56 €", eur),
            Ok(Montant::centimes(123_456))
        );
        assert_eq!(Montant::analyser("+3", eur), Ok(Montant::centimes(300)));
        assert_eq!(Montant::analyser(",5", eur), Ok(Montant::centimes(50)));
    }

    #[test]
    fn analyse_refuse_les_saisies_invalides() {
        let eur = Devise::EUR;
        for texte in ["", "abc", "1,234", "12,3,4", "--5", "1e3"] {
            assert!(
                Montant::analyser(texte, eur).is_err(),
                "« {texte} » accepté à tort"
            );
        }
    }

    #[test]
    fn devise_sans_decimales() {
        let jpy = Devise::nouvelle("jpy").unwrap();
        assert_eq!(Montant::analyser("1500", jpy), Ok(Montant::centimes(1500)));
        assert!(Montant::analyser("15,5", jpy).is_err());
        assert_eq!(Montant::centimes(1500).formater(jpy), "1\u{202f}500 ¥");
    }

    #[test]
    fn format_francais() {
        let eur = Devise::EUR;
        assert_eq!(
            Montant::centimes(-123_456).formater(eur),
            "-1\u{202f}234,56 €"
        );
        assert_eq!(Montant::centimes(5).formater(eur), "0,05 €");
        assert_eq!(
            Montant::centimes(100_000_000).formater_nombre(eur),
            "1\u{202f}000\u{202f}000,00"
        );
    }

    #[test]
    fn devise_invalide() {
        assert!(Devise::nouvelle("EURO").is_err());
        assert!(Devise::nouvelle("E1R").is_err());
        assert_eq!(Devise::nouvelle(" chf ").unwrap(), Devise::CHF);
    }

    #[test]
    fn somme_exacte_sans_flottants() {
        // 0,1 + 0,2 vaut exactement 0,3 : impossible avec des f64.
        let total: Montant = [Montant::centimes(10), Montant::centimes(20)].iter().sum();
        assert_eq!(total, Montant::centimes(30));
    }

    #[test]
    fn serialisation_json() {
        let json = serde_json::to_string(&Devise::EUR).unwrap();
        assert_eq!(json, "\"EUR\"");
        assert!(serde_json::from_str::<Devise>("\"XX\"").is_err());
    }
}

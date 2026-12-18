//! Dates calendaires (sans heure ni fuseau) : un mince habillage de `jiff::civil::Date`.
//!
//! Tout le projet passe par ce module : si la bibliothèque de dates change encore, seul ce
//! fichier et les tests sont concernés. Les dates se sérialisent au format ISO `AAAA-MM-JJ`.

use jiff::{Span, Unit};

use serde::{Deserialize, Serialize};

pub use jiff::civil::{Date, Weekday};

/// Jour de la semaine sérialisable (jiff ne fournit pas de serde pour `Weekday`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JourSemaine {
    Lundi,
    Mardi,
    Mercredi,
    Jeudi,
    Vendredi,
    Samedi,
    Dimanche,
}

impl JourSemaine {
    /// Lundi = 0 … dimanche = 6.
    pub fn depuis_lundi(self) -> u32 {
        self as u32
    }
}

/// Crée une date ; `None` si elle n'existe pas (31 février…).
pub fn nouvelle(annee: i32, mois: u32, jour: u32) -> Option<Date> {
    Date::new(
        i16::try_from(annee).ok()?,
        i8::try_from(mois).ok()?,
        i8::try_from(jour).ok()?,
    )
    .ok()
}

/// Années acceptées à la saisie. Un champ date du navigateur laisse taper « 0026 » : une
/// échéance automatique datée de l'an 26 créerait des dizaines de milliers d'opérations.
pub const ANNEES_PLAUSIBLES: std::ops::RangeInclusive<i32> = 1900..=2100;

/// Vrai si la date tombe dans [`ANNEES_PLAUSIBLES`].
pub fn plausible(date: Date) -> bool {
    ANNEES_PLAUSIBLES.contains(&annee(date))
}

/// Date du jour, dans le fuseau horaire du PC.
pub fn aujourd_hui() -> Date {
    jiff::ZonedDateTime::now().date()
}

/// Ajoute des jours (négatif pour reculer).
pub fn ajouter_jours(date: Date, jours: i64) -> Option<Date> {
    date.checked_add(Span::new().try_days(jours).ok()?).ok()
}

/// Ajoute des mois ; ramène au dernier jour du mois si le jour n'existe pas
/// (31 janvier + 1 mois = 28 février).
pub fn ajouter_mois(date: Date, mois: u32) -> Option<Date> {
    date.checked_add(Span::new().try_months(i64::from(mois)).ok()?)
        .ok()
}

/// Nombre de jours de `debut` à `fin` (négatif si `fin` précède `debut`).
pub fn jours_entre(debut: Date, fin: Date) -> i64 {
    debut
        .until((Unit::Day, fin))
        .map(|s| i64::from(s.get_days()))
        .unwrap_or(0)
}

/// Jour de la semaine, lundi = 0 … dimanche = 6.
pub fn depuis_lundi(jour: Weekday) -> u32 {
    u32::from(jour.to_monday_zero_offset().unsigned_abs())
}

/// Jour du mois, 1 à 31.
pub fn jour(date: Date) -> u32 {
    date.day().unsigned_abs().into()
}

/// Mois, 1 à 12.
pub fn mois(date: Date) -> u32 {
    date.month().unsigned_abs().into()
}

/// Année.
pub fn annee(date: Date) -> i32 {
    date.year().into()
}

/// Dernier jour du mois de `date`.
pub fn dernier_du_mois(date: Date) -> Date {
    date.last_of_month()
}

/// Même mois, autre jour ; `None` si le jour n'existe pas dans ce mois.
pub fn avec_jour(date: Date, jour: u32) -> Option<Date> {
    nouvelle(annee(date), mois(date), jour)
}

/// Lit une date selon un format `strftime` (`%d/%m/%Y`…), pour les profils CSV.
///
/// `%Y` accepterait « 25/11/26 » comme l'an 26 : une année de moins de quatre chiffres est
/// refusée avec `%Y` (un relevé aux années sur deux chiffres se lit avec `%y`).
pub fn analyser(texte: &str, format: &str) -> Option<Date> {
    let date = Date::strptime(format, texte).ok()?;
    (date.year() >= 1000 || !format.contains("%Y")).then_some(date)
}

/// Date formatée à la française : `29/11/2026`.
pub fn formater(date: Date) -> String {
    format!("{:02}/{:02}/{:04}", date.day(), date.month(), date.year())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculs_de_base() {
        let d = nouvelle(2027, 1, 31).unwrap();
        assert_eq!(ajouter_mois(d, 1), nouvelle(2027, 2, 28));
        assert_eq!(ajouter_jours(d, 1), nouvelle(2027, 2, 1));
        assert_eq!(
            jours_entre(
                nouvelle(2026, 11, 20).unwrap(),
                nouvelle(2026, 11, 29).unwrap()
            ),
            9
        );
        assert_eq!(
            jours_entre(
                nouvelle(2026, 11, 29).unwrap(),
                nouvelle(2026, 11, 20).unwrap()
            ),
            -9
        );
        assert!(nouvelle(2026, 2, 30).is_none());
    }

    #[test]
    fn lecture_et_format_francais() {
        let d = analyser("29/11/2026", "%d/%m/%Y").unwrap();
        assert_eq!(formater(d), "29/11/2026");
        assert!(analyser("32/13/2026", "%d/%m/%Y").is_none());
        assert!(analyser("25/11/26", "%d/%m/%Y").is_none(), "pas l'an 26");
        assert_eq!(analyser("25/11/26", "%d/%m/%y"), nouvelle(2026, 11, 25));
        assert_eq!(depuis_lundi(nouvelle(2026, 11, 29).unwrap().weekday()), 6); // dimanche
    }

    #[test]
    fn serialisation_iso() {
        let d = nouvelle(2026, 11, 29).unwrap();
        assert_eq!(serde_json::to_string(&d).unwrap(), "\"2026-11-29\"");
        assert_eq!(serde_json::from_str::<Date>("\"2026-11-29\"").unwrap(), d);
    }
}

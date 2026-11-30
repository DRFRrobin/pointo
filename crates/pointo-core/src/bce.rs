//! Taux de référence de la Banque centrale européenne (F-11).
//!
//! Le fichier quotidien de la BCE (`eurofxref-daily.xml`) donne, pour une date, le nombre
//! d'unités de chaque devise pour **1 euro** : `<Cube currency="USD" rate="1.0543"/>`.
//! On en tire, pour la devise de référence du fichier, le taux en millionièmes de l'unité
//! de référence pour une unité de chaque devise (voir [`crate::change`]), sans flottant.

use crate::date::Date;
use crate::erreur::{Erreur, Resultat};
use crate::montant::Devise;

/// Adresse du fichier quotidien de la BCE.
pub const URL_QUOTIDIEN: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";

/// Échelle interne des cours BCE lus (10⁻⁸), assez fine pour les 4 à 6 décimales publiées.
const ECHELLE_COURS: i128 = 100_000_000;

fn invalide(message: impl Into<String>) -> Erreur {
    Erreur::MontantInvalide(format!("fichier de la BCE : {}", message.into()))
}

/// « 1.0543 » → 105_430_000 (×10⁸).
fn cours(texte: &str) -> Option<i128> {
    let (entier, dec) = texte.trim().split_once('.').unwrap_or((texte.trim(), ""));
    if entier.is_empty()
        || dec.len() > 8
        || !entier
            .bytes()
            .chain(dec.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let mut d = dec.to_owned();
    while d.len() < 8 {
        d.push('0');
    }
    let v = entier.parse::<i128>().ok()? * ECHELLE_COURS + d.parse::<i128>().ok()?;
    (v > 0).then_some(v)
}

fn attribut<'a>(balise: &'a str, nom: &str) -> Option<&'a str> {
    let motif = format!("{nom}=");
    let debut = balise.find(&motif)? + motif.len();
    let reste = &balise[debut..];
    let guillemet = reste.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let fin = reste[1..].find(guillemet)?;
    Some(&reste[1..=fin])
}

/// Lit le fichier de la BCE : la date et le cours de chaque devise pour 1 euro (×10⁸).
fn lire(xml: &str) -> Resultat<(Date, Vec<(String, i128)>)> {
    let mut date = None;
    let mut cours_lus = Vec::new();
    for morceau in xml.split("<Cube").skip(1) {
        let balise = morceau.split('>').next().unwrap_or("");
        if let Some(t) = attribut(balise, "time") {
            date = Some(
                t.parse::<Date>()
                    .map_err(|_| invalide(format!("date « {t} »")))?,
            );
        }
        if let (Some(devise), Some(taux)) = (attribut(balise, "currency"), attribut(balise, "rate"))
        {
            let valeur = cours(taux).ok_or_else(|| invalide(format!("cours « {taux} »")))?;
            cours_lus.push((devise.to_owned(), valeur));
        }
    }
    let date = date.ok_or_else(|| invalide("date absente"))?;
    if cours_lus.is_empty() {
        return Err(invalide("aucun cours"));
    }
    Ok((date, cours_lus))
}

/// Taux du jour pour la devise de `reference` : liste (devise, taux en millionièmes de la
/// référence pour 1 unité de la devise), arrondis au plus proche. Les devises inconnues de
/// Pointo sont ignorées ; l'euro est ajouté quand la référence n'est pas l'euro.
pub fn taux_du_jour(xml: &str, reference: Devise) -> Resultat<(Date, Vec<(Devise, i64)>)> {
    let (date, mut liste) = lire(xml)?;
    liste.push(("EUR".to_owned(), ECHELLE_COURS));
    let cours_reference = liste
        .iter()
        .find(|(d, _)| d == reference.code())
        .map(|(_, c)| *c)
        .ok_or_else(|| invalide(format!("pas de cours pour {}", reference.code())))?;
    let mut taux = Vec::new();
    for (code, c) in liste {
        let Ok(devise) = Devise::nouvelle(&code) else {
            continue;
        };
        if devise == reference {
            continue;
        }
        // 1 devise = cours_reference / c unités de référence ; en millionièmes, arrondi.
        let micro = (cours_reference * 1_000_000 * 2 + c) / (2 * c);
        taux.push((
            devise,
            i64::try_from(micro).map_err(|_| Erreur::Depassement)?,
        ));
    }
    Ok((date, taux))
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<gesmes:Envelope xmlns:gesmes="http://www.gesmes.org/xml/2002-08-01" xmlns="http://www.ecb.int/vocabulary/2002-08-01/eurofxref">
  <gesmes:subject>Reference rates</gesmes:subject>
  <Cube>
    <Cube time='2026-11-27'>
      <Cube currency='USD' rate='1.0500'/>
      <Cube currency='JPY' rate='160.00'/>
      <Cube currency='CHF' rate='0.9400'/>
      <Cube currency='GBP' rate='0.8500'/>
    </Cube>
  </Cube>
</gesmes:Envelope>"#;

    fn taux(liste: &[(Devise, i64)], code: &str) -> i64 {
        liste.iter().find(|(d, _)| d.code() == code).unwrap().1
    }

    #[test]
    fn taux_en_euros() {
        let (date, liste) = taux_du_jour(XML, Devise::EUR).unwrap();
        assert_eq!(date.to_string(), "2026-11-27");
        // 1 USD = 1 / 1,05 EUR = 0,952381 EUR
        assert_eq!(taux(&liste, "USD"), 952_381);
        assert_eq!(taux(&liste, "JPY"), 6_250);
        assert!(!liste.iter().any(|(d, _)| *d == Devise::EUR));
    }

    #[test]
    fn taux_croises_pour_une_autre_reference() {
        let chf = Devise::nouvelle("CHF").unwrap();
        let (_, liste) = taux_du_jour(XML, chf).unwrap();
        // 1 EUR = 0,94 CHF ; 1 USD = 0,94 / 1,05 = 0,895238 CHF
        assert_eq!(taux(&liste, "EUR"), 940_000);
        assert_eq!(taux(&liste, "USD"), 895_238);
    }

    #[test]
    fn fichier_invalide_refuse() {
        assert!(taux_du_jour("<html>Maintenance</html>", Devise::EUR).is_err());
        assert!(taux_du_jour(&XML.replace("1.0500", "abc"), Devise::EUR).is_err());
    }
}

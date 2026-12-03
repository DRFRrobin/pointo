//! Lecture de tableurs Excel (.xlsx) : la première feuille est convertie en cellules de texte,
//! puis lue avec un [`super::csv::ProfilCsv`] comme un CSV (F-30).

use std::io::Cursor;

use calamine::{open_workbook_from_rs, Data, Reader, Xlsx};

use crate::ErreurImport;

/// Lit la première feuille. Les dates deviennent `JJ/MM/AAAA`, les nombres gardent leur point
/// décimal : prévoir `format_date = "%d/%m/%Y"` dans le profil.
pub fn lire_cellules(contenu: &[u8]) -> Result<Vec<Vec<String>>, ErreurImport> {
    let mut classeur: Xlsx<Cursor<&[u8]>> = open_workbook_from_rs(Cursor::new(contenu))
        .map_err(|e: calamine::XlsxError| ErreurImport::Tableur(e.to_string()))?;
    let feuille = classeur
        .worksheet_range_at(0)
        .ok_or_else(|| ErreurImport::Tableur("le classeur n'a aucune feuille".into()))?
        .map_err(|e| ErreurImport::Tableur(e.to_string()))?;
    Ok(feuille
        .rows()
        .map(|ligne| ligne.iter().map(texte_de).collect())
        .collect())
}

fn texte_de(cellule: &Data) -> String {
    match cellule {
        Data::Empty => String::new(),
        Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim().to_owned(),
        Data::Float(f) => nombre_de_tableur(*f),
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(d) => serie_vers_date(d.as_f64()).unwrap_or_default(),
        Data::Error(e) => format!("{e:?}"),
    }
}

/// Nombre d'une cellule en texte, sans les restes de calcul en virgule flottante : Excel enregistre
/// souvent `=A1-B1` ou `0,1+0,2` comme `0.30000000000000004`, que la lecture du montant refuserait
/// (plus de deux décimales). On arrondit à 9 décimales, bien au-delà du centime.
#[allow(clippy::float_arithmetic)] // mise en texte d'une cellule, avant la lecture du montant
fn nombre_de_tableur(f: f64) -> String {
    if !f.is_finite() {
        return f.to_string();
    }
    let texte = format!("{f:.9}");
    let texte = texte.trim_end_matches('0').trim_end_matches('.');
    if texte == "-0" {
        "0".to_owned()
    } else {
        texte.to_owned()
    }
}

/// Numéro de série Excel (jours depuis le 30/12/1899) → `JJ/MM/AAAA`.
#[allow(clippy::float_arithmetic, clippy::cast_possible_truncation)] // date d'un tableur, pas un montant
fn serie_vers_date(serie: f64) -> Option<String> {
    let origine = pointo_core::date::nouvelle(1899, 12, 30)?;
    let date = pointo_core::date::ajouter_jours(origine, serie.floor() as i64)?;
    Some(date.strftime("%d/%m/%Y").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numero_de_serie_excel() {
        assert_eq!(serie_vers_date(46_355.5).as_deref(), Some("29/11/2026"));
        assert_eq!(serie_vers_date(1.0).as_deref(), Some("31/12/1899"));
    }

    #[test]
    fn nombres_sans_restes_de_virgule_flottante() {
        assert_eq!(nombre_de_tableur(0.1 + 0.2), "0.3");
        assert_eq!(nombre_de_tableur(-12.299_999_999_999_999), "-12.3");
        assert_eq!(nombre_de_tableur(-42.1), "-42.1");
        assert_eq!(nombre_de_tableur(1250.0), "1250");
        assert_eq!(nombre_de_tableur(-0.000_000_000_1), "0");
        let montant = crate::formats::texte::montant(
            &nombre_de_tableur(100.0 - 87.66),
            pointo_core::Devise::EUR,
        );
        assert_eq!(montant, Some(pointo_core::Montant::centimes(1234)));
    }

    #[test]
    fn fichier_invalide_refuse() {
        assert!(matches!(
            lire_cellules(b"pas un xlsx"),
            Err(ErreurImport::Tableur(_))
        ));
    }
}

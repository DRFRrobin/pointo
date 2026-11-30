//! # pointo-export
//!
//! « Aucune donnée ne reste prisonnière du logiciel » (§ 6.2, F-48 à F-51).
//!
//! Prévu à l'étape 1d : archive ZIP complète (un CSV par table + JSON + photos), exports
//! partiels CSV / XLSX / QIF / OFX, PDF du récapitulatif. Bibliothèques envisagées :
//! `csv`, `rust_xlsxwriter`, `zip`, `serde_json`.

pub mod archive;
pub mod operations;
pub mod pdf;
pub mod zip;

use pointo_core::{Devise, Montant};

/// Réglages d'un export CSV (F-50) : par défaut, ouverture directe dans Excel français.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReglagesCsv {
    pub separateur: char,
    pub virgule_decimale: bool,
    /// Ajoute l'indicateur d'ordre des octets UTF-8, pour qu'Excel détecte l'encodage.
    pub bom_utf8: bool,
}

impl Default for ReglagesCsv {
    fn default() -> Self {
        ReglagesCsv {
            separateur: ';',
            virgule_decimale: true,
            bom_utf8: true,
        }
    }
}

/// Montant pour un CSV : `-1234,56` (pas de séparateur de milliers, pas de symbole).
pub fn montant_csv(montant: Montant, devise: Devise, reglages: &ReglagesCsv) -> String {
    let texte: String = montant
        .formater_nombre(devise)
        .chars()
        .filter(|c| *c != '\u{202f}')
        .collect();
    if reglages.virgule_decimale {
        texte
    } else {
        texte.replace(',', ".")
    }
}

/// Échappe un champ texte selon la RFC 4180 si nécessaire.
pub fn champ_csv(texte: &str, reglages: &ReglagesCsv) -> String {
    if texte.contains(reglages.separateur) || texte.contains('"') || texte.contains('\n') {
        format!("\"{}\"", texte.replace('"', "\"\""))
    } else {
        texte.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn montant_pour_excel_francais() {
        let r = ReglagesCsv::default();
        assert_eq!(
            montant_csv(Montant::centimes(-123_456), Devise::EUR, &r),
            "-1234,56"
        );
        let anglais = ReglagesCsv {
            virgule_decimale: false,
            ..r
        };
        assert_eq!(
            montant_csv(Montant::centimes(-123_456), Devise::EUR, &anglais),
            "-1234.56"
        );
    }

    #[test]
    fn echappement() {
        let r = ReglagesCsv::default();
        assert_eq!(champ_csv("Carrefour", &r), "Carrefour");
        assert_eq!(champ_csv("Courses; maison", &r), "\"Courses; maison\"");
        assert_eq!(champ_csv("Le \"Bistrot\"", &r), "\"Le \"\"Bistrot\"\"\"");
    }
}

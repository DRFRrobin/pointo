//! Lecteurs de formats de relevés (§ 4.1).

pub mod csv;
pub mod ofx;
pub mod qif;
pub mod texte;
pub mod xlsx;

use crate::{ErreurImport, LigneImportee};

/// Format d'un fichier de relevé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Ofx,
    Qif,
    Csv,
    Xlsx,
}

/// Un lecteur transforme le contenu brut d'un fichier en lignes importées.
pub trait Lecteur {
    fn lire(&self, contenu: &[u8]) -> Result<Vec<LigneImportee>, ErreurImport>;
}

/// Devine le format à partir de l'extension puis du contenu.
pub fn detecter(nom_fichier: &str, contenu: &[u8]) -> Option<Format> {
    let nom = nom_fichier.to_lowercase();
    let debut = String::from_utf8_lossy(&contenu[..contenu.len().min(512)]).to_uppercase();
    if nom.ends_with(".ofx")
        || nom.ends_with(".qfx")
        || debut.contains("<OFX>")
        || debut.contains("OFXHEADER")
    {
        Some(Format::Ofx)
    } else if nom.ends_with(".qif")
        || ["!TYPE", "!ACCOUNT", "!OPTION"]
            .iter()
            .any(|d| debut.trim_start_matches('\u{feff}').starts_with(d))
    {
        Some(Format::Qif)
    } else if nom.ends_with(".xlsx") {
        Some(Format::Xlsx)
    } else if nom.ends_with(".csv") || nom.ends_with(".txt") {
        Some(Format::Csv)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_du_format() {
        assert_eq!(detecter("releve.OFX", b""), Some(Format::Ofx));
        assert_eq!(
            detecter("export", b"OFXHEADER:100\nDATA:OFXSGML"),
            Some(Format::Ofx)
        );
        assert_eq!(
            detecter("money.dat", b"!Type:Bank\nD01/11/2026"),
            Some(Format::Qif)
        );
        assert_eq!(
            detecter("export.dat", "\u{feff}!Account\nNCourant".as_bytes()),
            Some(Format::Qif)
        );
        assert_eq!(
            detecter("cm.csv", b"Date;Libelle;Montant"),
            Some(Format::Csv)
        );
        assert_eq!(detecter("photo.jpg", b"\xFF\xD8"), None);
    }
}

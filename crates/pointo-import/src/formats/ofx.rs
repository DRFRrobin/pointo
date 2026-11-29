//! Lecture OFX / QFX (export « Money / Quicken » des banques, dont le Crédit Mutuel) — étape 1b.
//!
//! À implémenter : OFX 1.x (SGML, balises non fermées) et OFX 2.x (XML).
//! Champs utiles par `<STMTTRN>` : `DTPOSTED`, `TRNAMT`, `FITID`, `NAME`, `MEMO`, `CHECKNUM`.
//! Bibliothèque envisagée : `quick-xml` (après normalisation du SGML).

use super::Lecteur;
use crate::{ErreurImport, LigneImportee};

#[derive(Debug, Default)]
pub struct LecteurOfx;

impl Lecteur for LecteurOfx {
    fn lire(&self, _contenu: &[u8]) -> Result<Vec<LigneImportee>, ErreurImport> {
        Err(ErreurImport::NonImplemente("lecture OFX (étape 1b)"))
    }
}

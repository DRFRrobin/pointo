//! Lecture QIF (export depuis Microsoft Money, compte par compte) — étape 1b (F-31).
//!
//! Format ligne à ligne : `D` date, `T` montant, `P` tiers, `M` mémo, `L` catégorie,
//! `S`/`$` lignes de ventilation, `N` numéro, `C` état (`*` pointé, `X` rapproché), `^` fin.
//! Attention : le format de date dépend des réglages régionaux de Money (JJ/MM/AA en France).

use super::Lecteur;
use crate::{ErreurImport, LigneImportee};

#[derive(Debug, Default)]
pub struct LecteurQif;

impl Lecteur for LecteurQif {
    fn lire(&self, _contenu: &[u8]) -> Result<Vec<LigneImportee>, ErreurImport> {
        Err(ErreurImport::NonImplemente("lecture QIF (étape 1b)"))
    }
}

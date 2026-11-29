//! # pointo-import
//!
//! Lecture des relevés bancaires (§ 4.1) et moteur de détection des doublons (§ 4.2).
//! Le flux complet d'un import :
//!
//! 1. un [`formats::Lecteur`] transforme le fichier en [`LigneImportee`] ;
//! 2. [`doublons::classer`] répartit les lignes en Nouvelles / Déjà saisies / Ignorées (F-33) ;
//! 3. l'utilisateur valide, puis `pointo-store` écrit le lot dans une transaction annulable (F-37).

pub mod doublons;
pub mod formats;

use pointo_core::date::Date;
use pointo_core::Montant;
use serde::{Deserialize, Serialize};

/// Une ligne lue dans un relevé, avant toute décision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneImportee {
    pub date: Date,
    pub date_valeur: Option<Date>,
    /// Négatif = débit.
    pub montant: Montant,
    /// Libellé brut de la banque (« CB CARREF MKT 2811 LYON »).
    pub libelle: String,
    /// Identifiant bancaire unique (FITID en OFX), absent en CSV et QIF.
    pub id_bancaire: Option<String>,
    pub numero_cheque: Option<String>,
}

/// Erreurs d'import.
#[derive(Debug, thiserror::Error)]
pub enum ErreurImport {
    #[error("format non reconnu")]
    FormatInconnu,
    #[error("ligne {ligne} : {message}")]
    LigneInvalide { ligne: usize, message: String },
    #[error("lecture CSV : {0}")]
    Csv(#[from] csv::Error),
    #[error("pas encore implémenté : {0}")]
    NonImplemente(&'static str),
}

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
    /// Tiers lu séparément du libellé (QIF : champ `P`).
    #[serde(default)]
    pub tiers: Option<String>,
    /// Catégorie lue dans le fichier (QIF : champ `L`, « Parent:Enfant »).
    #[serde(default)]
    pub categorie: Option<String>,
    /// Ligne déjà pointée dans la source (QIF : état `*` ou `X`).
    #[serde(default)]
    pub pointee: bool,
    /// Ventilation lue dans le fichier (QIF : `S`, `$`, `E`).
    #[serde(default)]
    pub ventilation: Vec<LigneVentilationImportee>,
}

/// Une part d'une ligne ventilée lue dans un fichier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneVentilationImportee {
    pub categorie: String,
    pub montant: Montant,
    pub memo: String,
}

impl LigneImportee {
    /// Ligne minimale : les champs facultatifs sont à renseigner ensuite.
    pub fn nouvelle(date: Date, montant: Montant, libelle: impl Into<String>) -> Self {
        LigneImportee {
            date,
            date_valeur: None,
            montant,
            libelle: libelle.into(),
            id_bancaire: None,
            numero_cheque: None,
            tiers: None,
            categorie: None,
            pointee: false,
            ventilation: Vec::new(),
        }
    }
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
    #[error(
        "ce fichier est un tableur ou un CSV : choisissez d'abord les colonnes (profil d'import)"
    )]
    ProfilRequis,
    #[error("tableur illisible : {0}")]
    Tableur(String),
    #[error("ce fichier contient {0} comptes : choisissez celui à importer")]
    PlusieursComptes(usize),
    #[error("le compte « {0} » n'est pas dans ce fichier")]
    CompteIntrouvable(String),
    #[error("pas encore implémenté : {0}")]
    NonImplemente(&'static str),
}

use formats::csv::{lignes_depuis_cellules, LecteurCsv, ProfilCsv};
use formats::ofx::LecteurOfx;
use formats::qif::LecteurQif;
use formats::{Format, Lecteur};

/// Réglages de lecture d'un relevé.
#[derive(Debug, Clone, Default)]
pub struct OptionsLecture {
    /// Profil de colonnes, obligatoire pour un CSV ou un tableur.
    pub profil: Option<ProfilCsv>,
    /// QIF américain (MM/JJ/AAAA).
    pub qif_mois_en_premier: bool,
    /// OFX à plusieurs comptes : `ACCTID` du compte à lire.
    pub compte_ofx: Option<String>,
}

/// Un relevé lu : son format et ses lignes.
#[derive(Debug, Clone)]
pub struct Releve {
    pub format: Format,
    pub lignes: Vec<LigneImportee>,
    /// Solde d'ouverture d'un export Money (QIF), retiré des lignes : ce n'est pas une
    /// opération mais le solde du compte à sa création.
    pub solde_initial: Option<SoldeInitial>,
}

/// Premier enregistrement « Solde initial » d'un export Money.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SoldeInitial {
    pub date: Date,
    pub montant: Montant,
}

/// Lit un relevé quel que soit son format (devine le format d'après le nom et le contenu).
pub fn lire_releve(
    nom_fichier: &str,
    contenu: &[u8],
    options: &OptionsLecture,
) -> Result<Releve, ErreurImport> {
    let format = formats::detecter(nom_fichier, contenu).ok_or(ErreurImport::FormatInconnu)?;
    let mut lignes = match format {
        Format::Ofx => LecteurOfx {
            compte: options.compte_ofx.clone(),
        }
        .lire(contenu)?,
        Format::Qif => LecteurQif {
            mois_en_premier: options.qif_mois_en_premier,
        }
        .lire(contenu)?,
        Format::Csv => {
            let profil = options.profil.clone().ok_or(ErreurImport::ProfilRequis)?;
            LecteurCsv { profil }.lire(contenu)?
        }
        Format::Xlsx => {
            let profil = options.profil.as_ref().ok_or(ErreurImport::ProfilRequis)?;
            lignes_depuis_cellules(&formats::xlsx::lire_cellules(contenu)?, profil)?
        }
    };
    let solde_initial = match format {
        Format::Qif => formats::qif::extraire_solde_initial(&mut lignes),
        _ => None,
    };
    Ok(Releve {
        format,
        lignes,
        solde_initial,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lecture_par_format() {
        let ofx = b"OFXHEADER:100\nDATA:OFXSGML\n\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><BANKTRANLIST>\n<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261127<TRNAMT>-19.99<FITID>A1<NAME>CARREF</STMTTRN>\n</BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";
        let r = lire_releve("x.ofx", ofx, &OptionsLecture::default()).unwrap();
        assert_eq!((r.format, r.lignes.len()), (Format::Ofx, 1));
        assert!(matches!(
            lire_releve("x.csv", b"a;b", &OptionsLecture::default()),
            Err(ErreurImport::ProfilRequis)
        ));
        assert!(matches!(
            lire_releve("x.jpg", b"\xFF\xD8", &OptionsLecture::default()),
            Err(ErreurImport::FormatInconnu)
        ));
    }
}

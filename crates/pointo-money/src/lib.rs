//! # pointo-money — lecture directe des fichiers Microsoft Money (étape 2.7)
//!
//! Un fichier Microsoft Money (`.mny`) est une base de données **Jet 4** au format **MSISAM**
//! (le moteur d'Access, en version allégée), dont les premières pages sont chiffrées.
//!
//! - [`diagnostiquer`] reconnaît un fichier Money (ou une autre base Jet) d'après son en-tête ;
//! - [`lire`] vérifie le mot de passe, déchiffre le fichier et en extrait les comptes,
//!   catégories, tiers, opérations (ventilations et virements compris) et échéances, dans
//!   une forme neutre ([`FichierMoney`]) que l'application range ensuite dans un fichier Pointo.
//!
//! Le fichier n'est lu qu'en mémoire, jamais modifié.

mod chiffrement;
pub mod jet;
mod money;

pub use money::{
    lire, CategorieMoney, CompteMoney, EcheanceMoney, EtatMoney, FichierMoney, FrequenceMoney,
    MouvementMoney, OperationMoney, PartMoney, TiersMoney, TitreMoney,
};

use std::fmt;

/// Signature commune aux bases Jet, au tout début du fichier.
const MAGIQUE: [u8; 4] = [0x00, 0x01, 0x00, 0x00];
/// Position de l'octet de version dans l'en-tête.
const POSITION_VERSION: usize = 0x14;

/// Moteur de la base, d'après le nom écrit dans l'en-tête.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moteur {
    /// « MSISAM Database » : le format des fichiers Money.
    MsIsam,
    /// « Standard Jet DB » : une base Access (.mdb).
    Jet,
    /// « Standard ACE DB » : une base Access 2007 ou plus récente (.accdb).
    Ace,
}

/// Structure d'un fichier, sans aucune donnée personnelle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub moteur: Moteur,
    /// Octet de version de l'en-tête (0 : Jet 3, 1 : Jet 4, 2 et plus : ACE).
    pub version: u8,
    pub taille_page: u32,
    pub nb_pages: u64,
    pub taille: u64,
}

impl Diagnostic {
    /// Vrai pour un fichier Money.
    pub fn est_money(&self) -> bool {
        self.moteur == Moteur::MsIsam
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let moteur = match self.moteur {
            Moteur::MsIsam => "base MSISAM (Microsoft Money)",
            Moteur::Jet => "base Access (Jet)",
            Moteur::Ace => "base Access (ACE)",
        };
        write!(
            f,
            "{moteur}, version {}, {} pages de {} Ko ({} Ko)",
            self.version,
            self.nb_pages,
            self.taille_page / 1024,
            self.taille.div_ceil(1024)
        )
    }
}

/// Le fichier n'est pas une base Jet reconnue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErreurMoney {
    /// Pas d'en-tête Jet : ce n'est ni un fichier Money ni une base Access.
    PasUneBase,
    /// En-tête trop court (fichier tronqué ou vide).
    Tronque,
    /// Le fichier est protégé par un mot de passe : il faut le saisir.
    MotDePasseRequis,
    /// Le mot de passe saisi n'est pas le bon.
    MotDePasseIncorrect,
    /// Ancien chiffrement (Money 2000 et antérieurs), pas encore pris en charge.
    AncienChiffrement,
    /// Structure inattendue : fichier abîmé ou variante inconnue.
    Corrompu(String),
    /// Table attendue absente : ce n'est pas un fichier Money complet.
    TableAbsente(&'static str),
}

impl fmt::Display for ErreurMoney {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErreurMoney::PasUneBase => f.write_str("ce n'est pas un fichier Money"),
            ErreurMoney::Tronque => f.write_str("le fichier est incomplet"),
            ErreurMoney::MotDePasseRequis => {
                f.write_str("ce fichier Money est protégé par un mot de passe")
            }
            ErreurMoney::MotDePasseIncorrect => f.write_str("mot de passe incorrect"),
            ErreurMoney::AncienChiffrement => f.write_str(
                "ce fichier Money est trop ancien pour être lu directement (Money 2000 ou \
                 antérieur) : ouvrez-le dans une version plus récente de Money ou exportez-le en QIF",
            ),
            ErreurMoney::Corrompu(m) => write!(f, "fichier Money illisible ({m})"),
            ErreurMoney::TableAbsente(t) => {
                write!(f, "fichier Money incomplet : la table {t} manque")
            }
        }
    }
}

impl std::error::Error for ErreurMoney {}

/// Reconnaît une base Jet ou MSISAM d'après les premiers octets du fichier et la taille
/// totale. Seul l'en-tête est lu.
pub fn diagnostiquer(entete: &[u8], taille: u64) -> Result<Diagnostic, ErreurMoney> {
    if entete.len() < 4 || entete[..4] != MAGIQUE {
        return Err(ErreurMoney::PasUneBase);
    }
    let nom = entete.get(4..20).ok_or(ErreurMoney::Tronque)?;
    let moteur = match nom {
        b"MSISAM Database\0" => Moteur::MsIsam,
        b"Standard Jet DB\0" => Moteur::Jet,
        b"Standard ACE DB\0" => Moteur::Ace,
        _ => return Err(ErreurMoney::PasUneBase),
    };
    let version = *entete.get(POSITION_VERSION).ok_or(ErreurMoney::Tronque)?;
    // Jet 3 : pages de 2 Ko ; Jet 4, MSISAM et ACE : 4 Ko.
    let taille_page: u32 = if moteur == Moteur::Jet && version == 0 {
        2048
    } else {
        4096
    };
    Ok(Diagnostic {
        moteur,
        version,
        taille_page,
        nb_pages: taille / u64::from(taille_page),
        taille,
    })
}

/// Vrai si ces premiers octets sont ceux d'un fichier Money.
pub fn est_fichier_money(entete: &[u8]) -> bool {
    diagnostiquer(entete, 0).is_ok_and(|d| d.est_money())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// En-tête fabriqué : signature, nom du moteur, octet de version, le reste à zéro.
    fn entete(nom: &[u8; 16], version: u8) -> Vec<u8> {
        let mut v = vec![0u8; 128];
        v[..4].copy_from_slice(&MAGIQUE);
        v[4..20].copy_from_slice(nom);
        v[POSITION_VERSION] = version;
        v
    }

    #[test]
    fn fichier_money_reconnu() {
        let d = diagnostiquer(&entete(b"MSISAM Database\0", 1), 4096 * 300).unwrap();
        assert!(d.est_money());
        assert_eq!((d.taille_page, d.nb_pages), (4096, 300));
        assert_eq!(
            d.to_string(),
            "base MSISAM (Microsoft Money), version 1, 300 pages de 4 Ko (1200 Ko)"
        );
        assert!(est_fichier_money(&entete(b"MSISAM Database\0", 1)));
    }

    #[test]
    fn bases_access_reconnues_mais_pas_money() {
        let jet3 = diagnostiquer(&entete(b"Standard Jet DB\0", 0), 2048 * 10).unwrap();
        assert_eq!((jet3.moteur, jet3.taille_page), (Moteur::Jet, 2048));
        assert!(!jet3.est_money());
        let ace = diagnostiquer(&entete(b"Standard ACE DB\0", 2), 0).unwrap();
        assert_eq!(ace.moteur, Moteur::Ace);
        assert!(!est_fichier_money(&entete(b"Standard Jet DB\0", 1)));
    }

    #[test]
    fn autres_fichiers_refuses() {
        assert_eq!(
            diagnostiquer(b"!Type:Bank\n", 11),
            Err(ErreurMoney::PasUneBase)
        );
        assert_eq!(diagnostiquer(&MAGIQUE, 4), Err(ErreurMoney::Tronque));
        let mut inconnu = entete(b"MSISAM Database\0", 1);
        inconnu[4] = b'X';
        assert_eq!(diagnostiquer(&inconnu, 0), Err(ErreurMoney::PasUneBase));
        assert!(!est_fichier_money(b""));
    }
}

//! Lecture OFX / QFX (export « Money / Quicken » des banques, dont le Crédit Mutuel).
//!
//! Gère OFX 1.x (SGML, balises non fermées) et 2.x (XML) avec le même balayage :
//! on repère chaque bloc `<STMTTRN>` et on lit ses balises `<NOM>valeur`.
//! Champs utilisés : `DTPOSTED`, `DTUSER`, `TRNAMT`, `FITID`, `NAME`, `MEMO`, `CHECKNUM`.
//! Plusieurs comptes dans un même fichier (`STMTRS` / `CCSTMTRS`) et solde final (`LEDGERBAL`) sont lus par [`lire_comptes`].

use pointo_core::date::{self, Date};
use pointo_core::{Devise, Montant};

use super::texte;
use super::Lecteur;
use crate::{ErreurImport, LigneImportee};

/// Un compte (`STMTRS` ou `CCSTMTRS`) d'un fichier OFX. Un fichier peut en contenir plusieurs
/// (export « tous les comptes » du Crédit Mutuel).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompteOfx {
    /// `ACCTID` (numéro de compte), vide si le fichier n'en donne pas.
    pub id: String,
    pub banque: Option<String>,
    pub guichet: Option<String>,
    /// `ACCTTYPE` (`CHECKING`, `SAVINGS`, `CREDITLINE`…), tel que la banque le donne : le Crédit
    /// Mutuel met `CHECKING` même pour un livret.
    pub type_compte: Option<String>,
    pub devise: Devise,
    pub debut: Option<Date>,
    pub fin: Option<Date>,
    /// Solde comptable final (`LEDGERBAL`). Le solde « disponible » (`AVAILBAL`) est ignoré : le
    /// Crédit Mutuel y met 0,00.
    pub solde: Option<Montant>,
    pub date_solde: Option<Date>,
    pub lignes: Vec<LigneImportee>,
}

/// Lit tous les comptes d'un fichier OFX. Sans bloc `STMTRS` (OFX minimal), le fichier entier
/// forme un seul compte.
pub fn lire_comptes(contenu: &[u8]) -> Result<Vec<CompteOfx>, ErreurImport> {
    let texte = texte::decoder(contenu);
    let majuscules = texte.to_ascii_uppercase();
    if !majuscules.contains("<OFX") && !majuscules.contains("<STMTTRN>") {
        return Err(ErreurImport::FormatInconnu);
    }
    let devise_defaut = balise(&texte, "CURDEF")
        .and_then(|c| Devise::nouvelle(&c).ok())
        .unwrap_or(Devise::EUR);
    // Début de chaque relevé : `<STMTRS>` (compte) ou `<CCSTMTRS>` (carte de crédit).
    let mut debuts: Vec<usize> = ["<STMTRS>", "<CCSTMTRS>"]
        .iter()
        .flat_map(|m| majuscules.match_indices(m).map(|(i, _)| i))
        .collect();
    debuts.sort_unstable();
    if debuts.is_empty() {
        debuts.push(0);
    }
    let mut comptes = Vec::new();
    for (k, &debut) in debuts.iter().enumerate() {
        let fin = debuts.get(k + 1).copied().unwrap_or(texte.len());
        comptes.push(lire_un_compte(
            &texte[debut..fin],
            &majuscules[debut..fin],
            devise_defaut,
        )?);
    }
    Ok(comptes)
}

fn lire_un_compte(
    texte: &str,
    majuscules: &str,
    devise_defaut: Devise,
) -> Result<CompteOfx, ErreurImport> {
    let devise = balise(texte, "CURDEF")
        .and_then(|c| Devise::nouvelle(&c).ok())
        .unwrap_or(devise_defaut);
    let mut lignes = Vec::new();
    let mut reste = majuscules;
    let mut decalage = 0;
    let mut numero = 0;
    while let Some(debut) = reste.find("<STMTTRN>") {
        numero += 1;
        let apres = debut + "<STMTTRN>".len();
        // Le bloc se termine à `</STMTTRN>` (XML) ou à la transaction suivante (SGML).
        let fin = ["</STMTTRN>", "<STMTTRN>", "</BANKTRANLIST>"]
            .iter()
            .filter_map(|m| reste[apres..].find(m))
            .min()
            .map_or(reste.len(), |f| apres + f);
        // `majuscules` et `texte` ont les mêmes positions (ASCII uniquement mis en majuscules).
        let bloc = &texte[decalage + apres..decalage + fin];
        lignes.push(lire_transaction(bloc, numero, devise)?);
        decalage += fin;
        reste = &reste[fin..];
    }
    // Solde comptable : on ne regarde que le bloc LEDGERBAL (pas AVAILBAL).
    let bloc_solde = majuscules.find("<LEDGERBAL>").map(|d| {
        let apres = d + "<LEDGERBAL>".len();
        let fin = ["</LEDGERBAL>", "<AVAILBAL>", "</STMTRS>", "</CCSTMTRS>"]
            .iter()
            .filter_map(|m| majuscules[apres..].find(m))
            .min()
            .map_or(texte.len(), |f| apres + f);
        &texte[apres..fin]
    });
    let solde = bloc_solde
        .and_then(|b| balise(b, "BALAMT"))
        .and_then(|b| texte::montant(&b, devise));
    let date_solde = bloc_solde
        .and_then(|b| balise(b, "DTASOF"))
        .and_then(|d| date_ofx(&d));
    Ok(CompteOfx {
        id: balise(texte, "ACCTID").unwrap_or_default(),
        banque: balise(texte, "BANKID"),
        guichet: balise(texte, "BRANCHID"),
        type_compte: balise(texte, "ACCTTYPE"),
        devise,
        debut: balise(texte, "DTSTART").and_then(|d| date_ofx(&d)),
        fin: balise(texte, "DTEND").and_then(|d| date_ofx(&d)),
        solde,
        date_solde,
        lignes,
    })
}

/// Lecteur OFX. Avec plusieurs comptes dans le fichier, `compte` (le `ACCTID`) dit lequel lire.
#[derive(Debug, Default)]
pub struct LecteurOfx {
    pub compte: Option<String>,
}

impl Lecteur for LecteurOfx {
    fn lire(&self, contenu: &[u8]) -> Result<Vec<LigneImportee>, ErreurImport> {
        let mut comptes = lire_comptes(contenu)?;
        let choisi = match &self.compte {
            Some(id) => comptes
                .iter()
                .position(|c| &c.id == id)
                .ok_or_else(|| ErreurImport::CompteIntrouvable(id.clone()))?,
            None if comptes.len() > 1 => return Err(ErreurImport::PlusieursComptes(comptes.len())),
            None => 0,
        };
        Ok(comptes.swap_remove(choisi).lignes)
    }
}

fn lire_transaction(
    bloc: &str,
    numero: usize,
    devise: Devise,
) -> Result<LigneImportee, ErreurImport> {
    let erreur = |message: String| ErreurImport::LigneInvalide {
        ligne: numero,
        message,
    };
    let date_posted = balise(bloc, "DTPOSTED")
        .or_else(|| balise(bloc, "DTUSER"))
        .ok_or_else(|| erreur("date (DTPOSTED) manquante".into()))?;
    let date = date_ofx(&date_posted).ok_or_else(|| erreur(format!("date « {date_posted} »")))?;
    let brut = balise(bloc, "TRNAMT").ok_or_else(|| erreur("montant (TRNAMT) manquant".into()))?;
    let montant =
        texte::montant(&brut, devise).ok_or_else(|| erreur(format!("montant « {brut} »")))?;

    let nom = balise(bloc, "NAME").unwrap_or_default();
    let memo = balise(bloc, "MEMO").unwrap_or_default();
    let libelle = match (nom.is_empty(), memo.is_empty() || memo == nom) {
        (true, _) => memo,
        (false, true) => nom,
        (false, false) => format!("{nom} {memo}"),
    };
    let mut ligne = LigneImportee::nouvelle(date, montant, libelle);
    ligne.date_valeur = balise(bloc, "DTUSER").and_then(|d| date_ofx(&d));
    ligne.id_bancaire = balise(bloc, "FITID");
    ligne.numero_cheque = balise(bloc, "CHECKNUM");
    Ok(ligne)
}

/// Valeur d'une balise `<NOM>valeur`, jusqu'à la balise ou la ligne suivante.
fn balise(texte: &str, nom: &str) -> Option<String> {
    let ouverture = format!("<{nom}>");
    let majuscules = texte.to_ascii_uppercase();
    let debut = majuscules.find(&ouverture)? + ouverture.len();
    let fin = texte[debut..]
        .find(['<', '\r', '\n'])
        .map_or(texte.len(), |f| debut + f);
    let valeur = texte[debut..fin].trim();
    (!valeur.is_empty()).then(|| decoder_entites(valeur))
}

/// `&amp;` en dernier : sinon « &amp;lt; » (le texte « &lt; » écrit en XML) deviendrait « < ».
fn decoder_entites(valeur: &str) -> String {
    valeur
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// `20261129`, `20261129120000`, `20261129120000.000[+1:CET]` → date.
fn date_ofx(texte: &str) -> Option<Date> {
    let chiffres: String = texte.chars().take(8).collect();
    if chiffres.len() != 8 || !chiffres.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    date::nouvelle(
        chiffres[0..4].parse().ok()?,
        chiffres[4..6].parse().ok()?,
        chiffres[6..8].parse().ok()?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::Montant;

    #[test]
    fn entites_decodees_une_seule_fois() {
        assert_eq!(decoder_entites("AT&amp;T"), "AT&T");
        assert_eq!(decoder_entites("&amp;lt;3 &lt;b&gt;"), "&lt;3 <b>");
    }

    /// Exemple fictif (aucune donnée réelle), à compléter par un export réel anonymisé (F-32).
    const SGML: &str = "OFXHEADER:100\r\nDATA:OFXSGML\r\nVERSION:102\r\nCHARSET:1252\r\n\r\n\
<OFX>\r\n<BANKMSGSRSV1><STMTTRNRS><STMTRS>\r\n<CURDEF>EUR\r\n<BANKTRANLIST>\r\n\
<STMTTRN>\r\n<TRNTYPE>DEBIT\r\n<DTPOSTED>20261127120000\r\n<TRNAMT>-19.99\r\n<FITID>2026112701\r\n<NAME>CB CARREF MKT 2711 LYON\r\n<MEMO>CARTE 4974\r\n\
<STMTTRN>\r\n<TRNTYPE>CREDIT\r\n<DTPOSTED>20261128\r\n<TRNAMT>2500,00\r\n<FITID>2026112802\r\n<NAME>VIR SALAIRE ACME\r\n<CHECKNUM>0042\r\n\
</BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";

    #[test]
    fn ofx_sgml_sans_balises_fermantes() {
        let lignes = LecteurOfx::default().lire(SGML.as_bytes()).unwrap();
        assert_eq!(lignes.len(), 2);
        assert_eq!(lignes[0].montant, Montant::centimes(-1_999));
        assert_eq!(lignes[0].date, date::nouvelle(2026, 11, 27).unwrap());
        assert_eq!(lignes[0].id_bancaire.as_deref(), Some("2026112701"));
        assert_eq!(lignes[0].libelle, "CB CARREF MKT 2711 LYON CARTE 4974");
        assert_eq!(lignes[1].montant, Montant::centimes(250_000));
        assert_eq!(lignes[1].numero_cheque.as_deref(), Some("0042"));
    }

    #[test]
    fn ofx_xml_avec_balises_fermantes() {
        let xml = "<?xml version=\"1.0\"?><OFX><BANKTRANLIST>\
<STMTTRN><DTPOSTED>20261130</DTPOSTED><TRNAMT>-4.50</TRNAMT><FITID>A1</FITID><NAME>Caf&amp;Co</NAME></STMTTRN>\
</BANKTRANLIST></OFX>";
        let lignes = LecteurOfx::default().lire(xml.as_bytes()).unwrap();
        assert_eq!(lignes.len(), 1);
        assert_eq!(lignes[0].libelle, "Caf&Co");
        assert_eq!(lignes[0].montant, Montant::centimes(-450));
    }

    #[test]
    fn ofx_windows_1252() {
        let mut octets = b"<OFX><STMTTRN><DTPOSTED>20261130<TRNAMT>-1.00<FITID>B<NAME>Caf".to_vec();
        octets.push(0xE9);
        let lignes = LecteurOfx::default().lire(&octets).unwrap();
        assert_eq!(lignes[0].libelle, "Café");
    }

    #[test]
    fn erreurs_signalees() {
        assert!(matches!(
            LecteurOfx::default().lire(b"ceci n'est pas de l'OFX"),
            Err(ErreurImport::FormatInconnu)
        ));
        let sans_montant = "<OFX><STMTTRN><DTPOSTED>20261130<FITID>C";
        assert!(matches!(
            LecteurOfx::default().lire(sans_montant.as_bytes()),
            Err(ErreurImport::LigneInvalide { ligne: 1, .. })
        ));
    }
}

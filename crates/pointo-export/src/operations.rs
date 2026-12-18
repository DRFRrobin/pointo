//! Exports partiels des opérations d'un compte (F-49) : CSV, XLSX, QIF, OFX.
//! Chaque format est relu par l'import de Pointo dans les tests (aller-retour).

use pointo_core::date::{self, Date};
use pointo_core::{Devise, EtatPointage, Montant};

use crate::zip::Zip;
use crate::{champ_csv, montant_csv, ReglagesCsv};

/// Une opération prête à exporter (noms résolus, ventilation résumée).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LigneExport {
    pub id: i64,
    pub date: Date,
    pub tiers: String,
    pub categorie: String,
    pub memo: String,
    pub montant: Montant,
    pub numero: String,
    pub etat: EtatPointage,
}

const ENTETES: [&str; 7] = [
    "Date",
    "Tiers",
    "Catégorie",
    "Mémo",
    "Montant",
    "N°",
    "État",
];

fn etat(e: EtatPointage) -> &'static str {
    match e {
        EtatPointage::NonPointe => "",
        EtatPointage::Pointe => "Pointé",
        EtatPointage::Rapproche => "Rapproché",
    }
}

fn jj_mm_aaaa(d: Date) -> String {
    format!(
        "{:02}/{:02}/{}",
        date::jour(d),
        date::mois(d),
        date::annee(d)
    )
}

/// CSV (Excel français par défaut : `;`, virgule décimale, BOM UTF-8).
pub fn csv(lignes: &[LigneExport], devise: Devise, r: &ReglagesCsv) -> Vec<u8> {
    let sep = r.separateur.to_string();
    let mut s = String::new();
    if r.bom_utf8 {
        s.push('\u{feff}');
    }
    s.push_str(&ENTETES.join(&sep));
    s.push_str("\r\n");
    for l in lignes {
        let champs = [
            jj_mm_aaaa(l.date),
            champ_csv(&l.tiers, r),
            champ_csv(&l.categorie, r),
            champ_csv(&l.memo, r),
            montant_csv(l.montant, devise, r),
            champ_csv(&l.numero, r),
            etat(l.etat).to_owned(),
        ];
        s.push_str(&champs.join(&sep));
        s.push_str("\r\n");
    }
    s.into_bytes()
}

fn point_decimal(m: Montant, devise: Devise) -> String {
    montant_csv(
        m,
        devise,
        &ReglagesCsv {
            virgule_decimale: false,
            ..ReglagesCsv::default()
        },
    )
}

fn une_ligne(texte: &str) -> String {
    texte.replace(['\r', '\n'], " ")
}

/// QIF (`!Type:Bank`, dates JJ/MM/AAAA comme Money en français).
pub fn qif(lignes: &[LigneExport], devise: Devise) -> Vec<u8> {
    let mut s = String::from("!Type:Bank\r\n");
    for l in lignes {
        s.push_str(&format!("D{}\r\n", jj_mm_aaaa(l.date)));
        s.push_str(&format!("T{}\r\n", point_decimal(l.montant, devise)));
        if !l.tiers.is_empty() {
            s.push_str(&format!("P{}\r\n", une_ligne(&l.tiers)));
        }
        if !l.memo.is_empty() {
            s.push_str(&format!("M{}\r\n", une_ligne(&l.memo)));
        }
        if !l.numero.is_empty() {
            s.push_str(&format!("N{}\r\n", une_ligne(&l.numero)));
        }
        if !l.categorie.is_empty() && l.categorie != "Ventilation" {
            s.push_str(&format!(
                "L{}\r\n",
                une_ligne(&l.categorie).replace(" : ", ":")
            ));
        }
        match l.etat {
            EtatPointage::Pointe => s.push_str("C*\r\n"),
            EtatPointage::Rapproche => s.push_str("CX\r\n"),
            EtatPointage::NonPointe => {}
        }
        s.push_str("^\r\n");
    }
    s.into_bytes()
}

/// Plus long texte qu'Excel accepte dans une cellule.
const CELLULE_MAX: usize = 32_767;

fn xml(texte: &str) -> String {
    // Les caractères interdits en XML 1.0 (contrôles venus d'une lecture OCR ou de l'IA)
    // rendaient le classeur « endommagé » pour Excel ; un texte trop long aussi.
    let propre: String = texte
        .chars()
        .filter(|&c| {
            matches!(c, '\t' | '\n' | '\r')
                || (c >= ' ' && !matches!(c, '\u{FFFE}' | '\u{FFFF}'))
        })
        .take(CELLULE_MAX)
        .collect();
    propre
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// OFX 1.0.2 (SGML), un relevé bancaire. `FITID` = `POINTO-<id>`.
pub fn ofx(lignes: &[LigneExport], devise: Devise, compte: &str, aujourd_hui: Date) -> Vec<u8> {
    let ymd = |d: Date| {
        format!(
            "{:04}{:02}{:02}",
            date::annee(d),
            date::mois(d),
            date::jour(d)
        )
    };
    let (debut, fin) = match (
        lignes.iter().map(|l| l.date).min(),
        lignes.iter().map(|l| l.date).max(),
    ) {
        (Some(a), Some(b)) => (a, b),
        _ => (aujourd_hui, aujourd_hui),
    };
    let mut s = String::from(
        "OFXHEADER:100\r\nDATA:OFXSGML\r\nVERSION:102\r\nSECURITY:NONE\r\nENCODING:UTF-8\r\nCHARSET:NONE\r\nCOMPRESSION:NONE\r\nOLDFILEUID:NONE\r\nNEWFILEUID:NONE\r\n\r\n",
    );
    s.push_str("<OFX>\r\n<BANKMSGSRSV1>\r\n<STMTTRNRS>\r\n<TRNUID>1\r\n<STMTRS>\r\n");
    s.push_str(&format!("<CURDEF>{}\r\n", devise.code()));
    s.push_str(&format!(
        "<BANKACCTFROM>\r\n<BANKID>POINTO\r\n<ACCTID>{}\r\n<ACCTTYPE>CHECKING\r\n</BANKACCTFROM>\r\n",
        xml(compte)
    ));
    s.push_str(&format!(
        "<BANKTRANLIST>\r\n<DTSTART>{}\r\n<DTEND>{}\r\n",
        ymd(debut),
        ymd(fin)
    ));
    for l in lignes {
        let type_op = if l.montant.en_centimes() < 0 {
            "DEBIT"
        } else {
            "CREDIT"
        };
        s.push_str("<STMTTRN>\r\n");
        s.push_str(&format!(
            "<TRNTYPE>{type_op}\r\n<DTPOSTED>{}\r\n",
            ymd(l.date)
        ));
        s.push_str(&format!(
            "<TRNAMT>{}\r\n<FITID>POINTO-{}\r\n",
            point_decimal(l.montant, devise),
            l.id
        ));
        if !l.numero.is_empty() {
            s.push_str(&format!("<CHECKNUM>{}\r\n", xml(&l.numero)));
        }
        let nom = if l.tiers.is_empty() {
            &l.memo
        } else {
            &l.tiers
        };
        s.push_str(&format!("<NAME>{}\r\n", xml(&une_ligne(nom))));
        if !l.memo.is_empty() && !l.tiers.is_empty() {
            s.push_str(&format!("<MEMO>{}\r\n", xml(&une_ligne(&l.memo))));
        }
        s.push_str("</STMTTRN>\r\n");
    }
    let solde: Montant = lignes.iter().map(|l| l.montant).sum();
    s.push_str("</BANKTRANLIST>\r\n");
    s.push_str(&format!(
        "<LEDGERBAL>\r\n<BALAMT>{}\r\n<DTASOF>{}\r\n</LEDGERBAL>\r\n",
        point_decimal(solde, devise),
        ymd(fin)
    ));
    s.push_str("</STMTRS>\r\n</STMTTRNRS>\r\n</BANKMSGSRSV1>\r\n</OFX>\r\n");
    s.into_bytes()
}

fn colonne(i: usize) -> char {
    char::from(b'A' + u8::try_from(i).unwrap_or(0))
}

/// XLSX : une feuille « Opérations », dates en texte JJ/MM/AAAA et montants en nombres.
pub fn xlsx(lignes: &[LigneExport], devise: Devise) -> Vec<u8> {
    let cellule_texte = |r: usize, c: usize, t: &str| {
        format!(
            "<c r=\"{}{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
            colonne(c),
            r,
            xml(t)
        )
    };
    let mut feuille = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>",
    );
    feuille.push_str("<row r=\"1\">");
    for (c, e) in ENTETES.iter().enumerate() {
        feuille.push_str(&cellule_texte(1, c, e));
    }
    feuille.push_str("</row>");
    for (i, l) in lignes.iter().enumerate() {
        let r = i + 2;
        feuille.push_str(&format!("<row r=\"{r}\">"));
        feuille.push_str(&cellule_texte(r, 0, &jj_mm_aaaa(l.date)));
        feuille.push_str(&cellule_texte(r, 1, &l.tiers));
        feuille.push_str(&cellule_texte(r, 2, &l.categorie));
        feuille.push_str(&cellule_texte(r, 3, &l.memo));
        feuille.push_str(&format!(
            "<c r=\"E{r}\"><v>{}</v></c>",
            point_decimal(l.montant, devise)
        ));
        feuille.push_str(&cellule_texte(r, 5, &l.numero));
        feuille.push_str(&cellule_texte(r, 6, etat(l.etat)));
        feuille.push_str("</row>");
    }
    feuille.push_str("</sheetData></worksheet>");

    let mut z = Zip::nouveau();
    z.ajouter(
        "[Content_Types].xml",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
<Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>\
</Types>",
    );
    z.ajouter(
        "_rels/.rels",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
</Relationships>",
    );
    z.ajouter(
        "xl/workbook.xml",
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
<sheets><sheet name=\"Opérations\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>"
            .as_bytes(),
    );
    z.ajouter(
        "xl/_rels/workbook.xml.rels",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/>\
</Relationships>",
    );
    z.ajouter("xl/worksheets/sheet1.xml", feuille.as_bytes());
    z.terminer()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_import::{lire_releve, OptionsLecture};

    #[test]
    fn xml_sans_caracteres_interdits() {
        assert_eq!(xml("a\u{1}b\u{B}c\td<"), "abc\td&lt;");
        assert_eq!(xml(&"x".repeat(40_000)).len(), CELLULE_MAX);
    }

    fn lignes() -> Vec<LigneExport> {
        let d = |j| date::nouvelle(2026, 11, j).unwrap();
        vec![
            LigneExport {
                id: 1,
                date: d(3),
                tiers: "Boulangerie \"Le Fournil\"".into(),
                categorie: "Alimentation : Courses".into(),
                memo: "pain; croissants".into(),
                montant: Montant::centimes(-1_250),
                numero: String::new(),
                etat: EtatPointage::Pointe,
            },
            LigneExport {
                id: 2,
                date: d(28),
                tiers: "Employeur & Cie".into(),
                categorie: "Salaire".into(),
                memo: String::new(),
                montant: Montant::centimes(250_000),
                numero: "1234567".into(),
                etat: EtatPointage::NonPointe,
            },
        ]
    }

    fn montants(r: &[pointo_import::LigneImportee]) -> Vec<i64> {
        r.iter().map(|l| l.montant.en_centimes()).collect()
    }

    #[test]
    fn qif_aller_retour() {
        let octets = qif(&lignes(), Devise::EUR);
        let r = lire_releve("export.qif", &octets, &OptionsLecture::default()).unwrap();
        assert_eq!(montants(&r.lignes), vec![-1_250, 250_000]);
        assert_eq!(r.lignes[0].date, date::nouvelle(2026, 11, 3).unwrap());
    }

    #[test]
    fn ofx_aller_retour_avec_identifiants() {
        let octets = ofx(
            &lignes(),
            Devise::EUR,
            "123",
            date::nouvelle(2026, 11, 30).unwrap(),
        );
        let r = lire_releve("export.ofx", &octets, &OptionsLecture::default()).unwrap();
        assert_eq!(montants(&r.lignes), vec![-1_250, 250_000]);
        assert_eq!(r.lignes[1].id_bancaire.as_deref(), Some("POINTO-2"));
        assert!(r.lignes[1].libelle.contains("Employeur & Cie"));
    }

    #[test]
    fn xlsx_relu_par_calamine() {
        let octets = xlsx(&lignes(), Devise::EUR);
        let cellules = pointo_import::formats::xlsx::lire_cellules(&octets).unwrap();
        assert_eq!(cellules.len(), 3);
        assert_eq!(cellules[0][2], "Catégorie");
        assert_eq!(cellules[1][1], "Boulangerie \"Le Fournil\"");
        assert!(cellules[2][4].starts_with("2500"));
    }

    #[test]
    fn csv_echappe_et_se_relit() {
        let octets = csv(&lignes(), Devise::EUR, &ReglagesCsv::default());
        assert!(octets.starts_with("\u{feff}Date;Tiers".as_bytes()));
        let texte = String::from_utf8(octets).unwrap();
        assert!(texte.contains("\"pain; croissants\""));
        assert!(texte.contains("-12,50"));
    }
}

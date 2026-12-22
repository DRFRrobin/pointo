//! Lecture de tableurs Excel (.xlsx) : la première feuille est convertie en cellules de texte,
//! puis lue avec un [`super::csv::ProfilCsv`] comme un CSV (F-30).

use std::io::{Cursor, Read};

use calamine::{open_workbook_from_rs, Data, Reader, Xlsx};

use crate::ErreurImport;

/// Taille maximale du classeur une fois décompressé.
const DECOMPRESSE_MAX: u64 = 300 * 1024 * 1024;
/// Nombre maximal de fichiers dans le classeur.
const FICHIERS_MAX: usize = 10_000;
/// Étendue maximale de la feuille (lignes × colonnes), cases vides comprises.
const CASES_MAX: u64 = 5_000_000;
/// Texte total maximal : une même phrase peut être citée par des millions de cases.
const TEXTE_MAX: usize = 200 * 1024 * 1024;

fn trop_gros() -> ErreurImport {
    ErreurImport::Tableur("le classeur est trop grand pour un relevé".into())
}

/// Un .xlsx est une archive : quelques Ko peuvent s'étendre en plusieurs Gio (« bombe zip »).
/// Tout est décompressé une fois sans rien garder, en s'arrêtant à la limite : la taille
/// annoncée dans l'archive peut mentir.
fn verifier_taille(contenu: &[u8]) -> Result<(), ErreurImport> {
    let illisible = |e: zip::result::ZipError| ErreurImport::Tableur(e.to_string());
    let mut archive = zip::ZipArchive::new(Cursor::new(contenu)).map_err(illisible)?;
    if archive.len() > FICHIERS_MAX {
        return Err(trop_gros());
    }
    let mut reste = DECOMPRESSE_MAX;
    for i in 0..archive.len() {
        let fichier = archive.by_index(i).map_err(illisible)?;
        let lus = std::io::copy(&mut fichier.take(reste + 1), &mut std::io::sink())
            .map_err(|e| ErreurImport::Tableur(e.to_string()))?;
        reste = reste.checked_sub(lus).ok_or_else(trop_gros)?;
    }
    Ok(())
}

/// Lit la première feuille. Les dates deviennent `JJ/MM/AAAA`, les nombres gardent leur point
/// décimal : prévoir `format_date = "%d/%m/%Y"` dans le profil.
pub fn lire_cellules(contenu: &[u8]) -> Result<Vec<Vec<String>>, ErreurImport> {
    verifier_taille(contenu)?;
    let mut classeur: Xlsx<Cursor<&[u8]>> = open_workbook_from_rs(Cursor::new(contenu))
        .map_err(|e: calamine::XlsxError| ErreurImport::Tableur(e.to_string()))?;
    let illisible = |e: calamine::XlsxError| ErreurImport::Tableur(e.to_string());
    let nom = classeur
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| ErreurImport::Tableur("le classeur n'a aucune feuille".into()))?;
    // Case par case, et pas `worksheet_range` : il réserve d'avance le rectangle qui va de la
    // première à la dernière case, soit 17 milliards de cases pour une feuille qui n'en remplit
    // que deux, aux coins opposés.
    let mut lecteur = classeur.worksheet_cells_reader(&nom).map_err(illisible)?;
    let mut cases: Vec<((u32, u32), String)> = Vec::new();
    let mut octets = 0usize;
    while let Some(case) = lecteur.next_cell().map_err(illisible)? {
        let valeur = Data::from(case.get_value().clone());
        if valeur == Data::Empty {
            continue;
        }
        let texte = texte_de(&valeur);
        octets += texte.len();
        cases.push((case.get_position(), texte));
        if octets > TEXTE_MAX || cases.len() as u64 > CASES_MAX {
            return Err(trop_gros());
        }
    }
    en_tableau(cases)
}

/// Range les cases en lignes, depuis la première ligne et la première colonne utilisées.
fn en_tableau(cases: Vec<((u32, u32), String)>) -> Result<Vec<Vec<String>>, ErreurImport> {
    let lignes = || cases.iter().map(|((l, _), _)| *l);
    let colonnes = || cases.iter().map(|((_, c), _)| *c);
    let (Some(l0), Some(l1), Some(c0), Some(c1)) = (
        lignes().min(),
        lignes().max(),
        colonnes().min(),
        colonnes().max(),
    ) else {
        return Ok(Vec::new());
    };
    let (hauteur, largeur) = (u64::from(l1 - l0) + 1, u64::from(c1 - c0) + 1);
    if hauteur * largeur > CASES_MAX {
        return Err(trop_gros());
    }
    let mut tableau = vec![vec![String::new(); largeur as usize]; hauteur as usize];
    for ((l, c), texte) in cases {
        tableau[(l - l0) as usize][(c - c0) as usize] = texte;
    }
    Ok(tableau)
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
    fn deux_cases_aux_coins_opposes_ne_reservent_pas_des_gio() {
        let coins = vec![
            ((0, 0), "a".to_owned()),
            ((1_048_575, 16_383), "b".to_owned()),
        ];
        assert!(matches!(en_tableau(coins), Err(ErreurImport::Tableur(_))));
        let petit = vec![((2, 1), "a".to_owned()), ((3, 2), "b".to_owned())];
        assert_eq!(en_tableau(petit).unwrap(), [["a", ""], ["", "b"]]);
        assert!(en_tableau(Vec::new()).unwrap().is_empty());
    }

    #[test]
    fn bombe_zip_refusee_sans_tout_decompresser() {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        z.start_file(
            "xl/sharedStrings.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        let bloc = vec![b'A'; 1024 * 1024];
        for _ in 0..301 {
            z.write_all(&bloc).unwrap();
        }
        let bombe = z.finish().unwrap().into_inner();
        assert!(bombe.len() < 2 * 1024 * 1024);
        match lire_cellules(&bombe) {
            Err(ErreurImport::Tableur(m)) => assert!(m.contains("trop grand"), "{m}"),
            r => panic!("{r:?}"),
        }
    }

    #[test]
    fn fichier_invalide_refuse() {
        assert!(matches!(
            lire_cellules(b"pas un xlsx"),
            Err(ErreurImport::Tableur(_))
        ));
    }
}

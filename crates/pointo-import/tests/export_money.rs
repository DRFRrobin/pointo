//! Export QIF de Microsoft Money (1b.2). `tests/donnees/money_export_fictif.qif` est
//! **entièrement synthétique** : il reproduit la structure d'un export réel (CRLF, dates
//! `JJ/MM'AAAA`, séparateur de milliers, « Solde initial » en tête avec la catégorie
//! `[Nom du compte]`, libellés seuls dans `P`, achats identiques le même jour).

use pointo_core::date;
use pointo_core::Montant;
use pointo_import::{lire_releve, OptionsLecture, SoldeInitial};

const EXPORT: &[u8] = include_bytes!("donnees/money_export_fictif.qif");

#[test]
fn export_money_lu_entierement() {
    let r = lire_releve("Compte fictif.qif", EXPORT, &OptionsLecture::default()).unwrap();
    assert_eq!(
        r.solde_initial,
        Some(SoldeInitial {
            date: date::nouvelle(2024, 1, 4).unwrap(),
            montant: Montant::centimes(1_250),
        })
    );
    assert_eq!(
        r.lignes.len(),
        314,
        "le solde initial n'est pas une opération"
    );
    let total: i64 = r.lignes.iter().map(|l| l.montant.en_centimes()).sum();
    assert_eq!(total, 5_019_499);
    assert_eq!(r.lignes[0].date, date::nouvelle(2024, 1, 6).unwrap());
    assert_eq!(r.lignes[0].libelle, "VIR LIVRET IMAGINAIRE");
    assert!(r.lignes.iter().all(|l| l.categorie.is_none() && !l.pointee));
    // Séparateur de milliers.
    assert!(r
        .lignes
        .iter()
        .any(|l| l.montant == Montant::centimes(4_567_890)));
    assert!(r
        .lignes
        .iter()
        .any(|l| l.montant == Montant::centimes(-4_567_890)));
    // Trois achats identiques le même jour restent trois opérations.
    let jour = date::nouvelle(2025, 3, 14).unwrap();
    let identiques = r
        .lignes
        .iter()
        .filter(|l| l.date == jour && l.montant == Montant::centimes(-240))
        .count();
    assert_eq!(identiques, 3);
}

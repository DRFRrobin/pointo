//! Tests sur des relevés au format Crédit Mutuel (étape 1b, F-32, tâches 1b.1 et 1b.4).
//!
//! Les fichiers de `tests/donnees/` sont **entièrement synthétiques** : ils reproduisent la
//! structure des exports réels (en-tête OFX 1.02 SGML, plusieurs `STMTTRNRS`, `ACCTTYPE CHECKING`
//! même pour un livret, FITID de 9 à 10 caractères avec `@ $ % # _`, opérations à 0,00, solde
//! disponible à 0,00, CSV `;` en Windows-1252) mais aucun nom, numéro, libellé ni montant réel.

use pointo_core::date;
use pointo_core::Montant;
use pointo_import::formats::csv::{
    detecter_separateur, deviner_profil, lire_cellules, ColonnesMontant, ProfilCsv,
};
use pointo_import::formats::ofx::lire_comptes;
use pointo_import::formats::texte;
use pointo_import::{lire_releve, ErreurImport, OptionsLecture};

const OFX_COMPTES: &[u8] = include_bytes!("donnees/cm_comptes.ofx");
const OFX_COMPTE: &[u8] = include_bytes!("donnees/cm_compte.ofx");
const CSV_COMPTE: &[u8] = include_bytes!("donnees/cm_compte.csv");

#[test]
fn ofx_a_quatre_comptes() {
    let comptes = lire_comptes(OFX_COMPTES).unwrap();
    let ids: Vec<_> = comptes.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        ["00012345601", "00012345602", "00012345603", "00012345604"]
    );
    let nb: Vec<_> = comptes.iter().map(|c| c.lignes.len()).collect();
    assert_eq!(nb, [5, 4, 45, 3]);
    for c in &comptes {
        // Le Crédit Mutuel annonce CHECKING même pour un livret.
        assert_eq!(c.type_compte.as_deref(), Some("CHECKING"));
        assert_eq!(c.banque.as_deref(), Some("10278"));
        assert_eq!(c.devise.code(), "EUR");
        assert_eq!(c.fin, c.date_solde, "DTEND = date du solde");
        assert!(c.debut.unwrap() <= c.fin.unwrap());
    }
}

#[test]
fn ofx_solde_comptable_et_solde_disponible_ignore() {
    for c in lire_comptes(OFX_COMPTES).unwrap() {
        let solde = c.solde.expect("LEDGERBAL lu");
        // AVAILBAL vaut 0,00 dans l'export : on ne doit jamais le prendre pour le solde.
        assert_ne!(solde, Montant::ZERO);
        // Solde d'ouverture déduit = solde final − somme des mouvements : positif et plausible.
        let somme: i64 = c.lignes.iter().map(|l| l.montant.en_centimes()).sum();
        let ouverture = solde.en_centimes() - somme;
        assert!(
            (10_000..90_000).contains(&ouverture),
            "ouverture {ouverture}"
        );
    }
}

#[test]
fn ofx_fitid_avec_caracteres_speciaux_et_longueurs_variables() {
    let comptes = lire_comptes(OFX_COMPTES).unwrap();
    let ids: Vec<String> = comptes
        .iter()
        .flat_map(|c| c.lignes.iter().map(|l| l.id_bancaire.clone().unwrap()))
        .collect();
    for special in ['@', '$', '%', '#', '_'] {
        assert!(
            ids.iter().any(|i| i.contains(special)),
            "FITID avec {special}"
        );
    }
    assert!(ids.iter().any(|i| i.len() == 9) && ids.iter().any(|i| i.len() == 10));
    let uniques: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(uniques.len(), ids.len(), "FITID uniques dans le fichier");
}

#[test]
fn ofx_operations_a_zero_euro_lues() {
    let comptes = lire_comptes(OFX_COMPTES).unwrap();
    let zeros: Vec<_> = comptes[1]
        .lignes
        .iter()
        .filter(|l| l.montant == Montant::ZERO)
        .collect();
    assert_eq!(zeros.len(), 2);
    assert!(zeros.iter().all(|l| l.id_bancaire.is_some()));
}

#[test]
fn ofx_plusieurs_comptes_demande_un_choix() {
    let sans_choix = lire_releve("comptes.ofx", OFX_COMPTES, &OptionsLecture::default());
    assert!(matches!(sans_choix, Err(ErreurImport::PlusieursComptes(4))));

    let options = OptionsLecture {
        compte_ofx: Some("00012345603".into()),
        ..Default::default()
    };
    let r = lire_releve("comptes.ofx", OFX_COMPTES, &options).unwrap();
    assert_eq!(r.lignes.len(), 45, "seul le compte choisi est lu");

    let inconnu = OptionsLecture {
        compte_ofx: Some("99999".into()),
        ..Default::default()
    };
    assert!(matches!(
        lire_releve("comptes.ofx", OFX_COMPTES, &inconnu),
        Err(ErreurImport::CompteIntrouvable(_))
    ));
}

#[test]
fn ofx_un_seul_compte_se_lit_sans_choix() {
    let r = lire_releve("compte.ofx", OFX_COMPTE, &OptionsLecture::default()).unwrap();
    assert_eq!(r.lignes.len(), 5);
    assert_eq!(r.lignes[0].libelle, "INTERETS 2024 LIVRET BLEU");
}

#[test]
fn ofx_libelles_tronques_a_32_caracteres_conserves() {
    let comptes = lire_comptes(OFX_COMPTES).unwrap();
    let max = comptes[2]
        .lignes
        .iter()
        .map(|l| l.libelle.len())
        .max()
        .unwrap();
    assert_eq!(max, 32);
}

#[test]
fn csv_credit_mutuel_entete_en_windows_1252() {
    assert!(
        CSV_COMPTE.contains(&0xE9),
        "fixture bien en Windows-1252 (é = 0xE9)"
    );
    let texte = texte::decoder(CSV_COMPTE);
    assert!(texte.starts_with("Date;Date de valeur;Débit;Crédit;Libellé;Solde"));
    assert_eq!(detecter_separateur(&texte), b';');
}

#[test]
fn csv_profil_credit_mutuel_lit_le_releve() {
    let options = OptionsLecture {
        profil: Some(ProfilCsv::credit_mutuel()),
        ..Default::default()
    };
    let r = lire_releve("releve.csv", CSV_COMPTE, &options).unwrap();
    assert_eq!(r.lignes.len(), 5);
    let l = &r.lignes[0];
    assert_eq!(l.date, date::nouvelle(2025, 1, 8).unwrap());
    assert_eq!(l.montant, Montant::centimes(1_234));
    assert_eq!(l.libelle, "INTERETS 2024 LIVRET BLEU");
    assert!(l.date_valeur.is_some());
    // Une date de valeur différente de la date d'opération est conservée.
    assert!(r.lignes.iter().any(|l| l.date_valeur != Some(l.date)));
}

#[test]
fn csv_la_devinette_retrouve_le_profil_credit_mutuel() {
    let cellules = lire_cellules(CSV_COMPTE, b';').unwrap();
    let devine = deviner_profil(&cellules, b';').unwrap();
    let cm = ProfilCsv::credit_mutuel();
    assert_eq!(devine.separateur, cm.separateur);
    assert_eq!(devine.lignes_entete, cm.lignes_entete);
    assert_eq!(devine.format_date, cm.format_date);
    assert_eq!(devine.colonne_date, cm.colonne_date);
    assert_eq!(devine.colonne_date_valeur, cm.colonne_date_valeur);
    assert_eq!(devine.colonne_libelle, cm.colonne_libelle);
    assert_eq!(devine.montant, cm.montant);
    assert_eq!(
        cm.montant,
        ColonnesMontant::DebitCredit {
            debit: 2,
            credit: 3
        }
    );
}

#[test]
fn csv_et_ofx_du_meme_compte_donnent_les_memes_operations() {
    let ofx = lire_releve("compte.ofx", OFX_COMPTE, &OptionsLecture::default()).unwrap();
    let options = OptionsLecture {
        profil: Some(ProfilCsv::credit_mutuel()),
        ..Default::default()
    };
    let csv = lire_releve("releve.csv", CSV_COMPTE, &options).unwrap();
    assert_eq!(ofx.lignes.len(), csv.lignes.len());
    for (a, b) in ofx.lignes.iter().zip(&csv.lignes) {
        assert_eq!(
            (a.date, a.montant, &a.libelle),
            (b.date, b.montant, &b.libelle)
        );
    }
}

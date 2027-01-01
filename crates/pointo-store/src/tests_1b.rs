//! Tests de l'étape 1b : import, doublons, fusion, lot annulable.

use pointo_core::date::{nouvelle, Date};
use pointo_core::regle::{ChampRegle, OperateurRegle, Regle};
use pointo_core::{
    Compte, CompteId, Devise, EtatPointage, Montant, Operation, OperationId, RegleId, TypeCompte,
};
use pointo_import::formats::csv::ProfilCsv;
use pointo_import::{lire_releve, OptionsLecture};

use crate::importation::{DecisionFinale, Groupe, InfosFichier};
use crate::operations::{ColonneTri, Filtre};
use crate::Fichier;

fn d(a: i32, m: u32, j: u32) -> Date {
    nouvelle(a, m, j).unwrap()
}

fn compte(f: &mut Fichier) -> CompteId {
    f.creer_compte(&Compte::nouveau(
        CompteId(0),
        "Courant",
        TypeCompte::CompteCourant,
        Devise::EUR,
        Montant::ZERO,
        d(2026, 1, 1),
    ))
    .unwrap()
}

const OFX: &str = "OFXHEADER:100\nDATA:OFXSGML\n\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><BANKTRANLIST>\n\
<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261103<TRNAMT>-52.90<FITID>F1<NAME>CB CARREF MKT 0311 LYON</STMTTRN>\n\
<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261105<TRNAMT>-75.00<FITID>F2<NAME>PRLV EDF</STMTTRN>\n\
<STMTTRN><TRNTYPE>CREDIT<DTPOSTED>20261130<TRNAMT>2500.00<FITID>F3<NAME>VIR SALAIRE ACME</STMTTRN>\n\
</BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";

fn infos(nom: &str, octets: &[u8]) -> InfosFichier {
    InfosFichier {
        nom: nom.into(),
        empreinte: crate::pieces::empreinte(octets),
        format: "ofx".into(),
        profil: None,
    }
}

fn tout_creer(
    a: &crate::importation::AnalyseImport,
) -> Vec<(pointo_import::LigneImportee, DecisionFinale)> {
    a.lignes
        .iter()
        .map(|l| {
            let decision = match (l.groupe, l.operation_existante) {
                (Groupe::DejaSaisie, Some(operation)) => DecisionFinale::Fusionner { operation },
                (Groupe::Ignoree, _) => DecisionFinale::Ignorer,
                _ => DecisionFinale::Creer,
            };
            (l.ligne.clone(), decision)
        })
        .collect()
}

#[test]
fn reimporter_un_mois_deja_saisi_ne_cree_aucun_doublon() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    // Le mois a été saisi à la main, avec catégories et mémo.
    let carrefour = f.tiers_ou_creer("Carrefour").unwrap();
    let mut a = Operation::nouvelle(OperationId(0), c, d(2026, 11, 4), Montant::centimes(-5_290));
    a.tiers_id = Some(carrefour);
    a.categorie_id = f.categorie_par_nom("Supermarché").unwrap();
    a.memo = "courses de la semaine".into();
    let id_a = f.ajouter_operation(&a).unwrap();
    let mut b = Operation::nouvelle(OperationId(0), c, d(2026, 11, 5), Montant::centimes(-7_500));
    b.memo = "électricité".into();
    f.ajouter_operation(&b).unwrap();

    let lignes = lire_releve("releve.ofx", OFX.as_bytes(), &OptionsLecture::default())
        .unwrap()
        .lignes;
    let analyse = f
        .analyser_import(c, OFX.as_bytes(), lignes.clone())
        .unwrap();
    let groupes: Vec<_> = analyse.lignes.iter().map(|l| l.groupe).collect();
    assert_eq!(
        groupes,
        [Groupe::DejaSaisie, Groupe::DejaSaisie, Groupe::Nouvelle]
    );
    assert!(analyse.deja_importe.is_none());

    let resume = f
        .valider_import(
            c,
            &infos("releve.ofx", OFX.as_bytes()),
            tout_creer(&analyse),
            false,
            d(2026, 12, 1),
        )
        .unwrap();
    assert_eq!(
        (resume.creees, resume.fusionnees, resume.ignorees),
        (1, 2, 0)
    );
    assert_eq!(f.operations_du_compte(c).unwrap().len(), 3);

    // Fusion : l'opération manuelle garde catégorie et mémo, et reçoit libellé + FITID (F-34).
    let fusionnee = f.obtenir_operation(id_a).unwrap();
    assert_eq!(fusionnee.categorie_id, a.categorie_id);
    assert_eq!(fusionnee.memo, "courses de la semaine");
    assert_eq!(fusionnee.id_bancaire.as_deref(), Some("F1"));
    assert_eq!(
        fusionnee.libelle_bancaire.as_deref(),
        Some("CB CARREF MKT 0311 LYON")
    );
    assert_eq!(
        fusionnee.date,
        d(2026, 11, 4),
        "la date saisie est conservée"
    );

    // Réimport du même fichier : avertissement, et tout est ignoré.
    let seconde = f.analyser_import(c, OFX.as_bytes(), lignes).unwrap();
    assert!(seconde.deja_importe.is_some(), "avertissement de réimport");
    assert!(seconde.lignes.iter().all(|l| l.groupe == Groupe::Ignoree));
    let resume = f
        .valider_import(
            c,
            &infos("releve.ofx", OFX.as_bytes()),
            tout_creer(&seconde),
            false,
            d(2026, 12, 2),
        )
        .unwrap();
    assert_eq!(
        (resume.creees, resume.fusionnees, resume.ignorees),
        (0, 0, 3)
    );
    assert_eq!(f.operations_du_compte(c).unwrap().len(), 3, "aucun doublon");
}

#[test]
fn annuler_l_import_restaure_l_etat_d_avant() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    let mut a = Operation::nouvelle(OperationId(0), c, d(2026, 11, 4), Montant::centimes(-5_290));
    a.memo = "manuel".into();
    let id_a = f.ajouter_operation(&a).unwrap();
    let avant = f.obtenir_operation(id_a).unwrap();
    let lignes = lire_releve("r.ofx", OFX.as_bytes(), &OptionsLecture::default())
        .unwrap()
        .lignes;
    let analyse = f.analyser_import(c, OFX.as_bytes(), lignes).unwrap();
    f.valider_import(
        c,
        &infos("r.ofx", OFX.as_bytes()),
        tout_creer(&analyse),
        false,
        d(2026, 12, 1),
    )
    .unwrap();
    assert_eq!(f.operations_du_compte(c).unwrap().len(), 3);
    assert!(f.annuler().unwrap());
    let ops = f.operations_du_compte(c).unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(f.obtenir_operation(id_a).unwrap(), avant);
    assert!(f
        .import_precedent(&crate::pieces::empreinte(OFX.as_bytes()))
        .unwrap()
        .is_none());
    assert!(f.lister_tiers().unwrap().is_empty());
    // Et on peut le rétablir.
    assert!(f.refaire().unwrap());
    assert_eq!(f.operations_du_compte(c).unwrap().len(), 3);
}

#[test]
fn categorisation_par_regle_puis_par_historique() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    let edf = f.tiers_ou_creer("EDF").unwrap();
    let elec = f.categorie_par_nom("Électricité").unwrap().unwrap();
    f.creer_regle(&Regle {
        id: RegleId(0),
        champ: ChampRegle::Libelle,
        operateur: OperateurRegle::Contient,
        valeur: "prlv edf".into(),
        categorie: Some(elec),
        tiers: Some(edf),
        priorite: 10,
        montant_min: None,
        montant_max: None,
        compte: None,
    })
    .unwrap();
    // Historique : un ancien achat chez « Carrefour » rangé en Supermarché.
    let carrefour = f.tiers_ou_creer("Carrefour").unwrap();
    f.associer_libelle(carrefour, "CB CARREF MKT 0311 LYON")
        .unwrap();
    let super_id = f.categorie_par_nom("Supermarché").unwrap().unwrap();
    let mut ancien =
        Operation::nouvelle(OperationId(0), c, d(2026, 10, 3), Montant::centimes(-4_000));
    ancien.tiers_id = Some(carrefour);
    ancien.categorie_id = Some(super_id);
    f.ajouter_operation(&ancien).unwrap();

    let lignes = lire_releve("r.ofx", OFX.as_bytes(), &OptionsLecture::default())
        .unwrap()
        .lignes;
    let a = f.analyser_import(c, OFX.as_bytes(), lignes).unwrap();
    assert_eq!(a.lignes[0].categorie, Some(super_id));
    assert_eq!(a.lignes[0].origine_categorie, Some("historique"));
    assert_eq!(a.lignes[0].tiers.as_deref(), Some("Carrefour"));
    assert_eq!(a.lignes[1].categorie, Some(elec));
    assert_eq!(a.lignes[1].origine_categorie, Some("règle"));
    assert_eq!(a.lignes[2].categorie, None);

    f.valider_import(
        c,
        &infos("r.ofx", OFX.as_bytes()),
        tout_creer(&a),
        false,
        d(2026, 12, 1),
    )
    .unwrap();
    let reg = f
        .registre(c, &Filtre::default(), ColonneTri::Date, false)
        .unwrap();
    let edf_op = reg
        .iter()
        .find(|l| l.operation.date == d(2026, 11, 5))
        .unwrap();
    assert_eq!(edf_op.tiers.as_deref(), Some("EDF"));
    assert_eq!(edf_op.categorie.as_deref(), Some("Logement : Électricité"));
}

#[test]
fn option_pointer_les_operations_importees() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    let lignes = lire_releve("r.ofx", OFX.as_bytes(), &OptionsLecture::default())
        .unwrap()
        .lignes;
    let a = f.analyser_import(c, OFX.as_bytes(), lignes).unwrap();
    f.valider_import(
        c,
        &infos("r.ofx", OFX.as_bytes()),
        tout_creer(&a),
        true,
        d(2026, 12, 1),
    )
    .unwrap();
    assert!(f
        .operations_du_compte(c)
        .unwrap()
        .iter()
        .all(|o| o.etat == EtatPointage::Pointe));
}

#[test]
fn csv_sans_identifiant_reimporte_sans_doublon_meme_avec_lignes_identiques() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    let csv = "Date;Date de valeur;Débit;Crédit;Libellé;Solde\n\
               02/11/2026;02/11/2026;-1,50;;CAFE;0\n\
               02/11/2026;02/11/2026;-1,50;;CAFE;0\n\
               03/11/2026;03/11/2026;;10,00;REMBOURSEMENT;0\n";
    let options = OptionsLecture {
        profil: Some(ProfilCsv::credit_mutuel()),
        ..Default::default()
    };
    let lignes = lire_releve("cm.csv", csv.as_bytes(), &options)
        .unwrap()
        .lignes;
    let a = f
        .analyser_import(c, csv.as_bytes(), lignes.clone())
        .unwrap();
    f.valider_import(
        c,
        &infos("cm.csv", csv.as_bytes()),
        tout_creer(&a),
        false,
        d(2026, 12, 1),
    )
    .unwrap();
    assert_eq!(
        f.operations_du_compte(c).unwrap().len(),
        3,
        "deux cafés identiques restent deux opérations"
    );
    let b = f.analyser_import(c, csv.as_bytes(), lignes).unwrap();
    assert!(b.lignes.iter().all(|l| l.groupe == Groupe::Ignoree));
}

#[test]
fn qif_cree_categories_et_ventilation() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    let qif = "!Type:Bank\nD27/11/2026\nT-61,50\nPCarrefour\nSAlimentation:Supermarché\n$-42,10\nSMaison:Équipement\n$-12,90\nSNouvelle cat:Sous cat\n$-6,50\n^\n";
    let lignes = lire_releve("money.qif", qif.as_bytes(), &OptionsLecture::default())
        .unwrap()
        .lignes;
    let a = f.analyser_import(c, qif.as_bytes(), lignes).unwrap();
    f.valider_import(
        c,
        &infos("money.qif", qif.as_bytes()),
        tout_creer(&a),
        false,
        d(2026, 12, 1),
    )
    .unwrap();
    let op = &f.operations_du_compte(c).unwrap()[0];
    assert_eq!(op.ventilation.len(), 3);
    assert_eq!(
        op.ventilation
            .iter()
            .map(|l| l.montant.en_centimes())
            .sum::<i64>(),
        -6_150
    );
    assert!(f
        .categorie_par_chemin("Nouvelle cat:Sous cat")
        .unwrap()
        .is_some());
}

#[test]
fn profils_memorises_et_sauvegarde_avant_import() {
    let mut f = Fichier::en_memoire().unwrap();
    f.enregistrer_profil(&ProfilCsv::credit_mutuel()).unwrap();
    let mut p = ProfilCsv::credit_mutuel();
    p.separateur = b',';
    f.enregistrer_profil(&p).unwrap(); // même nom : remplacé
    let profils = f.lister_profils().unwrap();
    assert_eq!(profils.len(), 1);
    assert_eq!(profils[0].separateur, b',');
    f.supprimer_profil(&p.nom).unwrap();
    assert!(f.lister_profils().unwrap().is_empty());

    // Un import sur un vrai fichier écrit d'abord une sauvegarde à côté de lui.
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("Famille.pointo");
    let mut f = Fichier::creer(&chemin).unwrap();
    let c = compte(&mut f);
    let lignes = lire_releve("r.ofx", OFX.as_bytes(), &OptionsLecture::default())
        .unwrap()
        .lignes;
    let a = f.analyser_import(c, OFX.as_bytes(), lignes).unwrap();
    f.valider_import(
        c,
        &infos("r.ofx", OFX.as_bytes()),
        tout_creer(&a),
        false,
        d(2026, 12, 1),
    )
    .unwrap();
    let sauvegardes: Vec<_> = std::fs::read_dir(dossier.path().join("Sauvegardes"))
        .unwrap()
        .collect();
    assert_eq!(sauvegardes.len(), 1);
    // La sauvegarde est un fichier valide, sans les opérations importées.
    let copie = sauvegardes[0].as_ref().unwrap().path();
    let c2 = rusqlite::Connection::open(copie).unwrap();
    let n: i64 = c2
        .query_row("SELECT COUNT(*) FROM operation", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}

/// Relevés au format Crédit Mutuel (fixtures synthétiques) : le même compte importé en OFX puis en
/// CSV ne doit créer aucun doublon (condition de passage de l'étape 1b).
#[test]
fn ofx_puis_csv_du_meme_compte_ne_creent_aucun_doublon() {
    let ofx = include_bytes!("../../pointo-import/tests/donnees/cm_compte.ofx");
    let csv = include_bytes!("../../pointo-import/tests/donnees/cm_compte.csv");
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);

    let lignes = lire_releve("compte.ofx", ofx, &OptionsLecture::default())
        .unwrap()
        .lignes;
    let a = f.analyser_import(c, ofx, lignes).unwrap();
    assert!(a.lignes.iter().all(|l| l.groupe == Groupe::Nouvelle));
    f.valider_import(
        c,
        &infos("compte.ofx", ofx),
        tout_creer(&a),
        false,
        d(2026, 12, 1),
    )
    .unwrap();
    assert_eq!(f.operations_du_compte(c).unwrap().len(), 5);

    let options = OptionsLecture {
        profil: Some(ProfilCsv::credit_mutuel()),
        ..Default::default()
    };
    let lignes = lire_releve("releve.csv", csv, &options).unwrap().lignes;
    let b = f.analyser_import(c, csv, lignes).unwrap();
    assert!(
        b.lignes.iter().all(|l| l.groupe == Groupe::Ignoree),
        "{:?}",
        b.lignes.iter().map(|l| l.groupe).collect::<Vec<_>>()
    );
    f.valider_import(
        c,
        &infos("releve.csv", csv),
        tout_creer(&b),
        false,
        d(2026, 12, 2),
    )
    .unwrap();
    assert_eq!(
        f.operations_du_compte(c).unwrap().len(),
        5,
        "aucun doublon après les deux imports"
    );

    // Le même OFX réimporté : tout est ignoré (FITID connus).
    let lignes = lire_releve("compte.ofx", ofx, &OptionsLecture::default())
        .unwrap()
        .lignes;
    let r = f.analyser_import(c, ofx, lignes).unwrap();
    assert!(r.lignes.iter().all(|l| l.groupe == Groupe::Ignoree));
}

#[test]
fn csv_puis_ofx_du_meme_compte_ne_creent_aucun_doublon() {
    let ofx = include_bytes!("../../pointo-import/tests/donnees/cm_compte.ofx");
    let csv = include_bytes!("../../pointo-import/tests/donnees/cm_compte.csv");
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    let options = OptionsLecture {
        profil: Some(ProfilCsv::credit_mutuel()),
        ..Default::default()
    };
    let lignes = lire_releve("releve.csv", csv, &options).unwrap().lignes;
    let a = f.analyser_import(c, csv, lignes).unwrap();
    f.valider_import(
        c,
        &infos("releve.csv", csv),
        tout_creer(&a),
        false,
        d(2026, 12, 1),
    )
    .unwrap();

    let lignes = lire_releve("compte.ofx", ofx, &OptionsLecture::default())
        .unwrap()
        .lignes;
    let b = f.analyser_import(c, ofx, lignes).unwrap();
    assert!(b.lignes.iter().all(|l| l.groupe == Groupe::Ignoree));
}

fn echeance_rappel(f: &mut Fichier, c: CompteId, memo: &str, centimes: i64, jour: u32) {
    use pointo_core::{Duree, Echeance, EcheanceId, Frequence, JourEcheance, ModeEcheance};
    let tiers = f.tiers_ou_creer(memo).unwrap();
    f.creer_echeance(&Echeance {
        id: EcheanceId(0),
        compte_id: c,
        compte_destination: None,
        tiers_id: Some(tiers),
        categorie_id: f.categorie_par_nom("Loyer").unwrap(),
        ventilation: Vec::new(),
        montant: Montant::centimes(centimes),
        memo: memo.into(),
        frequence: Frequence::MENSUELLE,
        jour: JourEcheance::Fixe(jour as u8),
        date_debut: d(2026, 11, jour),
        duree: Duree::SansFin,
        mode: ModeEcheance::Rappel,
        report_jour_ouvre: false,
    })
    .unwrap();
}

const QIF_ECHEANCES: &str = "!Type:Bank\nD04/11/2026\nT-750.00\nPPRLV AGENCE DEMO\n^\n\
D06/11/2026\nT-71.30\nPPRLV ENERGIE\n^\nD20/11/2026\nT-75.00\nPCB RESTAURANT\n^\n";

#[test]
fn une_echeance_attendue_est_reconnue_rattachee_et_avancee() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    echeance_rappel(&mut f, c, "Loyer", -75_000, 5);
    echeance_rappel(&mut f, c, "Électricité", -6_800, 7);
    assert_eq!(f.echeances_dues(d(2026, 11, 30)).unwrap().len(), 2);

    let octets = QIF_ECHEANCES.as_bytes();
    let lignes = lire_releve("r.qif", octets, &OptionsLecture::default())
        .unwrap()
        .lignes;
    let analyse = f.analyser_import(c, octets, lignes).unwrap();
    // Loyer exact (1 jour d'écart), électricité à 5 % près, restaurant : rien.
    let loyer = analyse.lignes[0].echeance.as_ref().expect("loyer reconnu");
    assert_eq!(
        (loyer.date, loyer.libelle.as_str()),
        (d(2026, 11, 5), "Loyer")
    );
    assert_eq!(analyse.lignes[0].origine_categorie, Some("échéance"));
    assert_eq!(analyse.lignes[0].tiers.as_deref(), Some("Loyer"));
    assert!(analyse.lignes[1].echeance.is_some());
    assert!(analyse.lignes[2].echeance.is_none());

    f.valider_import(
        c,
        &infos("r.qif", octets),
        tout_creer(&analyse),
        false,
        d(2026, 11, 30),
    )
    .unwrap();
    let ops = f.operations_du_compte(c).unwrap();
    assert_eq!(ops.len(), 3, "pas d'opération en double pour l'échéance");
    let op_loyer = ops
        .iter()
        .find(|o| o.montant == Montant::centimes(-75_000))
        .unwrap();
    assert!(op_loyer.echeance_id.is_some());
    assert_eq!(op_loyer.categorie_id, f.categorie_par_nom("Loyer").unwrap());
    assert!(
        f.echeances_dues(d(2026, 11, 30)).unwrap().is_empty(),
        "les deux occurrences de novembre sont passées"
    );
    // L'import reste annulable d'un coup, échéances comprises.
    f.annuler().unwrap();
    assert!(f.operations_du_compte(c).unwrap().is_empty());
    assert_eq!(f.echeances_dues(d(2026, 11, 30)).unwrap().len(), 2);
}

#[test]
fn export_money_reimporte_sans_aucun_doublon() {
    const EXPORT: &[u8] =
        include_bytes!("../../pointo-import/tests/donnees/money_export_fictif.qif");
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    let releve = lire_releve("Compte fictif.qif", EXPORT, &OptionsLecture::default()).unwrap();
    assert!(releve.solde_initial.is_some());
    let analyse = f.analyser_import(c, EXPORT, releve.lignes.clone()).unwrap();
    assert!(analyse.lignes.iter().all(|l| l.groupe == Groupe::Nouvelle));
    let r = f
        .valider_import(
            c,
            &infos("Compte fictif.qif", EXPORT),
            tout_creer(&analyse),
            false,
            d(2026, 11, 30),
        )
        .unwrap();
    assert_eq!(r.creees, 314);

    // Deuxième import du même export : tout est reconnu, rien n'est créé.
    let analyse = f.analyser_import(c, EXPORT, releve.lignes).unwrap();
    assert!(analyse.deja_importe.is_some());
    assert!(analyse.lignes.iter().all(|l| l.groupe != Groupe::Nouvelle));
    let r = f
        .valider_import(
            c,
            &infos("Compte fictif.qif", EXPORT),
            tout_creer(&analyse),
            false,
            d(2026, 11, 30),
        )
        .unwrap();
    assert_eq!(r.creees, 0);
    assert_eq!(f.operations_du_compte(c).unwrap().len(), 314);
}

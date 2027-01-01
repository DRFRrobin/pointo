//! Tests de l'étape 1c (suite) : pointage, protection des opérations rapprochées, journal
//! d'audit, rapprochement (écart, ajustement, pause, historique, annulation).

use pointo_core::date::{nouvelle, Date};
use pointo_core::{
    Compte, CompteId, Devise, Erreur, EtatPointage, LigneVentilation, Montant, Operation,
    OperationId, TypeCompte,
};

use crate::{ErreurStockage, Fichier};

fn d(a: i32, m: u32, j: u32) -> Date {
    nouvelle(a, m, j).unwrap()
}

fn compte(f: &mut Fichier, type_compte: TypeCompte, ouverture: i64) -> CompteId {
    f.creer_compte(&Compte::nouveau(
        CompteId(0),
        "Test",
        type_compte,
        Devise::EUR,
        Montant::centimes(ouverture),
        d(2026, 1, 1),
    ))
    .unwrap()
}

fn op(f: &mut Fichier, c: CompteId, jour: u32, centimes: i64) -> OperationId {
    f.ajouter_operation(&Operation::nouvelle(
        OperationId(0),
        c,
        d(2026, 11, jour),
        Montant::centimes(centimes),
    ))
    .unwrap()
}

fn etat(f: &Fichier, id: OperationId) -> EtatPointage {
    f.obtenir_operation(id).unwrap().etat
}

#[test]
fn pointage_bascule_et_s_annule() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 100_000);
    let a = op(&mut f, c, 5, -2_500);
    assert_eq!(f.basculer_pointage(a).unwrap(), EtatPointage::Pointe);
    assert_eq!(etat(&f, a), EtatPointage::Pointe);
    assert_eq!(f.basculer_pointage(a).unwrap(), EtatPointage::NonPointe);
    f.basculer_pointage(a).unwrap();
    assert!(f.annuler().unwrap());
    assert_eq!(etat(&f, a), EtatPointage::NonPointe);
}

#[test]
fn pointage_en_lot_un_seul_annuler() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 100_000);
    let a = op(&mut f, c, 5, -2_500);
    let b = op(&mut f, c, 6, -1_000);
    let deja = op(&mut f, c, 7, -700);
    f.basculer_pointage(deja).unwrap();
    // Seules les opérations qui changent d'état sont comptées.
    assert_eq!(f.pointer_operations(&[a, b, deja], true).unwrap(), 2);
    assert_eq!(etat(&f, a), EtatPointage::Pointe);
    assert_eq!(etat(&f, b), EtatPointage::Pointe);
    // Un seul Ctrl+Z défait tout le lot, pas l'opération pointée avant.
    assert!(f.annuler().unwrap());
    assert_eq!(etat(&f, a), EtatPointage::NonPointe);
    assert_eq!(etat(&f, b), EtatPointage::NonPointe);
    assert_eq!(etat(&f, deja), EtatPointage::Pointe);
    assert_eq!(f.pointer_operations(&[deja, a], false).unwrap(), 1);
    assert_eq!(etat(&f, deja), EtatPointage::NonPointe);
    assert_eq!(f.pointer_operations(&[a], false).unwrap(), 0);
}

#[test]
fn pointage_en_lot_ignore_les_rapprochees() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 100_000);
    let a = op(&mut f, c, 5, -2_500);
    let b = op(&mut f, c, 6, -1_000);
    let r = rapprocher(&mut f, c, 97_500);
    f.basculer_pointage(a).unwrap();
    f.terminer_rapprochement(r, false, d(2026, 12, 1)).unwrap();
    assert_eq!(f.pointer_operations(&[a, b], false).unwrap(), 0);
    assert_eq!(f.pointer_operations(&[a, b], true).unwrap(), 1);
    assert_eq!(etat(&f, a), EtatPointage::Rapproche);
    assert_eq!(etat(&f, b), EtatPointage::Pointe);
}

fn rapprocher(f: &mut Fichier, c: CompteId, solde_fin: i64) -> pointo_core::RapprochementId {
    f.demarrer_rapprochement(c, d(2026, 11, 30), Montant::centimes(solde_fin))
        .unwrap()
}

#[test]
fn rapprochement_a_ecart_nul() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 100_000);
    let a = op(&mut f, c, 5, -2_500);
    let b = op(&mut f, c, 6, -1_000);
    let non_pointee = op(&mut f, c, 7, -700);
    let r = rapprocher(&mut f, c, 96_500);
    f.basculer_pointage(a).unwrap();
    f.basculer_pointage(b).unwrap();
    let e = f.etat_rapprochement(r).unwrap();
    assert_eq!(e.ecart, Montant::ZERO);
    assert_eq!(e.operations.len(), 3);
    assert_eq!(
        f.terminer_rapprochement(r, false, d(2026, 12, 1)).unwrap(),
        2
    );
    assert_eq!(etat(&f, a), EtatPointage::Rapproche);
    assert_eq!(etat(&f, non_pointee), EtatPointage::NonPointe);
    assert!(f.rapprochement_en_cours(c).unwrap().is_none());
    // Le rapprochement suivant repart du solde de fin du précédent.
    assert_eq!(
        f.solde_debut_rapprochement(c).unwrap(),
        Montant::centimes(96_500)
    );
    // Une opération rapprochée ne bascule plus.
    assert!(matches!(
        f.basculer_pointage(a),
        Err(ErreurStockage::Metier(Erreur::OperationRapprochee))
    ));
}

#[test]
fn ecart_refuse_puis_ajustement() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 100_000);
    let a = op(&mut f, c, 5, -2_500);
    f.basculer_pointage(a).unwrap();
    let r = rapprocher(&mut f, c, 97_000); // le relevé montre 5,00 € de moins
    assert!(matches!(
        f.terminer_rapprochement(r, false, d(2026, 12, 1)),
        Err(ErreurStockage::Metier(Erreur::EcartNonNul { .. }))
    ));
    // Rien n'a changé après le refus.
    assert_eq!(etat(&f, a), EtatPointage::Pointe);
    assert_eq!(
        f.terminer_rapprochement(r, true, d(2026, 12, 1)).unwrap(),
        2
    );
    let hist = f.historique_rapprochements(c).unwrap();
    assert_eq!(hist.len(), 1);
    let ajust = f.obtenir_operation(hist[0].ajustement_id.unwrap()).unwrap();
    assert_eq!(ajust.memo, "Écart de rapprochement");
    assert_eq!(ajust.montant, Montant::centimes(-500));
    assert_eq!(ajust.etat, EtatPointage::Rapproche);
}

#[test]
fn pause_et_reprise() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 0);
    let a = op(&mut f, c, 5, 1_000);
    let r = rapprocher(&mut f, c, 1_000);
    f.basculer_pointage(a).unwrap();
    // Un second rapprochement est refusé tant que le premier est en cours.
    assert!(f
        .demarrer_rapprochement(c, d(2026, 11, 30), Montant::ZERO)
        .is_err());
    assert_eq!(f.rapprochement_en_cours(c).unwrap().unwrap().id, r);
    f.modifier_rapprochement(r, d(2026, 11, 29), Montant::centimes(1_000))
        .unwrap();
    f.abandonner_rapprochement(r).unwrap();
    assert!(f.rapprochement_en_cours(c).unwrap().is_none());
    assert_eq!(etat(&f, a), EtatPointage::Pointe);
}

#[test]
fn annuler_le_dernier_rapprochement() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 0);
    let a = op(&mut f, c, 5, 1_000);
    f.basculer_pointage(a).unwrap();
    let r = rapprocher(&mut f, c, 1_200);
    f.terminer_rapprochement(r, true, d(2026, 12, 1)).unwrap();
    let nb = f.operations_du_compte(c).unwrap().len();
    assert_eq!(nb, 2);
    f.annuler_dernier_rapprochement(c).unwrap();
    assert_eq!(f.operations_du_compte(c).unwrap().len(), 1);
    assert_eq!(etat(&f, a), EtatPointage::Pointe);
    assert!(f.historique_rapprochements(c).unwrap().is_empty());
    assert!(f.annuler_dernier_rapprochement(c).is_err());
}

#[test]
fn operation_rapprochee_protegee_et_tracee() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 0);
    let a = op(&mut f, c, 5, 1_000);
    f.basculer_pointage(a).unwrap();
    let r = rapprocher(&mut f, c, 1_000);
    f.terminer_rapprochement(r, false, d(2026, 12, 1)).unwrap();

    let mut modif = f.obtenir_operation(a).unwrap();
    modif.memo = "corrigé".into();
    assert!(matches!(
        f.modifier_operation(&modif, false),
        Err(ErreurStockage::Metier(Erreur::OperationRapprochee))
    ));
    assert!(f.journal_audit(10).unwrap().is_empty());
    f.modifier_operation(&modif, true).unwrap();
    f.supprimer_operation(a, true).unwrap();
    let journal = f.journal_audit(10).unwrap();
    assert_eq!(journal.len(), 2);
    assert!(journal[1].action.contains("modification"));
    assert!(journal[1].apres.as_deref().unwrap().contains("corrigé"));
    assert!(journal[0].action.contains("suppression"));
    assert!(journal[0].apres.is_none());
}

#[test]
fn aide_a_l_ecart_suspects_et_doublons() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 0);
    let a = op(&mut f, c, 5, -700);
    let b = op(&mut f, c, 6, -700);
    let r = rapprocher(&mut f, c, -700);
    let e = f.etat_rapprochement(r).unwrap();
    assert_eq!(e.ecart, Montant::centimes(-700));
    assert!(e.suspects.contains(&a) && e.suspects.contains(&b));
    assert_eq!(e.doublons, vec![(a, b)]);
}

#[test]
fn rapprochement_d_une_caisse_et_d_une_carte_differee() {
    for type_compte in [TypeCompte::Especes, TypeCompte::CarteDebitDiffere] {
        let mut f = Fichier::en_memoire().unwrap();
        let c = compte(&mut f, type_compte, 5_000);
        let a = op(&mut f, c, 5, -1_250);
        f.basculer_pointage(a).unwrap();
        let r = rapprocher(&mut f, c, 3_750);
        assert_eq!(
            f.terminer_rapprochement(r, false, d(2026, 12, 1)).unwrap(),
            1
        );
        assert_eq!(etat(&f, a), EtatPointage::Rapproche);
    }
}

#[test]
fn suppression_en_lot_un_seul_annuler() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 100_000);
    let a = op(&mut f, c, 5, -2_500);
    let b = op(&mut f, c, 6, -1_000);
    let garde = op(&mut f, c, 7, -700);
    assert_eq!(f.supprimer_operations(&[a, b], false).unwrap(), 2);
    assert!(f.obtenir_operation(a).is_err() && f.obtenir_operation(b).is_err());
    assert!(f.obtenir_operation(garde).is_ok());
    // Un seul Ctrl+Z rétablit tout le lot, un seul Ctrl+Y le refait.
    assert!(f.annuler().unwrap());
    assert!(f.obtenir_operation(a).is_ok() && f.obtenir_operation(b).is_ok());
    assert!(f.refaire().unwrap());
    assert!(f.obtenir_operation(a).is_err() && f.obtenir_operation(b).is_err());
    assert!(f.annuler().unwrap());
    // L'opération saisie avant le lot n'a pas bougé.
    assert!(f.obtenir_operation(garde).is_ok());
}

#[test]
fn suppression_en_lot_des_rapprochees_demande_confirmation_et_trace() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 100_000);
    let a = op(&mut f, c, 5, -2_500);
    let b = op(&mut f, c, 6, -1_000);
    let r = rapprocher(&mut f, c, 97_500);
    f.basculer_pointage(a).unwrap();
    f.terminer_rapprochement(r, false, d(2026, 12, 1)).unwrap();
    // Sans confirmation : refusé, et rien n'est supprimé (pas même la non rapprochée).
    assert!(matches!(
        f.supprimer_operations(&[b, a], false),
        Err(ErreurStockage::Metier(Erreur::OperationRapprochee))
    ));
    assert!(f.obtenir_operation(a).is_ok() && f.obtenir_operation(b).is_ok());
    assert!(f.journal_audit(10).unwrap().is_empty());
    // Confirmé : supprimé, et la rapprochée entre au journal d'audit.
    assert_eq!(f.supprimer_operations(&[b, a], true).unwrap(), 2);
    let journal = f.journal_audit(10).unwrap();
    assert_eq!(journal.len(), 1);
    assert!(journal[0].action.contains("suppression"));
    assert!(f.annuler().unwrap());
    assert_eq!(etat(&f, a), EtatPointage::Rapproche);
}

#[test]
fn suppression_en_lot_ignore_les_ids_deja_disparus() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 100_000);
    let a = op(&mut f, c, 5, -2_500);
    assert_eq!(f.supprimer_operations(&[a, a], false).unwrap(), 1);
    assert!(f
        .supprimer_operations(&[OperationId(9_999)], false)
        .is_err());
}

#[test]
fn classement_en_lot_un_seul_annuler() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 100_000);
    let livret = compte(&mut f, TypeCompte::LivretA, 0);
    let a = op(&mut f, c, 5, -2_500);
    let b = op(&mut f, c, 6, -1_000);
    let cats = f.lister_categories().unwrap();
    let (cat, autre) = (cats[0].id, cats[1].id);
    // Ventilée : elle prend le tiers et garde ses catégories.
    let ventilee = op(&mut f, c, 7, -900);
    let mut o = f.obtenir_operation(ventilee).unwrap();
    o.ventilation = vec![
        LigneVentilation::categorie(autre, Montant::centimes(-400), ""),
        LigneVentilation::categorie(autre, Montant::centimes(-500), ""),
    ];
    f.modifier_operation(&o, false).unwrap();
    f.creer_virement(&crate::virements::DemandeVirement {
        compte_source: c,
        compte_destination: livret,
        date: d(2026, 11, 8),
        montant_debite: Montant::centimes(700),
        montant_credite: Montant::centimes(700),
        memo: String::new(),
    })
    .unwrap();
    let virement = f
        .operations_du_compte(c)
        .unwrap()
        .into_iter()
        .find(Operation::est_virement)
        .unwrap();

    let bilan = f
        .classer_operations(
            &[a, b, b, ventilee, virement.id],
            Some(cat),
            Some(" EDF "),
            false,
        )
        .unwrap();
    assert_eq!((bilan.modifiees, bilan.ignorees), (3, 1));
    let tiers = f.tiers_ou_creer("EDF").unwrap();
    for id in [a, b] {
        let o = f.obtenir_operation(id).unwrap();
        assert_eq!((o.categorie_id, o.tiers_id), (Some(cat), Some(tiers)));
    }
    let v = f.obtenir_operation(ventilee).unwrap();
    assert_eq!((v.categorie_id, v.tiers_id), (None, Some(tiers)));
    assert_eq!(v.ventilation, o.ventilation);
    assert_eq!(f.obtenir_operation(virement.id).unwrap(), virement);
    // Un champ non choisi reste tel quel.
    f.classer_operations(&[a], Some(autre), None, false)
        .unwrap();
    assert_eq!(f.obtenir_operation(a).unwrap().tiers_id, Some(tiers));
    assert!(f.annuler().unwrap());
    // Un seul Ctrl+Z défait tout le lot.
    assert!(f.annuler().unwrap());
    for id in [a, b, ventilee] {
        let o = f.obtenir_operation(id).unwrap();
        assert_eq!((o.categorie_id, o.tiers_id), (None, None));
    }
}

#[test]
fn classement_en_lot_des_rapprochees_demande_confirmation() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, TypeCompte::CompteCourant, 100_000);
    let a = op(&mut f, c, 5, -2_500);
    let b = op(&mut f, c, 6, -1_000);
    let r = rapprocher(&mut f, c, 97_500);
    f.basculer_pointage(a).unwrap();
    f.terminer_rapprochement(r, false, d(2026, 12, 1)).unwrap();
    // Refusé : rien ne change, pas même la non rapprochée, et le tiers n'est pas créé.
    assert!(matches!(
        f.classer_operations(&[b, a], None, Some("EDF"), false),
        Err(ErreurStockage::Metier(Erreur::OperationRapprochee))
    ));
    assert_eq!(f.obtenir_operation(b).unwrap().tiers_id, None);
    assert!(f.lister_tiers().unwrap().iter().all(|t| t.nom != "EDF"));
    let bilan = f
        .classer_operations(&[b, a], None, Some("EDF"), true)
        .unwrap();
    assert_eq!(bilan.modifiees, 2);
    assert_eq!(etat(&f, a), EtatPointage::Rapproche);
    assert_eq!(f.journal_audit(10).unwrap().len(), 1);
}

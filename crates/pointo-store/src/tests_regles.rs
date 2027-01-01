//! Règles sur le montant et le compte, et « Appliquer à l'historique » (F-20).

use pointo_core::date::nouvelle;
use pointo_core::regle::{ChampRegle, OperateurRegle, Regle};
use pointo_core::{
    CategorieId, Compte, CompteId, Devise, EtatPointage, LigneVentilation, Montant, Operation,
    OperationId, RegleId, TypeCompte,
};

use crate::Fichier;

fn compte(f: &mut Fichier, nom: &str) -> CompteId {
    f.creer_compte(&Compte::nouveau(
        CompteId(0),
        nom,
        TypeCompte::CompteCourant,
        Devise::EUR,
        Montant::ZERO,
        nouvelle(2026, 1, 1).unwrap(),
    ))
    .unwrap()
}

fn regle(valeur: &str, categorie: CategorieId, priorite: i32) -> Regle {
    Regle {
        id: RegleId(0),
        champ: ChampRegle::Libelle,
        operateur: OperateurRegle::Contient,
        valeur: valeur.into(),
        categorie: Some(categorie),
        tiers: None,
        priorite,
        montant_min: None,
        montant_max: None,
        compte: None,
    }
}

fn operation(
    f: &mut Fichier,
    c: CompteId,
    centimes: i64,
    modifier: impl FnOnce(&mut Operation),
) -> OperationId {
    let mut o = Operation::nouvelle(
        OperationId(0),
        c,
        nouvelle(2026, 3, 1).unwrap(),
        Montant::centimes(centimes),
    );
    o.libelle_bancaire = Some("CB TOTAL 1234".into());
    modifier(&mut o);
    f.ajouter_operation(&o).unwrap()
}

fn cat(f: &Fichier, nom: &str) -> CategorieId {
    f.categorie_par_nom(nom).unwrap().unwrap()
}

#[test]
fn historique_apercu_puis_un_seul_annuler() {
    let mut f = Fichier::en_memoire().unwrap();
    let (a, b) = (compte(&mut f, "A"), compte(&mut f, "B"));
    let (courses, loyer) = (cat(&f, "Supermarché"), cat(&f, "Loyer"));
    let total = f.tiers_ou_creer("Total").unwrap();
    let vide = operation(&mut f, a, -5_000, |_| {});
    let classee = operation(&mut f, a, -6_000, |o| o.categorie_id = Some(loyer));
    let rapprochee = operation(&mut f, a, -7_000, |o| o.etat = EtatPointage::Rapproche);
    let autre_compte = operation(&mut f, b, -5_000, |_| {});
    let trop_petite = operation(&mut f, a, -100, |_| {});
    let ventilee = operation(&mut f, a, -5_000, |o| {
        o.ventilation = vec![LigneVentilation::categorie(
            loyer,
            Montant::centimes(-5_000),
            "",
        )];
    });
    let id = f
        .creer_regle(&Regle {
            tiers: Some(total),
            montant_min: Some(Montant::centimes(2_000)),
            compte: Some(a),
            ..regle("total", courses, 10)
        })
        .unwrap();

    let apercu = f.apercu_regles_historique(None).unwrap();
    let mut ids: Vec<_> = apercu.iter().map(|c| c.operation.id).collect();
    ids.sort();
    assert_eq!(ids, [vide, classee, rapprochee]);
    assert_eq!(apercu.iter().filter(|c| c.remplace()).count(), 1);
    assert_eq!(apercu.iter().filter(|c| c.rapprochee()).count(), 1);
    // L'aperçu n'écrit rien.
    assert_eq!(f.obtenir_operation(vide).unwrap().categorie_id, None);

    // Seulement les opérations choisies ; les autres, même demandées, sont ignorées.
    let n = f
        .appliquer_regles_historique(
            Some(id),
            &[vide, rapprochee, autre_compte, trop_petite, ventilee],
        )
        .unwrap();
    assert_eq!(n, 2);
    for o in [vide, rapprochee] {
        let op = f.obtenir_operation(o).unwrap();
        assert_eq!((op.categorie_id, op.tiers_id), (Some(courses), Some(total)));
    }
    assert_eq!(
        f.obtenir_operation(rapprochee).unwrap().etat,
        EtatPointage::Rapproche
    );
    assert_eq!(
        f.obtenir_operation(classee).unwrap().categorie_id,
        Some(loyer)
    );
    assert_eq!(
        f.obtenir_operation(autre_compte).unwrap().categorie_id,
        None
    );

    // Un seul Ctrl+Z remet les deux, la règle reste ; puis rétablir.
    assert!(f.annuler().unwrap());
    for o in [vide, rapprochee] {
        let op = f.obtenir_operation(o).unwrap();
        assert_eq!((op.categorie_id, op.tiers_id), (None, None));
    }
    assert_eq!(f.lister_regles().unwrap().len(), 1);
    assert!(f.refaire().unwrap());
    assert_eq!(
        f.obtenir_operation(vide).unwrap().categorie_id,
        Some(courses)
    );
}

#[test]
fn historique_d_une_regle_respecte_la_priorite() {
    let mut f = Fichier::en_memoire().unwrap();
    let a = compte(&mut f, "A");
    let (courses, loyer) = (cat(&f, "Supermarché"), cat(&f, "Loyer"));
    operation(&mut f, a, -5_000, |_| {});
    let large = f.creer_regle(&regle("total", courses, 20)).unwrap();
    let forte = f.creer_regle(&regle("cb total", loyer, 10)).unwrap();
    assert!(f.apercu_regles_historique(Some(large)).unwrap().is_empty());
    let c = f.apercu_regles_historique(Some(forte)).unwrap();
    assert_eq!(c[0].categorie, Some(loyer));
}

#[test]
fn conditions_enregistrees_et_annulables() {
    let mut f = Fichier::en_memoire().unwrap();
    let a = compte(&mut f, "A");
    let courses = cat(&f, "Supermarché");
    let complete = Regle {
        montant_min: Some(Montant::centimes(100)),
        montant_max: Some(Montant::centimes(200)),
        compte: Some(a),
        ..regle("", courses, 10)
    };
    let id = f.creer_regle(&complete).unwrap();
    let enregistree = Regle { id, ..complete };
    assert_eq!(
        f.lister_regles().unwrap(),
        std::slice::from_ref(&enregistree)
    );

    f.modifier_regle(&Regle {
        id,
        ..regle("x", courses, 5)
    })
    .unwrap();
    f.annuler().unwrap();
    assert_eq!(
        f.lister_regles().unwrap(),
        std::slice::from_ref(&enregistree)
    );

    // Le compte supprimé emporte sa règle ; Ctrl+Z remet les deux.
    f.supprimer_compte(a).unwrap();
    assert!(f.lister_regles().unwrap().is_empty());
    f.annuler().unwrap();
    assert_eq!(
        f.lister_regles().unwrap(),
        std::slice::from_ref(&enregistree)
    );

    // Sans condition, ou bornes inversées : refusé.
    assert!(f.creer_regle(&regle(" ", courses, 1)).is_err());
    assert!(f
        .creer_regle(&Regle {
            montant_min: Some(Montant::centimes(300)),
            ..enregistree
        })
        .is_err());
}

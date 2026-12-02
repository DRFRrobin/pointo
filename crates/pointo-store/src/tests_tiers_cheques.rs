//! Tests de l'écran « Catégories et tiers » (fusion, renommage, suppression d'un tiers) et du
//! numéro de chèque suivant proposé par le formulaire de saisie.

use pointo_core::date::{nouvelle, Date};
use pointo_core::regle::{ChampRegle, OperateurRegle, Regle};
use pointo_core::{
    Compte, CompteId, Devise, Montant, MoyenPaiement, Operation, OperationId, RegleId, TypeCompte,
};

use crate::{ErreurStockage, Fichier};

fn d(m: u32, j: u32) -> Date {
    nouvelle(2026, m, j).unwrap()
}

fn compte(f: &mut Fichier) -> CompteId {
    f.creer_compte(&Compte::nouveau(
        CompteId(0),
        "Courant",
        TypeCompte::CompteCourant,
        Devise::EUR,
        Montant::ZERO,
        d(1, 1),
    ))
    .unwrap()
}

#[test]
fn fusion_de_deux_tiers_puis_annulation() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    let brut = f.tiers_ou_creer("CARREFOUR MKT 123").unwrap();
    let propre = f.tiers_ou_creer("Carrefour").unwrap();
    let courses = f.categorie_par_nom("Alimentation : Courses").unwrap();
    f.definir_categorie_du_tiers(brut, courses).unwrap();
    f.associer_libelle(brut, "CB CARREFOUR MKT 123").unwrap();
    let mut o = Operation::nouvelle(OperationId(0), c, d(11, 2), Montant::centimes(-4_210));
    o.tiers_id = Some(brut);
    let id = f.ajouter_operation(&o).unwrap();
    f.creer_regle(&Regle {
        id: RegleId(0),
        champ: ChampRegle::Libelle,
        operateur: OperateurRegle::Contient,
        valeur: "CARREFOUR".into(),
        categorie: None,
        tiers: Some(brut),
        priorite: 10,
    })
    .unwrap();

    f.fusionner_tiers(brut, propre).unwrap();

    assert_eq!(f.obtenir_operation(id).unwrap().tiers_id, Some(propre));
    let tous = f.lister_tiers().unwrap();
    assert_eq!(tous.len(), 1);
    assert_eq!(tous[0].categorie_par_defaut, courses);
    assert_eq!(tous[0].libelles_bancaires, ["CB CARREFOUR MKT 123"]);
    assert_eq!(f.lister_regles().unwrap()[0].tiers, Some(propre));
    assert_eq!(f.usages_tiers().unwrap()[&propre.0], 1);

    // Un seul Ctrl+Z rend les deux tiers.
    f.annuler().unwrap();
    assert_eq!(f.lister_tiers().unwrap().len(), 2);
    assert_eq!(f.obtenir_operation(id).unwrap().tiers_id, Some(brut));
}

#[test]
fn renommer_vers_un_nom_pris_est_refuse() {
    let mut f = Fichier::en_memoire().unwrap();
    let a = f.tiers_ou_creer("EDF").unwrap();
    f.tiers_ou_creer("Engie").unwrap();
    let e = f.renommer_tiers(a, "engie").unwrap_err();
    assert!(matches!(e, ErreurStockage::DonneeInvalide(_)), "{e}");
    f.renommer_tiers(a, "EDF Énergie").unwrap();
    assert_eq!(f.lister_tiers().unwrap()[0].nom, "EDF Énergie");
}

#[test]
fn supprimer_un_tiers_inutilise_seulement() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    let utilise = f.tiers_ou_creer("Boulangerie").unwrap();
    let libre = f.tiers_ou_creer("Ancien fournisseur").unwrap();
    let mut o = Operation::nouvelle(OperationId(0), c, d(11, 2), Montant::centimes(-120));
    o.tiers_id = Some(utilise);
    f.ajouter_operation(&o).unwrap();
    assert!(f.supprimer_tiers(utilise).is_err());
    f.supprimer_tiers(libre).unwrap();
    assert_eq!(f.lister_tiers().unwrap().len(), 1);
}

#[test]
fn numero_de_cheque_suivant() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    assert_eq!(f.prochain_numero_cheque(c).unwrap(), None);
    for (n, moyen) in [
        ("0041", MoyenPaiement::Cheque),
        ("0039", MoyenPaiement::Cheque),
        ("REF-9", MoyenPaiement::Cheque),
        ("9999", MoyenPaiement::Virement),
    ] {
        let mut o = Operation::nouvelle(OperationId(0), c, d(11, 2), Montant::centimes(-3_000));
        o.moyen_paiement = Some(moyen);
        o.numero = Some(n.into());
        f.ajouter_operation(&o).unwrap();
    }
    assert_eq!(
        f.prochain_numero_cheque(c).unwrap().as_deref(),
        Some("0042")
    );
}

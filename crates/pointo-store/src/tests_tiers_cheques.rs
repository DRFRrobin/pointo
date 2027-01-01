//! Tests de l'écran « Catégories et tiers » (fusion, renommage, suppression d'un tiers) et du
//! numéro de chèque suivant proposé par le formulaire de saisie.

use pointo_core::date::{nouvelle, Date};
use pointo_core::regle::{ChampRegle, OperateurRegle, Regle};
use pointo_core::{
    Compte, CompteId, Devise, Montant, MoyenPaiement, Operation, OperationId, RegleId, TiersId,
    TypeCompte,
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
        montant_min: None,
        montant_max: None,
        compte: None,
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

#[test]
fn tiers_du_compte_pointes_en_tete_et_variantes_regroupees() {
    use pointo_core::EtatPointage;
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f);
    let autre = compte(&mut f);
    let courses = f.categorie_par_nom("Alimentation : Courses").unwrap();
    let ajouter = |f: &mut Fichier, compte, nom: &str, jour, centimes, pointee: bool| {
        let t = f.tiers_ou_creer(nom).unwrap();
        let mut o = Operation::nouvelle(
            OperationId(0),
            compte,
            d(11, jour),
            Montant::centimes(centimes),
        );
        o.tiers_id = Some(t);
        o.categorie_id = courses;
        o.moyen_paiement = Some(MoyenPaiement::Carte);
        if pointee {
            o.etat = EtatPointage::Pointe;
        }
        f.ajouter_operation(&o).unwrap();
    };
    ajouter(&mut f, c, "Amazon", 1, -1_000, false);
    ajouter(&mut f, c, "Amazon", 2, -1_000, false);
    ajouter(&mut f, c, "Société Générale", 3, -500, true);
    ajouter(&mut f, c, "SOCIETE GENERALE", 4, -700, true);
    ajouter(&mut f, c, "Societe generale", 5, -900, false);
    ajouter(&mut f, autre, "Boulangerie", 6, -300, true);

    let t = f.tiers_du_compte(c).unwrap();
    let noms: Vec<_> = t.iter().map(|p| p.nom.as_str()).collect();
    assert_eq!(noms, ["Société Générale", "Amazon", "Boulangerie"]);
    assert_eq!((t[0].usages, t[0].pointees), (3, 2));
    assert_eq!(
        t[0].variantes,
        ["SOCIETE GENERALE"],
        "« Societe generale » est déjà ce tiers (casse)"
    );
    // Préremplissage : la plus récente des variantes sur ce compte.
    let derniere = t[0].derniere.as_ref().unwrap();
    assert_eq!(derniere.montant, Some(Montant::centimes(-900)));
    assert_eq!(derniere.categorie, courses);
    assert_eq!(derniere.moyen, Some(MoyenPaiement::Carte));
    // Tiers d'un autre compte : proposé après, sans usage ici.
    assert_eq!((t[2].usages, t[2].pointees), (0, 0));
}

#[test]
fn beneficiaire_cree_retire_fusionne_et_annule() {
    let mut f = Fichier::en_memoire().unwrap();
    let est = |f: &Fichier, id| f.beneficiaires().unwrap().contains(&id);

    // Création : le tiers et sa marque partent d'un seul Ctrl+Z.
    let elise = f.creer_beneficiaire(" Élise Exemple ").unwrap();
    assert!(est(&f, elise));
    assert!(f.lister_tiers().unwrap()[0].beneficiaire);
    assert!(f.annuler().unwrap());
    assert!(f.lister_tiers().unwrap().is_empty());
    assert!(f.refaire().unwrap());
    assert!(est(&f, elise));

    // Un tiers déjà connu devient bénéficiaire, sans doublon.
    let edf = f.tiers_ou_creer("EDF").unwrap();
    assert!(!est(&f, edf));
    assert_eq!(f.creer_beneficiaire("edf").unwrap(), edf);
    assert!(est(&f, edf));
    f.definir_beneficiaire(edf, false).unwrap();
    assert!(!est(&f, edf));
    f.annuler().unwrap();
    assert!(est(&f, edf));

    // Supprimé puis rétabli par Ctrl+Z : il reste bénéficiaire.
    f.supprimer_tiers(elise).unwrap();
    f.annuler().unwrap();
    assert!(est(&f, elise));

    // Fusionné dans un tiers ordinaire : la marque suit.
    let autre = f.tiers_ou_creer("Elise E.").unwrap();
    f.fusionner_tiers(elise, autre).unwrap();
    assert!(est(&f, autre));

    assert!(f.creer_beneficiaire("  ").is_err());
    assert!(f.definir_beneficiaire(TiersId(9999), true).is_err());
}

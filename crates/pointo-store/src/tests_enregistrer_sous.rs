//! « Enregistrer sous… » (menu Fichier) : une copie complète, avec la même protection, sans
//! toucher au fichier ouvert ni à un fichier de comptes en cours d'utilisation.

use pointo_core::{Compte, CompteId, Devise, Montant, TypeCompte};

use crate::verrou::chemin_verrou;
use crate::{fichier_chiffre, ErreurStockage, Fichier};

fn compte(nom: &str) -> Compte {
    Compte::nouveau(
        CompteId(0),
        nom,
        TypeCompte::CompteCourant,
        Devise::EUR,
        Montant::ZERO,
        pointo_core::date::nouvelle(2026, 1, 1).unwrap(),
    )
}

#[test]
fn copie_complete_et_fichier_ouvert_inchange() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("Comptes.pointo");
    let cible = d.path().join("Copie.pointo");
    let mut f = Fichier::creer(&p).unwrap();
    // Saisie encore dans le journal (-wal) : la copie la contient quand même.
    f.creer_compte(&compte("Courant")).unwrap();
    f.enregistrer_copie(&cible).unwrap();
    assert_eq!(f.chemin(), Some(p.as_path()));
    f.creer_compte(&compte("Après")).unwrap();
    assert!(!chemin_verrou(&cible).exists());
    assert!(!cible.with_extension("pointo-partiel").exists());
    f.fermer();
    let copie = Fichier::ouvrir(&cible).unwrap();
    assert!(!copie.lecture_seule());
    let noms: Vec<_> = copie
        .lister_comptes()
        .unwrap()
        .into_iter()
        .map(|c| c.nom)
        .collect();
    assert_eq!(noms, ["Courant"]);
}

#[test]
fn copie_d_un_fichier_protege_reste_protegee() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("Comptes.pointo");
    let cible = d.path().join("Clé USB.pointo");
    let mut f = Fichier::creer_avec_mot_de_passe(&p, Some("secret de test 42")).unwrap();
    f.creer_compte(&compte("Courant")).unwrap();
    f.enregistrer_copie(&cible).unwrap();
    f.fermer();
    assert!(fichier_chiffre(&cible));
    assert!(matches!(
        Fichier::ouvrir(&cible),
        Err(ErreurStockage::MotDePasseRequis)
    ));
    let copie = Fichier::ouvrir_avec_mot_de_passe(&cible, Some("secret de test 42")).unwrap();
    assert_eq!(copie.lister_comptes().unwrap().len(), 1);
}

#[test]
fn remplace_une_ancienne_copie_fermee() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("Comptes.pointo");
    let cible = d.path().join("Copie.pointo");
    Fichier::creer(&cible).unwrap().fermer();
    let mut f = Fichier::creer(&p).unwrap();
    f.creer_compte(&compte("Courant")).unwrap();
    f.enregistrer_copie(&cible).unwrap();
    f.fermer();
    assert_eq!(
        Fichier::ouvrir(&cible)
            .unwrap()
            .lister_comptes()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn refuse_le_fichier_ouvert_et_un_fichier_en_cours_d_utilisation() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("Comptes.pointo");
    let autre = d.path().join("Autre.pointo");
    let f = Fichier::creer(&p).unwrap();
    assert!(matches!(
        f.enregistrer_copie(&d.path().join(".").join("Comptes.pointo")),
        Err(ErreurStockage::CopieRefusee(_))
    ));
    let ouvert_ailleurs = Fichier::creer(&autre).unwrap();
    assert!(matches!(
        f.enregistrer_copie(&autre),
        Err(ErreurStockage::CopieRefusee(_))
    ));
    ouvert_ailleurs.fermer();
    // Fichier ouvert intact.
    assert!(p.exists());
    assert!(chemin_verrou(&p).exists());
}

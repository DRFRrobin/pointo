//! Tests de l'étape 1d (exports et sauvegardes).

use pointo_core::date::nouvelle;
use pointo_core::{Compte, CompteId, Devise, Montant, Operation, OperationId, TypeCompte};

use crate::sauvegarde::{dossier_sauvegardes, lister_sauvegardes, restaurer};
use crate::Fichier;

fn compte(f: &mut Fichier) -> CompteId {
    f.creer_compte(&Compte::nouveau(
        CompteId(0),
        "Courant",
        TypeCompte::CompteCourant,
        Devise::EUR,
        Montant::ZERO,
        nouvelle(2026, 1, 1).unwrap(),
    ))
    .unwrap()
}

#[test]
fn sauvegarde_a_la_fermeture_seulement_si_modifie() {
    let dir = tempfile::tempdir().unwrap();
    let chemin = dir.path().join("Famille.pointo");
    let f = Fichier::creer(&chemin).unwrap();
    f.fermer();
    assert!(
        lister_sauvegardes(&chemin).unwrap().is_empty(),
        "rien de modifié"
    );
    let mut f = Fichier::ouvrir(&chemin).unwrap();
    compte(&mut f);
    f.fermer();
    assert_eq!(lister_sauvegardes(&chemin).unwrap().len(), 1);
}

#[test]
fn restaurer_remet_l_etat_sauvegarde_et_garde_l_actuel() {
    let dir = tempfile::tempdir().unwrap();
    let chemin = dir.path().join("Comptes.pointo");
    let mut f = Fichier::creer(&chemin).unwrap();
    let c = compte(&mut f);
    f.fermer(); // sauvegarde n° 1 : un compte, aucune opération
    let sauvegarde = lister_sauvegardes(&chemin).unwrap()[0].chemin.clone();

    // Les noms de sauvegarde sont à la seconde : on attend pour ne pas écraser la première.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let mut f = Fichier::ouvrir(&chemin).unwrap();
    f.ajouter_operation(&Operation::nouvelle(
        OperationId(0),
        c,
        nouvelle(2026, 11, 5).unwrap(),
        Montant::centimes(-500),
    ))
    .unwrap();
    drop(f);
    std::thread::sleep(std::time::Duration::from_millis(1100));

    restaurer(&chemin, &sauvegarde).unwrap();
    let f = Fichier::ouvrir(&chemin).unwrap();
    assert!(f.operations_du_compte(c).unwrap().is_empty());
    // L'état d'avant la restauration a été gardé.
    assert!(lister_sauvegardes(&chemin).unwrap().len() >= 3);
    assert!(dossier_sauvegardes(&chemin).ends_with("Sauvegardes"));
}

#[test]
fn restaurer_refuse_une_sauvegarde_endommagee() {
    let dir = tempfile::tempdir().unwrap();
    let chemin = dir.path().join("Comptes.pointo");
    Fichier::creer(&chemin).unwrap().fermer();
    let abimee = dir.path().join("abimee.pointo");
    std::fs::write(
        &abimee,
        b"ceci n'est pas une base SQLite, ceci n'est pas une base",
    )
    .unwrap();
    assert!(restaurer(&chemin, &abimee).is_err());
    assert!(
        Fichier::ouvrir(&chemin).is_ok(),
        "le fichier d'origine est intact"
    );
}

#[test]
fn export_complet_sans_tables_internes() {
    let mut f = Fichier::en_memoire().unwrap();
    compte(&mut f);
    let tables = f.tables_pour_export().unwrap();
    let noms: Vec<&str> = tables.iter().map(|t| t.nom.as_str()).collect();
    assert!(noms.contains(&"compte") && noms.contains(&"operation"));
    assert!(!noms.contains(&"annuler_journal"));
    let parametres = tables.iter().find(|t| t.nom == "parametre").unwrap();
    assert!(parametres.lignes.iter().all(|l| match &l[0] {
        pointo_export::archive::Valeur::Texte(cle) => !cle.starts_with('_'),
        _ => true,
    }));
    let zip = f.exporter_archive().unwrap();
    assert!(zip.starts_with(&[0x50, 0x4b, 3, 4]));
}

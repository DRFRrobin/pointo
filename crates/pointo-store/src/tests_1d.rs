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

    restaurer(&chemin, &sauvegarde, None, None).unwrap();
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
    assert!(restaurer(&chemin, &abimee, None, None).is_err());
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

mod chiffrement {
    use crate::{fichier_chiffre, ErreurStockage, Fichier};

    fn dossier(nom: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pointo-chiffre-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn nb_categories(f: &Fichier) -> usize {
        f.lister_categories().unwrap().len()
    }

    #[test]
    fn creer_chiffre_rouvrir_et_mauvais_mot_de_passe() {
        let d = dossier("creer");
        let chemin = d.join("secret.pointo");
        let f = Fichier::creer_avec_mot_de_passe(&chemin, Some("cheval-batterie")).unwrap();
        assert!(f.est_chiffre());
        let n = nb_categories(&f);
        f.fermer();
        assert!(fichier_chiffre(&chemin));
        // Rien de lisible en clair dans le fichier.
        let octets = std::fs::read(&chemin).unwrap();
        assert!(!octets.windows(6).any(|w| w == b"SQLite"));
        assert!(matches!(
            Fichier::ouvrir(&chemin).err(),
            Some(ErreurStockage::MotDePasseRequis)
        ));
        assert!(matches!(
            Fichier::ouvrir_avec_mot_de_passe(&chemin, Some("autre-chose")).err(),
            Some(ErreurStockage::MotDePasseIncorrect)
        ));
        let f = Fichier::ouvrir_avec_mot_de_passe(&chemin, Some("cheval-batterie")).unwrap();
        assert_eq!(nb_categories(&f), n);
        assert!(f.verifier_mot_de_passe("cheval-batterie"));
        assert!(!f.verifier_mot_de_passe("x"));
        assert!(Fichier::creer_avec_mot_de_passe(&d.join("court.pointo"), Some("abc")).is_err());
    }

    #[test]
    fn proteger_changer_retirer_et_sauvegardes() {
        let d = dossier("changer");
        let chemin = d.join("comptes.pointo");
        let mut f = Fichier::creer(&chemin).unwrap();
        assert!(!f.est_chiffre());
        let n = nb_categories(&f);

        f.definir_mot_de_passe(Some("premier-mdp")).unwrap();
        assert!(f.est_chiffre());
        assert_eq!(nb_categories(&f), n);
        // Hors du dossier « Sauvegardes » (Windows ne distingue pas les majuscules) : cette
        // copie garde son mot de passe d'origine quand celui du fichier change.
        let copie = f.sauvegarder(&d.join("copies-a-part")).unwrap();
        // La sauvegarde est chiffrée elle aussi, avec le même mot de passe.
        assert!(fichier_chiffre(&copie));
        f.definir_mot_de_passe(Some("second-mdp")).unwrap();
        f.fermer();
        assert!(Fichier::ouvrir_avec_mot_de_passe(&chemin, Some("premier-mdp")).is_err());
        let mut f = Fichier::ouvrir_avec_mot_de_passe(&chemin, Some("second-mdp")).unwrap();
        assert_eq!(nb_categories(&f), n);

        f.definir_mot_de_passe(None).unwrap();
        assert!(!f.est_chiffre());
        f.fermer();
        assert!(!fichier_chiffre(&chemin));
        let f = Fichier::ouvrir(&chemin).unwrap();
        assert_eq!(nb_categories(&f), n);
        assert_eq!(
            f.version_format().unwrap(),
            crate::migrations::VERSION_COURANTE
        );
        f.fermer();

        // Restaurer la sauvegarde chiffrée demande son mot de passe.
        assert!(matches!(
            crate::sauvegarde::restaurer(&chemin, &copie, None, None).err(),
            Some(ErreurStockage::MotDePasseRequis)
        ));
        crate::sauvegarde::restaurer(&chemin, &copie, Some("premier-mdp"), None).unwrap();
        assert!(Fichier::ouvrir_avec_mot_de_passe(&chemin, Some("premier-mdp")).is_ok());
    }
}

//! Fichier d'un ancien format ouvert alors qu'un verrou est présent : il est mis à jour
//! automatiquement (sauvegarde avant), protégé ou non, au lieu de refuser de s'ouvrir.

use pointo_core::{Compte, CompteId, Devise, Montant, Operation, OperationId, TypeCompte};

use crate::verrou::{chemin_verrou, Occupant};
use crate::{migrations, sauvegarde, Fichier};

const MOT_DE_PASSE: &str = "phrase-de-test-longue";

/// Un fichier au format 12 (avant les discussions), avec une opération, fermé.
fn fichier_format_12(dossier: &std::path::Path, cle: Option<&str>) -> std::path::PathBuf {
    let chemin = dossier.join("Relevé.pointo");
    let mut f = Fichier::creer_avec_mot_de_passe(&chemin, cle).unwrap();
    let jour = pointo_core::date::nouvelle(2026, 11, 2).unwrap();
    let c = f
        .creer_compte(&Compte::nouveau(
            CompteId(0),
            "Courant",
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::ZERO,
            jour,
        ))
        .unwrap();
    f.ajouter_operation(&Operation::nouvelle(
        OperationId(0),
        c,
        jour,
        Montant::centimes(-1_250),
    ))
    .unwrap();
    f.fermer();
    let c = crate::connexion_sur(&chemin, None, cle).unwrap();
    c.execute_batch(crate::rangement::tests::DEFAIRE_MIGRATION_14)
        .unwrap();
    c.execute_batch("DROP TABLE discussion; PRAGMA user_version = 12;")
        .unwrap();
    drop(c);
    // Les sauvegardes de la fermeture sont écartées, pour reconnaître celle de la migration.
    let _ = std::fs::remove_dir_all(sauvegarde::dossier_sauvegardes(&chemin));
    chemin
}

fn poser_verrou(chemin: &std::path::Path, occupant: &Occupant) {
    std::fs::write(
        chemin_verrou(chemin),
        serde_json::to_string(occupant).unwrap(),
    )
    .unwrap();
}

fn verifier_migre(f: &Fichier, chemin: &std::path::Path) {
    assert_eq!(f.version_format().unwrap(), migrations::VERSION_COURANTE);
    assert!(f.verifier_integrite().unwrap());
    assert!(f.lister_discussions().unwrap().is_empty());
    let c = f.lister_comptes().unwrap()[0].id;
    assert_eq!(f.operations_du_compte(c).unwrap().len(), 1);
    assert_eq!(
        sauvegarde::lister_sauvegardes(chemin).unwrap().len(),
        1,
        "une sauvegarde avant la mise à jour"
    );
}

fn ouvert_ailleurs(cle: Option<&str>) {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = fichier_format_12(dossier.path(), cle);
    poser_verrou(
        &chemin,
        &Occupant {
            machine: "AUTRE-PC-DE-TEST".into(),
            processus: 4242,
            depuis: "2026-12-02T20:00:00Z".into(),
        },
    );
    // Avant : « le fichier est dans un ancien format (version 12) : ouvrez-le d'abord en
    // écriture ». Maintenant : mis à jour, puis ouvert en lecture seule (l'autre PC écrit).
    let f = Fichier::ouvrir_avec_mot_de_passe(&chemin, cle).unwrap();
    assert!(f.lecture_seule());
    assert_eq!(f.est_chiffre(), cle.is_some());
    verifier_migre(&f, &chemin);
    // Le verrou de l'autre PC est intact.
    assert!(chemin_verrou(&chemin).exists());
}

#[test]
fn ancien_format_chiffre_ouvert_ailleurs_mis_a_jour() {
    ouvert_ailleurs(Some(MOT_DE_PASSE));
}

#[test]
fn ancien_format_en_clair_ouvert_ailleurs_mis_a_jour() {
    ouvert_ailleurs(None);
}

#[test]
fn ancien_format_chiffre_mauvais_mot_de_passe_refuse() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = fichier_format_12(dossier.path(), Some(MOT_DE_PASSE));
    poser_verrou(
        &chemin,
        &Occupant {
            machine: "AUTRE-PC-DE-TEST".into(),
            processus: 4242,
            depuis: String::new(),
        },
    );
    assert!(Fichier::ouvrir_avec_mot_de_passe(&chemin, Some("mauvaise-phrase-longue")).is_err());
    let c = crate::connexion_sur(&chemin, None, Some(MOT_DE_PASSE)).unwrap();
    assert_eq!(migrations::version(&c).unwrap(), 12);
}

#[test]
fn ancien_format_chiffre_sans_verrou_mis_a_jour() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = fichier_format_12(dossier.path(), Some(MOT_DE_PASSE));
    let f = Fichier::ouvrir_avec_mot_de_passe(&chemin, Some(MOT_DE_PASSE)).unwrap();
    assert!(!f.lecture_seule());
    verifier_migre(&f, &chemin);
}

/// Verrou laissé sur ce PC par un Pointo qui ne tourne plus (mise à jour, plantage) : repris
/// sans rien demander, le fichier s'ouvre normalement en écriture et se met à jour.
#[cfg(target_os = "linux")]
#[test]
fn verrou_abandonne_sur_ce_pc_repris() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = fichier_format_12(dossier.path(), Some(MOT_DE_PASSE));
    poser_verrou(
        &chemin,
        &Occupant {
            processus: u32::MAX - 7,
            ..Occupant::actuel()
        },
    );
    let f = Fichier::ouvrir_avec_mot_de_passe(&chemin, Some(MOT_DE_PASSE)).unwrap();
    assert!(!f.lecture_seule());
    verifier_migre(&f, &chemin);
}

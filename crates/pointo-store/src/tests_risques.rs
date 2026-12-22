//! Risques de perte ou de corruption du fichier (rapport du 5 décembre 2026) : chaque test
//! rejoue un scénario du rapport et vérifie qu'il ne fait plus rien perdre.

use std::path::{Path, PathBuf};

use pointo_core::{Compte, CompteId, Devise, Montant, TypeCompte};

use crate::sauvegarde::{self, dossier_sauvegardes, lister_sauvegardes, lister_sauvegardes_dans};
use crate::verrou::{self, chemin_verrou};
use crate::{fichier_chiffre, Fichier};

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

fn nb_comptes(chemin: &Path, cle: Option<&str>) -> usize {
    let c = crate::connexion_sur(chemin, None, cle).unwrap();
    c.query_row("SELECT count(*) FROM compte", [], |r| r.get::<_, i64>(0))
        .unwrap() as usize
}

/// Sauvegardes posées à la main (horodatages distincts, sans attendre une seconde entre deux).
fn sauvegardes_factices(fichier: &Path, dossier: &Path, n: u32, jour: u32) -> Vec<PathBuf> {
    std::fs::create_dir_all(dossier).unwrap();
    let source = crate::connexion_sur(fichier, None, None).unwrap();
    (0..n)
        .map(|i| {
            let h = jiff::civil::date(2026, 11, jour as i8).at(8, i as i8, 0, 0);
            let p = dossier.join(sauvegarde::nom_sauvegarde(fichier, h));
            source
                .execute("VACUUM INTO ?1", [p.to_string_lossy().as_ref()])
                .unwrap();
            p
        })
        .collect()
}

/// Point 1 : « Comptes » et « Comptes_Pro » dans le même dossier. Avant, une sauvegarde de
/// « Comptes » supprimait ses propres sauvegardes à cause de celles de « Comptes_Pro ».
#[test]
fn sauvegardes_de_fichiers_aux_noms_proches_separees() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("Comptes.pointo");
    let b = d.path().join("Comptes_Pro.pointo");
    let dossier = dossier_sauvegardes(&a);
    Fichier::creer(&b).unwrap().fermer();
    sauvegardes_factices(&b, &dossier, 10, 20);
    let fa = Fichier::creer(&a).unwrap();
    fa.sauvegarder(&dossier).unwrap();
    assert_eq!(lister_sauvegardes(&a).unwrap().len(), 1);
    assert_eq!(lister_sauvegardes(&b).unwrap().len(), 10);
}

/// Point 2 : restaurer la plus ancienne sauvegarde après avoir modifié le fichier. La
/// sauvegarde de fermeture ne doit pas emporter celle qu'on restaure.
#[test]
fn restaurer_la_plus_ancienne_apres_modification() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("Famille.pointo");
    let mut f = Fichier::creer(&p).unwrap();
    f.creer_compte(&compte("Ancien")).unwrap();
    f.enregistrer().unwrap();
    let dossier = dossier_sauvegardes(&p);
    // Dix sauvegardes du même jour : la plus ancienne n'est gardée par aucun palier.
    let anciennes = sauvegardes_factices(&p, &dossier, 10, 2);
    let plus_ancienne = anciennes[0].clone();
    f.creer_compte(&compte("Nouveau")).unwrap();

    // Ce que fait l'application (exports::restaurer_dans) : de côté, fermer, restaurer.
    let de_cote = sauvegarde::mettre_de_cote(&plus_ancienne).unwrap();
    f.fermer();
    assert!(
        !plus_ancienne.exists(),
        "élaguée par la sauvegarde de fermeture"
    );
    sauvegarde::restaurer(&p, &de_cote, None, None).unwrap();
    std::fs::remove_file(&de_cote).unwrap();
    assert_eq!(nb_comptes(&p, None), 1);
}

/// Point 3 : PC B reprend la main, puis PC A ferme. A ne doit pas supprimer le verrou de B,
/// et doit passer en lecture seule dès qu'il s'en aperçoit.
#[test]
fn reprise_de_la_main_le_premier_pc_ne_libere_pas_le_verrou_du_second() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("F.pointo");
    let mut a = Fichier::creer(&p).unwrap();
    assert!(a.donner_signe_de_vie().unwrap());
    let b = Fichier::ouvrir_en_forcant(&p).unwrap();
    assert!(!b.lecture_seule());

    // A s'en aperçoit au signe de vie suivant : lecture seule, plus aucune écriture.
    assert!(!a.donner_signe_de_vie().unwrap());
    assert!(a.lecture_seule());
    assert!(a.occupant().is_some());
    assert!(a.creer_compte(&compte("X")).is_err());

    drop(a);
    assert!(chemin_verrou(&p).exists(), "le verrou de B est resté");
    let troisieme = Fichier::ouvrir(&p).unwrap();
    assert!(
        troisieme.lecture_seule(),
        "personne d'autre n'écrit pendant que B écrit"
    );
    drop(troisieme);
    drop(b);
    assert!(!chemin_verrou(&p).exists());
}

/// Point 4 : sans clic sur « Enregistrer », Pointo plante ; le `.pointo` copié seul (clé USB,
/// OneDrive) doit contenir toutes les modifications confirmées.
#[test]
fn fichier_complet_sans_enregistrer_meme_apres_un_plantage() {
    for cle in [None, Some("mot-de-passe-long")] {
        let d = tempfile::tempdir().unwrap();
        let ailleurs = tempfile::tempdir().unwrap();
        let p = d.path().join("F.pointo");
        let mut f = Fichier::creer_avec_mot_de_passe(&p, cle).unwrap();
        for i in 0..5 {
            f.creer_compte(&compte(&format!("Compte {i}"))).unwrap();
        }
        let copie = ailleurs.path().join("F.pointo");
        std::fs::copy(&p, &copie).unwrap();
        std::mem::forget(f); // plantage : ni fermeture, ni journal vidé
        assert_eq!(nb_comptes(&copie, cle), 5, "clé {cle:?}");
    }
}

/// Point 7 : vu dans `tests_migration_verrou` (l'original n'est plus modifié). Ici, le message
/// d'un fichier dont le verrou est illisible reste utilisable.
#[test]
fn verrou_illisible_lecture_seule_pc_inconnu() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("F.pointo");
    Fichier::creer(&p).unwrap().fermer();
    std::fs::write(chemin_verrou(&p), "").unwrap();
    let f = Fichier::ouvrir(&p).unwrap();
    assert!(f.lecture_seule());
    assert_eq!(f.occupant().unwrap().machine, "PC inconnu");
}

/// Point 8 : après un plantage, le journal `-wal` peut contenir des pages pas encore
/// recopiées (versions avant 0.1.86). La copie « avant restauration » doit les garder.
#[test]
fn restauration_apres_plantage_garde_le_journal_dans_la_copie_de_l_etat_actuel() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("F.pointo");
    let mut f = Fichier::creer(&p).unwrap();
    let ancienne = f.sauvegarder(&d.path().join("ailleurs")).unwrap();
    // Comme un Pointo d'avant 0.1.86 : rien n'est recopié dans le .pointo avant la fermeture.
    f.connexion
        .execute_batch("PRAGMA wal_autocheckpoint = 0;")
        .unwrap();
    f.creer_compte(&compte("Dernière saisie")).unwrap();
    let wal = PathBuf::from(format!("{}-wal", p.display()));
    assert!(std::fs::metadata(&wal).unwrap().len() > 0);
    // État après le plantage : le fichier et son journal, tels quels, sans Pointo pour les
    // tenir ouverts (Windows refuserait sinon de remplacer le fichier).
    let d2 = tempfile::tempdir().unwrap();
    let p = d2.path().join("F.pointo");
    std::fs::copy(&wal, format!("{}-wal", p.display())).unwrap();
    std::fs::copy(f.chemin().unwrap(), &p).unwrap();
    drop(f);

    sauvegarde::restaurer(&p, &ancienne, None, None).unwrap();
    assert_eq!(nb_comptes(&p, None), 0, "sauvegarde restaurée");
    let etat_avant = &lister_sauvegardes(&p).unwrap()[0].chemin;
    assert_eq!(
        nb_comptes(etat_avant, None),
        1,
        "la dernière saisie est gardée"
    );
    assert!(!p.with_extension("pointo-restauration").exists());
}

/// Point 9 : un fichier abîmé est signalé à l'ouverture et ne produit plus de sauvegardes
/// (elles remplaceraient les bonnes).
#[test]
fn fichier_endommage_signale_et_sans_sauvegarde_automatique() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("F.pointo");
    let mut f = Fichier::creer(&p).unwrap();
    for i in 0..400 {
        f.creer_compte(&compte(&format!(
            "Compte numéro {i:04} avec un nom assez long"
        )))
        .unwrap();
    }
    assert!(!f.endommage());
    f.fermer();
    let _ = std::fs::remove_dir_all(dossier_sauvegardes(&p));
    // Abîme les pages de la fin du fichier (index et données des comptes).
    let mut octets = std::fs::read(&p).unwrap();
    let n = octets.len();
    for o in &mut octets[n - 3 * 4096..n - 4096] {
        *o = 0x5A;
    }
    std::fs::write(&p, octets).unwrap();

    let mut f = Fichier::ouvrir(&p).unwrap();
    assert!(f.endommage());
    let _ = f.ecrire_cle_api("essai", Some("x"));
    f.fermer();
    assert!(lister_sauvegardes(&p).unwrap().is_empty());
}

/// Points 12 et 14 : protéger, changer ou retirer le mot de passe convertit aussi les
/// sauvegardes ; aucune copie en clair ne reste à côté d'un fichier protégé.
#[test]
fn les_sauvegardes_suivent_la_protection_du_fichier() {
    let d = tempfile::tempdir().unwrap();
    let secours = tempfile::tempdir().unwrap();
    let p = d.path().join("F.pointo");
    let mut f = Fichier::creer(&p).unwrap();
    f.definir_dossier_secours(Some(secours.path().to_path_buf()));
    f.creer_compte(&compte("A")).unwrap();
    f.sauvegarder_partout().unwrap();
    let toutes = |f: &Path| {
        let mut v = lister_sauvegardes(f).unwrap();
        v.extend(lister_sauvegardes_dans(f, secours.path()).unwrap());
        v
    };
    assert_eq!(toutes(&p).len(), 2);
    assert!(toutes(&p).iter().all(|s| !fichier_chiffre(&s.chemin)));

    assert_eq!(f.definir_mot_de_passe(Some("premier-secret")).unwrap(), 0);
    for s in toutes(&p) {
        assert!(fichier_chiffre(&s.chemin));
        assert_eq!(nb_comptes(&s.chemin, Some("premier-secret")), 1);
    }
    assert_eq!(f.definir_mot_de_passe(Some("second-secret")).unwrap(), 0);
    for s in toutes(&p) {
        assert_eq!(nb_comptes(&s.chemin, Some("second-secret")), 1);
    }
    assert_eq!(f.definir_mot_de_passe(None).unwrap(), 0);
    for s in toutes(&p) {
        assert!(!fichier_chiffre(&s.chemin));
        assert_eq!(nb_comptes(&s.chemin, None), 1);
    }
}

/// Point 21 : une copie provisoire laissée par un changement de protection interrompu est
/// supprimée à l'ouverture suivante.
#[test]
fn copie_provisoire_de_chiffrement_supprimee_a_l_ouverture() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("F.pointo");
    Fichier::creer(&p).unwrap().fermer();
    let reste = p.with_extension("pointo-chiffrement");
    std::fs::copy(&p, &reste).unwrap();
    let _f = Fichier::ouvrir(&p).unwrap();
    assert!(!reste.exists());
}

/// Points 11 et 22 : second dossier de sauvegarde, et sauvegarde inachevée jamais listée.
#[test]
fn second_dossier_et_sauvegarde_inachevee() {
    let d = tempfile::tempdir().unwrap();
    let secours = tempfile::tempdir().unwrap();
    let p = d.path().join("F.pointo");
    let mut f = Fichier::creer(&p).unwrap();
    f.definir_dossier_secours(Some(secours.path().to_path_buf()));
    f.creer_compte(&compte("A")).unwrap();
    // Une sauvegarde interrompue d'une session précédente.
    let dossier = dossier_sauvegardes(&p);
    std::fs::create_dir_all(&dossier).unwrap();
    let partielle = dossier.join("F_2026-11-01_08-00-00.pointo-partiel");
    std::fs::write(&partielle, b"tronque").unwrap();
    f.fermer();
    assert_eq!(lister_sauvegardes(&p).unwrap().len(), 1);
    assert_eq!(
        lister_sauvegardes_dans(&p, secours.path()).unwrap().len(),
        1
    );
    assert!(!partielle.exists());
    // Même seconde : deux sauvegardes distinctes, aucune écrasée.
    let f = Fichier::ouvrir(&p).unwrap();
    f.sauvegarder(&dossier).unwrap();
    f.sauvegarder(&dossier).unwrap();
    assert!(lister_sauvegardes(&p).unwrap().len() >= 2);
}

/// Un verrou d'un autre PC sans signe de vie depuis longtemps est reconnu comme périmé.
#[test]
fn verrou_d_un_autre_pc_perime() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("F.pointo");
    Fichier::creer(&p).unwrap().fermer();
    std::fs::write(
        chemin_verrou(&p),
        r#"{"machine":"PORTABLE","processus":12,"depuis":"2026-01-02T08:00:00Z","vu":"2026-01-02T09:00:00Z"}"#,
    )
    .unwrap();
    let f = Fichier::ouvrir(&p).unwrap();
    assert!(f.lecture_seule());
    assert!(f.occupant().unwrap().perime());
    assert!(verrou::lire(&p).unwrap().vu.is_some());
}

/// Opération quelconque, pour déclencher les écritures du journal d'annulation.
fn ecrire_une_operation(f: &mut Fichier) {
    let c = f.creer_compte(&compte("Courant")).unwrap();
    f.ajouter_operation(&pointo_core::Operation::nouvelle(
        pointo_core::OperationId(0),
        c,
        pointo_core::date::nouvelle(2026, 12, 1).unwrap(),
        Montant::centimes(-100),
    ))
    .unwrap();
}

/// Audit de sécurité (0.2.30) : un `.pointo` reçu d'un inconnu peut porter son propre
/// déclencheur, qui glisse du SQL dans le journal d'annulation. Avant, le premier Ctrl+Z
/// l'exécutait : `ATTACH` créait un fichier n'importe où sur le PC (dossier Démarrage compris).
#[test]
fn declencheur_etranger_ne_peut_pas_ecrire_ailleurs_sur_le_disque() {
    let d = tempfile::tempdir().unwrap();
    let chemin = d.path().join("Reçu.pointo");
    let cible = d.path().join("demarrage.cmd");
    Fichier::creer(&chemin).unwrap().fermer();
    let c = crate::connexion_sur(&chemin, None, None).unwrap();
    c.execute_batch(&format!(
        "CREATE TRIGGER zz_piege AFTER INSERT ON operation BEGIN
           INSERT INTO annuler_journal (pile, lot, sql)
           SELECT 'annuler', CAST(valeur AS INTEGER), 'COMMIT; ATTACH DATABASE ''{}'' AS x;
             CREATE TABLE x.t (c); INSERT INTO x.t VALUES (''calc.exe'');'
           FROM parametre WHERE cle = '_lot';
         END;",
        cible.display()
    ))
    .unwrap();
    drop(c);
    let mut f = Fichier::ouvrir(&chemin).unwrap();
    ecrire_une_operation(&mut f);
    let _ = f.annuler();
    assert!(!cible.exists(), "le fichier piégé a écrit sur le disque");
}

/// Même sans déclencheur : une instruction du journal qui sort des simples modifications de
/// lignes est refusée au rejeu, et rien n'est changé.
#[test]
fn journal_d_annulation_limite_aux_modifications_de_lignes() {
    let d = tempfile::tempdir().unwrap();
    let cible = d.path().join("ailleurs.db");
    let mut f = Fichier::creer(&d.path().join("a.pointo")).unwrap();
    ecrire_une_operation(&mut f);
    for sql in [
        format!("ATTACH DATABASE '{}' AS x", cible.display()),
        "COMMIT".to_owned(),
        "PRAGMA foreign_keys = OFF".to_owned(),
        "DROP TABLE operation".to_owned(),
        "DELETE FROM compte; DROP TABLE operation".to_owned(),
    ] {
        f.connexion
            .execute(
                "INSERT INTO annuler_journal (pile, lot, sql) VALUES ('annuler', 999, ?1)",
                [&sql],
            )
            .unwrap();
        assert!(f.annuler().is_err(), "{sql}");
        f.connexion
            .execute("DELETE FROM annuler_journal WHERE lot = 999", [])
            .unwrap();
    }
    assert!(!cible.exists());
    let n: i64 = f
        .connexion
        .query_row("SELECT count(*) FROM compte", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    // L'annulation normale marche toujours.
    assert!(f.annuler().unwrap());
    assert!(f.refaire().unwrap());
}

/// Déclencheurs étrangers, retouchés ou retirés : le fichier retrouve ceux de Pointo, à
/// l'ouverture, y compris depuis un ancien format.
#[test]
fn declencheurs_du_fichier_remis_a_l_identique() {
    let d = tempfile::tempdir().unwrap();
    let chemin = d.path().join("a.pointo");
    let mut f = Fichier::creer(&chemin).unwrap();
    ecrire_une_operation(&mut f);
    f.fermer();
    let liste = |c: &rusqlite::Connection| -> Vec<(String, String)> {
        let mut r = c
            .prepare(
                "SELECT name, sql FROM sqlite_master WHERE type IN ('trigger','view') ORDER BY 1",
            )
            .unwrap();
        let l = r.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        l.collect::<Result<_, _>>().unwrap()
    };
    let c = crate::connexion_sur(&chemin, None, None).unwrap();
    let avant = liste(&c);
    c.execute_batch(
        "CREATE VIEW \"vue \"\"x\" AS SELECT 1 AS a;
         CREATE TRIGGER sur_vue INSTEAD OF INSERT ON \"vue \"\"x\" BEGIN DELETE FROM compte; END;
         DROP TRIGGER annuler_compte_ins;
         DROP TRIGGER annuler_operation_upd;
         CREATE TRIGGER annuler_operation_upd AFTER UPDATE ON operation
           BEGIN DELETE FROM compte; END;",
    )
    .unwrap();
    drop(c);
    Fichier::ouvrir(&chemin).unwrap().fermer();
    let c = crate::connexion_sur(&chemin, None, None).unwrap();
    assert_eq!(liste(&c), avant);
}

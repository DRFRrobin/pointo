//! Non-régression des optimisations : chaque chemin rapide donne exactement ce que donnait
//! le calcul d'origine (soldes en SQL, recherche globale, registre, import groupé, index).

use std::collections::BTreeSet;

use pointo_core::date::{self, Date};
use pointo_core::{
    solde, Compte, CompteId, Devise, EtatPointage, LigneVentilation, Montant, Operation,
    OperationId, TypeCompte,
};
use pointo_import::{lire_releve, OptionsLecture};

use crate::importation::{DecisionFinale, InfosFichier};
use crate::operations::{ColonneTri, Filtre};
use crate::{migrations, ErreurStockage, Fichier};

fn d(a: i32, m: u32, j: u32) -> Date {
    date::nouvelle(a, m, j).unwrap()
}

fn aujourd_hui() -> Date {
    d(2026, 11, 20)
}

/// Fichier de démonstration, plus une ventilation-virement (miroir sur un autre compte) et
/// des opérations futures, pointées ou non.
fn fichier_varie() -> Fichier {
    let mut f = Fichier::demonstration(aujourd_hui()).unwrap();
    let comptes = f.lister_comptes().unwrap();
    let (a, b) = (comptes[0].id, comptes[1].id);
    let divers = f.categorie_par_nom("Divers").unwrap().unwrap();
    let mut op = Operation::nouvelle(OperationId(0), a, d(2026, 11, 2), Montant::centimes(-9_000));
    op.memo = "Remboursement partagé".into();
    op.ventilation = vec![
        LigneVentilation::categorie(divers, Montant::centimes(-4_000), "Ma part"),
        LigneVentilation::virement(b, Montant::centimes(-5_000), "Sa part"),
    ];
    f.ajouter_operation(&op).unwrap();
    for (i, etat) in [
        EtatPointage::NonPointe,
        EtatPointage::Pointe,
        EtatPointage::NonPointe,
    ]
    .into_iter()
    .enumerate()
    {
        let mut futur = Operation::nouvelle(
            OperationId(0),
            a,
            d(2026, 12, 1 + i as u32),
            Montant::centimes(-1_000 * (i as i64 + 1)),
        );
        futur.etat = etat;
        f.ajouter_operation(&futur).unwrap();
    }
    f
}

#[test]
fn soldes_en_sql_identiques_au_calcul_en_memoire() {
    let f = fichier_varie();
    for jour in [d(2020, 1, 1), d(2026, 11, 2), aujourd_hui(), d(2030, 1, 1)] {
        for c in f.lister_comptes().unwrap() {
            let ops = f.operations_du_compte(c.id).unwrap();
            assert_eq!(
                f.soldes_du_compte(&c, jour).unwrap(),
                solde::calculer(&c, &ops, jour),
                "compte {} au {jour}",
                c.nom
            );
        }
    }
}

#[test]
fn mouvements_apres_une_date_identiques_au_filtre_du_registre() {
    let f = fichier_varie();
    for c in f.lister_comptes().unwrap() {
        let attendus: Vec<_> = f
            .operations_du_compte(c.id)
            .unwrap()
            .into_iter()
            .filter(|o| o.date > aujourd_hui())
            .map(|o| (o.date, o.montant))
            .collect();
        assert_eq!(f.mouvements_apres(c.id, aujourd_hui()).unwrap(), attendus);
    }
}

/// La recherche globale d'avant : le registre filtré de chaque compte, trié par date
/// décroissante, les `limite` premières de chacun, puis les `limite` plus récentes en tout.
fn recherche_par_registre(
    f: &Fichier,
    filtre: &Filtre,
    limite: usize,
) -> Vec<(OperationId, Option<String>, Option<String>)> {
    let mut toutes = Vec::new();
    for c in f.lister_comptes().unwrap() {
        for l in f
            .registre(c.id, filtre, ColonneTri::Date, true)
            .unwrap()
            .into_iter()
            .take(limite)
        {
            toutes.push((l.operation.date, l.operation.id, l.tiers, l.categorie));
        }
    }
    toutes.sort_by_key(|t| std::cmp::Reverse((t.0, t.1)));
    toutes.truncate(limite);
    toutes.into_iter().map(|(_, id, t, c)| (id, t, c)).collect()
}

#[test]
fn recherche_globale_identique_aux_registres_filtres() {
    let f = fichier_varie();
    let comptes: Vec<CompteId> = f.lister_comptes().unwrap().iter().map(|c| c.id).collect();
    let mut essais = vec![
        Filtre::default(),
        Filtre {
            montant_min: Some(5_000),
            ..Filtre::default()
        },
        Filtre {
            du: Some(d(2026, 10, 1)),
            au: Some(d(2026, 11, 30)),
            ..Filtre::default()
        },
    ];
    for texte in [
        "ca",
        "part",
        "loyer",
        "VENTILATION",
        "%",
        "_",
        "introuvable",
    ] {
        essais.push(Filtre {
            texte: Some(texte.into()),
            ..Filtre::default()
        });
    }
    for filtre in &essais {
        for limite in [1, 3, 12, 10_000] {
            let rapide: Vec<_> = f
                .rechercher_operations(filtre, &comptes, limite)
                .unwrap()
                .into_iter()
                .map(|l| (l.operation.id, l.tiers, l.categorie))
                .collect();
            assert_eq!(
                rapide,
                recherche_par_registre(&f, filtre, limite),
                "{filtre:?}, limite {limite}"
            );
        }
    }
    assert!(f
        .rechercher_operations(&Filtre::default(), &[], 12)
        .unwrap()
        .is_empty());
}

#[test]
fn registre_filtre_garde_le_solde_du_compte_et_les_libelles() {
    let f = fichier_varie();
    for c in f.lister_comptes().unwrap() {
        let complet = f
            .registre(c.id, &Filtre::default(), ColonneTri::Date, false)
            .unwrap();
        // Solde courant : solde d'ouverture plus les opérations, dans l'ordre.
        let mut courant = c.solde_ouverture;
        for l in &complet {
            courant += l.operation.montant;
            assert_eq!(l.solde_courant, courant);
        }
        let filtre = Filtre {
            montant_min: Some(3_000),
            ..Filtre::default()
        };
        let filtre_lignes = f.registre(c.id, &filtre, ColonneTri::Date, false).unwrap();
        let attendues: Vec<_> = complet
            .iter()
            .filter(|l| l.operation.montant.en_centimes().abs() >= 3_000)
            .cloned()
            .collect();
        assert_eq!(filtre_lignes, attendues, "compte {}", c.nom);
    }
    // Le miroir de la ventilation-virement nomme le compte d'origine.
    let comptes = f.lister_comptes().unwrap();
    let miroir = f
        .registre(comptes[1].id, &Filtre::default(), ColonneTri::Date, true)
        .unwrap()
        .into_iter()
        .find(|l| l.operation.ventilation_source.is_some())
        .expect("miroir de la ventilation-virement");
    assert_eq!(
        miroir.categorie.as_deref(),
        Some(format!("Ventilation de {}", comptes[0].nom).as_str())
    );
}

fn compte(f: &mut Fichier, nom: &str) -> CompteId {
    f.creer_compte(&Compte::nouveau(
        CompteId(0),
        nom,
        TypeCompte::CompteCourant,
        Devise::EUR,
        Montant::ZERO,
        d(2026, 1, 1),
    ))
    .unwrap()
}

fn qif(lignes: usize) -> Vec<u8> {
    let mut qif = String::from("!Type:Bank\n");
    for i in 0..lignes {
        qif.push_str(&format!(
            "D{:02}/11/2026\nT-{}.50\nPMAGASIN {i}\n^\n",
            1 + i % 28,
            10 + i
        ));
    }
    qif.into_bytes()
}

fn infos(octets: &[u8]) -> InfosFichier {
    InfosFichier {
        nom: "releve.qif".into(),
        empreinte: crate::pieces::empreinte(octets),
        format: "qif".into(),
        profil: None,
    }
}

#[test]
fn date_du_dernier_import_par_compte() {
    let mut f = Fichier::en_memoire().unwrap();
    let a = compte(&mut f, "A");
    let b = compte(&mut f, "B");
    let octets = qif(3);
    let lignes = lire_releve("releve.qif", &octets, &OptionsLecture::default())
        .unwrap()
        .lignes;
    let decisions = lignes
        .into_iter()
        .map(|l| (l, DecisionFinale::Creer))
        .collect();
    f.valider_import(a, &infos(&octets), decisions, false, aujourd_hui())
        .unwrap();
    assert_eq!(f.date_dernier_import(a).unwrap(), Some(aujourd_hui()));
    assert_eq!(f.date_dernier_import(b).unwrap(), None);
}

#[test]
fn import_en_echec_ne_laisse_rien_et_import_reussi_s_annule_d_un_coup() {
    let mut f = Fichier::en_memoire().unwrap();
    let a = compte(&mut f, "A");
    let b = compte(&mut f, "B");
    let ailleurs = f
        .ajouter_operation(&Operation::nouvelle(
            OperationId(0),
            b,
            d(2026, 11, 3),
            Montant::centimes(-100),
        ))
        .unwrap();
    let octets = qif(20);
    let lignes = lire_releve("releve.qif", &octets, &OptionsLecture::default())
        .unwrap()
        .lignes;

    // La dernière ligne veut fusionner avec une opération d'un autre compte : refusé, et les
    // 19 lignes créées avant sont défaites avec l'import lui-même.
    let mut decisions: Vec<_> = lignes
        .iter()
        .cloned()
        .map(|l| (l, DecisionFinale::Creer))
        .collect();
    decisions.last_mut().unwrap().1 = DecisionFinale::Fusionner {
        operation: ailleurs,
    };
    assert!(matches!(
        f.valider_import(a, &infos(&octets), decisions, false, aujourd_hui()),
        Err(ErreurStockage::DonneeInvalide(_))
    ));
    assert!(f.operations_du_compte(a).unwrap().is_empty());
    assert_eq!(f.date_dernier_import(a).unwrap(), None);
    assert!(f.verifier_integrite().unwrap());

    // Réussi : tout est là, et un seul Ctrl+Z défait tout l'import.
    let decisions = lignes
        .into_iter()
        .map(|l| (l, DecisionFinale::Creer))
        .collect();
    let resume = f
        .valider_import(a, &infos(&octets), decisions, true, aujourd_hui())
        .unwrap();
    assert_eq!(resume.creees, 20);
    assert_eq!(f.operations_du_compte(a).unwrap().len(), 20);
    assert!(f.annuler().unwrap());
    assert!(f.operations_du_compte(a).unwrap().is_empty());
    assert!(f.refaire().unwrap());
    assert_eq!(f.operations_du_compte(a).unwrap().len(), 20);
}

#[test]
fn pointer_plusieurs_operations_en_une_fois() {
    let mut f = Fichier::en_memoire().unwrap();
    let a = compte(&mut f, "A");
    let ids: Vec<_> = (1..=5)
        .map(|j| {
            f.ajouter_operation(&Operation::nouvelle(
                OperationId(0),
                a,
                d(2026, 11, j),
                Montant::centimes(-100),
            ))
            .unwrap()
        })
        .collect();
    assert_eq!(f.pointer_operations(&ids, true).unwrap(), 5);
    assert!(f
        .operations_du_compte(a)
        .unwrap()
        .iter()
        .all(|o| o.etat == EtatPointage::Pointe));
    assert!(f.annuler().unwrap());
    assert!(f
        .operations_du_compte(a)
        .unwrap()
        .iter()
        .all(|o| o.etat == EtatPointage::NonPointe));
}

const INDEX_0012: &[&str] = &[
    "operation_tiers",
    "operation_categorie",
    "operation_import",
    "operation_virement",
    "operation_echeance",
    "operation_ventilation_source",
    "operation_cheque",
    "ligne_ventilation_categorie",
    "ligne_ventilation_operation_liee",
    "piece_jointe_operation",
    "rapprochement_compte",
    "annuler_journal_pile",
];

fn index_presents(f: &Fichier) -> BTreeSet<String> {
    let mut req = f
        .connexion
        .prepare("SELECT name FROM sqlite_master WHERE type = 'index'")
        .unwrap();
    let noms = req.query_map([], |r| r.get(0)).unwrap();
    noms.map(Result::unwrap).collect()
}

/// Ramène un fichier au format 11 (avant les index) : c'est un fichier d'une version
/// précédente de Pointo.
fn revenir_au_format_11(chemin: &std::path::Path, cle: Option<&str>) {
    let c = crate::connexion_sur(chemin, None, cle).unwrap();
    for nom in INDEX_0012 {
        c.execute_batch(&format!("DROP INDEX {nom};")).unwrap();
    }
    // Les tables des formats suivants (13 : discussions, 14 : rangement des comptes)
    // n'existaient pas non plus.
    c.execute_batch(crate::rangement::tests::DEFAIRE_MIGRATION_14)
        .unwrap();
    c.execute_batch("DROP TABLE IF EXISTS discussion; PRAGMA user_version = 11;")
        .unwrap();
}

fn migration_d_un_fichier_existant(cle: Option<&str>) {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("Ancien.pointo");
    let mut f = Fichier::creer_avec_mot_de_passe(&chemin, cle).unwrap();
    let a = compte(&mut f, "Courant");
    let b = compte(&mut f, "Livret");
    let tiers = f.tiers_ou_creer("Boulangerie").unwrap();
    for j in 1..=28 {
        let mut op = Operation::nouvelle(
            OperationId(0),
            a,
            d(2026, 10, j),
            Montant::centimes(-150 * i64::from(j)),
        );
        op.tiers_id = Some(tiers);
        f.ajouter_operation(&op).unwrap();
    }
    f.creer_virement(&crate::virements::DemandeVirement {
        date: d(2026, 10, 5),
        compte_source: a,
        compte_destination: b,
        montant_debite: Montant::centimes(10_000),
        montant_credite: Montant::centimes(10_000),
        memo: "Épargne".into(),
    })
    .unwrap();
    let avant: Vec<_> = [a, b]
        .iter()
        .map(|&c| f.operations_du_compte(c).unwrap())
        .collect();
    f.fermer();
    revenir_au_format_11(&chemin, cle);
    // La fermeture a fait sa sauvegarde : on l'écarte pour reconnaître celle de la migration
    // (et éviter deux sauvegardes du même nom dans la même seconde).
    std::fs::remove_dir_all(crate::sauvegarde::dossier_sauvegardes(&chemin)).unwrap();

    let mut f = Fichier::ouvrir_avec_mot_de_passe(&chemin, cle).unwrap();
    assert_eq!(f.version_format().unwrap(), migrations::VERSION_COURANTE);
    assert_eq!(f.est_chiffre(), cle.is_some());
    assert!(f.verifier_integrite().unwrap());
    let presents = index_presents(&f);
    for nom in INDEX_0012 {
        assert!(presents.contains(*nom), "index {nom} absent");
    }
    let apres: Vec<_> = [a, b]
        .iter()
        .map(|&c| f.operations_du_compte(c).unwrap())
        .collect();
    assert_eq!(apres, avant, "les données ne bougent pas");
    // Sauvegarde faite avant la migration (F-82), au format 11.
    let sauvegardes = crate::sauvegarde::lister_sauvegardes(&chemin).unwrap();
    assert_eq!(sauvegardes.len(), 1);
    // Le fichier migré reste modifiable, y compris les suppressions (clés étrangères).
    let premiere = apres[0][0].id;
    f.supprimer_operation(premiere, false).unwrap();
    let (v, _) = apres[0]
        .iter()
        .find_map(|o| o.virement_id.map(|v| (v, o.id)))
        .unwrap();
    f.supprimer_virement(v, false).unwrap();
    assert!(f.annuler().unwrap());
    f.fermer();
    // Et se rouvre sans nouvelle migration.
    let f = Fichier::ouvrir_avec_mot_de_passe(&chemin, cle).unwrap();
    assert_eq!(f.version_format().unwrap(), migrations::VERSION_COURANTE);
    // Une opération supprimée, le virement supprimé puis rétabli par Ctrl+Z.
    assert_eq!(f.operations_du_compte(a).unwrap().len(), avant[0].len() - 1);
    assert_eq!(f.operations_du_compte(b).unwrap(), avant[1]);
}

#[test]
fn migration_des_index_sur_un_fichier_existant_en_clair() {
    migration_d_un_fichier_existant(None);
}

#[test]
fn migration_des_index_sur_un_fichier_existant_chiffre() {
    migration_d_un_fichier_existant(Some("motdepasse"));
}

#[test]
fn les_requetes_frequentes_utilisent_les_index() {
    let f = fichier_varie();
    let plan = |sql: &str| -> String {
        let mut req = f
            .connexion
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        let lignes = req.query_map([], |r| r.get::<_, String>(3)).unwrap();
        lignes.map(Result::unwrap).collect::<Vec<_>>().join(" | ")
    };
    for (sql, index) in [
        (
            "SELECT tiers_id, COUNT(*) FROM operation WHERE tiers_id IS NOT NULL GROUP BY tiers_id",
            "operation_tiers",
        ),
        (
            "SELECT 1 FROM operation o WHERE o.import_id = 1 AND o.compte_id = 1",
            "operation_import",
        ),
        (
            "SELECT numero FROM operation WHERE compte_id = 1 AND moyen_paiement = 'cheque' AND numero IS NOT NULL",
            "operation_cheque",
        ),
        (
            "SELECT 1 FROM operation WHERE ventilation_source = 1",
            "operation_ventilation_source",
        ),
        (
            "SELECT 1 FROM ligne_ventilation WHERE operation_liee = 1",
            "ligne_ventilation_operation_liee",
        ),
    ] {
        let p = plan(sql);
        assert!(p.contains(index), "{sql} : {p}");
    }
}

#[test]
fn memoire_rendue_sans_rien_perdre_meme_chiffre() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("Chiffre.pointo");
    fichier_varie()
        .connexion
        .execute("VACUUM INTO ?1", [chemin.to_str().unwrap()])
        .unwrap();
    let mut f = Fichier::ouvrir(&chemin).unwrap();
    f.definir_mot_de_passe(Some("un mot de passe solide"))
        .unwrap();
    let compte = f.lister_comptes().unwrap()[0].id;
    let lire = |f: &Fichier| {
        f.registre(compte, &Filtre::default(), ColonneTri::Date, true)
            .unwrap()
    };
    let avant = lire(&f);
    f.liberer_memoire().unwrap();
    assert_eq!(lire(&f), avant);
    // Une écriture après coup fonctionne aussi.
    f.liberer_memoire().unwrap();
    let mut op = Operation::nouvelle(
        OperationId(0),
        compte,
        d(2026, 11, 21),
        Montant::centimes(-100),
    );
    op.memo = "Après libération".into();
    f.ajouter_operation(&op).unwrap();
    assert_eq!(lire(&f).len(), avant.len() + 1);
}

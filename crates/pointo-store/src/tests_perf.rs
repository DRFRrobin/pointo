//! Bancs d'essai de performance (1d.10, cahier des charges § 9) : un fichier de 100 000
//! opérations s'ouvre en moins de 2 s, un relevé de 1 000 lignes s'importe en moins de 5 s.
//!
//! Ignorés par défaut (longs en mode debug) ; la CI les lance en release :
//! `cargo test --release -p pointo-store perf -- --ignored`.

use std::time::{Duration, Instant};

use pointo_core::date::{self, Date};
use pointo_core::{
    solde, Compte, CompteId, Devise, EtatPointage, Montant, Operation, OperationId, TypeCompte,
};
use pointo_import::{lire_releve, OptionsLecture};

use crate::importation::{DecisionFinale, Groupe, InfosFichier};
use crate::operations::{ColonneTri, Filtre};
use crate::{journal, Fichier};

fn jour(n: i64) -> Date {
    date::ajouter_jours(date::nouvelle(2016, 1, 1).unwrap(), n).unwrap()
}

/// Fichier de `n` opérations réparties sur 4 comptes et 10 ans, avec tiers et catégories.
fn gros_fichier(n: usize) -> Fichier {
    let mut f = Fichier::en_memoire().unwrap();
    let comptes: Vec<CompteId> = ["Courant", "Joint", "Livret", "Carte"]
        .iter()
        .map(|&nom| {
            f.creer_compte(&Compte::nouveau(
                CompteId(0),
                nom,
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::centimes(100_000),
                jour(0),
            ))
            .unwrap()
        })
        .collect();
    let tiers: Vec<_> = (0..50)
        .map(|i| f.tiers_ou_creer(&format!("Tiers {i}")).unwrap())
        .collect();
    let categories: Vec<_> = f
        .lister_categories()
        .unwrap()
        .iter()
        .map(|c| c.id)
        .collect();
    f.en_un_lot(|f| {
        for i in 0..n {
            let mut op = Operation::nouvelle(
                OperationId(0),
                comptes[i % comptes.len()],
                jour((i * 3650 / n) as i64),
                Montant::centimes(-((i as i64 * 7_919) % 20_000) - 100),
            );
            op.tiers_id = Some(tiers[i % tiers.len()]);
            op.categorie_id = Some(categories[i % categories.len()]);
            op.memo = format!("opération {i}");
            op.etat = if i < n * 9 / 10 {
                EtatPointage::Rapproche
            } else {
                EtatPointage::NonPointe
            };
            f.ajouter_operation(&op)?;
        }
        Ok(())
    })
    .unwrap();
    journal::vider(&f.connexion).unwrap();
    f
}

/// Ce que fait Pointo à l'ouverture : comptes, soldes de l'accueil, registre du premier compte.
fn ouvrir_comme_l_application(chemin: &std::path::Path) -> usize {
    let f = Fichier::ouvrir(chemin).unwrap();
    let aujourd_hui = jour(3650);
    let comptes = f.lister_comptes().unwrap();
    for c in &comptes {
        let ops = f.operations_du_compte(c.id).unwrap();
        solde::calculer(c, &ops, aujourd_hui);
    }
    f.echeances_a_venir(aujourd_hui, 30).unwrap();
    f.registre(comptes[0].id, &Filtre::default(), ColonneTri::Date, true)
        .unwrap()
        .len()
}

#[test]
#[ignore = "banc d'essai : cargo test --release -p pointo-store perf -- --ignored"]
fn perf_ouvrir_100_000_operations_en_moins_de_2_s() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("Gros.pointo");
    let f = gros_fichier(100_000);
    f.connexion
        .execute("VACUUM INTO ?1", [chemin.to_str().unwrap()])
        .unwrap();
    drop(f);

    let debut = Instant::now();
    let lignes = ouvrir_comme_l_application(&chemin);
    let duree = debut.elapsed();
    println!("ouverture de 100 000 opérations : {duree:?}");
    assert_eq!(lignes, 25_000);
    assert!(duree < Duration::from_secs(2), "{duree:?}");
}

#[test]
#[ignore = "banc d'essai : cargo test --release -p pointo-store perf -- --ignored"]
fn perf_importer_1_000_lignes_en_moins_de_5_s() {
    // Le compte contient déjà 20 000 opérations : la détection des doublons travaille.
    let mut f = gros_fichier(20_000);
    let compte = f.lister_comptes().unwrap()[0].id;
    let mut qif = String::from("!Type:Bank\n");
    for i in 0..1_000i64 {
        let d = jour(3000 + i / 3);
        qif.push_str(&format!(
            "D{:02}/{:02}/{}\nT-{}.{:02}\nPPRLV MAGASIN {}\n^\n",
            date::jour(d),
            date::mois(d),
            date::annee(d),
            10 + i % 90,
            i % 100,
            i % 37
        ));
    }
    let octets = qif.as_bytes();

    let debut = Instant::now();
    let lignes = lire_releve("releve.qif", octets, &OptionsLecture::default())
        .unwrap()
        .lignes;
    assert_eq!(lignes.len(), 1_000);
    let analyse = f.analyser_import(compte, octets, lignes).unwrap();
    let decisions = analyse
        .lignes
        .iter()
        .map(|l| {
            let d = match (l.groupe, l.operation_existante) {
                (Groupe::DejaSaisie, Some(operation)) => DecisionFinale::Fusionner { operation },
                (Groupe::Ignoree, _) => DecisionFinale::Ignorer,
                _ => DecisionFinale::Creer,
            };
            (l.ligne.clone(), d)
        })
        .collect();
    let infos = InfosFichier {
        nom: "releve.qif".into(),
        empreinte: analyse.empreinte.clone(),
        format: "qif".into(),
        profil: None,
    };
    let resume = f
        .valider_import(compte, &infos, decisions, false, jour(3650))
        .unwrap();
    let duree = debut.elapsed();
    println!("import de 1 000 lignes : {duree:?} ({resume:?})");
    assert_eq!(resume.creees + resume.fusionnees + resume.ignorees, 1_000);
    assert!(duree < Duration::from_secs(5), "{duree:?}");
}

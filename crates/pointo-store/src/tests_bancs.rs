//! Bancs de mesure détaillés sur un gros fichier : 8 comptes, ventilations, virements,
//! échéances, en clair et chiffré (SQLCipher). Ils affichent les durées de chaque étape pour
//! comparer avant / après une optimisation ; ils ne vérifient pas de seuil.
//!
//! `POINTO_BANC_OPS=200000 cargo test --release -p pointo-store bancs -- --ignored --nocapture --test-threads 1`

#![allow(clippy::float_arithmetic)] // durées affichées, jamais des montants

use std::time::{Duration, Instant};

use pointo_core::date::{self, Date};
use pointo_core::echeance::{Duree, Frequence, JourEcheance};
use pointo_core::{
    solde, Compte, CompteId, Devise, Echeance, EcheanceId, EtatPointage, LigneVentilation,
    ModeEcheance, Montant, Operation, OperationId, TypeCompte,
};
use pointo_import::{lire_releve, OptionsLecture};

use crate::importation::{DecisionFinale, Groupe, InfosFichier};
use crate::operations::{ColonneTri, Filtre};
use crate::virements::DemandeVirement;
use crate::{journal, Fichier};

fn jour(n: i64) -> Date {
    date::ajouter_jours(date::nouvelle(2016, 1, 1).unwrap(), n).unwrap()
}

fn nombre_operations() -> usize {
    std::env::var("POINTO_BANC_OPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100_000)
}

/// Gros fichier réaliste : 8 comptes, 300 tiers, 5 % d'opérations ventilées, 2 % de virements,
/// 40 échéances. 90 % des opérations sont rapprochées.
fn gros_fichier(n: usize) -> Fichier {
    let mut f = Fichier::en_memoire().unwrap();
    let comptes: Vec<CompteId> = [
        "Courant", "Joint", "Livret A", "Carte", "LDDS", "Pro", "Épargne", "Vacances",
    ]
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
    let tiers: Vec<_> = (0..300)
        .map(|i| f.tiers_ou_creer(&format!("Tiers numéro {i}")).unwrap())
        .collect();
    let categories: Vec<_> = f
        .lister_categories()
        .unwrap()
        .iter()
        .map(|c| c.id)
        .collect();
    // Répartition inégale : le compte courant porte la moitié des opérations.
    let compte_de = |i: usize| match i % 16 {
        0..=7 => comptes[0],
        8..=10 => comptes[1],
        11 => comptes[2],
        12 | 13 => comptes[3],
        14 => comptes[5],
        _ => comptes[(i / 16) % 8],
    };
    f.en_un_lot(|f| {
        for i in 0..n {
            let d = jour((i * 3650 / n) as i64);
            if i % 50 == 7 {
                f.creer_virement(&DemandeVirement {
                    date: d,
                    compte_source: comptes[0],
                    compte_destination: comptes[1 + i % 7],
                    montant_debite: Montant::centimes(5_000 + (i as i64 % 100) * 10),
                    montant_credite: Montant::centimes(5_000 + (i as i64 % 100) * 10),
                    memo: format!("Virement {i}"),
                })?;
                continue;
            }
            let montant = Montant::centimes(-((i as i64 * 7_919) % 20_000) - 100);
            let mut op = Operation::nouvelle(OperationId(0), compte_de(i), d, montant);
            op.tiers_id = Some(tiers[i % tiers.len()]);
            op.memo = format!("Mémo de l'opération {i}");
            op.libelle_bancaire = Some(format!("PRLV SEPA TIERS {} REF{i}", i % 300));
            if i % 20 == 3 {
                let a = Montant::centimes(montant.en_centimes() / 3);
                op.ventilation = vec![
                    LigneVentilation {
                        categorie_id: Some(categories[i % categories.len()]),
                        montant: a,
                        memo: "part 1".into(),
                        article: None,
                        compte_virement: None,
                    },
                    LigneVentilation {
                        categorie_id: Some(categories[(i + 5) % categories.len()]),
                        montant: montant - a,
                        memo: "part 2".into(),
                        article: None,
                        compte_virement: None,
                    },
                ];
            } else {
                op.categorie_id = Some(categories[i % categories.len()]);
            }
            op.etat = if i < n * 9 / 10 {
                EtatPointage::Rapproche
            } else if i % 3 == 0 {
                EtatPointage::Pointe
            } else {
                EtatPointage::NonPointe
            };
            f.ajouter_operation(&op)?;
        }
        for k in 0..40i64 {
            f.creer_echeance(&Echeance {
                id: EcheanceId(0),
                compte_id: comptes[(k % 4) as usize],
                compte_destination: (k % 10 == 0).then_some(comptes[7]),
                tiers_id: Some(tiers[k as usize]),
                categorie_id: Some(categories[k as usize % categories.len()]),
                ventilation: Vec::new(),
                montant: Montant::centimes(-1_000 * (k + 1)),
                memo: format!("Échéance {k}"),
                frequence: Frequence::MENSUELLE,
                jour: JourEcheance::Fixe((k % 28 + 1) as u8),
                date_debut: jour(3600 + k),
                duree: Duree::SansFin,
                mode: if k % 2 == 0 {
                    ModeEcheance::Rappel
                } else {
                    ModeEcheance::Automatique
                },
                report_jour_ouvre: false,
            })?;
        }
        Ok(())
    })
    .unwrap();
    journal::vider(&f.connexion).unwrap();
    f
}

/// Mesure `f` : meilleure durée sur `fois` essais (après un premier passage de chauffe).
fn mesurer<T>(nom: &str, fois: usize, mut f: impl FnMut() -> T) -> Duration {
    std::hint::black_box(f());
    let mut meilleure = Duration::MAX;
    for _ in 0..fois {
        let debut = Instant::now();
        std::hint::black_box(f());
        meilleure = meilleure.min(debut.elapsed());
    }
    println!("BANC {nom:<48} {:>10.2} ms", meilleure.as_secs_f64() * 1e3);
    meilleure
}

/// Ce que fait l'Accueil : pour chaque compte, ses soldes.
fn soldes_accueil(f: &Fichier, aujourd_hui: Date) -> i64 {
    let mut total = 0;
    for c in f.lister_comptes().unwrap() {
        let s = f.soldes_du_compte(&c, aujourd_hui).unwrap();
        total += s.actuel.en_centimes();
    }
    total
}

fn soldes_accueil_en_memoire(f: &Fichier, aujourd_hui: Date) -> i64 {
    let mut total = 0;
    for c in f.lister_comptes().unwrap() {
        let ops = f.operations_du_compte(c.id).unwrap();
        total += solde::calculer(&c, &ops, aujourd_hui).actuel.en_centimes();
    }
    total
}

fn qif(lignes: i64) -> String {
    let mut qif = String::from("!Type:Bank\n");
    for i in 0..lignes {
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
    qif
}

fn bancs_sur(chemin: &std::path::Path, cle: Option<&str>, etiquette: &str) {
    let aujourd_hui = jour(3650);
    mesurer(&format!("{etiquette} ouverture"), 5, || {
        Fichier::ouvrir_avec_mot_de_passe(chemin, cle).unwrap()
    });
    let mut f = Fichier::ouvrir_avec_mot_de_passe(chemin, cle).unwrap();
    let comptes = f.lister_comptes().unwrap();
    let courant = comptes.iter().find(|c| c.nom == "Courant").unwrap().id;
    let n_courant = f.operations_du_compte(courant).unwrap().len();
    println!("BANC {etiquette} compte courant : {n_courant} opérations");

    mesurer(&format!("{etiquette} lister_comptes"), 20, || {
        f.lister_comptes().unwrap()
    });
    mesurer(
        &format!("{etiquette} operations_du_compte (courant)"),
        5,
        || f.operations_du_compte(courant).unwrap(),
    );
    let attendu = soldes_accueil_en_memoire(&f, aujourd_hui);
    assert_eq!(soldes_accueil(&f, aujourd_hui), attendu);
    mesurer(
        &format!("{etiquette} soldes accueil (ops en mémoire)"),
        5,
        || soldes_accueil_en_memoire(&f, aujourd_hui),
    );
    mesurer(
        &format!("{etiquette} soldes accueil (soldes_du_compte)"),
        5,
        || soldes_accueil(&f, aujourd_hui),
    );
    mesurer(
        &format!("{etiquette} registre courant sans filtre"),
        5,
        || {
            f.registre(courant, &Filtre::default(), ColonneTri::Date, true)
                .unwrap()
        },
    );
    let texte = Filtre {
        texte: Some("tiers numéro 12".into()),
        ..Filtre::default()
    };
    mesurer(
        &format!("{etiquette} registre courant filtre texte"),
        5,
        || f.registre(courant, &texte, ColonneTri::Date, true).unwrap(),
    );
    let ids: Vec<CompteId> = comptes.iter().map(|c| c.id).collect();
    let par_registre = || {
        let mut toutes = Vec::new();
        for c in &comptes {
            toutes.extend(
                f.registre(c.id, &texte, ColonneTri::Date, true)
                    .unwrap()
                    .into_iter()
                    .take(12)
                    .map(|l| l.operation.id),
            );
        }
        toutes.sort_by(|a, b| b.cmp(a));
        toutes
    };
    let trouvees: Vec<_> = f
        .rechercher_operations(&texte, &ids, 12)
        .unwrap()
        .into_iter()
        .map(|l| (l.operation.date, l.operation.id))
        .collect();
    assert_eq!(trouvees.len(), 12);
    mesurer(
        &format!("{etiquette} recherche globale (registre x8)"),
        3,
        par_registre,
    );
    mesurer(
        &format!("{etiquette} recherche globale (rechercher_operations)"),
        5,
        || f.rechercher_operations(&texte, &ids, 12).unwrap(),
    );
    mesurer(&format!("{etiquette} echeances_dues + a_venir"), 20, || {
        (
            f.echeances_dues(aujourd_hui).unwrap(),
            f.echeances_a_venir(aujourd_hui, 30).unwrap(),
        )
    });
    mesurer(
        &format!("{etiquette} historique + date import (8 comptes)"),
        20,
        || {
            for c in &comptes {
                f.historique_rapprochements(c.id).unwrap();
                f.date_dernier_import(c.id).unwrap();
                f.rapprochement_en_cours(c.id).unwrap();
                f.valeur_titres(c.id, aujourd_hui).unwrap();
            }
        },
    );
    mesurer(
        &format!("{etiquette} libelles + tiers + catégories"),
        20,
        || {
            (
                f.libelles_categories().unwrap(),
                f.lister_tiers().unwrap(),
                f.lister_categories().unwrap(),
            )
        },
    );
    mesurer(
        &format!("{etiquette} usages tiers + catégories"),
        5,
        || (f.usages_tiers().unwrap(), f.usages_categories().unwrap()),
    );
    mesurer(&format!("{etiquette} prochain_numero_cheque"), 20, || {
        f.prochain_numero_cheque(courant).unwrap()
    });

    // Écritures (une commande = un lot d'annulation, une transaction).
    let mut k = 0i64;
    mesurer(&format!("{etiquette} ajouter_operation (x20)"), 3, || {
        for _ in 0..20 {
            k += 1;
            let mut op = Operation::nouvelle(
                OperationId(0),
                courant,
                jour(3640),
                Montant::centimes(-k - 1),
            );
            op.memo = "banc".into();
            f.ajouter_operation(&op).unwrap();
        }
    });
    mesurer(&format!("{etiquette} annuler + refaire"), 5, || {
        f.annuler().unwrap();
        f.refaire().unwrap();
    });

    let texte_qif = qif(1_000);
    let lignes = lire_releve(
        "releve.qif",
        texte_qif.as_bytes(),
        &OptionsLecture::default(),
    )
    .unwrap()
    .lignes;
    mesurer(
        &format!("{etiquette} analyser_import 1 000 lignes"),
        3,
        || {
            f.analyser_import(courant, texte_qif.as_bytes(), lignes.clone())
                .unwrap()
        },
    );
    // Validation (une fois : elle modifie le fichier), sauvegarde préalable comprise.
    let analyse = f
        .analyser_import(courant, texte_qif.as_bytes(), lignes)
        .unwrap();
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
    let debut = Instant::now();
    f.valider_import(courant, &infos, decisions, false, aujourd_hui)
        .unwrap();
    println!(
        "BANC {:<48} {:>10.2} ms",
        format!("{etiquette} valider_import 1 000 lignes (+ sauvegarde)"),
        debut.elapsed().as_secs_f64() * 1e3
    );
    // Un dossier neuf à chaque fois : deux sauvegardes dans la même seconde auraient le même nom.
    let mut n = 0;
    mesurer(&format!("{etiquette} sauvegarde du fichier"), 3, || {
        n += 1;
        let dossier = chemin.with_extension(format!("sauvegardes-{n}"));
        f.sauvegarder(&dossier).unwrap()
    });
}

#[test]
#[ignore = "banc de mesure : voir l'en-tête du module"]
fn bancs_gros_fichier() {
    let n = nombre_operations();
    let debut = Instant::now();
    let f = gros_fichier(n);
    println!(
        "BANC génération de {n} opérations : {:.1} s",
        debut.elapsed().as_secs_f64()
    );
    let dossier = tempfile::tempdir().unwrap();
    let clair = dossier.path().join("Gros.pointo");
    let chiffre = dossier.path().join("Gros-chiffre.pointo");
    f.connexion
        .execute("VACUUM INTO ?1", [clair.to_str().unwrap()])
        .unwrap();
    f.connexion
        .execute(
            "ATTACH DATABASE ?1 AS cible KEY 'motdepasse'",
            [chiffre.to_str().unwrap()],
        )
        .unwrap();
    f.connexion
        .query_row("SELECT sqlcipher_export('cible')", [], |_| Ok(()))
        .unwrap();
    let version = f.version_format().unwrap();
    f.connexion
        .execute_batch(&format!(
            "PRAGMA cible.user_version = {version}; DETACH DATABASE cible;"
        ))
        .unwrap();
    drop(f);
    println!(
        "BANC taille du fichier : {:.1} Mo",
        std::fs::metadata(&clair).unwrap().len() as f64 / 1e6
    );
    bancs_sur(&clair, None, "[clair]");
    bancs_sur(&chiffre, Some("motdepasse"), "[chiffré]");
}

//! Détection des doublons à l'import (§ 4.2).
//!
//! Trois niveaux, du plus sûr au plus flou :
//! 1. **identifiant bancaire** déjà connu → ligne ignorée ;
//! 2. **même fichier** déjà importé → avertissement (géré par `pointo-store` via l'empreinte) ;
//! 3. **rapprochement avec la saisie manuelle** : même montant au centime, date à ± N jours,
//!    libellé proche du tiers → fusion proposée, avec un score de confiance.
//!
//! Un quatrième cas couvre le **même relevé lu dans deux formats** (OFX puis CSV du même compte) :
//! une ligne dont l'identifiant ne correspond à rien mais qui a la même date, le même montant et
//! le même libellé bancaire qu'une opération déjà importée est ignorée.
//!
//! Règle « un pour un » : une opération existante n'absorbe qu'une seule ligne importée.

use std::collections::{HashMap, HashSet};

use pointo_core::date::Date;
use pointo_core::{Montant, Operation, OperationId};
use serde::{Deserialize, Serialize};

use crate::LigneImportee;

/// Réglages du moteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reglages {
    /// Fenêtre de dates en jours (± 3 par défaut, § 11.3).
    pub fenetre_jours: i64,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages { fenetre_jours: 3 }
    }
}

/// Décision proposée pour une ligne (les trois groupes de l'écran F-33).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Decision {
    /// Opération à créer.
    Nouvelle,
    /// Fusion proposée avec une opération déjà saisie ; `confiance` entre 0 et 100.
    DejaSaisie {
        operation: OperationId,
        confiance: u8,
    },
    /// Identifiant bancaire déjà importé.
    Ignoree,
}

/// Classe chaque ligne importée. `existantes` = opérations du compte concerné, avec le nom
/// du tiers (ou le mémo) pour la comparaison des libellés.
pub fn classer(
    lignes: &[LigneImportee],
    existantes: &[(Operation, String)],
    reglages: Reglages,
) -> Vec<Decision> {
    let ids_connus: HashSet<&str> = existantes
        .iter()
        .filter_map(|(op, _)| op.id_bancaire.as_deref())
        .collect();
    let deja_connue = |ligne: &LigneImportee| {
        ligne
            .id_bancaire
            .as_deref()
            .is_some_and(|id| ids_connus.contains(id))
    };

    // Index des opérations par montant (saisies à la main) et par (date, montant) (déjà
    // importées) : chaque ligne ne regarde que ses candidates au lieu de tout le compte.
    // Les listes sont dans l'ordre de `existantes`, ce qui garde le résultat identique.
    let mut saisies_par_montant: HashMap<Montant, Vec<usize>> = HashMap::new();
    let mut importees_par_jour: HashMap<(Date, Montant), Vec<usize>> = HashMap::new();
    let mut premiere_par_id: HashMap<&str, usize> = HashMap::new();
    for (j, (op, _)) in existantes.iter().enumerate() {
        match op.id_bancaire.as_deref() {
            None => saisies_par_montant.entry(op.montant).or_default().push(j),
            Some(id) => {
                importees_par_jour
                    .entry((op.date, op.montant))
                    .or_default()
                    .push(j);
                premiere_par_id.entry(id).or_insert(j);
            }
        }
    }

    // Tous les couples candidats (ligne, opération, score), puis affectation gloutonne
    // par score décroissant pour respecter la règle « un pour un ».
    let mut candidats: Vec<(usize, usize, u8)> = Vec::new();
    for (i, ligne) in lignes.iter().enumerate() {
        if deja_connue(ligne) {
            continue;
        }
        for &j in saisies_par_montant
            .get(&ligne.montant)
            .map_or(&[][..], Vec::as_slice)
        {
            let (op, nom_tiers) = &existantes[j];
            if let Some(score) = score(ligne, op, nom_tiers, reglages) {
                candidats.push((i, j, score));
            }
        }
    }
    candidats.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)));

    let mut decisions = vec![Decision::Nouvelle; lignes.len()];
    for (i, ligne) in lignes.iter().enumerate() {
        if deja_connue(ligne) {
            decisions[i] = Decision::Ignoree;
        }
    }
    let mut lignes_prises = HashSet::new();
    let mut ops_prises = HashSet::new();
    for (i, j, confiance) in candidats {
        if lignes_prises.contains(&i) || ops_prises.contains(&j) {
            continue;
        }
        lignes_prises.insert(i);
        ops_prises.insert(j);
        decisions[i] = Decision::DejaSaisie {
            operation: existantes[j].0.id,
            confiance,
        };
    }
    // Même relevé dans un autre format : date, montant et libellé bancaire identiques à une
    // opération déjà importée (identifiant différent) et pas encore « prise » par une ligne.
    let mut ops_importees_prises: HashSet<usize> = lignes
        .iter()
        .filter_map(|l| l.id_bancaire.as_deref())
        .filter_map(|id| premiere_par_id.get(id).copied())
        .collect();
    let mut libelles_normalises: HashMap<usize, String> = HashMap::new();
    for (i, ligne) in lignes.iter().enumerate() {
        if decisions[i] != Decision::Nouvelle {
            continue;
        }
        let Some(memes) = importees_par_jour.get(&(ligne.date, ligne.montant)) else {
            continue;
        };
        let libelle = normaliser(&ligne.libelle);
        let trouvee = memes.iter().copied().find(|&j| {
            !ops_importees_prises.contains(&j)
                && libelles_normalises
                    .entry(j)
                    .or_insert_with(|| {
                        existantes[j]
                            .0
                            .libelle_bancaire
                            .as_deref()
                            .map(normaliser)
                            // Sans libellé, l'opération ne peut pas correspondre : une valeur
                            // impossible (un libellé normalisé n'a jamais d'espace en tête).
                            .unwrap_or_else(|| " ".to_owned())
                    })
                    .as_str()
                    == libelle
        });
        if let Some(j) = trouvee {
            ops_importees_prises.insert(j);
            decisions[i] = Decision::Ignoree;
        }
    }
    decisions
}

/// Minuscules et espaces compactés, pour comparer deux libellés bancaires.
fn normaliser(libelle: &str) -> String {
    libelle
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Score de confiance (0 à 100) qu'une ligne corresponde à une opération, ou `None`
/// si elle ne peut pas correspondre (montant différent ou date hors fenêtre).
#[allow(clippy::float_arithmetic)] // score indicatif, jamais un montant
pub fn score(
    ligne: &LigneImportee,
    op: &Operation,
    nom_tiers: &str,
    reglages: Reglages,
) -> Option<u8> {
    if ligne.montant != op.montant {
        return None;
    }
    let ecart_jours = pointo_core::date::jours_entre(op.date, ligne.date).abs();
    if ecart_jours > reglages.fenetre_jours {
        return None;
    }
    // Montant identique : base 50. Date : jusqu'à 25 points. Libellé : jusqu'à 25 points.
    let points_date = 25 - (25 * ecart_jours / (reglages.fenetre_jours + 1)) as u8;
    let points_libelle = (25.0 * similarite(&ligne.libelle, nom_tiers)).round() as u8;
    Some(50 + points_date + points_libelle)
}

/// Similarité 0..=1 entre un libellé bancaire et un nom de tiers. On compare chaque mot
/// du tiers au libellé, car le libellé contient du bruit (« CB », dates, villes).
#[allow(clippy::float_arithmetic)] // score indicatif, jamais un montant
fn similarite(libelle: &str, tiers: &str) -> f64 {
    let libelle = libelle.to_lowercase();
    let tiers = tiers.to_lowercase();
    if tiers.trim().is_empty() {
        return 0.0;
    }
    if libelle.contains(tiers.trim()) {
        return 1.0;
    }
    let mots_libelle: Vec<&str> = libelle.split_whitespace().collect();
    let mots_tiers: Vec<&str> = tiers.split_whitespace().collect();
    let total: f64 = mots_tiers
        .iter()
        .map(|mt| {
            mots_libelle
                .iter()
                .map(|ml| {
                    // « CARREF » est un préfixe tronqué de « Carrefour » : correspondance forte.
                    if mt.starts_with(ml) && ml.len() >= 4 {
                        0.9
                    } else {
                        strsim::jaro_winkler(ml, mt)
                    }
                })
                .fold(0.0, f64::max)
        })
        .sum();
    total / mots_tiers.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::date::Date;
    use pointo_core::{CompteId, Montant};

    fn date(j: u32) -> Date {
        pointo_core::date::nouvelle(2026, 11, j).unwrap()
    }

    fn ligne(jour: u32, centimes: i64, libelle: &str, id: Option<&str>) -> LigneImportee {
        let mut l = LigneImportee::nouvelle(date(jour), Montant::centimes(centimes), libelle);
        l.id_bancaire = id.map(Into::into);
        l
    }

    fn op(id: i64, jour: u32, centimes: i64) -> Operation {
        Operation::nouvelle(
            OperationId(id),
            CompteId(1),
            date(jour),
            Montant::centimes(centimes),
        )
    }

    #[test]
    fn depense_saisie_a_la_main_reconnue_dans_le_csv() {
        let existantes = vec![(op(1, 27, -1_999), "Carrefour".to_string())];
        let lignes = vec![ligne(29, -1_999, "CB CARREF MKT 2711 LYON", None)];
        let d = classer(&lignes, &existantes, Reglages::default());
        match d[0] {
            Decision::DejaSaisie {
                operation,
                confiance,
            } => {
                assert_eq!(operation, OperationId(1));
                assert!(confiance >= 70, "confiance trop faible : {confiance}");
            }
            ref autre => panic!("fusion attendue, obtenu {autre:?}"),
        }
    }

    #[test]
    fn hors_fenetre_ou_montant_different_donne_une_nouvelle_operation() {
        let existantes = vec![(op(1, 20, -1_999), "Carrefour".to_string())];
        let lignes = vec![
            ligne(29, -1_999, "CB CARREFOUR", None), // 9 jours d'écart
            ligne(20, -2_000, "CB CARREFOUR", None), // 1 centime d'écart
        ];
        assert_eq!(
            classer(&lignes, &existantes, Reglages::default()),
            vec![Decision::Nouvelle, Decision::Nouvelle]
        );
    }

    #[test]
    fn deux_cafes_le_meme_jour_restent_deux_operations() {
        let existantes = vec![
            (op(1, 10, -250), "Café du coin".to_string()),
            (op(2, 10, -250), "Café du coin".to_string()),
        ];
        let lignes = vec![
            ligne(10, -250, "CB CAFE DU COIN", None),
            ligne(10, -250, "CB CAFE DU COIN", None),
            ligne(10, -250, "CB CAFE DU COIN", None),
        ];
        let d = classer(&lignes, &existantes, Reglages::default());
        let fusions = d
            .iter()
            .filter(|x| matches!(x, Decision::DejaSaisie { .. }))
            .count();
        assert_eq!(
            fusions, 2,
            "chaque opération existante n'absorbe qu'une ligne"
        );
        assert_eq!(d[2], Decision::Nouvelle);
    }

    #[test]
    fn identifiant_bancaire_deja_importe_ignore() {
        let mut deja = op(1, 10, -4_500);
        deja.id_bancaire = Some("FITID-42".into());
        let existantes = vec![(deja, "EDF".to_string())];
        let lignes = vec![ligne(10, -4_500, "PRLV EDF", Some("FITID-42"))];
        assert_eq!(
            classer(&lignes, &existantes, Reglages::default()),
            vec![Decision::Ignoree]
        );
    }

    fn op_importee(
        id: i64,
        jour: u32,
        centimes: i64,
        id_bancaire: &str,
        libelle: &str,
    ) -> Operation {
        let mut o = op(id, jour, centimes);
        o.id_bancaire = Some(id_bancaire.into());
        o.libelle_bancaire = Some(libelle.into());
        o
    }

    #[test]
    fn meme_releve_dans_un_autre_format_est_ignore_un_pour_un() {
        // Deux cafés identiques déjà importés (OFX), puis le CSV du même mois avec trois cafés.
        let existantes = vec![
            (
                op_importee(1, 2, -150, "A1", "CAFE  du coin"),
                String::new(),
            ),
            (op_importee(2, 2, -150, "A2", "CAFE DU COIN"), String::new()),
        ];
        let lignes = vec![
            ligne(2, -150, "CAFE DU COIN", Some("auto:1")),
            ligne(2, -150, "CAFE DU COIN", Some("auto:2")),
            ligne(2, -150, "CAFE DU COIN", Some("auto:3")),
        ];
        let d = classer(&lignes, &existantes, Reglages::default());
        assert_eq!(
            d,
            vec![Decision::Ignoree, Decision::Ignoree, Decision::Nouvelle],
            "chaque opération importée n'absorbe qu'une ligne"
        );
    }

    #[test]
    fn libelle_ou_date_different_reste_nouvelle() {
        let existantes = vec![(op_importee(1, 2, -150, "A1", "CAFE DU COIN"), String::new())];
        let lignes = vec![
            ligne(2, -150, "TABAC", Some("auto:1")),
            ligne(3, -150, "CAFE DU COIN", Some("auto:2")),
        ];
        assert_eq!(
            classer(&lignes, &existantes, Reglages::default()),
            vec![Decision::Nouvelle, Decision::Nouvelle]
        );
    }

    /// L'algorithme d'origine, en O(lignes × opérations) : la version indexée doit donner
    /// exactement les mêmes décisions.
    fn classer_naif(
        lignes: &[LigneImportee],
        existantes: &[(Operation, String)],
        reglages: Reglages,
    ) -> Vec<Decision> {
        let ids_connus: HashSet<&str> = existantes
            .iter()
            .filter_map(|(op, _)| op.id_bancaire.as_deref())
            .collect();
        let connue = |l: &LigneImportee| {
            l.id_bancaire
                .as_deref()
                .is_some_and(|id| ids_connus.contains(id))
        };
        let mut candidats = Vec::new();
        for (i, ligne) in lignes.iter().enumerate() {
            if connue(ligne) {
                continue;
            }
            for (j, (op, nom)) in existantes.iter().enumerate() {
                if op.id_bancaire.is_some() {
                    continue;
                }
                if let Some(s) = score(ligne, op, nom, reglages) {
                    candidats.push((i, j, s));
                }
            }
        }
        candidats.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)));
        let mut decisions = vec![Decision::Nouvelle; lignes.len()];
        for (i, l) in lignes.iter().enumerate() {
            if connue(l) {
                decisions[i] = Decision::Ignoree;
            }
        }
        let (mut li, mut op) = (HashSet::new(), HashSet::new());
        for (i, j, confiance) in candidats {
            if li.contains(&i) || op.contains(&j) {
                continue;
            }
            li.insert(i);
            op.insert(j);
            decisions[i] = Decision::DejaSaisie {
                operation: existantes[j].0.id,
                confiance,
            };
        }
        let mut prises: HashSet<usize> = lignes
            .iter()
            .filter_map(|l| l.id_bancaire.as_deref())
            .filter_map(|id| {
                existantes
                    .iter()
                    .position(|(o, _)| o.id_bancaire.as_deref() == Some(id))
            })
            .collect();
        for (i, ligne) in lignes.iter().enumerate() {
            if decisions[i] != Decision::Nouvelle {
                continue;
            }
            let libelle = normaliser(&ligne.libelle);
            let trouvee = existantes.iter().enumerate().position(|(j, (o, _))| {
                o.id_bancaire.is_some()
                    && !prises.contains(&j)
                    && o.date == ligne.date
                    && o.montant == ligne.montant
                    && o.libelle_bancaire
                        .as_deref()
                        .is_some_and(|l| normaliser(l) == libelle)
            });
            if let Some(j) = trouvee {
                prises.insert(j);
                decisions[i] = Decision::Ignoree;
            }
        }
        decisions
    }

    #[test]
    fn version_indexee_identique_a_l_algorithme_d_origine() {
        // Générateur pseudo-aléatoire déterministe : montants et jours resserrés pour
        // multiplier les collisions (fusions, ex aequo, mêmes relevés, identifiants connus).
        let mut graine: u64 = 0x5eed_1234;
        let mut tirer = |n: u64| {
            graine = graine
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (graine >> 33) % n
        };
        let libelles = [
            "CAFE DU COIN",
            "cafe  du coin",
            "CB CARREF",
            "PRLV EDF",
            "",
            "TABAC",
        ];
        let tiers = ["Café du coin", "Carrefour", "EDF", "", "Tabac presse"];
        for essai in 0..200 {
            let mut existantes = Vec::new();
            for j in 0..(5 + tirer(40)) {
                let mut o = op(
                    j as i64 + 1,
                    1 + tirer(20) as u32,
                    -(100 + 50 * tirer(4) as i64),
                );
                if tirer(3) == 0 {
                    o.id_bancaire = Some(format!("ID{}", tirer(15)));
                    if tirer(4) != 0 {
                        o.libelle_bancaire =
                            Some(libelles[tirer(libelles.len() as u64) as usize].into());
                    }
                }
                let nom = tiers[tirer(tiers.len() as u64) as usize].to_owned();
                existantes.push((o, nom));
            }
            let lignes: Vec<_> = (0..(1 + tirer(30)))
                .map(|_| {
                    let id = match tirer(3) {
                        0 => None,
                        1 => Some(format!("ID{}", tirer(15))),
                        _ => Some(format!("auto:{}", tirer(1000))),
                    };
                    ligne(
                        1 + tirer(20) as u32,
                        -(100 + 50 * tirer(4) as i64),
                        libelles[tirer(libelles.len() as u64) as usize],
                        id.as_deref(),
                    )
                })
                .collect();
            for fenetre in [0, 3, 7] {
                let r = Reglages {
                    fenetre_jours: fenetre,
                };
                assert_eq!(
                    classer(&lignes, &existantes, r),
                    classer_naif(&lignes, &existantes, r),
                    "essai {essai}, fenêtre {fenetre}"
                );
            }
        }
    }
}

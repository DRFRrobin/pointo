//! Détection des abonnements (étape 3, tâche 3.5).
//!
//! Un abonnement est une suite de débits au même tiers, sur le même compte, de montant
//! proche, à intervalle régulier (mensuel, trimestriel ou annuel), qui n'a pas encore
//! d'échéance. Pointo le propose : l'utilisateur crée l'échéance en un clic ou l'écarte.
//!
//! Règles, volontairement prudentes pour éviter les fausses alertes (les courses au même
//! supermarché ne sont pas un abonnement) :
//! - au moins 3 paiements (2 pour un rythme annuel) ;
//! - **tous** les écarts entre paiements dans la même fourchette (mensuel : 26 à 35 jours,
//!   trimestriel : 85 à 97, annuel : 350 à 380) ;
//! - chaque montant à 10 % ou 1 € près du dernier ;
//! - toujours en cours : le dernier paiement date de moins d'une période + 15 jours.
//!
//! Les virements, les crédits et les opérations sans tiers sont ignorés.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::date::{self, Date};
use crate::echeance::{Echeance, Frequence};
use crate::ids::{CategorieId, CompteId, TiersId};
use crate::montant::Montant;
use crate::operation::Operation;

/// Rythme reconnu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rythme {
    Mensuel,
    Trimestriel,
    Annuel,
}

impl Rythme {
    /// Écart accepté entre deux paiements, en jours (bornes comprises).
    fn fourchette(self) -> (i64, i64) {
        match self {
            Rythme::Mensuel => (26, 35),
            Rythme::Trimestriel => (85, 97),
            Rythme::Annuel => (350, 380),
        }
    }

    fn paiements_minimum(self) -> usize {
        match self {
            Rythme::Annuel => 2,
            _ => 3,
        }
    }

    pub fn par_an(self) -> i64 {
        match self {
            Rythme::Mensuel => 12,
            Rythme::Trimestriel => 4,
            Rythme::Annuel => 1,
        }
    }

    pub fn frequence(self) -> Frequence {
        match self {
            Rythme::Mensuel => Frequence::MENSUELLE,
            Rythme::Trimestriel => Frequence::TRIMESTRIELLE,
            Rythme::Annuel => Frequence::ANNUELLE,
        }
    }

    fn mois(self) -> u32 {
        (12 / self.par_an()) as u32
    }
}

/// Un abonnement détecté.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Abonnement {
    pub compte_id: CompteId,
    pub tiers_id: TiersId,
    /// Catégorie du dernier paiement, si elle est simple.
    pub categorie_id: Option<CategorieId>,
    pub rythme: Rythme,
    /// Montant du dernier paiement (négatif).
    pub montant: Montant,
    pub nombre_paiements: usize,
    pub premier_paiement: Date,
    pub dernier_paiement: Date,
    /// Date attendue du prochain paiement.
    pub prochain_paiement: Date,
    /// Coût sur un an (positif) : montant × nombre de paiements par an.
    pub cout_annuel: Montant,
}

impl Abonnement {
    /// Clé stable pour écarter une proposition : « compte:tiers ».
    pub fn cle(&self) -> String {
        format!("{}:{}", self.compte_id.0, self.tiers_id.0)
    }
}

fn ecart_jours(a: Date, b: Date) -> i64 {
    (b - a).get_days().into()
}

/// Montant « proche » du montant de référence : 10 % ou 1 € (100 unités) près.
fn proche(montant: Montant, reference: Montant) -> bool {
    let (m, r) = (montant.en_centimes(), reference.en_centimes());
    let tolerance = (r.abs() / 10).max(100);
    (m - r).abs() <= tolerance
}

fn rythme_de(dates: &[Date]) -> Option<Rythme> {
    [Rythme::Mensuel, Rythme::Trimestriel, Rythme::Annuel]
        .into_iter()
        .find(|r| {
            let (min, max) = r.fourchette();
            dates.len() >= r.paiements_minimum()
                && dates
                    .windows(2)
                    .all(|w| (min..=max).contains(&ecart_jours(w[0], w[1])))
        })
}

/// Abonnements détectés au jour `aujourd_hui`, du plus cher au moins cher sur un an. Les
/// couples (compte, tiers) déjà couverts par une échéance, et les clés `ecartes`, sont omis.
pub fn detecter(
    operations: &[Operation],
    echeances: &[Echeance],
    ecartes: &HashSet<String>,
    aujourd_hui: Date,
) -> Vec<Abonnement> {
    let couverts: HashSet<(CompteId, TiersId)> = echeances
        .iter()
        .filter_map(|e| e.tiers_id.map(|t| (e.compte_id, t)))
        .collect();
    let mut groupes: BTreeMap<(CompteId, TiersId), Vec<&Operation>> = BTreeMap::new();
    for o in operations {
        let Some(tiers) = o.tiers_id else { continue };
        if o.est_virement() || o.montant.en_centimes() >= 0 || o.date > aujourd_hui {
            continue;
        }
        if couverts.contains(&(o.compte_id, tiers)) {
            continue;
        }
        groupes.entry((o.compte_id, tiers)).or_default().push(o);
    }

    let mut sortie = Vec::new();
    for ((compte_id, tiers_id), mut ops) in groupes {
        ops.sort_by_key(|o| (o.date, o.id));
        let dernier = *ops.last().expect("groupe non vide");
        // Un seul paiement par jour compte (un remboursement partiel ou un doublon ne casse
        // pas le rythme) ; on garde le dernier de chaque jour.
        ops.dedup_by_key(|o| o.date);
        if !ops.iter().all(|o| proche(o.montant, dernier.montant)) {
            continue;
        }
        let dates: Vec<Date> = ops.iter().map(|o| o.date).collect();
        let Some(rythme) = rythme_de(&dates) else {
            continue;
        };
        let Some(prochain) = date::ajouter_mois(dernier.date, rythme.mois()) else {
            continue;
        };
        // Toujours en cours : le prochain paiement n'est pas en retard de plus de 15 jours.
        if ecart_jours(prochain, aujourd_hui) > 15 {
            continue;
        }
        let abonnement = Abonnement {
            compte_id,
            tiers_id,
            categorie_id: if dernier.est_ventilee() {
                None
            } else {
                dernier.categorie_id
            },
            rythme,
            montant: dernier.montant,
            nombre_paiements: ops.len(),
            premier_paiement: dates[0],
            dernier_paiement: dernier.date,
            prochain_paiement: prochain,
            cout_annuel: Montant::centimes(-dernier.montant.en_centimes() * rythme.par_an()),
        };
        if !ecartes.contains(&abonnement.cle()) {
            sortie.push(abonnement);
        }
    }
    sortie.sort_by(|a, b| {
        b.cout_annuel
            .cmp(&a.cout_annuel)
            .then(a.tiers_id.cmp(&b.tiers_id))
    });
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::echeance::{Duree, JourEcheance, ModeEcheance};
    use crate::ids::{EcheanceId, OperationId, VirementId};

    fn d(a: i32, m: u32, j: u32) -> Date {
        date::nouvelle(a, m, j).unwrap()
    }

    fn op(id: i64, date: Date, centimes: i64, tiers: i64) -> Operation {
        let mut o = Operation::nouvelle(
            OperationId(id),
            CompteId(1),
            date,
            Montant::centimes(centimes),
        );
        o.tiers_id = Some(TiersId(tiers));
        o.categorie_id = Some(CategorieId(7));
        o
    }

    fn aucun() -> HashSet<String> {
        HashSet::new()
    }

    fn netflix() -> Vec<Operation> {
        vec![
            op(1, d(2026, 8, 5), -1_349, 1),
            op(2, d(2026, 9, 5), -1_349, 1),
            op(3, d(2026, 10, 6), -1_399, 1), // hausse de prix : reste proche
            op(4, d(2026, 11, 5), -1_399, 1),
        ]
    }

    #[test]
    fn quatre_prelevements_mensuels_donnent_un_abonnement() {
        let a = detecter(&netflix(), &[], &aucun(), d(2026, 11, 20));
        assert_eq!(a.len(), 1);
        let x = &a[0];
        assert_eq!(x.rythme, Rythme::Mensuel);
        assert_eq!(x.montant, Montant::centimes(-1_399));
        assert_eq!(x.nombre_paiements, 4);
        assert_eq!(x.prochain_paiement, d(2026, 12, 5));
        assert_eq!(x.cout_annuel, Montant::centimes(16_788));
        assert_eq!(x.categorie_id, Some(CategorieId(7)));
        assert_eq!(x.cle(), "1:1");
    }

    #[test]
    fn courses_irregulieres_ne_sont_pas_un_abonnement() {
        let ops = vec![
            op(1, d(2026, 9, 2), -4_210, 2),
            op(2, d(2026, 9, 9), -6_150, 2),
            op(3, d(2026, 10, 1), -3_890, 2),
            op(4, d(2026, 11, 2), -5_020, 2),
        ];
        assert!(detecter(&ops, &[], &aucun(), d(2026, 11, 20)).is_empty());
        // Même montant mais rythme hebdomadaire : pas retenu non plus.
        let hebdo: Vec<_> = (0..5)
            .map(|i| op(i, d(2026, 10, 1 + 7 * i as u32), -500, 3))
            .collect();
        assert!(detecter(&hebdo, &[], &aucun(), d(2026, 11, 5)).is_empty());
    }

    #[test]
    fn deux_paiements_mensuels_ne_suffisent_pas() {
        let ops = netflix()[2..].to_vec();
        assert!(detecter(&ops, &[], &aucun(), d(2026, 11, 20)).is_empty());
    }

    #[test]
    fn deja_en_echeance_ou_ecarte_ou_arrete() {
        let e = Echeance {
            id: EcheanceId(1),
            compte_id: CompteId(1),
            compte_destination: None,
            tiers_id: Some(TiersId(1)),
            categorie_id: None,
            ventilation: vec![],
            montant: Montant::centimes(-1_399),
            memo: String::new(),
            frequence: Frequence::MENSUELLE,
            jour: JourEcheance::CommeLaDateDeDebut,
            date_debut: d(2026, 12, 5),
            duree: Duree::SansFin,
            mode: ModeEcheance::Rappel,
            report_jour_ouvre: false,
        };
        assert!(detecter(&netflix(), &[e], &aucun(), d(2026, 11, 20)).is_empty());
        let ecartes: HashSet<String> = ["1:1".to_owned()].into();
        assert!(detecter(&netflix(), &[], &ecartes, d(2026, 11, 20)).is_empty());
        // Plus aucun paiement depuis le 5 novembre : arrêté au 1er février.
        assert!(detecter(&netflix(), &[], &aucun(), d(2027, 2, 1)).is_empty());
        // Mais encore proposé le 20 décembre (15 jours de retard tolérés).
        assert_eq!(
            detecter(&netflix(), &[], &aucun(), d(2026, 12, 20)).len(),
            1
        );
    }

    #[test]
    fn annuel_et_trimestriel_tries_par_cout() {
        let mut ops = vec![
            op(1, d(2025, 3, 15), -48_000, 5), // assurance annuelle
            op(2, d(2026, 3, 14), -49_500, 5),
            op(3, d(2026, 2, 10), -3_000, 6), // trimestriel
            op(4, d(2026, 5, 11), -3_000, 6),
            op(5, d(2026, 8, 10), -3_000, 6),
            op(6, d(2026, 11, 9), -3_000, 6),
        ];
        ops.extend(netflix());
        let a = detecter(&ops, &[], &aucun(), d(2026, 11, 20));
        let rythmes: Vec<_> = a.iter().map(|x| (x.tiers_id.0, x.rythme)).collect();
        assert_eq!(
            rythmes,
            vec![
                (5, Rythme::Annuel),
                (1, Rythme::Mensuel),
                (6, Rythme::Trimestriel)
            ]
        );
        assert_eq!(a[0].prochain_paiement, d(2027, 3, 14));
        assert_eq!(a[2].cout_annuel, Montant::centimes(12_000));
    }

    #[test]
    fn virements_et_credits_ignores() {
        let mut ops = netflix();
        for o in &mut ops {
            o.virement_id = Some(VirementId(1));
        }
        assert!(detecter(&ops, &[], &aucun(), d(2026, 11, 20)).is_empty());
        let credits: Vec<_> = netflix()
            .into_iter()
            .map(|o| Operation {
                montant: -o.montant,
                ..o
            })
            .collect();
        assert!(detecter(&credits, &[], &aucun(), d(2026, 11, 20)).is_empty());
    }
}

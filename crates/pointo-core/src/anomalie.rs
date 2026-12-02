//! Alertes d'anomalies (étape 3, tâche 3.6) : ce qui mérite un coup d'œil dans les opérations
//! récentes. Calcul local, sans IA.
//!
//! - **Montant inhabituel** : un débit à un tiers déjà payé au moins 3 fois auparavant, d'au
//!   moins 3 fois la médiane de ses paiements précédents et 20 € de plus.
//! - **Frais bancaires nouveaux** : une opération classée en frais bancaires dont le tiers (ou,
//!   sans tiers, le libellé bancaire) n'apparaît dans aucuns frais des 12 mois précédents.
//! - **Prélèvement en double** : deux débits du même compte, au même tiers, du même montant
//!   (20 € ou plus), à 3 jours d'écart au plus.
//! - **Échéance attendue non venue** : un rappel d'échéance en attente depuis plus de 7 jours
//!   (calculé côté stockage, voir [`echeance_en_retard`]).
//!
//! Seules les opérations des [`FENETRE_JOURS`] derniers jours sont examinées ; l'historique
//! sert de référence. Les virements sont ignorés. Chaque alerte a une clé stable pour pouvoir
//! être écartée.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::date::{self, Date};
use crate::ids::{CategorieId, CompteId, EcheanceId, OperationId, TiersId};
use crate::montant::Montant;
use crate::operation::Operation;

/// Nombre de jours examinés avant aujourd'hui.
pub const FENETRE_JOURS: i64 = 30;
/// Montant minimal (en centimes, 20 €) d'un débit pour le signaler en double.
pub const MONTANT_MINIMUM_DOUBLE: i64 = 2_000;
/// Retard au-delà duquel un rappel d'échéance non traité est signalé.
pub const RETARD_ECHEANCE_JOURS: i64 = 7;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TypeAnomalie {
    MontantInhabituel {
        operation: OperationId,
        /// Médiane des paiements précédents au même tiers (positive).
        habituel: Montant,
    },
    FraisNouveaux {
        operation: OperationId,
    },
    Double {
        premiere: OperationId,
        seconde: OperationId,
    },
    EcheanceEnRetard {
        echeance: EcheanceId,
        date: Date,
    },
}

/// Une anomalie à signaler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anomalie {
    pub genre: TypeAnomalie,
    pub compte_id: CompteId,
    pub date: Date,
    /// Montant concerné (signé, celui de l'opération ou de l'échéance).
    pub montant: Montant,
    pub tiers_id: Option<TiersId>,
}

impl Anomalie {
    /// Clé stable, pour écarter l'alerte.
    pub fn cle(&self) -> String {
        match &self.genre {
            TypeAnomalie::MontantInhabituel { operation, .. } => format!("montant:{}", operation.0),
            TypeAnomalie::FraisNouveaux { operation } => format!("frais:{}", operation.0),
            TypeAnomalie::Double { premiere, seconde } => {
                format!("double:{}-{}", premiere.0, seconde.0)
            }
            TypeAnomalie::EcheanceEnRetard { echeance, date } => {
                format!("echeance:{}:{date}", echeance.0)
            }
        }
    }
}

fn jours_entre(a: Date, b: Date) -> i64 {
    (b - a).get_days().into()
}

fn mediane(mut valeurs: Vec<i64>) -> i64 {
    valeurs.sort_unstable();
    let n = valeurs.len();
    if n % 2 == 1 {
        valeurs[n / 2]
    } else {
        (valeurs[n / 2 - 1] + valeurs[n / 2]) / 2
    }
}

fn recente(o: &Operation, aujourd_hui: Date) -> bool {
    let ecart = jours_entre(o.date, aujourd_hui);
    (0..=FENETRE_JOURS).contains(&ecart)
}

/// Le rappel d'échéance dû le `date` et toujours en attente est-il en retard ?
pub fn echeance_en_retard(date: Date, aujourd_hui: Date) -> bool {
    jours_entre(date, aujourd_hui) > RETARD_ECHEANCE_JOURS
}

/// Anomalies des opérations récentes, de la plus récente à la plus ancienne. `frais` : les
/// catégories de frais bancaires (et leurs sous-catégories). Les clés `ecartees` sont omises.
pub fn detecter(
    operations: &[Operation],
    frais: &HashSet<CategorieId>,
    ecartees: &HashSet<String>,
    aujourd_hui: Date,
) -> Vec<Anomalie> {
    let mut ops: Vec<&Operation> = operations
        .iter()
        .filter(|o| !o.est_virement() && o.date <= aujourd_hui)
        .collect();
    ops.sort_by_key(|o| (o.date, o.id));
    let mut sortie = Vec::new();

    // Montants inhabituels : paiements précédents au même tiers.
    let mut historique: HashMap<TiersId, Vec<i64>> = HashMap::new();
    for o in &ops {
        let Some(tiers) = o.tiers_id else { continue };
        let debit = -o.montant.en_centimes();
        if debit <= 0 {
            continue;
        }
        if recente(o, aujourd_hui) {
            if let Some(avant) = historique.get(&tiers).filter(|h| h.len() >= 3) {
                let habituel = mediane(avant.clone());
                if debit >= 3 * habituel && debit - habituel >= 2_000 {
                    sortie.push(Anomalie {
                        genre: TypeAnomalie::MontantInhabituel {
                            operation: o.id,
                            habituel: Montant::centimes(habituel),
                        },
                        compte_id: o.compte_id,
                        date: o.date,
                        montant: o.montant,
                        tiers_id: Some(tiers),
                    });
                }
            }
        }
        historique.entry(tiers).or_default().push(debit);
    }

    // Frais bancaires nouveaux.
    let est_frais = |o: &Operation| {
        o.parts_par_categorie()
            .iter()
            .any(|(c, m)| m.en_centimes() < 0 && c.is_some_and(|c| frais.contains(&c)))
    };
    let origine = |o: &Operation| match (o.tiers_id, &o.libelle_bancaire) {
        (Some(t), _) => Some(format!("t{}", t.0)),
        (None, Some(l)) => Some(format!("l{}", l.trim().to_lowercase())),
        (None, None) => None,
    };
    for o in ops
        .iter()
        .filter(|o| recente(o, aujourd_hui) && est_frais(o))
    {
        let Some(cle) = origine(o) else { continue };
        let Some(un_an_avant) = date::ajouter_jours(o.date, -365) else {
            continue;
        };
        let deja = ops.iter().any(|p| {
            p.date < o.date
                && p.date >= un_an_avant
                && est_frais(p)
                && origine(p).as_ref() == Some(&cle)
        });
        if !deja {
            sortie.push(Anomalie {
                genre: TypeAnomalie::FraisNouveaux { operation: o.id },
                compte_id: o.compte_id,
                date: o.date,
                montant: o.montant,
                tiers_id: o.tiers_id,
            });
        }
    }

    // Prélèvements en double.
    for (i, a) in ops.iter().enumerate() {
        // Petits achats répétés (boulangerie, café) : pas un doublon à signaler.
        if a.montant.en_centimes() > -MONTANT_MINIMUM_DOUBLE || a.tiers_id.is_none() {
            continue;
        }
        for b in &ops[i + 1..] {
            if jours_entre(a.date, b.date) > 3 {
                break;
            }
            if b.compte_id == a.compte_id
                && b.tiers_id == a.tiers_id
                && b.montant == a.montant
                && recente(b, aujourd_hui)
            {
                sortie.push(Anomalie {
                    genre: TypeAnomalie::Double {
                        premiere: a.id,
                        seconde: b.id,
                    },
                    compte_id: b.compte_id,
                    date: b.date,
                    montant: b.montant,
                    tiers_id: b.tiers_id,
                });
                break;
            }
        }
    }

    sortie.retain(|a| !ecartees.contains(&a.cle()));
    sortie.sort_by(|a, b| b.date.cmp(&a.date).then(a.cle().cmp(&b.cle())));
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(m: u32, j: u32) -> Date {
        date::nouvelle(2026, m, j).unwrap()
    }

    fn op(id: i64, date: Date, centimes: i64, tiers: Option<i64>) -> Operation {
        let mut o = Operation::nouvelle(
            OperationId(id),
            CompteId(1),
            date,
            Montant::centimes(centimes),
        );
        o.tiers_id = tiers.map(TiersId);
        o
    }

    fn rien() -> HashSet<String> {
        HashSet::new()
    }

    fn edf(montant_novembre: i64) -> Vec<Operation> {
        vec![
            op(1, d(7, 10), -8_900, Some(1)),
            op(2, d(8, 10), -9_100, Some(1)),
            op(3, d(9, 10), -8_700, Some(1)),
            op(4, d(10, 10), -9_000, Some(1)),
            op(5, d(11, 10), montant_novembre, Some(1)),
        ]
    }

    #[test]
    fn un_edf_a_trois_fois_la_moyenne_est_signale() {
        let a = detecter(&edf(-27_000), &HashSet::new(), &rien(), d(11, 20));
        assert_eq!(a.len(), 1);
        assert_eq!(
            a[0].genre,
            TypeAnomalie::MontantInhabituel {
                operation: OperationId(5),
                habituel: Montant::centimes(8_950),
            }
        );
        assert_eq!(a[0].cle(), "montant:5");
        // Un montant normal, ou une hausse de moins de trois fois, ne l'est pas.
        assert!(detecter(&edf(-12_000), &HashSet::new(), &rien(), d(11, 20)).is_empty());
        // Trop ancien (hors des 30 derniers jours).
        assert!(detecter(&edf(-27_000), &HashSet::new(), &rien(), d(12, 20)).is_empty());
        // Écarté.
        let ecartees: HashSet<String> = ["montant:5".to_owned()].into();
        assert!(detecter(&edf(-27_000), &HashSet::new(), &ecartees, d(11, 20)).is_empty());
    }

    #[test]
    fn petits_montants_et_historique_court_ignores() {
        // 3 cafés à 1,50 € puis un à 5 € : plus de 3 fois, mais moins de 20 € d'écart ; et
        // des cafés identiques à un jour d'écart ne sont pas des doublons.
        let ops = vec![
            op(1, d(11, 1), -150, Some(2)),
            op(2, d(11, 2), -150, Some(2)),
            op(3, d(11, 3), -150, Some(2)),
            op(4, d(11, 4), -500, Some(2)),
        ];
        assert!(detecter(&ops, &HashSet::new(), &rien(), d(11, 20)).is_empty());
        // Seulement 2 paiements avant : pas assez pour juger.
        let ops = vec![
            op(1, d(9, 1), -1_000, Some(3)),
            op(2, d(10, 1), -1_000, Some(3)),
            op(3, d(11, 1), -9_000, Some(3)),
        ];
        assert!(detecter(&ops, &HashSet::new(), &rien(), d(11, 20)).is_empty());
    }

    #[test]
    fn frais_bancaires_nouveaux() {
        let frais: HashSet<CategorieId> = [CategorieId(9)].into();
        let mut cotisation_2025 = op(1, date::nouvelle(2025, 12, 1).unwrap(), -2_400, None);
        cotisation_2025.libelle_bancaire = Some("COTIS CARTE".into());
        cotisation_2025.categorie_id = Some(CategorieId(9));
        let mut cotisation = op(2, d(11, 2), -2_400, None);
        cotisation.libelle_bancaire = Some("Cotis carte ".into());
        cotisation.categorie_id = Some(CategorieId(9));
        let mut commission = op(3, d(11, 5), -800, None);
        commission.libelle_bancaire = Some("COMMISSION INTERVENTION".into());
        commission.categorie_id = Some(CategorieId(9));
        let a = detecter(
            &[cotisation_2025, cotisation, commission],
            &frais,
            &rien(),
            d(11, 20),
        );
        assert_eq!(a.len(), 1);
        assert_eq!(
            a[0].genre,
            TypeAnomalie::FraisNouveaux {
                operation: OperationId(3)
            }
        );
    }

    #[test]
    fn prelevement_en_double() {
        let ops = vec![
            op(1, d(11, 3), -4_990, Some(4)),
            op(2, d(11, 5), -4_990, Some(4)),
            op(3, d(11, 12), -4_990, Some(4)), // 7 jours après : pas un doublon
            op(4, d(11, 3), -4_990, Some(5)),  // autre tiers
        ];
        let a = detecter(&ops, &HashSet::new(), &rien(), d(11, 20));
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].cle(), "double:1-2");
        let mut virements = ops.clone();
        for o in &mut virements {
            o.virement_id = Some(crate::ids::VirementId(1));
        }
        assert!(detecter(&virements, &HashSet::new(), &rien(), d(11, 20)).is_empty());
    }

    #[test]
    fn retard_d_echeance() {
        assert!(!echeance_en_retard(d(11, 10), d(11, 17)));
        assert!(echeance_en_retard(d(11, 10), d(11, 18)));
        let a = Anomalie {
            genre: TypeAnomalie::EcheanceEnRetard {
                echeance: EcheanceId(3),
                date: d(11, 10),
            },
            compte_id: CompteId(1),
            date: d(11, 10),
            montant: Montant::centimes(-75_000),
            tiers_id: None,
        };
        assert_eq!(a.cle(), "echeance:3:2026-11-10");
    }
}

//! Prévisionnel (étape 3, tâche 3.7) : solde projeté jour par jour sur 3, 6 ou 12 mois.
//!
//! Trois sortes de mouvements prévus entrent dans la projection :
//! - les opérations déjà saisies à une date future ;
//! - les occurrences des échéances pas encore créées (une occurrence en retard compte
//!   aujourd'hui : elle est toujours attendue) ;
//! - si on le demande, ce qui reste à dépenser des budgets, réparti jour par jour sur la
//!   période du budget. Ce qui est déjà engagé dans la catégorie (dépenses de la période,
//!   opérations futures, échéances prévues) est retiré du budget, pour ne rien compter deux
//!   fois. Le report d'un mois sur l'autre n'est pas projeté : chaque période futur repart du
//!   montant saisi.
//!
//! Le calcul part du solde à la date du jour (opérations jusqu'à aujourd'hui inclus).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::budget::{depenses_cumulees, Budget, PeriodeBudget};
use crate::categorie::Categorie;
use crate::date::{self, Date};
use crate::ids::{CategorieId, CompteId};
use crate::montant::Montant;
use crate::operation::Operation;

/// Horizons proposés, en mois.
pub const HORIZONS_MOIS: [u32; 3] = [3, 6, 12];

/// D'où vient un mouvement prévu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origine {
    /// Opération déjà saisie à une date future.
    Operation,
    /// Occurrence d'une échéance.
    Echeance,
    /// Dépense prévue d'après un budget.
    Budget,
}

/// Un mouvement prévu sur un compte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mouvement {
    pub date: Date,
    pub compte_id: CompteId,
    pub montant: Montant,
    pub origine: Origine,
}

/// Solde prévu un jour donné.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointPrevu {
    pub date: Date,
    pub solde: Montant,
}

/// Dernier jour de l'horizon : `mois` mois après aujourd'hui.
pub fn fin_horizon(aujourd_hui: Date, mois: u32) -> Option<Date> {
    date::ajouter_mois(aujourd_hui, mois)
}

/// Solde prévu chaque jour d'`aujourd_hui` à `fin` inclus. Le point du jour comprend les
/// mouvements datés d'aujourd'hui ou avant (échéances en retard) ; ceux après `fin` sont
/// ignorés.
pub fn courbe<'a>(
    solde_du_jour: Montant,
    mouvements: impl IntoIterator<Item = &'a Mouvement>,
    aujourd_hui: Date,
    fin: Date,
) -> Vec<PointPrevu> {
    let mut par_jour: BTreeMap<Date, Montant> = BTreeMap::new();
    for m in mouvements {
        if m.date <= fin {
            *par_jour
                .entry(m.date.max(aujourd_hui))
                .or_insert(Montant::ZERO) += m.montant;
        }
    }
    let mut points = Vec::new();
    let mut solde = solde_du_jour;
    let mut jour = aujourd_hui;
    while jour <= fin {
        if let Some(m) = par_jour.get(&jour) {
            solde += *m;
        }
        points.push(PointPrevu { date: jour, solde });
        let Some(suivant) = date::ajouter_jours(jour, 1) else {
            break;
        };
        jour = suivant;
    }
    points
}

/// Point le plus bas d'une courbe (le premier en cas d'égalité).
pub fn point_bas(points: &[PointPrevu]) -> Option<PointPrevu> {
    points
        .iter()
        .copied()
        .reduce(|bas, p| if p.solde < bas.solde { p } else { bas })
}

/// Répartit `montant` à parts égales, au centime près, sur les jours de `du` à `au` inclus ;
/// les centimes restants vont aux premiers jours.
fn repartir(montant: Montant, du: Date, au: Date) -> Vec<(Date, Montant)> {
    let jours = date::jours_entre(du, au) + 1;
    if jours <= 0 {
        return Vec::new();
    }
    let total = montant.en_centimes();
    let (part, reste) = (total / jours, total % jours);
    let mut parts = Vec::new();
    let mut jour = du;
    for i in 0..jours {
        let centimes = part + if i < reste.abs() { reste.signum() } else { 0 };
        if centimes != 0 {
            parts.push((jour, Montant::centimes(centimes)));
        }
        let Some(suivant) = date::ajouter_jours(jour, 1) else {
            break;
        };
        jour = suivant;
    }
    parts
}

/// Bornes de la période d'un budget qui contient `jour`.
fn periode_contenant(periode: PeriodeBudget, jour: Date) -> Option<(Date, Date)> {
    let debut = match periode {
        PeriodeBudget::Mensuel => date::avec_jour(jour, 1)?,
        PeriodeBudget::Annuel => date::nouvelle(date::annee(jour), 1, 1)?,
    };
    let fin = match periode {
        PeriodeBudget::Mensuel => date::dernier_du_mois(debut),
        PeriodeBudget::Annuel => date::nouvelle(date::annee(jour), 12, 31)?,
    };
    Some((debut, fin))
}

/// Dépenses prévues d'après les budgets, de demain à `fin` : pour chaque période de chaque
/// budget, le montant pas encore engagé, réparti sur les jours qui restent de la période.
///
/// `engagees` réunit tout ce qui compte déjà contre les budgets : les opérations saisies
/// (passées et futures) et les occurrences d'échéance prévues, sous forme d'opérations.
/// Quand une catégorie et l'une de ses sous-catégories ont toutes deux un budget de même
/// période, la part prévue pour la sous-catégorie est retirée de celle du parent.
///
/// Renvoie des montants négatifs (des dépenses), par jour et par catégorie budgétée.
pub fn depenses_budgetees(
    budgets: &[Budget],
    categories: &[Categorie],
    engagees: &[Operation],
    aujourd_hui: Date,
    fin: Date,
) -> Vec<(Date, CategorieId, Montant)> {
    let Some(demain) = date::ajouter_jours(aujourd_hui, 1) else {
        return Vec::new();
    };
    let parents: HashMap<CategorieId, Option<CategorieId>> =
        categories.iter().map(|c| (c.id, c.parent_id)).collect();
    let est_sous_categorie = |c: CategorieId| matches!(parents.get(&c), Some(Some(_)));
    // Sous-catégories d'abord : leur part prévue est retirée de celle du parent.
    let mut ordre: Vec<&Budget> = budgets.iter().collect();
    ordre.sort_by_key(|b| !est_sous_categorie(b.categorie));

    let mut depenses = Vec::new();
    // Part prévue de chaque sous-catégorie, par (parent, période, début de période).
    let mut prevu_enfants: HashMap<(CategorieId, PeriodeBudget, Date), Montant> = HashMap::new();
    for b in ordre {
        let mut jour = demain;
        while jour <= fin {
            let Some((debut, fin_periode)) = periode_contenant(b.periode, jour) else {
                break;
            };
            let engage = depenses_cumulees(engagees, categories, debut, fin_periode)
                .get(&b.categorie)
                .copied()
                .unwrap_or(Montant::ZERO);
            let enfants = prevu_enfants
                .get(&(b.categorie, b.periode, debut))
                .copied()
                .unwrap_or(Montant::ZERO);
            let reste = b.montant - engage - enfants;
            if reste.est_credit() {
                if let Some(Some(parent)) = parents.get(&b.categorie) {
                    *prevu_enfants
                        .entry((*parent, b.periode, debut))
                        .or_insert(Montant::ZERO) += reste;
                }
                for (d, m) in repartir(reste, jour, fin_periode) {
                    if d <= fin {
                        depenses.push((d, b.categorie, -m));
                    }
                }
            }
            let Some(suivant) = date::ajouter_jours(fin_periode, 1) else {
                break;
            };
            jour = suivant;
        }
    }
    depenses.sort_by_key(|(d, c, _)| (*d, *c));
    depenses
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorie::NatureCategorie;
    use crate::echeance::{Duree, Echeance, Frequence, JourEcheance, ModeEcheance};
    use crate::ids::{EcheanceId, OperationId};

    fn d(m: u32, j: u32) -> Date {
        date::nouvelle(2026, m, j).unwrap()
    }

    fn echeance(montant: i64, debut: Date) -> Echeance {
        Echeance {
            id: EcheanceId(1),
            compte_id: CompteId(1),
            compte_destination: None,
            tiers_id: None,
            categorie_id: None,
            ventilation: vec![],
            montant: Montant::centimes(montant),
            memo: String::new(),
            frequence: Frequence::MENSUELLE,
            jour: JourEcheance::CommeLaDateDeDebut,
            date_debut: debut,
            duree: Duree::SansFin,
            mode: ModeEcheance::Automatique,
            report_jour_ouvre: false,
        }
    }

    fn mouvements(e: &Echeance, du: Date, au: Date) -> Vec<Mouvement> {
        e.occurrences_entre(du, au)
            .unwrap()
            .into_iter()
            .map(|date| Mouvement {
                date,
                compte_id: e.compte_id,
                montant: e.montant,
                origine: Origine::Echeance,
            })
            .collect()
    }

    fn categorie(id: i64, parent: Option<i64>) -> Categorie {
        Categorie {
            id: CategorieId(id),
            parent_id: parent.map(CategorieId),
            nom: format!("c{id}"),
            nature: NatureCategorie::Depense,
        }
    }

    #[test]
    fn loyer_et_salaire_sur_trois_mois() {
        let aujourd_hui = d(9, 15);
        let fin = fin_horizon(aujourd_hui, 3).unwrap();
        assert_eq!(fin, d(12, 15));
        let loyer = echeance(-75_000, d(1, 5));
        let salaire = echeance(250_000, d(1, 28));
        let mut prevus = mouvements(&loyer, d(9, 16), fin);
        prevus.extend(mouvements(&salaire, d(9, 16), fin));
        // Loyers : 5 octobre, 5 novembre, 5 décembre ; salaires : 28 septembre, octobre,
        // novembre.
        assert_eq!(prevus.len(), 6);

        let points = courbe(Montant::centimes(120_000), &prevus, aujourd_hui, fin);
        assert_eq!(points.len(), 92);
        assert_eq!(points[0].date, aujourd_hui);
        assert_eq!(points[0].solde, Montant::centimes(120_000));
        let solde_le = |j: Date| points.iter().find(|p| p.date == j).unwrap().solde;
        assert_eq!(solde_le(d(9, 27)), Montant::centimes(120_000));
        assert_eq!(solde_le(d(9, 28)), Montant::centimes(370_000));
        assert_eq!(solde_le(d(10, 5)), Montant::centimes(295_000));
        assert_eq!(
            points.last().unwrap().solde,
            Montant::centimes(120_000 + 3 * 250_000 - 3 * 75_000)
        );
        let bas = point_bas(&points).unwrap();
        assert_eq!(bas.date, aujourd_hui);
    }

    #[test]
    fn echeance_en_retard_et_mouvement_au_dela_de_l_horizon() {
        let aujourd_hui = d(9, 15);
        let m = |date, centimes| Mouvement {
            date,
            compte_id: CompteId(1),
            montant: Montant::centimes(centimes),
            origine: Origine::Echeance,
        };
        let prevus = [
            m(d(9, 10), -5_000),
            m(d(9, 20), -1_000),
            m(d(10, 1), -9_999),
        ];
        let points = courbe(Montant::centimes(10_000), &prevus, aujourd_hui, d(9, 30));
        assert_eq!(points[0].solde, Montant::centimes(5_000));
        assert_eq!(points.last().unwrap().solde, Montant::centimes(4_000));
        assert_eq!(point_bas(&points).unwrap().date, d(9, 20));
    }

    #[test]
    fn repartition_au_centime() {
        let parts = repartir(Montant::centimes(1_000), d(9, 1), d(9, 3));
        let total: i64 = parts.iter().map(|(_, m)| m.en_centimes()).sum();
        assert_eq!(total, 1_000);
        assert_eq!(parts[0].1, Montant::centimes(334));
        assert_eq!(parts[2].1, Montant::centimes(333));
    }

    #[test]
    fn budget_mensuel_moins_ce_qui_est_engage() {
        let cats = [categorie(1, None)];
        let budgets = [Budget::mensuel(CategorieId(1), Montant::centimes(30_000))];
        // 100 € déjà dépensés en septembre, une échéance de 50 € le 25 septembre.
        let mut courses = Operation::nouvelle(
            OperationId(1),
            CompteId(1),
            d(9, 3),
            Montant::centimes(-10_000),
        );
        courses.categorie_id = Some(CategorieId(1));
        let mut prevue = courses.clone();
        prevue.date = d(9, 25);
        prevue.montant = Montant::centimes(-5_000);
        let depenses = depenses_budgetees(&budgets, &cats, &[courses, prevue], d(9, 15), d(10, 31));
        let total_mois = |m| -> i64 {
            depenses
                .iter()
                .filter(|(j, _, _)| date::mois(*j) == m)
                .map(|(_, _, x)| x.en_centimes())
                .sum()
        };
        // Septembre : 300 − 100 − 50 = 150 € sur les 15 jours restants ; octobre : 300 €.
        assert_eq!(total_mois(9), -15_000);
        assert_eq!(total_mois(10), -30_000);
        assert_eq!(depenses[0].0, d(9, 16));
        assert_eq!(depenses[0].2, Montant::centimes(-1_000));
    }

    #[test]
    fn budget_depasse_ne_prevoit_rien_et_horizon_tronque() {
        let cats = [categorie(1, None)];
        let budgets = [Budget::mensuel(CategorieId(1), Montant::centimes(10_000))];
        let mut o = Operation::nouvelle(
            OperationId(1),
            CompteId(1),
            d(9, 2),
            Montant::centimes(-12_000),
        );
        o.categorie_id = Some(CategorieId(1));
        let depenses = depenses_budgetees(&budgets, &cats, &[o], d(9, 15), d(10, 10));
        assert!(depenses.iter().all(|(j, _, _)| date::mois(*j) == 10));
        assert!(depenses.iter().all(|(j, _, _)| *j <= d(10, 10)));
        // Dix jours sur trente et un d'octobre.
        let total: i64 = depenses.iter().map(|(_, _, m)| m.en_centimes()).sum();
        assert_eq!(total, -(10 * 323));
    }

    #[test]
    fn sous_categorie_budgetee_retiree_du_parent() {
        let cats = [categorie(1, None), categorie(2, Some(1))];
        let budgets = [
            Budget::mensuel(CategorieId(1), Montant::centimes(50_000)),
            Budget::mensuel(CategorieId(2), Montant::centimes(10_000)),
        ];
        let depenses = depenses_budgetees(&budgets, &cats, &[], d(9, 30), d(10, 31));
        let par_categorie = |c| -> i64 {
            depenses
                .iter()
                .filter(|(_, x, _)| *x == CategorieId(c))
                .map(|(_, _, m)| m.en_centimes())
                .sum()
        };
        assert_eq!(par_categorie(2), -10_000);
        assert_eq!(par_categorie(1), -40_000);
    }

    #[test]
    fn budget_annuel_reparti_sur_le_reste_de_l_annee() {
        let cats = [categorie(1, None)];
        let budgets = [Budget {
            categorie: CategorieId(1),
            montant: Montant::centimes(120_000),
            periode: PeriodeBudget::Annuel,
            report: false,
        }];
        let mut vacances = Operation::nouvelle(
            OperationId(1),
            CompteId(1),
            d(7, 10),
            Montant::centimes(-90_000),
        );
        vacances.categorie_id = Some(CategorieId(1));
        let depenses = depenses_budgetees(&budgets, &cats, &[vacances], d(12, 1), d(12, 31));
        let total: i64 = depenses.iter().map(|(_, _, m)| m.en_centimes()).sum();
        assert_eq!(total, -30_000);
        assert_eq!(depenses.len(), 30);
    }
}

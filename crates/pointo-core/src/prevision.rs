//! Prévision du solde d'un compte, jour par jour (« Prévision de solde » de l'Accueil et du
//! registre). Le point de départ est le solde actuel ; chaque jour ajoute les opérations déjà
//! saisies à cette date et les échéances attendues. Calcul pur, sans base ni interface.
//!
//! Le rapport « Prévision de trésorerie » peut aussi compter les budgets (étape 3, tâche
//! 3.7) : ce qui reste à dépenser de chaque budget est réparti jour par jour sur la période du
//! budget. Ce qui est déjà engagé dans la catégorie (dépenses de la période, opérations
//! futures, échéances prévues) est retiré du budget, pour ne rien compter deux fois. Le report
//! d'un mois sur l'autre n'est pas projeté : chaque période future repart du montant saisi.

use std::collections::HashMap;

use serde::Serialize;

use crate::budget::{depenses_cumulees, Budget, PeriodeBudget};
use crate::categorie::Categorie;
use crate::date::{self, Date};
use crate::ids::CategorieId;
use crate::montant::Montant;
use crate::operation::Operation;

/// Un mouvement attendu : opération future déjà saisie, ou occurrence d'échéance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mouvement {
    pub date: Date,
    pub montant: Montant,
}

/// Solde prévu au soir d'un jour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PointPrevision {
    pub date: Date,
    pub solde: Montant,
}

/// Courbe de prévision sur `jours` jours après `aujourd_hui` (aujourd'hui compris en premier
/// point, soit `jours + 1` points). Un mouvement daté d'aujourd'hui ou avant (rappel en
/// retard) pèse sur le premier point : il reste à payer.
pub fn courbe(
    solde_actuel: Montant,
    aujourd_hui: Date,
    mouvements: &[Mouvement],
    jours: i64,
) -> Vec<PointPrevision> {
    let mut tries: Vec<Mouvement> = mouvements.to_vec();
    tries.sort_by_key(|m| m.date);
    let mut solde = solde_actuel;
    let mut suivant = 0;
    let mut points = Vec::new();
    for n in 0..=jours.max(0) {
        let Some(jour) = date::ajouter_jours(aujourd_hui, n) else {
            break;
        };
        while suivant < tries.len() && tries[suivant].date <= jour {
            solde += tries[suivant].montant;
            suivant += 1;
        }
        points.push(PointPrevision { date: jour, solde });
    }
    points
}

/// Point le plus bas d'une courbe (le premier en cas d'égalité) : le moment à surveiller.
pub fn point_bas(points: &[PointPrevision]) -> Option<PointPrevision> {
    points
        .iter()
        .copied()
        .reduce(|bas, p| if p.solde < bas.solde { p } else { bas })
}

/// Solde prévu à une date donnée (dernier point à cette date ou avant).
pub fn solde_au(points: &[PointPrevision], jour: Date) -> Option<Montant> {
    points
        .iter()
        .take_while(|p| p.date <= jour)
        .last()
        .map(|p| p.solde)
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
    use crate::ids::{CompteId, EcheanceId, OperationId};

    fn categorie(id: i64, parent: Option<i64>) -> Categorie {
        Categorie {
            id: CategorieId(id),
            parent_id: parent.map(CategorieId),
            nom: format!("c{id}"),
            nature: NatureCategorie::Depense,
        }
    }

    fn mensuelle(montant: i64, debut: Date) -> Echeance {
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

    #[test]
    fn loyer_et_salaire_sur_trois_mois() {
        let dm = |m, j| date::nouvelle(2026, m, j).unwrap();
        let aujourd_hui = dm(9, 15);
        let fin = dm(12, 15);
        let jours = date::jours_entre(aujourd_hui, fin);
        let mut prevus = Vec::new();
        for e in [mensuelle(-75_000, dm(1, 5)), mensuelle(250_000, dm(1, 28))] {
            for date in e.occurrences_entre(dm(9, 16), fin).unwrap() {
                prevus.push(Mouvement {
                    date,
                    montant: e.montant,
                });
            }
        }
        // Loyers les 5 octobre, novembre et décembre ; salaires les 28 septembre, octobre et
        // novembre.
        assert_eq!(prevus.len(), 6);
        let pts = courbe(Montant::centimes(120_000), aujourd_hui, &prevus, jours);
        assert_eq!(pts.len(), 92);
        assert_eq!(solde_au(&pts, dm(9, 27)), Some(Montant::centimes(120_000)));
        assert_eq!(solde_au(&pts, dm(9, 28)), Some(Montant::centimes(370_000)));
        assert_eq!(solde_au(&pts, dm(10, 5)), Some(Montant::centimes(295_000)));
        assert_eq!(
            pts.last().unwrap().solde,
            Montant::centimes(120_000 + 3 * 250_000 - 3 * 75_000)
        );
    }

    fn d(j: u32) -> Date {
        date::nouvelle(2026, 12, j).unwrap()
    }

    fn m(jour: u32, centimes: i64) -> Mouvement {
        Mouvement {
            date: d(jour),
            montant: Montant::centimes(centimes),
        }
    }

    #[test]
    fn courbe_jour_par_jour() {
        let pts = courbe(
            Montant::centimes(100_000),
            d(1),
            &[m(5, -72_000), m(3, -1_000), m(6, 210_500)],
            6,
        );
        assert_eq!(pts.len(), 7);
        assert_eq!(pts[0].solde, Montant::centimes(100_000));
        assert_eq!(pts[2].solde, Montant::centimes(99_000)); // le 3
        assert_eq!(pts[4].solde, Montant::centimes(27_000)); // le 5, après le loyer
        assert_eq!(pts[5].solde, Montant::centimes(237_500)); // le 6, salaire
        let bas = point_bas(&pts).unwrap();
        assert_eq!((bas.date, bas.solde), (d(5), Montant::centimes(27_000)));
        assert_eq!(solde_au(&pts, d(4)), Some(Montant::centimes(99_000)));
    }

    #[test]
    fn rappel_en_retard_compte_des_aujourd_hui() {
        let retard = Mouvement {
            date: date::nouvelle(2026, 11, 28).unwrap(),
            montant: Montant::centimes(-6_800),
        };
        let pts = courbe(Montant::centimes(10_000), d(1), &[retard], 2);
        assert_eq!(pts[0].solde, Montant::centimes(3_200));
        assert_eq!(pts[2].solde, Montant::centimes(3_200));
    }

    #[test]
    fn sans_mouvement_la_courbe_est_plate() {
        let pts = courbe(Montant::centimes(-500), d(1), &[], 3);
        assert!(pts.iter().all(|p| p.solde == Montant::centimes(-500)));
        assert_eq!(point_bas(&pts).unwrap().date, d(1));
    }

    fn dm(m: u32, j: u32) -> Date {
        date::nouvelle(2026, m, j).unwrap()
    }

    #[test]
    fn repartition_au_centime() {
        let parts = repartir(Montant::centimes(1_000), dm(9, 1), dm(9, 3));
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
            dm(9, 3),
            Montant::centimes(-10_000),
        );
        courses.categorie_id = Some(CategorieId(1));
        let mut prevue = courses.clone();
        prevue.date = dm(9, 25);
        prevue.montant = Montant::centimes(-5_000);
        let depenses =
            depenses_budgetees(&budgets, &cats, &[courses, prevue], dm(9, 15), dm(10, 31));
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
        assert_eq!(depenses[0].0, dm(9, 16));
        assert_eq!(depenses[0].2, Montant::centimes(-1_000));
    }

    #[test]
    fn budget_depasse_ne_prevoit_rien_et_horizon_tronque() {
        let cats = [categorie(1, None)];
        let budgets = [Budget::mensuel(CategorieId(1), Montant::centimes(10_000))];
        let mut o = Operation::nouvelle(
            OperationId(1),
            CompteId(1),
            dm(9, 2),
            Montant::centimes(-12_000),
        );
        o.categorie_id = Some(CategorieId(1));
        let depenses = depenses_budgetees(&budgets, &cats, &[o], dm(9, 15), dm(10, 10));
        assert!(depenses.iter().all(|(j, _, _)| date::mois(*j) == 10));
        assert!(depenses.iter().all(|(j, _, _)| *j <= dm(10, 10)));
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
        let depenses = depenses_budgetees(&budgets, &cats, &[], dm(9, 30), dm(10, 31));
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
            dm(7, 10),
            Montant::centimes(-90_000),
        );
        vacances.categorie_id = Some(CategorieId(1));
        let depenses = depenses_budgetees(&budgets, &cats, &[vacances], dm(12, 1), dm(12, 31));
        let total: i64 = depenses.iter().map(|(_, _, m)| m.en_centimes()).sum();
        assert_eq!(total, -30_000);
        assert_eq!(depenses.len(), 30);
    }
}

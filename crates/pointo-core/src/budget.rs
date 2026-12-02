//! Budgets par catégorie de dépense (étape 3, F-69 à F-72).
//!
//! Un budget fixe ce qu'on s'autorise à dépenser dans une catégorie, chaque mois ou sur
//! l'année civile. Le réalisé d'une catégorie de premier niveau comprend celui de ses
//! sous-catégories : un budget « Alimentation » suit aussi « Alimentation : Supermarché ».
//! Comme pour le récapitulatif, les virements sont exclus et une opération ventilée compte
//! pour sa part dans chaque catégorie ; un remboursement (montant positif dans une catégorie
//! de dépense) diminue le réalisé.
//!
//! **Report** (budget mensuel seulement) : ce qui reste d'un mois s'ajoute au suivant, un
//! dépassement s'en retire. Le report court depuis janvier et repart de zéro chaque année.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::categorie::Categorie;
use crate::date::{self, Date};
use crate::ids::CategorieId;
use crate::montant::Montant;
use crate::operation::Operation;
use crate::solde::totaux_par_categorie;

/// À partir de ce pourcentage du budget consommé, le budget est « bientôt atteint ».
pub const SEUIL_ALERTE_POURCENT: i64 = 80;

/// Période d'un budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PeriodeBudget {
    /// Montant par mois.
    #[default]
    Mensuel,
    /// Montant pour l'année civile (vacances, impôts, cadeaux…).
    Annuel,
}

impl PeriodeBudget {
    pub fn code(self) -> &'static str {
        match self {
            PeriodeBudget::Mensuel => "mensuel",
            PeriodeBudget::Annuel => "annuel",
        }
    }

    pub fn depuis_code(code: &str) -> Option<Self> {
        match code {
            "mensuel" => Some(PeriodeBudget::Mensuel),
            "annuel" => Some(PeriodeBudget::Annuel),
            _ => None,
        }
    }
}

/// Budget d'une catégorie (montant positif, dans la devise des comptes suivis).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    pub categorie: CategorieId,
    /// Par mois ou par an selon `periode`.
    pub montant: Montant,
    pub periode: PeriodeBudget,
    /// Reporter le reste (ou le dépassement) d'un mois sur le suivant. Sans effet sur un
    /// budget annuel.
    pub report: bool,
}

impl Budget {
    /// Budget mensuel sans report.
    pub fn mensuel(categorie: CategorieId, montant: Montant) -> Self {
        Budget {
            categorie,
            montant,
            periode: PeriodeBudget::Mensuel,
            report: false,
        }
    }
}

/// Où en est un budget sur la période.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatBudget {
    /// Moins de [`SEUIL_ALERTE_POURCENT`] % consommé.
    DansLeBudget,
    /// Entre [`SEUIL_ALERTE_POURCENT`] % et 100 % compris.
    BientotAtteint,
    /// Plus que le budget.
    Depasse,
}

/// Suivi d'un budget pour un mois donné : le mois lui-même (budget mensuel) ou l'année
/// jusqu'à la fin de ce mois (budget annuel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiviBudget {
    pub categorie: CategorieId,
    pub periode: PeriodeBudget,
    /// Montant saisi (par mois ou par an).
    pub montant: Montant,
    /// Reste reporté des mois précédents de l'année (négatif après un dépassement) ; zéro
    /// sans report.
    pub report: Montant,
    /// Disponible sur la période : `montant + report`.
    pub budget: Montant,
    /// Dépensé (positif) ; négatif si les remboursements dépassent les dépenses.
    pub realise: Montant,
    /// `budget - realise` : négatif en cas de dépassement.
    pub reste: Montant,
    /// Part du budget consommée, en pour cent entiers (arrondi inférieur, 0 si négatif).
    pub pourcent: i64,
    pub etat: EtatBudget,
}

/// Catégorie à laquelle une catégorie est rattachée pour les budgets : elle-même, et aussi
/// sa catégorie parente si c'en est une sous-catégorie.
fn rattachements(categories: &[Categorie]) -> HashMap<CategorieId, Option<CategorieId>> {
    categories.iter().map(|c| (c.id, c.parent_id)).collect()
}

/// Dépenses (positives) par catégorie sur `[debut, fin]`, une sous-catégorie comptant aussi
/// dans sa catégorie parente. Les opérations sans catégorie sont ignorées.
pub fn depenses_cumulees(
    operations: &[Operation],
    categories: &[Categorie],
    debut: Date,
    fin: Date,
) -> BTreeMap<CategorieId, Montant> {
    let parents = rattachements(categories);
    let totaux = totaux_par_categorie(
        operations
            .iter()
            .filter(|o| o.date >= debut && o.date <= fin),
    );
    let mut cumul: BTreeMap<CategorieId, Montant> = BTreeMap::new();
    for (categorie, total) in totaux {
        let Some(categorie) = categorie else { continue };
        let depense = -total;
        *cumul.entry(categorie).or_insert(Montant::ZERO) += depense;
        if let Some(Some(parent)) = parents.get(&categorie) {
            *cumul.entry(*parent).or_insert(Montant::ZERO) += depense;
        }
    }
    cumul
}

/// État d'un budget d'après son montant et le réalisé.
pub fn etat(budget: Montant, realise: Montant) -> (i64, EtatBudget) {
    let b = budget.en_centimes();
    let r = realise.en_centimes();
    let pourcent = if b <= 0 {
        if r > 0 {
            100
        } else {
            0
        }
    } else {
        (r.max(0) * 100) / b
    };
    let etat = if r > b {
        EtatBudget::Depasse
    } else if b > 0 && r * 100 >= b * SEUIL_ALERTE_POURCENT {
        EtatBudget::BientotAtteint
    } else {
        EtatBudget::DansLeBudget
    };
    (pourcent, etat)
}

/// Premier et dernier jour du mois, `None` si invalide.
fn mois_bornes(annee: i32, mois: u32) -> Option<(Date, Date)> {
    let debut = date::nouvelle(annee, mois, 1)?;
    Some((debut, date::dernier_du_mois(debut)))
}

/// Suivi de chaque budget pour le mois (`annee`, `mois`), dans l'ordre des budgets reçus.
/// Un mois invalide donne une liste vide.
pub fn suivre_budgets(
    budgets: &[Budget],
    categories: &[Categorie],
    operations: &[Operation],
    annee: i32,
    mois: u32,
) -> Vec<SuiviBudget> {
    let (Some((debut, fin)), Some((janvier, _))) =
        (mois_bornes(annee, mois), mois_bornes(annee, 1))
    else {
        return Vec::new();
    };
    let du_mois = depenses_cumulees(operations, categories, debut, fin);
    let de_l_annee = depenses_cumulees(operations, categories, janvier, fin);
    // Avant le mois : de janvier à la veille du premier du mois (vide en janvier).
    let avant = match debut.yesterday() {
        Ok(veille) if mois > 1 => depenses_cumulees(operations, categories, janvier, veille),
        _ => BTreeMap::new(),
    };
    let lire = |m: &BTreeMap<CategorieId, Montant>, c| m.get(&c).copied().unwrap_or(Montant::ZERO);
    budgets
        .iter()
        .map(|b| {
            let (report, realise) = match b.periode {
                PeriodeBudget::Annuel => (Montant::ZERO, lire(&de_l_annee, b.categorie)),
                PeriodeBudget::Mensuel if b.report => {
                    let prevu_avant =
                        Montant::centimes(b.montant.en_centimes() * i64::from(mois - 1));
                    (
                        prevu_avant - lire(&avant, b.categorie),
                        lire(&du_mois, b.categorie),
                    )
                }
                PeriodeBudget::Mensuel => (Montant::ZERO, lire(&du_mois, b.categorie)),
            };
            let budget = b.montant + report;
            let (pourcent, etat) = etat(budget, realise);
            SuiviBudget {
                categorie: b.categorie,
                periode: b.periode,
                montant: b.montant,
                report,
                budget,
                realise,
                reste: budget - realise,
                pourcent,
                etat,
            }
        })
        .collect()
}

/// Avance tolérée sur le rythme de la période, en points de pourcentage, avant de signaler
/// un budget.
pub const AVANCE_TOLEREE_POINTS: i64 = 15;

/// Pourquoi un budget est signalé sur l'Accueil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotifAlerte {
    /// Le budget est dépassé.
    Depasse,
    /// Au moins [`SEUIL_ALERTE_POURCENT`] % du budget est consommé.
    BientotAtteint,
    /// La dépense va plus vite que la période (le mois, ou l'année pour un budget annuel) :
    /// consommé en avance d'au moins [`AVANCE_TOLEREE_POINTS`] points sur la part écoulée.
    EnAvance,
}

/// Un budget à signaler, avec la dépense attendue à ce jour au rythme d'une période régulière.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlerteBudget {
    pub suivi: SuiviBudget,
    pub motif: MotifAlerte,
    /// Budget × part de la période écoulée.
    pub attendu_a_ce_jour: Montant,
}

/// Part du mois écoulée le jour `jour` (1 à 31) d'un mois de `jours_du_mois` jours, en pour
/// cent entiers : 100 le dernier jour.
pub fn part_ecoulee(jour: u32, jours_du_mois: u32) -> i64 {
    if jours_du_mois == 0 {
        return 100;
    }
    i64::from(jour.min(jours_du_mois)) * 100 / i64::from(jours_du_mois)
}

/// (jours écoulés, jours de la période) au jour `aujourd_hui`, fin de journée comprise.
fn avancement(periode: PeriodeBudget, aujourd_hui: Date) -> (i64, i64) {
    match periode {
        PeriodeBudget::Mensuel => (
            i64::from(aujourd_hui.day()),
            i64::from(aujourd_hui.days_in_month()),
        ),
        PeriodeBudget::Annuel => (
            i64::from(aujourd_hui.day_of_year()),
            i64::from(aujourd_hui.days_in_year()),
        ),
    }
}

/// Budgets à signaler au jour `aujourd_hui` (dépassés, bientôt atteints, ou en avance sur le
/// rythme du mois ou de l'année), du plus consommé au moins consommé. Les suivis doivent
/// porter sur le mois de `aujourd_hui`.
pub fn alertes(suivis: &[SuiviBudget], aujourd_hui: Date) -> Vec<AlerteBudget> {
    let mut sortie: Vec<AlerteBudget> = suivis
        .iter()
        .filter_map(|s| {
            let (fait, total) = avancement(s.periode, aujourd_hui);
            let ecoule = fait * 100 / total.max(1);
            let motif = match s.etat {
                EtatBudget::Depasse => MotifAlerte::Depasse,
                EtatBudget::BientotAtteint => MotifAlerte::BientotAtteint,
                EtatBudget::DansLeBudget if s.pourcent >= ecoule + AVANCE_TOLEREE_POINTS => {
                    MotifAlerte::EnAvance
                }
                EtatBudget::DansLeBudget => return None,
            };
            let attendu = s.budget.en_centimes().max(0) * fait / total.max(1);
            Some(AlerteBudget {
                suivi: *s,
                motif,
                attendu_a_ce_jour: Montant::centimes(attendu),
            })
        })
        .collect();
    sortie.sort_by(|a, b| {
        b.suivi
            .pourcent
            .cmp(&a.suivi.pourcent)
            .then(a.suivi.categorie.cmp(&b.suivi.categorie))
    });
    sortie
}

/// Un mois du bilan annuel d'un budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoisBilan {
    pub mois: u32,
    pub suivi: SuiviBudget,
}

/// Bilan de l'année d'un budget mensuel : le suivi de chaque mois de janvier à `jusqu_a`
/// (report compris). Pour un budget annuel, chaque mois donne le cumul depuis janvier.
pub fn bilan_annuel(
    budget: &Budget,
    categories: &[Categorie],
    operations: &[Operation],
    annee: i32,
    jusqu_a: u32,
) -> Vec<MoisBilan> {
    (1..=jusqu_a.min(12))
        .filter_map(|mois| {
            suivre_budgets(
                std::slice::from_ref(budget),
                categories,
                operations,
                annee,
                mois,
            )
            .into_iter()
            .next()
            .map(|suivi| MoisBilan { mois, suivi })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorie::NatureCategorie;
    use crate::date;
    use crate::ids::{CompteId, OperationId, VirementId};
    use crate::ventilation::LigneVentilation;

    fn cat(id: i64, parent: Option<i64>, nom: &str) -> Categorie {
        Categorie {
            id: CategorieId(id),
            parent_id: parent.map(CategorieId),
            nom: nom.into(),
            nature: NatureCategorie::Depense,
        }
    }

    fn categories() -> Vec<Categorie> {
        vec![
            cat(1, None, "Alimentation"),
            cat(2, Some(1), "Supermarché"),
            cat(3, Some(1), "Restaurant"),
            cat(4, None, "Loisirs"),
        ]
    }

    fn op(id: i64, jour: u32, centimes: i64, categorie: i64) -> Operation {
        let mut o = Operation::nouvelle(
            OperationId(id),
            CompteId(1),
            date::nouvelle(2026, 11, jour).unwrap(),
            Montant::centimes(centimes),
        );
        o.categorie_id = Some(CategorieId(categorie));
        o
    }

    fn budget(categorie: i64, centimes: i64) -> Budget {
        Budget::mensuel(CategorieId(categorie), Montant::centimes(centimes))
    }

    #[test]
    fn les_sous_categories_comptent_dans_la_categorie_parente() {
        let ops = vec![
            op(1, 3, -4_210, 2),
            op(2, 10, -6_150, 2),
            op(3, 17, -3_640, 2),
            op(4, 20, -2_500, 3),
            op(5, 21, -1_000, 1),
        ];
        let s = suivre_budgets(
            &[budget(1, 40_000), budget(2, 15_000)],
            &categories(),
            &ops,
            2026,
            11,
        );
        // Alimentation : 42,10 + 61,50 + 36,40 + 25,00 + 10,00 = 175,00
        assert_eq!(s[0].realise, Montant::centimes(17_500));
        assert_eq!(s[0].reste, Montant::centimes(22_500));
        assert_eq!(s[0].pourcent, 43);
        assert_eq!(s[0].etat, EtatBudget::DansLeBudget);
        // Supermarché seul : 140,00 sur 150,00 → 93 %, bientôt atteint
        assert_eq!(s[1].realise, Montant::centimes(14_000));
        assert_eq!(s[1].pourcent, 93);
        assert_eq!(s[1].etat, EtatBudget::BientotAtteint);
    }

    #[test]
    fn depassement_signale_et_reste_negatif() {
        let ops = vec![op(1, 5, -8_000, 4), op(2, 12, -4_500, 4)];
        let s = suivre_budgets(&[budget(4, 10_000)], &categories(), &ops, 2026, 11);
        assert_eq!(s[0].realise, Montant::centimes(12_500));
        assert_eq!(s[0].reste, Montant::centimes(-2_500));
        assert_eq!(s[0].pourcent, 125);
        assert_eq!(s[0].etat, EtatBudget::Depasse);
    }

    #[test]
    fn exactement_le_budget_n_est_pas_un_depassement() {
        assert_eq!(
            etat(Montant::centimes(10_000), Montant::centimes(10_000)),
            (100, EtatBudget::BientotAtteint)
        );
        assert_eq!(
            etat(Montant::centimes(10_000), Montant::centimes(7_999)),
            (79, EtatBudget::DansLeBudget)
        );
        assert_eq!(
            etat(Montant::centimes(10_000), Montant::centimes(8_000)),
            (80, EtatBudget::BientotAtteint)
        );
    }

    #[test]
    fn virements_hors_periode_et_remboursements() {
        let mut virement = op(1, 5, -50_000, 4);
        virement.virement_id = Some(VirementId(1));
        let ops = vec![
            virement,
            op(2, 6, -6_000, 4),
            op(3, 8, 1_500, 4), // remboursement
            Operation {
                date: date::nouvelle(2026, 10, 31).unwrap(),
                ..op(4, 1, -9_999, 4)
            },
            Operation {
                date: date::nouvelle(2026, 12, 1).unwrap(),
                ..op(5, 1, -9_999, 4)
            },
        ];
        let s = suivre_budgets(&[budget(4, 10_000)], &categories(), &ops, 2026, 11);
        assert_eq!(s[0].realise, Montant::centimes(4_500));
        assert_eq!(s[0].etat, EtatBudget::DansLeBudget);
    }

    #[test]
    fn operation_ventilee_compte_pour_sa_part() {
        let mut ticket = op(1, 9, -6_150, 2);
        ticket.ventilation = vec![
            LigneVentilation {
                categorie_id: Some(CategorieId(2)),
                montant: Montant::centimes(-4_210),
                memo: String::new(),
                article: None,
                compte_virement: None,
            },
            LigneVentilation {
                categorie_id: Some(CategorieId(4)),
                montant: Montant::centimes(-1_940),
                memo: String::new(),
                article: None,
                compte_virement: None,
            },
        ];
        let s = suivre_budgets(
            &[budget(1, 30_000), budget(4, 5_000)],
            &categories(),
            &[ticket],
            2026,
            11,
        );
        assert_eq!(s[0].realise, Montant::centimes(4_210));
        assert_eq!(s[1].realise, Montant::centimes(1_940));
    }

    #[test]
    fn remboursements_superieurs_aux_depenses() {
        let (p, e) = etat(Montant::centimes(10_000), Montant::centimes(-2_000));
        assert_eq!((p, e), (0, EtatBudget::DansLeBudget));
    }

    fn suivi(categorie: i64, budget_c: i64, realise_c: i64) -> SuiviBudget {
        let (pourcent, e) = etat(Montant::centimes(budget_c), Montant::centimes(realise_c));
        SuiviBudget {
            categorie: CategorieId(categorie),
            periode: PeriodeBudget::Mensuel,
            montant: Montant::centimes(budget_c),
            report: Montant::ZERO,
            budget: Montant::centimes(budget_c),
            realise: Montant::centimes(realise_c),
            reste: Montant::centimes(budget_c - realise_c),
            pourcent,
            etat: e,
        }
    }

    #[test]
    fn budget_a_85_pour_cent_le_10_du_mois_est_signale() {
        let a = alertes(&[suivi(1, 10_000, 8_500)], nov(10));
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].motif, MotifAlerte::BientotAtteint);
        assert_eq!(a[0].attendu_a_ce_jour, Montant::centimes(3_333));
    }

    #[test]
    fn rythme_du_mois() {
        let suivis = [
            suivi(1, 10_000, 5_000),  // 50 % le 10 (33 % écoulé) : en avance
            suivi(2, 10_000, 4_000),  // 40 % : dans la tolérance
            suivi(3, 10_000, 12_000), // dépassé
            suivi(4, 10_000, 0),
        ];
        let a = alertes(&suivis, nov(10));
        let motifs: Vec<_> = a.iter().map(|x| (x.suivi.categorie.0, x.motif)).collect();
        assert_eq!(
            motifs,
            vec![(3, MotifAlerte::Depasse), (1, MotifAlerte::EnAvance)]
        );
        // En fin de mois, plus d'« avance » possible sous 100 %.
        assert!(alertes(&[suivi(1, 10_000, 7_900)], nov(30)).is_empty());
        assert_eq!(part_ecoulee(31, 31), 100);
        assert_eq!(part_ecoulee(1, 0), 100);
    }

    fn nov(jour: u32) -> Date {
        date::nouvelle(2026, 11, jour).unwrap()
    }

    fn op_le(id: i64, mois: u32, jour: u32, centimes: i64, categorie: i64) -> Operation {
        Operation {
            date: date::nouvelle(2026, mois, jour).unwrap(),
            ..op(id, 1, centimes, categorie)
        }
    }

    #[test]
    fn report_de_janvier_sur_fevrier() {
        let b = Budget {
            report: true,
            ..budget(4, 10_000)
        };
        let ops = vec![op_le(1, 1, 10, -13_000, 4), op_le(2, 2, 5, -2_000, 4)];
        let s = suivre_budgets(&[b], &categories(), &ops, 2026, 2);
        assert_eq!(s[0].report, Montant::centimes(-3_000));
        assert_eq!(s[0].budget, Montant::centimes(7_000));
        assert_eq!(s[0].reste, Montant::centimes(5_000));
        // En mars : 300 € prévus, 150 € dépensés avant → 150 € reportés.
        let s = suivre_budgets(&[b], &categories(), &ops, 2026, 3);
        assert_eq!(s[0].report, Montant::centimes(5_000));
        assert_eq!(s[0].budget, Montant::centimes(15_000));
        // Janvier : pas de report (l'année repart de zéro).
        let s = suivre_budgets(&[b], &categories(), &ops, 2026, 1);
        assert_eq!(s[0].report, Montant::ZERO);
        assert_eq!(s[0].etat, EtatBudget::Depasse);
        // Sans l'option, rien n'est reporté.
        let s = suivre_budgets(&[budget(4, 10_000)], &categories(), &ops, 2026, 2);
        assert_eq!(s[0].report, Montant::ZERO);
    }

    #[test]
    fn report_qui_absorbe_tout_le_budget() {
        let b = Budget {
            report: true,
            ..budget(4, 10_000)
        };
        let ops = vec![op_le(1, 1, 10, -25_000, 4), op_le(2, 2, 5, -100, 4)];
        let s = suivre_budgets(&[b], &categories(), &ops, 2026, 2);
        assert_eq!(s[0].budget, Montant::centimes(-5_000));
        assert_eq!(s[0].etat, EtatBudget::Depasse);
        assert_eq!(s[0].pourcent, 100);
    }

    #[test]
    fn budget_annuel_cumule_depuis_janvier() {
        let b = Budget {
            periode: PeriodeBudget::Annuel,
            ..budget(4, 120_000)
        };
        let ops = vec![
            op_le(1, 2, 10, -30_000, 4),
            op_le(2, 7, 5, -50_000, 4),
            op_le(3, 12, 5, -99_999, 4),
            Operation {
                date: date::nouvelle(2025, 12, 31).unwrap(),
                ..op(4, 1, -99_999, 4)
            },
        ];
        let s = suivre_budgets(&[b], &categories(), &ops, 2026, 7);
        assert_eq!(s[0].realise, Montant::centimes(80_000));
        assert_eq!(s[0].reste, Montant::centimes(40_000));
        assert_eq!(s[0].pourcent, 66);
        // Le 1er août (213e jour, 58 % de l'année) : 66 % n'est pas 15 points d'avance.
        let a = alertes(&s, date::nouvelle(2026, 8, 1).unwrap());
        assert!(a.is_empty());
        // Le 1er février (32e jour, 8 %) : 25 % est en avance.
        let s = suivre_budgets(&[b], &categories(), &ops, 2026, 2);
        let a = alertes(&s, date::nouvelle(2026, 2, 1).unwrap());
        assert_eq!(a[0].motif, MotifAlerte::EnAvance);
        assert_eq!(
            a[0].attendu_a_ce_jour,
            Montant::centimes(120_000 * 32 / 365)
        );
    }

    #[test]
    fn bilan_mois_par_mois() {
        let b = Budget {
            report: true,
            ..budget(4, 10_000)
        };
        let ops = vec![op_le(1, 1, 10, -13_000, 4), op_le(2, 2, 5, -2_000, 4)];
        let bilan = bilan_annuel(&b, &categories(), &ops, 2026, 3);
        assert_eq!(bilan.len(), 3);
        assert_eq!(bilan[0].suivi.realise, Montant::centimes(13_000));
        assert_eq!(bilan[1].suivi.budget, Montant::centimes(7_000));
        assert_eq!(bilan[2].suivi.report, Montant::centimes(5_000));
        assert_eq!(
            PeriodeBudget::depuis_code("annuel"),
            Some(PeriodeBudget::Annuel)
        );
        assert_eq!(PeriodeBudget::Mensuel.code(), "mensuel");
    }
}

//! Budgets mensuels par catégorie de dépense (étape 3, F-69 à F-71).
//!
//! Un budget fixe ce qu'on s'autorise à dépenser chaque mois dans une catégorie. Le réalisé
//! d'une catégorie de premier niveau comprend celui de ses sous-catégories : un budget
//! « Alimentation » suit aussi « Alimentation : Supermarché ». Comme pour le récapitulatif,
//! les virements sont exclus et une opération ventilée compte pour sa part dans chaque
//! catégorie ; un remboursement (montant positif dans une catégorie de dépense) diminue le
//! réalisé.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::categorie::Categorie;
use crate::date::Date;
use crate::ids::CategorieId;
use crate::montant::Montant;
use crate::operation::Operation;
use crate::solde::totaux_par_categorie;

/// À partir de ce pourcentage du budget consommé, le budget est « bientôt atteint ».
pub const SEUIL_ALERTE_POURCENT: i64 = 80;

/// Budget mensuel d'une catégorie (montant positif, dans la devise des comptes suivis).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    pub categorie: CategorieId,
    pub montant_mensuel: Montant,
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

/// Suivi d'un budget sur un mois.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiviBudget {
    pub categorie: CategorieId,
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
    let pourcent = if b <= 0 { 0 } else { (r.max(0) * 100) / b };
    let etat = if r > b {
        EtatBudget::Depasse
    } else if b > 0 && r * 100 >= b * SEUIL_ALERTE_POURCENT {
        EtatBudget::BientotAtteint
    } else {
        EtatBudget::DansLeBudget
    };
    (pourcent, etat)
}

/// Suivi de chaque budget sur la période `[debut, fin]` (en général un mois), dans l'ordre
/// des budgets reçus.
pub fn suivre_budgets(
    budgets: &[Budget],
    categories: &[Categorie],
    operations: &[Operation],
    debut: Date,
    fin: Date,
) -> Vec<SuiviBudget> {
    let depenses = depenses_cumulees(operations, categories, debut, fin);
    budgets
        .iter()
        .map(|b| {
            let realise = depenses.get(&b.categorie).copied().unwrap_or(Montant::ZERO);
            let (pourcent, etat) = etat(b.montant_mensuel, realise);
            SuiviBudget {
                categorie: b.categorie,
                budget: b.montant_mensuel,
                realise,
                reste: b.montant_mensuel - realise,
                pourcent,
                etat,
            }
        })
        .collect()
}

/// Avance tolérée sur le rythme du mois, en points de pourcentage, avant de signaler un budget.
pub const AVANCE_TOLEREE_POINTS: i64 = 15;

/// Pourquoi un budget est signalé sur l'Accueil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotifAlerte {
    /// Le budget est dépassé.
    Depasse,
    /// Au moins [`SEUIL_ALERTE_POURCENT`] % du budget est consommé.
    BientotAtteint,
    /// La dépense va plus vite que le mois : consommé en avance d'au moins
    /// [`AVANCE_TOLEREE_POINTS`] points sur la part du mois écoulée.
    EnAvance,
}

/// Un budget à signaler, avec la dépense attendue à ce jour au rythme d'un mois régulier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlerteBudget {
    pub suivi: SuiviBudget,
    pub motif: MotifAlerte,
    /// Budget × part du mois écoulée.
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

/// Budgets à signaler en cours de mois (dépassés, bientôt atteints, ou en avance sur le
/// rythme), du plus consommé au moins consommé.
pub fn alertes(suivis: &[SuiviBudget], jour: u32, jours_du_mois: u32) -> Vec<AlerteBudget> {
    let ecoule = part_ecoulee(jour, jours_du_mois);
    let mut sortie: Vec<AlerteBudget> = suivis
        .iter()
        .filter_map(|s| {
            let motif = match s.etat {
                EtatBudget::Depasse => MotifAlerte::Depasse,
                EtatBudget::BientotAtteint => MotifAlerte::BientotAtteint,
                EtatBudget::DansLeBudget if s.pourcent >= ecoule + AVANCE_TOLEREE_POINTS => {
                    MotifAlerte::EnAvance
                }
                EtatBudget::DansLeBudget => return None,
            };
            let attendu = s.budget.en_centimes() * i64::from(jour.min(jours_du_mois))
                / i64::from(jours_du_mois.max(1));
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

    fn novembre() -> (Date, Date) {
        (
            date::nouvelle(2026, 11, 1).unwrap(),
            date::nouvelle(2026, 11, 30).unwrap(),
        )
    }

    fn budget(categorie: i64, centimes: i64) -> Budget {
        Budget {
            categorie: CategorieId(categorie),
            montant_mensuel: Montant::centimes(centimes),
        }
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
        let (d, f) = novembre();
        let s = suivre_budgets(
            &[budget(1, 40_000), budget(2, 15_000)],
            &categories(),
            &ops,
            d,
            f,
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
        let (d, f) = novembre();
        let s = suivre_budgets(&[budget(4, 10_000)], &categories(), &ops, d, f);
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
        let (d, f) = novembre();
        let s = suivre_budgets(&[budget(4, 10_000)], &categories(), &ops, d, f);
        assert_eq!(s[0].realise, Montant::centimes(4_500));
        assert_eq!(s[0].etat, EtatBudget::DansLeBudget);
    }

    #[test]
    fn operation_ventilee_compte_pour_sa_part() {
        let mut ticket = op(1, 9, -6_150, 2);
        ticket.ventilation = vec![
            LigneVentilation {
                categorie_id: CategorieId(2),
                montant: Montant::centimes(-4_210),
                memo: String::new(),
                article: None,
            },
            LigneVentilation {
                categorie_id: CategorieId(4),
                montant: Montant::centimes(-1_940),
                memo: String::new(),
                article: None,
            },
        ];
        let (d, f) = novembre();
        let s = suivre_budgets(
            &[budget(1, 30_000), budget(4, 5_000)],
            &categories(),
            &[ticket],
            d,
            f,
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
            budget: Montant::centimes(budget_c),
            realise: Montant::centimes(realise_c),
            reste: Montant::centimes(budget_c - realise_c),
            pourcent,
            etat: e,
        }
    }

    #[test]
    fn budget_a_85_pour_cent_le_10_du_mois_est_signale() {
        let a = alertes(&[suivi(1, 10_000, 8_500)], 10, 30);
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
        let a = alertes(&suivis, 10, 30);
        let motifs: Vec<_> = a.iter().map(|x| (x.suivi.categorie.0, x.motif)).collect();
        assert_eq!(
            motifs,
            vec![(3, MotifAlerte::Depasse), (1, MotifAlerte::EnAvance)]
        );
        // En fin de mois, plus d'« avance » possible sous 100 %.
        assert!(alertes(&[suivi(1, 10_000, 7_900)], 30, 30).is_empty());
        assert_eq!(part_ecoulee(31, 31), 100);
        assert_eq!(part_ecoulee(1, 0), 100);
    }
}

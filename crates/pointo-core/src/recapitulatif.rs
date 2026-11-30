//! Récapitulatif par catégorie (F-43 à F-47) : total d'une période, comparaison avec le mois
//! précédent (M-1) et moyenne des 12 mois précédents. Les virements sont exclus ; une
//! opération ventilée compte pour sa part dans chaque catégorie.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::date::{self, Date};
use crate::ids::CategorieId;
use crate::montant::Montant;
use crate::operation::Operation;
use crate::solde::totaux_par_categorie;

/// Une ligne du récapitulatif.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneRecap {
    /// `None` : opérations sans catégorie.
    pub categorie: Option<CategorieId>,
    pub total: Montant,
    /// Total du mois précédent ; `None` pour une période libre.
    pub mois_precedent: Option<Montant>,
    /// Moyenne mensuelle des 12 mois précédents ; `None` pour une période libre.
    pub moyenne_12_mois: Option<Montant>,
}

/// Premier et dernier jour d'un mois, `None` si le mois est invalide.
pub fn bornes_du_mois(annee: i32, mois: u32) -> Option<(Date, Date)> {
    let debut = date::nouvelle(annee, mois, 1)?;
    Some((debut, date::dernier_du_mois(debut)))
}

/// Le mois qui précède (`annee`, `mois`).
fn mois_avant(annee: i32, mois: u32) -> (i32, u32) {
    if mois == 1 {
        (annee - 1, 12)
    } else {
        (annee, mois - 1)
    }
}

fn dans(ops: &[Operation], debut: Date, fin: Date) -> impl Iterator<Item = &Operation> {
    ops.iter().filter(move |o| o.date >= debut && o.date <= fin)
}

/// Récapitulatif d'une période libre (sans comparaison), triée par total croissant
/// (les plus grosses dépenses d'abord).
pub fn recapitulatif_periode(operations: &[Operation], debut: Date, fin: Date) -> Vec<LigneRecap> {
    let mut lignes: Vec<LigneRecap> = totaux_par_categorie(dans(operations, debut, fin))
        .into_iter()
        .map(|(categorie, total)| LigneRecap {
            categorie,
            total,
            mois_precedent: None,
            moyenne_12_mois: None,
        })
        .collect();
    lignes.sort_by_key(|l| (l.total, l.categorie));
    lignes
}

/// Récapitulatif d'un mois, avec M-1 et moyenne des 12 mois précédents. Une catégorie qui
/// n'a de mouvement qu'avant apparaît aussi (total à zéro), pour que la comparaison se voie.
pub fn recapitulatif_mensuel(operations: &[Operation], annee: i32, mois: u32) -> Vec<LigneRecap> {
    let Some((debut, fin)) = bornes_du_mois(annee, mois) else {
        return Vec::new();
    };
    let (a1, m1) = mois_avant(annee, mois);
    let precedent =
        bornes_du_mois(a1, m1).map(|(d, f)| totaux_par_categorie(dans(operations, d, f)));
    let (mut a12, mut m12) = (a1, m1);
    for _ in 1..12 {
        (a12, m12) = mois_avant(a12, m12);
    }
    let debut12 = bornes_du_mois(a12, m12).map(|(d, _)| d);
    let fin12 = bornes_du_mois(a1, m1).map(|(_, f)| f);
    let douze = match (debut12, fin12) {
        (Some(d), Some(f)) => totaux_par_categorie(dans(operations, d, f)),
        _ => Default::default(),
    };
    let courant = totaux_par_categorie(dans(operations, debut, fin));
    let precedent = precedent.unwrap_or_default();

    let cles: BTreeSet<Option<CategorieId>> = courant
        .keys()
        .chain(precedent.keys())
        .chain(douze.keys())
        .copied()
        .collect();
    let mut lignes: Vec<LigneRecap> = cles
        .into_iter()
        .map(|c| LigneRecap {
            categorie: c,
            total: courant.get(&c).copied().unwrap_or(Montant::ZERO),
            mois_precedent: Some(precedent.get(&c).copied().unwrap_or(Montant::ZERO)),
            moyenne_12_mois: Some(Montant::centimes(
                douze.get(&c).map_or(0, |m| m.en_centimes()) / 12,
            )),
        })
        .collect();
    lignes.sort_by_key(|l| (l.total, l.categorie));
    lignes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{CompteId, OperationId};

    fn op(id: i64, a: i32, m: u32, j: u32, centimes: i64, cat: i64) -> Operation {
        let mut o = Operation::nouvelle(
            OperationId(id),
            CompteId(1),
            date::nouvelle(a, m, j).unwrap(),
            Montant::centimes(centimes),
        );
        o.categorie_id = Some(CategorieId(cat));
        o
    }

    #[test]
    fn mois_precedent_et_moyenne_sur_douze_mois() {
        let mut ops = vec![
            op(1, 2026, 11, 3, -10_000, 1),
            op(2, 2026, 10, 3, -6_000, 1),
            op(3, 2025, 12, 3, -12_000, 1), // 11 mois avant octobre : dans la fenêtre
            op(4, 2025, 10, 3, -50_000, 1), // trop ancien (13 mois avant novembre)
            op(5, 2026, 11, 9, -2_000, 2),
        ];
        let mut virement = op(6, 2026, 11, 9, -99_999, 1);
        virement.virement_id = Some(crate::ids::VirementId(1));
        ops.push(virement);
        let r = recapitulatif_mensuel(&ops, 2026, 11);
        let l1 = r
            .iter()
            .find(|l| l.categorie == Some(CategorieId(1)))
            .unwrap();
        assert_eq!(l1.total, Montant::centimes(-10_000));
        assert_eq!(l1.mois_precedent, Some(Montant::centimes(-6_000)));
        // fenêtre : de décembre 2025 à octobre 2026 → -18 000 / 12 = -1 500
        assert_eq!(l1.moyenne_12_mois, Some(Montant::centimes(-1_500)));
        let l2 = r
            .iter()
            .find(|l| l.categorie == Some(CategorieId(2)))
            .unwrap();
        assert_eq!(l2.mois_precedent, Some(Montant::ZERO));
    }

    #[test]
    fn periode_libre_sans_comparaison_et_bornes_incluses() {
        let ops = vec![
            op(1, 2026, 11, 1, -100, 1),
            op(2, 2026, 11, 30, -200, 1),
            op(3, 2026, 12, 1, -400, 1),
        ];
        let r = recapitulatif_periode(
            &ops,
            date::nouvelle(2026, 11, 1).unwrap(),
            date::nouvelle(2026, 11, 30).unwrap(),
        );
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].total, Montant::centimes(-300));
        assert_eq!(r[0].mois_precedent, None);
    }

    #[test]
    fn janvier_compare_a_decembre_de_l_annee_precedente() {
        let ops = vec![op(1, 2025, 12, 5, -700, 1), op(2, 2026, 1, 5, -900, 1)];
        let r = recapitulatif_mensuel(&ops, 2026, 1);
        assert_eq!(r[0].total, Montant::centimes(-900));
        assert_eq!(r[0].mois_precedent, Some(Montant::centimes(-700)));
    }
}

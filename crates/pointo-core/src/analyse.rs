//! Calculs des rapports (galerie « Rapports ») et du détail d'une catégorie ou d'un tiers :
//! dépenses et revenus mois par mois, « Qui je paie », solde en fin de mois. Les virements
//! internes sont exclus des dépenses et revenus (F-28) ; une opération ventilée compte pour
//! sa part dans chaque catégorie (F-43).

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use crate::compte::Compte;
use crate::date::{self, Date};
use crate::ids::{CategorieId, TiersId};
use crate::montant::Montant;
use crate::operation::Operation;
use crate::recapitulatif::bornes_du_mois;

/// Les `nombre` mois qui finissent par (`annee`, `mois`), du plus ancien au plus récent.
pub fn mois_glissants(annee: i32, mois: u32, nombre: u32) -> Vec<(i32, u32)> {
    let mut liste = Vec::new();
    let (mut a, mut m) = (annee, mois.clamp(1, 12));
    for _ in 0..nombre {
        liste.push((a, m));
        if m == 1 {
            a -= 1;
            m = 12;
        } else {
            m -= 1;
        }
    }
    liste.reverse();
    liste
}

/// Dépenses (négatives) et revenus (positifs) d'un mois.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TotauxMois {
    pub annee: i32,
    pub mois: u32,
    pub depenses: Montant,
    pub revenus: Montant,
}

/// Parts (catégorie, montant) d'une opération hors virement.
fn parts(o: &Operation) -> Vec<(Option<CategorieId>, Montant)> {
    if o.est_virement() {
        Vec::new()
    } else {
        o.parts_par_categorie()
    }
}

/// Dépenses et revenus de chaque mois glissant.
pub fn par_mois(operations: &[Operation], annee: i32, mois: u32, nombre: u32) -> Vec<TotauxMois> {
    mois_glissants(annee, mois, nombre)
        .into_iter()
        .map(|(a, m)| {
            let mut t = TotauxMois {
                annee: a,
                mois: m,
                depenses: Montant::ZERO,
                revenus: Montant::ZERO,
            };
            if let Some((debut, fin)) = bornes_du_mois(a, m) {
                for o in operations
                    .iter()
                    .filter(|o| o.date >= debut && o.date <= fin)
                {
                    for (_, montant) in parts(o) {
                        if montant.est_debit() {
                            t.depenses += montant;
                        } else {
                            t.revenus += montant;
                        }
                    }
                }
            }
            t
        })
        .collect()
}

/// Total d'un ensemble de catégories (une catégorie et ses sous-catégories) pour chaque mois.
pub fn par_mois_categories(
    operations: &[Operation],
    categories: &HashSet<CategorieId>,
    annee: i32,
    mois: u32,
    nombre: u32,
) -> Vec<(i32, u32, Montant)> {
    mois_glissants(annee, mois, nombre)
        .into_iter()
        .map(|(a, m)| {
            let total = bornes_du_mois(a, m)
                .map(|(debut, fin)| {
                    operations
                        .iter()
                        .filter(|o| o.date >= debut && o.date <= fin)
                        .flat_map(parts)
                        .filter(|(c, _)| c.is_some_and(|c| categories.contains(&c)))
                        .map(|(_, montant)| montant)
                        .sum()
                })
                .unwrap_or(Montant::ZERO);
            (a, m, total)
        })
        .collect()
}

/// Total d'un tiers sur une période (« Qui je paie »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TotalTiers {
    /// `None` : opérations sans tiers.
    pub tiers: Option<TiersId>,
    pub total: Montant,
    pub nombre: u32,
}

/// Totaux par tiers entre `debut` et `fin`, les plus grosses dépenses d'abord.
pub fn par_tiers(operations: &[Operation], debut: Date, fin: Date) -> Vec<TotalTiers> {
    let mut totaux: BTreeMap<Option<TiersId>, (Montant, u32)> = BTreeMap::new();
    for o in operations
        .iter()
        .filter(|o| !o.est_virement() && o.date >= debut && o.date <= fin)
    {
        let t = totaux.entry(o.tiers_id).or_insert((Montant::ZERO, 0));
        t.0 += o.montant;
        t.1 += 1;
    }
    let mut lignes: Vec<TotalTiers> = totaux
        .into_iter()
        .map(|(tiers, (total, nombre))| TotalTiers {
            tiers,
            total,
            nombre,
        })
        .collect();
    lignes.sort_by_key(|l| (l.total, l.tiers));
    lignes
}

/// Solde d'un compte au soir de `jour` (opérations datées jusqu'à ce jour inclus).
pub fn solde_au(compte: &Compte, operations: &[Operation], jour: Date) -> Montant {
    compte.solde_ouverture
        + operations
            .iter()
            .filter(|o| o.compte_id == compte.id && o.date <= jour)
            .map(|o| o.montant)
            .sum::<Montant>()
}

/// Solde d'un compte à la fin de chacun des mois glissants (évolution du patrimoine). Un mois
/// qui se termine après `aujourd_hui` est arrêté à aujourd'hui : on ne montre pas le futur.
pub fn soldes_fin_de_mois(
    compte: &Compte,
    operations: &[Operation],
    annee: i32,
    mois: u32,
    nombre: u32,
    aujourd_hui: Date,
) -> Vec<(i32, u32, Montant)> {
    mois_glissants(annee, mois, nombre)
        .into_iter()
        .map(|(a, m)| {
            let fin = date::nouvelle(a, m, 1)
                .map(date::dernier_du_mois)
                .map(|f| f.min(aujourd_hui))
                .unwrap_or(aujourd_hui);
            (a, m, solde_au(compte, operations, fin))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compte::TypeCompte;
    use crate::ids::*;
    use crate::montant::Devise;
    use crate::ventilation::LigneVentilation;

    fn d(m: u32, j: u32) -> Date {
        date::nouvelle(2026, m, j).unwrap()
    }

    fn op(id: i64, m: u32, j: u32, centimes: i64) -> Operation {
        Operation::nouvelle(
            OperationId(id),
            CompteId(1),
            d(m, j),
            Montant::centimes(centimes),
        )
    }

    #[test]
    fn mois_glissants_passent_l_annee() {
        assert_eq!(
            mois_glissants(2026, 2, 4),
            [(2025, 11), (2025, 12), (2026, 1), (2026, 2)]
        );
        assert!(mois_glissants(2026, 2, 0).is_empty());
    }

    #[test]
    fn depenses_et_revenus_par_mois_sans_virements() {
        let mut vir = op(3, 11, 10, -20_000);
        vir.virement_id = Some(VirementId(1));
        let ops = [
            op(1, 10, 5, -4_210),
            op(2, 11, 3, 245_000),
            vir,
            op(4, 11, 20, -8_900),
        ];
        let t = par_mois(&ops, 2026, 11, 2);
        assert_eq!(t[0].depenses, Montant::centimes(-4_210));
        assert_eq!(t[0].revenus, Montant::ZERO);
        assert_eq!(t[1].depenses, Montant::centimes(-8_900));
        assert_eq!(t[1].revenus, Montant::centimes(245_000));
    }

    #[test]
    fn categorie_avec_ventilation() {
        let mut o = op(1, 11, 2, -6_150);
        o.ventilation = vec![
            LigneVentilation {
                categorie_id: Some(CategorieId(2)),
                montant: Montant::centimes(-4_210),
                memo: String::new(),
                article: None,
                compte_virement: None,
            },
            LigneVentilation {
                categorie_id: Some(CategorieId(9)),
                montant: Montant::centimes(-1_940),
                memo: String::new(),
                article: None,
                compte_virement: None,
            },
        ];
        let mut simple = op(2, 11, 9, -1_000);
        simple.categorie_id = Some(CategorieId(2));
        let cats: HashSet<CategorieId> = [CategorieId(2)].into();
        let serie = par_mois_categories(&[o, simple], &cats, 2026, 11, 1);
        assert_eq!(serie, [(2026, 11, Montant::centimes(-5_210))]);
    }

    #[test]
    fn qui_je_paie() {
        let mut a = op(1, 11, 2, -1_000);
        a.tiers_id = Some(TiersId(7));
        let mut b = op(2, 11, 3, -3_000);
        b.tiers_id = Some(TiersId(7));
        let mut c = op(3, 11, 4, -2_500);
        c.tiers_id = Some(TiersId(8));
        let hors = op(4, 12, 1, -9_999);
        let t = par_tiers(&[a, b, c, hors], d(11, 1), d(11, 30));
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].tiers, Some(TiersId(7)));
        assert_eq!(t[0].total, Montant::centimes(-4_000));
        assert_eq!(t[0].nombre, 2);
    }

    #[test]
    fn soldes_en_fin_de_mois() {
        let compte = Compte::nouveau(
            CompteId(1),
            "Courant",
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::centimes(100_000),
            d(9, 1),
        );
        let ops = [
            op(1, 10, 5, -10_000),
            op(2, 11, 5, 20_000),
            op(3, 12, 20, -500),
        ];
        let s = soldes_fin_de_mois(&compte, &ops, 2026, 12, 3, d(12, 10));
        assert_eq!(s[0], (2026, 10, Montant::centimes(90_000)));
        assert_eq!(s[1], (2026, 11, Montant::centimes(110_000)));
        // Décembre arrêté au 10 : l'opération du 20 n'est pas encore passée.
        assert_eq!(s[2], (2026, 12, Montant::centimes(110_000)));
    }
}

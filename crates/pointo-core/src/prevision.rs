//! Prévision du solde d'un compte, jour par jour (« Prévision de solde » de l'Accueil et du
//! registre). Le point de départ est le solde actuel ; chaque jour ajoute les opérations déjà
//! saisies à cette date et les échéances attendues. Calcul pur, sans base ni interface.

use serde::Serialize;

use crate::date::{self, Date};
use crate::montant::Montant;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}

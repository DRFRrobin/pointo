//! Soldes d'un compte (F-07, F-25) et totaux par catégorie (F-28, F-43).

use std::collections::BTreeMap;

use crate::date::Date;
use serde::{Deserialize, Serialize};

use crate::compte::Compte;
use crate::ids::CategorieId;
use crate::montant::{Devise, Montant};
use crate::operation::{EtatPointage, Operation};

/// Les trois soldes affichés sur l'Accueil (F-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Soldes {
    /// Solde à la date du jour : opérations datées jusqu'à aujourd'hui inclus.
    pub actuel: Montant,
    /// Solde des seules opérations pointées ou rapprochées (ce que la banque a confirmé).
    pub pointe: Montant,
    /// Solde en comptant toutes les opérations saisies, y compris futures.
    pub a_venir: Montant,
}

/// Calcule les soldes d'un compte à la date `aujourd_hui`.
/// Les opérations d'autres comptes sont ignorées.
pub fn calculer(compte: &Compte, operations: &[Operation], aujourd_hui: Date) -> Soldes {
    let mut soldes = Soldes {
        actuel: compte.solde_ouverture,
        pointe: compte.solde_ouverture,
        a_venir: compte.solde_ouverture,
    };
    for op in operations.iter().filter(|o| o.compte_id == compte.id) {
        soldes.a_venir += op.montant;
        if op.date <= aujourd_hui {
            soldes.actuel += op.montant;
        }
        if op.etat != EtatPointage::NonPointe {
            soldes.pointe += op.montant;
        }
    }
    soldes
}

/// Additionne des soldes par devise : le patrimoine de l'Accueil (F-07).
/// La conversion vers la devise de référence viendra avec les taux de change (tâche 1a.7) ;
/// en attendant, chaque devise a son propre total.
pub fn totaux_par_devise(
    soldes: impl IntoIterator<Item = (Devise, Soldes)>,
) -> BTreeMap<Devise, Soldes> {
    let mut totaux: BTreeMap<Devise, Soldes> = BTreeMap::new();
    for (devise, s) in soldes {
        let t = totaux.entry(devise).or_insert(Soldes {
            actuel: Montant::ZERO,
            pointe: Montant::ZERO,
            a_venir: Montant::ZERO,
        });
        t.actuel += s.actuel;
        t.pointe += s.pointe;
        t.a_venir += s.a_venir;
    }
    totaux
}

/// Totaux par catégorie sur un ensemble d'opérations : les virements internes sont exclus
/// (F-28) et une opération ventilée compte pour sa part dans chaque catégorie (F-43).
/// La clé `None` regroupe les opérations sans catégorie.
pub fn totaux_par_categorie<'a>(
    operations: impl IntoIterator<Item = &'a Operation>,
) -> BTreeMap<Option<CategorieId>, Montant> {
    let mut totaux = BTreeMap::new();
    for op in operations.into_iter().filter(|o| !o.est_virement()) {
        for (categorie, montant) in op.parts_par_categorie() {
            *totaux.entry(categorie).or_insert(Montant::ZERO) += montant;
        }
    }
    totaux
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compte::TypeCompte;
    use crate::ids::*;
    use crate::montant::Devise;
    use crate::ventilation::LigneVentilation;

    fn date(j: u32) -> Date {
        crate::date::nouvelle(2026, 11, j).unwrap()
    }

    fn op(id: i64, jour: u32, centimes: i64, etat: EtatPointage) -> Operation {
        let mut o = Operation::nouvelle(
            OperationId(id),
            CompteId(1),
            date(jour),
            Montant::centimes(centimes),
        );
        o.etat = etat;
        o
    }

    #[test]
    fn trois_soldes() {
        let compte = Compte::nouveau(
            CompteId(1),
            "Courant",
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::centimes(100_000),
            date(1),
        );
        let ops = vec![
            op(1, 3, -2_500, EtatPointage::Rapproche),
            op(2, 10, -1_999, EtatPointage::Pointe),
            op(3, 15, -4_000, EtatPointage::NonPointe),
            op(4, 30, 250_000, EtatPointage::NonPointe), // salaire à venir
        ];
        let s = calculer(&compte, &ops, date(20));
        assert_eq!(s.actuel, Montant::centimes(100_000 - 2_500 - 1_999 - 4_000));
        assert_eq!(s.pointe, Montant::centimes(100_000 - 2_500 - 1_999));
        assert_eq!(
            s.a_venir,
            Montant::centimes(100_000 - 2_500 - 1_999 - 4_000 + 250_000)
        );
    }

    #[test]
    fn patrimoine_par_devise() {
        let s = |a, p, v| Soldes {
            actuel: Montant::centimes(a),
            pointe: Montant::centimes(p),
            a_venir: Montant::centimes(v),
        };
        let totaux = totaux_par_devise([
            (Devise::EUR, s(100, 90, 110)),
            (Devise::USD, s(5, 5, 5)),
            (Devise::EUR, s(-30, 0, -30)),
        ]);
        assert_eq!(totaux[&Devise::EUR], s(70, 90, 80));
        assert_eq!(totaux[&Devise::USD], s(5, 5, 5));
    }

    #[test]
    fn recapitulatif_exclut_virements_et_respecte_la_ventilation() {
        let mut ticket = op(1, 5, -6_150, EtatPointage::NonPointe);
        ticket.ventilation = vec![
            LigneVentilation {
                categorie_id: Some(CategorieId(1)),
                montant: Montant::centimes(-4_210),
                memo: String::new(),
                article: None,
                compte_virement: None,
            },
            LigneVentilation {
                categorie_id: Some(CategorieId(2)),
                montant: Montant::centimes(-1_290),
                memo: String::new(),
                article: None,
                compte_virement: None,
            },
            LigneVentilation {
                categorie_id: Some(CategorieId(3)),
                montant: Montant::centimes(-650),
                memo: String::new(),
                article: None,
                compte_virement: None,
            },
        ];
        let mut virement = op(2, 5, -10_000, EtatPointage::NonPointe);
        virement.virement_id = Some(VirementId(1));
        let mut courses = op(3, 6, -1_000, EtatPointage::NonPointe);
        courses.categorie_id = Some(CategorieId(1));

        let totaux = totaux_par_categorie(&[ticket, virement, courses]);
        assert_eq!(totaux[&Some(CategorieId(1))], Montant::centimes(-5_210));
        assert_eq!(totaux[&Some(CategorieId(2))], Montant::centimes(-1_290));
        assert_eq!(totaux[&Some(CategorieId(3))], Montant::centimes(-650));
        assert!(
            !totaux.contains_key(&None),
            "le virement ne doit pas apparaître"
        );
    }
}

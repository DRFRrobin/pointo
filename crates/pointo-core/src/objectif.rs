//! Objectifs d'épargne : un montant à atteindre sur un compte, à une date. La progression est le
//! solde actuel du compte ; le reste est réparti sur les mois qui restent.

use serde::{Deserialize, Serialize};

use crate::date::{annee, jour, mois, Date};
use crate::{CompteId, Montant};

/// Un objectif tel qu'enregistré (au plus un par compte). `id` = 0 pour un nouvel objectif.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objectif {
    pub id: i64,
    pub nom: String,
    pub compte: CompteId,
    pub montant: Montant,
    pub date_cible: Date,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatObjectif {
    EnCours,
    Atteint,
    /// La date est passée sans que le montant soit atteint.
    DatePassee,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuiviObjectif {
    /// Ce qui manque encore (zéro une fois l'objectif atteint).
    pub reste: Montant,
    /// De 0 à 100, arrondi vers le bas : 100 seulement quand le montant est atteint.
    pub pourcent: i64,
    pub etat: EtatObjectif,
    /// À mettre de côté chaque mois pour y arriver ; `None` si atteint ou date passée.
    pub par_mois: Option<Montant>,
}

/// Mois entamés d'ici la date (au moins un).
fn mois_restants(aujourd_hui: Date, cible: Date) -> i64 {
    let rang = |d: Date| i64::from(annee(d)) * 12 + i64::from(mois(d));
    let entame = i64::from(jour(cible) > jour(aujourd_hui));
    (rang(cible) - rang(aujourd_hui) + entame).max(1)
}

/// Où en est l'objectif avec ce solde, à la date `aujourd_hui`.
pub fn suivre(objectif: &Objectif, solde: Montant, aujourd_hui: Date) -> SuiviObjectif {
    let (cible, acquis) = (objectif.montant.en_centimes(), solde.en_centimes());
    if acquis >= cible {
        return SuiviObjectif {
            reste: Montant::ZERO,
            pourcent: 100,
            etat: EtatObjectif::Atteint,
            par_mois: None,
        };
    }
    // `acquis < cible` : le quotient tient entre 0 et 99.
    let pourcent = (i128::from(acquis.max(0)) * 100 / i128::from(cible.max(1))) as i64;
    let reste = cible.saturating_sub(acquis);
    let passee = objectif.date_cible < aujourd_hui;
    let par_mois = (!passee).then(|| {
        let n = mois_restants(aujourd_hui, objectif.date_cible);
        Montant::centimes(reste / n + i64::from(reste % n != 0))
    });
    SuiviObjectif {
        reste: Montant::centimes(reste),
        pourcent,
        etat: if passee {
            EtatObjectif::DatePassee
        } else {
            EtatObjectif::EnCours
        },
        par_mois,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::nouvelle;

    fn suivi(solde: i64, auj: (i32, u32, u32)) -> SuiviObjectif {
        let o = Objectif {
            id: 1,
            nom: "Vacances".into(),
            compte: CompteId(1),
            montant: Montant::centimes(100_000),
            date_cible: nouvelle(2027, 7, 1).unwrap(),
        };
        let auj = nouvelle(auj.0, auj.1, auj.2).unwrap();
        suivre(&o, Montant::centimes(solde), auj)
    }

    #[test]
    fn reste_reparti_sur_les_mois() {
        let s = suivi(40_000, (2027, 1, 1));
        assert_eq!(s.etat, EtatObjectif::EnCours);
        assert_eq!((s.pourcent, s.reste), (40, Montant::centimes(60_000)));
        assert_eq!(s.par_mois, Some(Montant::centimes(10_000)));
        // Arrondi vers le haut : sept versements suffisent toujours.
        let s = suivi(0, (2026, 12, 1));
        assert_eq!(s.par_mois, Some(Montant::centimes(14_286)));
        // Un mois entamé compte ; le jour même aussi.
        assert_eq!(
            suivi(0, (2027, 6, 15)).par_mois,
            Some(Montant::centimes(100_000))
        );
        assert_eq!(
            suivi(0, (2027, 7, 1)).par_mois,
            Some(Montant::centimes(100_000))
        );
    }

    #[test]
    fn bornes_et_etats() {
        assert_eq!(suivi(99_999, (2027, 1, 1)).pourcent, 99);
        let atteint = suivi(120_000, (2028, 1, 1));
        assert_eq!(atteint.etat, EtatObjectif::Atteint);
        assert_eq!((atteint.pourcent, atteint.reste), (100, Montant::ZERO));
        let negatif = suivi(-5_000, (2027, 1, 1));
        assert_eq!(
            (negatif.pourcent, negatif.reste),
            (0, Montant::centimes(105_000))
        );
        let passee = suivi(40_000, (2027, 7, 2));
        assert_eq!(passee.etat, EtatObjectif::DatePassee);
        assert_eq!(passee.par_mois, None);
    }
}

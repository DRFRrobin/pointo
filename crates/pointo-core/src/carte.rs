//! Carte à débit différé (F-06) : le total des paiements du cycle est prélevé en une fois
//! sur le compte courant, à la date de prélèvement, sous forme d'un virement.
//!
//! Convention du cycle (à confirmer avec un vrai relevé de carte) : le prélèvement du mois M
//! couvre les paiements datés de la veille du prélèvement du mois M-1 (exclu) jusqu'à la date
//! de prélèvement du mois M (incluse). Les virements, dont les prélèvements précédents,
//! ne comptent pas dans le total.

use crate::compte::{Compte, TypeCompte};
use crate::date::{self, Date};
use crate::erreur::{Erreur, Resultat};
use crate::ids::VirementId;
use crate::operation::Operation;
use crate::virement::NouveauVirement;

/// Date de prélèvement d'un mois : le jour choisi, ramené au dernier jour des mois plus courts.
pub fn date_prelevement(annee: i32, mois: u32, jour: u8) -> Option<Date> {
    let premier = date::nouvelle(annee, mois, 1)?;
    let dernier = date::jour(date::dernier_du_mois(premier));
    date::nouvelle(annee, mois, u32::from(jour).min(dernier))
}

/// Cycle d'une carte pour un mois : (premier jour inclus, date de prélèvement incluse).
pub fn cycle(carte: &Compte, annee: i32, mois: u32) -> Resultat<(Date, Date)> {
    let jour = carte
        .jour_prelevement
        .filter(|j| (1..=31).contains(j))
        .ok_or_else(|| Erreur::CarteIncomplete("jour de prélèvement manquant".into()))?;
    let (annee_prec, mois_prec) = if mois == 1 {
        (annee - 1, 12)
    } else {
        (annee, mois - 1)
    };
    let fin = date_prelevement(annee, mois, jour)
        .ok_or_else(|| Erreur::CarteIncomplete(format!("mois {mois} invalide")))?;
    let precedent = date_prelevement(annee_prec, mois_prec, jour)
        .ok_or_else(|| Erreur::CarteIncomplete(format!("mois {mois} invalide")))?;
    let debut = date::ajouter_jours(precedent, 1).unwrap_or(precedent);
    Ok((debut, fin))
}

/// Virement de prélèvement du mois pour une carte, ou `None` si rien n'est à prélever.
/// `operations` : les opérations du compte carte (les autres comptes sont ignorés).
pub fn prelevement_du_mois(
    carte: &Compte,
    operations: &[Operation],
    annee: i32,
    mois: u32,
    id: VirementId,
) -> Resultat<Option<NouveauVirement>> {
    if carte.type_compte != TypeCompte::CarteDebitDiffere {
        return Err(Erreur::CarteIncomplete(
            "ce compte n'est pas une carte à débit différé".into(),
        ));
    }
    let courant = carte
        .compte_lie
        .ok_or_else(|| Erreur::CarteIncomplete("compte courant rattaché manquant".into()))?;
    let (debut, fin) = cycle(carte, annee, mois)?;
    let total: crate::Montant = operations
        .iter()
        .filter(|o| {
            o.compte_id == carte.id && !o.est_virement() && o.date >= debut && o.date <= fin
        })
        .map(|o| o.montant)
        .sum();
    if !total.est_debit() {
        return Ok(None);
    }
    Ok(Some(NouveauVirement {
        id,
        date: fin,
        compte_source: courant,
        compte_destination: carte.id,
        montant_debite: -total,
        montant_credite: -total,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{CompteId, OperationId};
    use crate::montant::{Devise, Montant};

    fn d(a: i32, m: u32, j: u32) -> Date {
        date::nouvelle(a, m, j).unwrap()
    }

    fn carte(jour: u8) -> Compte {
        let mut c = Compte::nouveau(
            CompteId(2),
            "Carte Visa",
            TypeCompte::CarteDebitDiffere,
            Devise::EUR,
            Montant::ZERO,
            d(2026, 1, 1),
        );
        c.compte_lie = Some(CompteId(1));
        c.jour_prelevement = Some(jour);
        c
    }

    fn paiement(id: i64, date: Date, centimes: i64) -> Operation {
        Operation::nouvelle(
            OperationId(id),
            CompteId(2),
            date,
            Montant::centimes(centimes),
        )
    }

    #[test]
    fn trois_paiements_cb_donnent_un_prelevement_du_total_a_la_bonne_date() {
        // Critère de la tâche 1a.5.
        let ops = vec![
            paiement(1, d(2026, 11, 3), -2_500),
            paiement(2, d(2026, 11, 14), -4_000),
            paiement(3, d(2026, 11, 28), -1_050),
            paiement(4, d(2026, 10, 20), -9_999), // cycle précédent (prélevé le 28/10)
            paiement(5, d(2026, 11, 29), -777),   // cycle suivant
        ];
        let v = prelevement_du_mois(&carte(28), &ops, 2026, 11, VirementId(1))
            .unwrap()
            .unwrap();
        assert_eq!(v.date, d(2026, 11, 28));
        assert_eq!(v.montant_debite, Montant::centimes(7_550));
        assert_eq!(v.compte_source, CompteId(1));
        assert_eq!(v.compte_destination, CompteId(2));
    }

    #[test]
    fn jour_31_ramene_au_dernier_jour_et_passage_d_annee() {
        assert_eq!(date_prelevement(2027, 2, 31), Some(d(2027, 2, 28)));
        let (debut, fin) = cycle(&carte(15), 2027, 1).unwrap();
        assert_eq!((debut, fin), (d(2026, 12, 16), d(2027, 1, 15)));
    }

    #[test]
    fn rien_a_prelever_ou_carte_incomplete() {
        assert_eq!(
            prelevement_du_mois(&carte(28), &[], 2026, 11, VirementId(1)),
            Ok(None)
        );
        let mut sans_lien = carte(28);
        sans_lien.compte_lie = None;
        assert!(prelevement_du_mois(&sans_lien, &[], 2026, 11, VirementId(1)).is_err());
        let mut courant = carte(28);
        courant.type_compte = TypeCompte::CompteCourant;
        assert!(prelevement_du_mois(&courant, &[], 2026, 11, VirementId(1)).is_err());
    }

    #[test]
    fn un_prelevement_deja_fait_ne_compte_pas() {
        let mut deja = paiement(9, d(2026, 11, 28), 7_550);
        deja.virement_id = Some(VirementId(1));
        let ops = vec![paiement(1, d(2026, 11, 3), -2_000), deja];
        let v = prelevement_du_mois(&carte(28), &ops, 2026, 11, VirementId(2))
            .unwrap()
            .unwrap();
        assert_eq!(v.montant_debite, Montant::centimes(2_000));
    }
}

//! Pointage et rapprochement de fin de mois (§ 5, F-38 à F-42), à la manière de Money.

use crate::date::Date;
use serde::{Deserialize, Serialize};

use crate::erreur::{Erreur, Resultat};
use crate::ids::{CompteId, OperationId, RapprochementId};
use crate::montant::Montant;
use crate::operation::{EtatPointage, Operation};

/// Un rapprochement, en cours ou clôturé. Table `rapprochement`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rapprochement {
    pub id: RapprochementId,
    pub compte_id: CompteId,
    pub date_releve: Date,
    /// Repris du rapprochement précédent (ou solde d'ouverture du compte).
    pub solde_debut: Montant,
    /// Solde de fin indiqué sur le relevé.
    pub solde_fin: Montant,
    /// `None` tant que le rapprochement est en cours (ou en pause).
    pub date_cloture: Option<Date>,
    /// Opération d'ajustement « Écart de rapprochement », le cas échéant.
    pub ajustement_id: Option<OperationId>,
}

impl Rapprochement {
    /// Total pointé = solde de début + opérations du compte à l'état « pointé »
    /// datées jusqu'à la date du relevé.
    pub fn total_pointe(&self, operations: &[Operation]) -> Montant {
        self.solde_debut
            + operations
                .iter()
                .filter(|o| self.concerne(o) && o.etat == EtatPointage::Pointe)
                .map(|o| o.montant)
                .sum::<Montant>()
    }

    /// Écart restant affiché dans le bandeau : solde du relevé − total pointé.
    pub fn ecart(&self, operations: &[Operation]) -> Montant {
        self.solde_fin - self.total_pointe(operations)
    }

    /// Opérations à afficher sur l'écran de rapprochement : non rapprochées, jusqu'à la date du relevé.
    pub fn a_examiner<'a>(&self, operations: &'a [Operation]) -> Vec<&'a Operation> {
        operations
            .iter()
            .filter(|o| self.concerne(o) && o.etat != EtatPointage::Rapproche)
            .collect()
    }

    /// « Terminer » : si l'écart est nul, toutes les opérations pointées passent à « rapproché ».
    pub fn terminer(&mut self, operations: &mut [Operation], aujourd_hui: Date) -> Resultat<usize> {
        let ecart = self.ecart(operations);
        if !ecart.est_nul() {
            return Err(Erreur::EcartNonNul { ecart });
        }
        let mut nombre = 0;
        for op in operations.iter_mut() {
            if self.concerne(op) && op.etat == EtatPointage::Pointe {
                op.etat = EtatPointage::Rapproche;
                op.rapprochement_id = Some(self.id);
                nombre += 1;
            }
        }
        self.date_cloture = Some(aujourd_hui);
        Ok(nombre)
    }

    /// Aide à la recherche d'écart (F-41) : opérations non pointées dont le montant égale l'écart,
    /// et opérations pointées dont le montant vaut la moitié de l'écart au signe près
    /// (opération saisie avec le mauvais signe).
    pub fn suspects<'a>(&self, operations: &'a [Operation]) -> Vec<&'a Operation> {
        let ecart = self.ecart(operations);
        if ecart.est_nul() {
            return Vec::new();
        }
        let demi = ecart.en_centimes() % 2 == 0;
        operations
            .iter()
            .filter(|o| self.concerne(o) && o.etat != EtatPointage::Rapproche)
            .filter(|o| {
                (o.etat == EtatPointage::NonPointe && o.montant == ecart)
                    || (demi
                        && o.etat == EtatPointage::Pointe
                        && o.montant.en_centimes() * 2 == -ecart.en_centimes())
            })
            .collect()
    }

    fn concerne(&self, op: &Operation) -> bool {
        op.compte_id == self.compte_id && op.date <= self.date_releve
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(j: u32) -> Date {
        crate::date::nouvelle(2026, 11, j).unwrap()
    }

    fn op(id: i64, centimes: i64, etat: EtatPointage) -> Operation {
        let mut o = Operation::nouvelle(
            OperationId(id),
            CompteId(1),
            date(10),
            Montant::centimes(centimes),
        );
        o.etat = etat;
        o
    }

    fn rappro(solde_fin: i64) -> Rapprochement {
        Rapprochement {
            id: RapprochementId(1),
            compte_id: CompteId(1),
            date_releve: date(30),
            solde_debut: Montant::centimes(100_000),
            solde_fin: Montant::centimes(solde_fin),
            date_cloture: None,
            ajustement_id: None,
        }
    }

    #[test]
    fn ecart_nul_passe_les_pointees_en_rapprochees() {
        let mut ops = vec![
            op(1, -2_500, EtatPointage::Pointe),
            op(2, -1_000, EtatPointage::Pointe),
            op(3, -700, EtatPointage::NonPointe),
        ];
        let mut r = rappro(96_500);
        assert_eq!(r.ecart(&ops), Montant::ZERO);
        assert_eq!(r.terminer(&mut ops, date(30)), Ok(2));
        assert_eq!(ops[0].etat, EtatPointage::Rapproche);
        assert_eq!(ops[1].rapprochement_id, Some(RapprochementId(1)));
        assert_eq!(ops[2].etat, EtatPointage::NonPointe);
        assert!(r.date_cloture.is_some());
    }

    #[test]
    fn ecart_non_nul_refuse_et_suspects_trouves() {
        let mut ops = vec![
            op(1, -2_500, EtatPointage::Pointe),
            op(2, -700, EtatPointage::NonPointe),
        ];
        let mut r = rappro(96_800);
        assert_eq!(r.ecart(&ops), Montant::centimes(-700));
        let suspects: Vec<_> = r.suspects(&ops).iter().map(|o| o.id).collect();
        assert_eq!(suspects, vec![OperationId(2)]);
        assert_eq!(
            r.terminer(&mut ops, date(30)),
            Err(Erreur::EcartNonNul {
                ecart: Montant::centimes(-700)
            })
        );
    }

    #[test]
    fn mauvais_signe_detecte() {
        // Remboursement de 15 € saisi comme une dépense : l'écart vaut 30 €.
        let ops = vec![op(1, -1_500, EtatPointage::Pointe)];
        let r = rappro(101_500);
        assert_eq!(r.ecart(&ops), Montant::centimes(3_000));
        assert_eq!(r.suspects(&ops).len(), 1);
    }
}

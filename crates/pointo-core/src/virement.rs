//! Virements entre comptes (§ 3.7, F-26 à F-29).
//!
//! Un virement relie deux opérations : la sortie (montant négatif) et l'entrée (montant positif).
//! Modifier ou supprimer l'une doit modifier l'autre (F-26) : c'est `pointo-store` qui garantit
//! cette cohérence dans une transaction.

use crate::date::Date;
use serde::{Deserialize, Serialize};

use crate::erreur::{Erreur, Resultat};
use crate::ids::{CompteId, OperationId, VirementId};
use crate::montant::Montant;
use crate::operation::{MoyenPaiement, Operation};

/// Lien entre les deux opérations d'un virement. Table `virement`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Virement {
    pub id: VirementId,
    pub operation_sortie_id: OperationId,
    pub operation_entree_id: OperationId,
}

/// Paramètres d'un nouveau virement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NouveauVirement {
    pub id: VirementId,
    pub date: Date,
    pub compte_source: CompteId,
    pub compte_destination: CompteId,
    /// Montant débité du compte source (positif), dans sa devise.
    pub montant_debite: Montant,
    /// Montant crédité sur le compte destination (positif), dans sa devise.
    /// Égal à `montant_debite` si les deux comptes ont la même devise (F-27).
    pub montant_credite: Montant,
}

impl NouveauVirement {
    /// Construit les deux opérations liées. Les identifiants sont fournis par le stockage.
    pub fn operations(
        &self,
        id_sortie: OperationId,
        id_entree: OperationId,
    ) -> Resultat<(Operation, Operation, Virement)> {
        if !self.montant_debite.est_credit() || !self.montant_credite.est_credit() {
            return Err(Erreur::MontantInvalide(
                "un virement doit porter des montants positifs".into(),
            ));
        }
        let mut sortie = Operation::nouvelle(
            id_sortie,
            self.compte_source,
            self.date,
            -self.montant_debite,
        );
        let mut entree = Operation::nouvelle(
            id_entree,
            self.compte_destination,
            self.date,
            self.montant_credite,
        );
        for op in [&mut sortie, &mut entree] {
            op.virement_id = Some(self.id);
            op.moyen_paiement = Some(MoyenPaiement::Virement);
        }
        let lien = Virement {
            id: self.id,
            operation_sortie_id: id_sortie,
            operation_entree_id: id_entree,
        };
        Ok((sortie, entree, lien))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virement_courant_vers_livret_a() {
        let v = NouveauVirement {
            id: VirementId(1),
            date: crate::date::nouvelle(2026, 12, 5).unwrap(),
            compte_source: CompteId(1),
            compte_destination: CompteId(2),
            montant_debite: Montant::centimes(10_000),
            montant_credite: Montant::centimes(10_000),
        };
        let (sortie, entree, lien) = v.operations(OperationId(10), OperationId(11)).unwrap();
        assert_eq!(sortie.montant, Montant::centimes(-10_000));
        assert_eq!(entree.montant, Montant::centimes(10_000));
        assert!(sortie.est_virement() && entree.est_virement());
        assert_eq!(lien.operation_entree_id, OperationId(11));
    }
}

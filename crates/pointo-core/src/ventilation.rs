//! Ventilation d'une opération sur plusieurs catégories (F-19).

use serde::{Deserialize, Serialize};

use crate::erreur::{Erreur, Resultat};
use crate::ids::CategorieId;
use crate::montant::Montant;

/// Une ligne de ventilation. Table `ligne_ventilation`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneVentilation {
    pub categorie_id: CategorieId,
    /// Même signe que l'opération (négatif pour une dépense).
    pub montant: Montant,
    pub memo: String,
    /// Texte de l'article extrait d'un ticket par l'IA (lot 2).
    pub article: Option<String>,
}

/// Reste non affecté = montant de l'opération − somme des lignes.
/// Zéro quand la ventilation est complète.
pub fn reste_non_affecte(montant_operation: Montant, lignes: &[LigneVentilation]) -> Montant {
    montant_operation - lignes.iter().map(|l| l.montant).sum::<Montant>()
}

/// Vérifie que le total des lignes égale le montant de l'opération (F-19).
pub fn verifier(montant_operation: Montant, lignes: &[LigneVentilation]) -> Resultat<()> {
    let reste = reste_non_affecte(montant_operation, lignes);
    if lignes.is_empty() || reste.est_nul() {
        Ok(())
    } else {
        Err(Erreur::VentilationIncomplete { reste })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ligne(cat: i64, centimes: i64) -> LigneVentilation {
        LigneVentilation {
            categorie_id: CategorieId(cat),
            montant: Montant::centimes(centimes),
            memo: String::new(),
            article: None,
        }
    }

    #[test]
    fn ticket_de_supermarche_du_cahier_des_charges() {
        // 42,10 € Alimentation + 12,90 € Maison + 6,50 € Hygiène = 61,50 €
        let lignes = vec![ligne(1, -4210), ligne(2, -1290), ligne(3, -650)];
        assert_eq!(verifier(Montant::centimes(-6150), &lignes), Ok(()));
    }

    #[test]
    fn reste_non_affecte_signale() {
        let lignes = vec![ligne(1, -4210), ligne(2, -1290)];
        assert_eq!(
            verifier(Montant::centimes(-6150), &lignes),
            Err(Erreur::VentilationIncomplete {
                reste: Montant::centimes(-650)
            })
        );
    }
}

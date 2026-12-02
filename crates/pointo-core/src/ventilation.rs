//! Ventilation d'une opération sur plusieurs catégories (F-19). Comme dans Money, une ligne peut
//! aussi envoyer sa part vers un autre compte (virement) : la part de capital d'une mensualité
//! de prêt, par exemple. Une telle ligne n'a pas de catégorie et ne compte ni en dépense ni en
//! revenu.

use serde::{Deserialize, Serialize};

use crate::erreur::{Erreur, Resultat};
use crate::ids::{CategorieId, CompteId};
use crate::montant::Montant;

/// Une ligne de ventilation. Table `ligne_ventilation`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneVentilation {
    /// Catégorie de la ligne ; vide pour une ligne de virement.
    pub categorie_id: Option<CategorieId>,
    /// Même signe que l'opération (négatif pour une dépense).
    pub montant: Montant,
    pub memo: String,
    /// Texte de l'article extrait d'un ticket par l'IA (lot 2).
    pub article: Option<String>,
    /// Virement : la part va vers ce compte (une opération miroir y est créée).
    #[serde(default)]
    pub compte_virement: Option<CompteId>,
}

impl LigneVentilation {
    /// Ligne classée dans une catégorie.
    pub fn categorie(categorie_id: CategorieId, montant: Montant, memo: impl Into<String>) -> Self {
        LigneVentilation {
            categorie_id: Some(categorie_id),
            montant,
            memo: memo.into(),
            article: None,
            compte_virement: None,
        }
    }

    /// Ligne de virement vers un autre compte.
    pub fn virement(compte: CompteId, montant: Montant, memo: impl Into<String>) -> Self {
        LigneVentilation {
            categorie_id: None,
            montant,
            memo: memo.into(),
            article: None,
            compte_virement: Some(compte),
        }
    }

    pub fn est_virement(&self) -> bool {
        self.compte_virement.is_some()
    }
}

/// Reste non affecté = montant de l'opération − somme des lignes.
/// Zéro quand la ventilation est complète.
pub fn reste_non_affecte(montant_operation: Montant, lignes: &[LigneVentilation]) -> Montant {
    montant_operation - lignes.iter().map(|l| l.montant).sum::<Montant>()
}

/// Vérifie que le total des lignes égale le montant de l'opération (F-19).
pub fn verifier(montant_operation: Montant, lignes: &[LigneVentilation]) -> Resultat<()> {
    if lignes
        .iter()
        .any(|l| l.categorie_id.is_some() == l.compte_virement.is_some())
    {
        return Err(Erreur::VentilationLigneInvalide);
    }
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
        LigneVentilation::categorie(CategorieId(cat), Montant::centimes(centimes), "")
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

    #[test]
    fn ligne_de_virement_sans_categorie() {
        let mut lignes = vec![
            ligne(1, -25_000),
            LigneVentilation::virement(CompteId(9), Montant::centimes(-30_460), "Capital"),
        ];
        assert_eq!(verifier(Montant::centimes(-55_460), &lignes), Ok(()));
        lignes[1].categorie_id = Some(CategorieId(2));
        assert_eq!(
            verifier(Montant::centimes(-55_460), &lignes),
            Err(Erreur::VentilationLigneInvalide)
        );
        lignes[1].categorie_id = None;
        lignes[1].compte_virement = None;
        assert_eq!(
            verifier(Montant::centimes(-55_460), &lignes),
            Err(Erreur::VentilationLigneInvalide)
        );
    }
}

//! Règles d'affectation automatique sans IA (F-20) :
//! « si le tiers contient X, alors catégorie Y », appliquées à la saisie et à l'import.

use serde::{Deserialize, Serialize};

use crate::ids::{CategorieId, RegleId, TiersId};

/// Champ testé par une règle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChampRegle {
    /// Nom du tiers ou libellé bancaire.
    Libelle,
    Memo,
}

/// Opérateur de comparaison (insensible à la casse).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperateurRegle {
    Contient,
    CommencePar,
    EgalA,
}

/// Une règle. Table `regle`. La plus petite `priorite` gagne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regle {
    pub id: RegleId,
    pub champ: ChampRegle,
    pub operateur: OperateurRegle,
    pub valeur: String,
    pub categorie: Option<CategorieId>,
    pub tiers: Option<TiersId>,
    pub priorite: i32,
}

impl Regle {
    /// La règle s'applique-t-elle à ce texte ?
    pub fn correspond(&self, texte: &str) -> bool {
        let texte = texte.to_lowercase();
        let valeur = self.valeur.to_lowercase();
        match self.operateur {
            OperateurRegle::Contient => texte.contains(&valeur),
            OperateurRegle::CommencePar => texte.starts_with(&valeur),
            OperateurRegle::EgalA => texte.trim() == valeur.trim(),
        }
    }
}

/// Première règle (par priorité) qui correspond au libellé ou au mémo.
pub fn premiere_regle<'a>(regles: &'a [Regle], libelle: &str, memo: &str) -> Option<&'a Regle> {
    let mut triees: Vec<&Regle> = regles.iter().collect();
    triees.sort_by_key(|r| r.priorite);
    triees.into_iter().find(|r| match r.champ {
        ChampRegle::Libelle => r.correspond(libelle),
        ChampRegle::Memo => r.correspond(memo),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_regle_prioritaire_gagne() {
        let regles = vec![
            Regle {
                id: RegleId(1),
                champ: ChampRegle::Libelle,
                operateur: OperateurRegle::Contient,
                valeur: "carref".into(),
                categorie: Some(CategorieId(10)),
                tiers: None,
                priorite: 20,
            },
            Regle {
                id: RegleId(2),
                champ: ChampRegle::Libelle,
                operateur: OperateurRegle::Contient,
                valeur: "CARREF MKT".into(),
                categorie: Some(CategorieId(11)),
                tiers: None,
                priorite: 10,
            },
        ];
        let r = premiere_regle(&regles, "CB CARREF MKT 2811 LYON", "").unwrap();
        assert_eq!(r.id, RegleId(2));
        assert!(premiere_regle(&regles, "SNCF", "").is_none());
    }
}

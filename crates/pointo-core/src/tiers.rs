//! Tiers (bénéficiaires, commerçants, employeurs) et saisie semi-automatique (F-14).

use serde::{Deserialize, Serialize};

use crate::ids::{CategorieId, TiersId};

/// Un tiers. Table `tiers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tiers {
    pub id: TiersId,
    pub nom: String,
    pub categorie_par_defaut: Option<CategorieId>,
    /// Libellés bancaires déjà rencontrés pour ce tiers (« CB CARREF MKT 2811 »).
    pub libelles_bancaires: Vec<String>,
}

/// Saisie semi-automatique : tiers dont le nom commence par `saisie` (insensible à la casse),
/// puis ceux qui le contiennent. F-14 : « Carr » propose « Carrefour ».
pub fn suggerer<'a>(tous: &'a [Tiers], saisie: &str) -> Vec<&'a Tiers> {
    let saisie = saisie.trim().to_lowercase();
    if saisie.is_empty() {
        return Vec::new();
    }
    let (mut debut, mut milieu): (Vec<&Tiers>, Vec<&Tiers>) = (Vec::new(), Vec::new());
    for t in tous {
        let nom = t.nom.to_lowercase();
        if nom.starts_with(&saisie) {
            debut.push(t);
        } else if nom.contains(&saisie) {
            milieu.push(t);
        }
    }
    debut.extend(milieu);
    debut
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiers(id: i64, nom: &str) -> Tiers {
        Tiers {
            id: TiersId(id),
            nom: nom.into(),
            categorie_par_defaut: None,
            libelles_bancaires: vec![],
        }
    }

    #[test]
    fn carr_propose_carrefour_en_premier() {
        let tous = vec![
            tiers(1, "Boulangerie"),
            tiers(2, "Le Carré"),
            tiers(3, "Carrefour"),
        ];
        let noms: Vec<_> = suggerer(&tous, "carr")
            .iter()
            .map(|t| t.nom.as_str())
            .collect();
        assert_eq!(noms, ["Carrefour", "Le Carré"]);
    }
}

//! Catégories sur deux niveaux (F-18).

use serde::{Deserialize, Serialize};

use crate::ids::CategorieId;

/// Dépense ou revenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NatureCategorie {
    Depense,
    Revenu,
}

/// Une catégorie ou sous-catégorie (`parent_id` renseigné). Table `categorie`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Categorie {
    pub id: CategorieId,
    pub parent_id: Option<CategorieId>,
    pub nom: String,
    pub nature: NatureCategorie,
}

/// Nom de la catégorie spéciale utilisée par les ajustements de rapprochement (§ 5.2).
pub const CATEGORIE_ECART_RAPPROCHEMENT: &str = "Écart de rapprochement";

/// Catégories fournies par défaut à la création d'un fichier : (parent, sous-catégories).
/// À ajuster avec la liste de catégories Money de Damien (§ 11.3).
pub const CATEGORIES_PAR_DEFAUT: &[(&str, NatureCategorie, &[&str])] = &[
    (
        "Alimentation",
        NatureCategorie::Depense,
        &["Supermarché", "Boulangerie", "Restaurant"],
    ),
    (
        "Logement",
        NatureCategorie::Depense,
        &["Loyer", "Électricité", "Eau", "Assurance habitation"],
    ),
    (
        "Transport",
        NatureCategorie::Depense,
        &["Carburant", "Transports en commun", "Entretien véhicule"],
    ),
    (
        "Maison",
        NatureCategorie::Depense,
        &["Équipement", "Bricolage"],
    ),
    (
        "Santé",
        NatureCategorie::Depense,
        &["Médecin", "Pharmacie", "Mutuelle"],
    ),
    ("Hygiène", NatureCategorie::Depense, &[]),
    (
        "Loisirs",
        NatureCategorie::Depense,
        &["Sorties", "Vacances", "Abonnements"],
    ),
    (
        "Communication",
        NatureCategorie::Depense,
        &["Internet", "Téléphone"],
    ),
    ("Impôts et taxes", NatureCategorie::Depense, &[]),
    ("Frais bancaires", NatureCategorie::Depense, &[]),
    (
        "Divers",
        NatureCategorie::Depense,
        &[CATEGORIE_ECART_RAPPROCHEMENT],
    ),
    ("Salaire", NatureCategorie::Revenu, &[]),
    ("Intérêts", NatureCategorie::Revenu, &[]),
    ("Remboursements", NatureCategorie::Revenu, &[]),
    ("Autres revenus", NatureCategorie::Revenu, &[]),
];

impl Categorie {
    pub fn est_sous_categorie(&self) -> bool {
        self.parent_id.is_some()
    }

    /// Nom complet « Parent > Enfant », à partir de la liste de toutes les catégories.
    pub fn nom_complet(&self, toutes: &[Categorie]) -> String {
        match self
            .parent_id
            .and_then(|p| toutes.iter().find(|c| c.id == p))
        {
            Some(parent) => format!("{} > {}", parent.nom, self.nom),
            None => self.nom.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nom_complet_sur_deux_niveaux() {
        let alim = Categorie {
            id: CategorieId(1),
            parent_id: None,
            nom: "Alimentation".into(),
            nature: NatureCategorie::Depense,
        };
        let supermarche = Categorie {
            id: CategorieId(2),
            parent_id: Some(CategorieId(1)),
            nom: "Supermarché".into(),
            nature: NatureCategorie::Depense,
        };
        let toutes = vec![alim.clone(), supermarche.clone()];
        assert_eq!(
            supermarche.nom_complet(&toutes),
            "Alimentation > Supermarché"
        );
        assert_eq!(alim.nom_complet(&toutes), "Alimentation");
    }

    #[test]
    fn categories_par_defaut_contiennent_l_ecart_de_rapprochement() {
        assert!(CATEGORIES_PAR_DEFAUT
            .iter()
            .any(|(_, _, enfants)| enfants.contains(&CATEGORIE_ECART_RAPPROCHEMENT)));
    }
}

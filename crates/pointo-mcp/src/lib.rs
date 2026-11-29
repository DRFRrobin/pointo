//! # pointo-mcp — lot 2
//!
//! Serveur MCP intégré (§ 7.3) : Claude Desktop ou LM Studio appellent Pointo.
//! Règle de sécurité (F-64) : **lecture seule, plus création de brouillons**. Aucun outil ne
//! modifie ni ne supprime une opération existante. Le serveur n'est actif que si Pointo est
//! ouvert et l'option cochée (F-65).
//!
//! Bibliothèque envisagée : `rmcp` (SDK MCP officiel en Rust).

/// Droit d'écriture d'un outil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ecriture {
    Aucune,
    BrouillonSeulement,
}

/// Description d'un outil exposé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outil {
    pub nom: &'static str,
    pub description: &'static str,
    pub ecriture: Ecriture,
}

/// Les outils du § 7.3.
pub const OUTILS: &[Outil] = &[
    Outil {
        nom: "lister_comptes",
        description: "Comptes, types et soldes",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "lister_categories",
        description: "Arbre des catégories",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "chercher_operations",
        description: "Recherche d'opérations par période, tiers, catégorie ou montant",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "recapitulatif",
        description: "Totaux par catégorie sur une période",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "proposer_operation",
        description:
            "Crée une opération en brouillon (boîte « À valider »), avec ventilation et photo",
        ecriture: Ecriture::BrouillonSeulement,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aucun_outil_ne_modifie_l_existant() {
        // F-64 : seul `proposer_operation` écrit, et uniquement un brouillon.
        let ecrivains: Vec<_> = OUTILS
            .iter()
            .filter(|o| o.ecriture != Ecriture::Aucune)
            .collect();
        assert_eq!(ecrivains.len(), 1);
        assert_eq!(ecrivains[0].nom, "proposer_operation");
        assert_eq!(ecrivains[0].ecriture, Ecriture::BrouillonSeulement);
    }
}

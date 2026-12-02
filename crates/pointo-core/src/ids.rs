//! Identifiants typés : impossible de passer un `CompteId` là où un `OperationId` est attendu.

use serde::{Deserialize, Serialize};

macro_rules! identifiant {
    ($(#[$doc:meta])* $nom:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $nom(pub i64);

        impl std::fmt::Display for $nom {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

identifiant!(
    /// Identifiant d'un compte (table `compte`).
    CompteId
);
identifiant!(
    /// Identifiant d'une opération (table `operation`).
    OperationId
);
identifiant!(
    /// Identifiant d'une catégorie (table `categorie`).
    CategorieId
);
identifiant!(
    /// Identifiant d'un tiers (table `tiers`).
    TiersId
);
identifiant!(
    /// Identifiant d'une échéance (table `echeance`).
    EcheanceId
);
identifiant!(
    /// Identifiant d'un virement (table `virement`).
    VirementId
);
identifiant!(
    /// Identifiant d'un rapprochement (table `rapprochement`).
    RapprochementId
);
identifiant!(
    /// Identifiant d'un lot d'import (table `import`).
    ImportId
);
identifiant!(
    /// Identifiant d'une règle d'affectation (table `regle`).
    RegleId
);
identifiant!(
    /// Identifiant d'une pièce jointe (table `piece_jointe`).
    PieceJointeId
);
identifiant!(
    /// Identifiant d'un titre de placement (table `titre`).
    TitreId
);
identifiant!(
    /// Identifiant d'un mouvement de titres (table `mouvement_titre`).
    MouvementId
);

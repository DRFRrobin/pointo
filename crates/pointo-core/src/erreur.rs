//! Erreurs métier communes.

use crate::montant::Devise;

/// Résultat standard de `pointo-core`.
pub type Resultat<T> = Result<T, Erreur>;

/// Erreurs métier. Les messages sont destinés à être affichés tels quels à l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Erreur {
    #[error("montant invalide : « {0} »")]
    MontantInvalide(String),

    #[error("code devise invalide : « {0} » (attendu : code ISO 4217 sur 3 lettres, ex. EUR)")]
    DeviseInvalide(String),

    #[error("opération impossible entre deux devises différentes ({0} et {1})")]
    DevisesDifferentes(Devise, Devise),

    #[error("dépassement de capacité lors d'un calcul de montant")]
    Depassement,

    #[error(
        "la ventilation ne correspond pas au montant de l'opération : reste non affecté {reste}"
    )]
    VentilationIncomplete { reste: crate::montant::Montant },

    #[error(
        "l'opération est rapprochée : une confirmation explicite est nécessaire pour la modifier"
    )]
    OperationRapprochee,

    #[error("le rapprochement ne peut pas être terminé : écart restant {ecart}")]
    EcartNonNul { ecart: crate::montant::Montant },

    #[error("carte à débit différé incomplète : {0}")]
    CarteIncomplete(String),

    #[error("échéance invalide : {0}")]
    EcheanceInvalide(String),

    #[error("chaque ligne de ventilation va soit dans une catégorie, soit vers un compte")]
    VentilationLigneInvalide,

    #[error("prêt invalide : {0}")]
    PretInvalide(String),

    #[error("placement invalide : {0}")]
    PlacementInvalide(String),
}

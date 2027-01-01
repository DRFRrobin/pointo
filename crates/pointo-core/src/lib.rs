//! # pointo-core
//!
//! Cœur métier de Pointo, indépendant de l'interface, de la base de données et de l'IA
//! (cahier des charges, § 10). Tout ce qui calcule un solde, une échéance ou un
//! rapprochement vit ici et se teste sans fenêtre ni fichier.
//!
//! Règle d'or (§ 9) : **aucun montant en nombre à virgule flottante**. Les montants sont
//! des entiers dans la plus petite unité de la devise (centimes pour l'euro), voir [`Montant`].

pub mod abonnement;
pub mod analyse;
pub mod anomalie;
pub mod bce;
pub mod budget;
pub mod carte;
pub mod categorie;
pub mod change;
pub mod compte;
pub mod date;
pub mod echeance;
pub mod erreur;
pub mod ids;
pub mod montant;
pub mod objectif;
pub mod operation;
pub mod placement;
pub mod pret;
pub mod prevision;
pub mod programmes;
pub mod rapprochement;
pub mod recapitulatif;
pub mod regle;
pub mod solde;
pub mod tiers;
pub mod ventilation;
pub mod virement;

pub use categorie::{Categorie, NatureCategorie};
pub use compte::{Compte, GroupeCompte, TypeCompte};
pub use date::Date;
pub use echeance::{Duree, Echeance, Frequence, JourEcheance, ModeEcheance, Periode};
pub use erreur::{Erreur, Resultat};
pub use ids::*;
pub use montant::{Devise, Montant};
pub use operation::{EtatPointage, MoyenPaiement, Operation};
pub use rapprochement::Rapprochement;
pub use solde::Soldes;
pub use tiers::Tiers;
pub use ventilation::LigneVentilation;
pub use virement::Virement;

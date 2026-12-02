//! # pointo-ia — étape 2
//!
//! L'IA est **optionnelle** et ne fait que **proposer** (§ 7). Ce crate contient :
//! - [`client`] : les requêtes vers LM Studio (API compatible OpenAI, sur le PC) ou Claude
//!   (API Anthropic, clé dans le gestionnaire d'identifiants Windows), sans réseau : c'est
//!   l'application qui les envoie ;
//! - [`categorisation`] : tiers lisible et catégorie proposés pour les lignes importées ;
//! - [`photo`] : la préparation de la photo (redressement, contraste, réduction) ;
//! - le schéma structuré d'un ticket extrait ([`TicketExtrait`]) ;
//! - les contrôles de cohérence avant l'écran de validation ([`verifier_coherence`]).

pub mod assistant;
pub mod categorisation;
pub mod client;
pub mod photo;

use pointo_core::date::Date;
use pointo_core::{Devise, Montant};
use serde::{Deserialize, Serialize};

/// Réglages IA (F-57). Désactivée par défaut.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "fournisseur", rename_all = "snake_case")]
pub enum ReglagesIa {
    #[default]
    Desactivee,
    /// Rien ne quitte le PC (F-58).
    LmStudio { adresse: String, modele: String },
    /// La photo est envoyée à Anthropic (F-58). La clé n'est jamais stockée ici.
    Claude { modele: String },
}

/// Une ligne d'article lue sur le ticket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArticleExtrait {
    pub libelle: String,
    pub quantite: Option<u32>,
    /// Prix total de la ligne, positif.
    pub prix: Montant,
    pub categorie_proposee: Option<String>,
}

/// Résultat structuré renvoyé par le modèle (§ 7.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketExtrait {
    pub commercant: Option<String>,
    pub date: Option<Date>,
    pub total_ttc: Montant,
    pub devise: Devise,
    pub moyen_paiement: Option<String>,
    pub articles: Vec<ArticleExtrait>,
    /// Confiance par champ, 0 à 100.
    pub confiance: Vec<(String, u8)>,
}

/// Champ à signaler en orange sur l'écran de validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alerte {
    SommeDesLignesDifferente { somme: Montant, total: Montant },
    DateDansLeFutur(Date),
    DateTropAncienne(Date),
    TotalNulOuNegatif,
}

impl Alerte {
    /// Message affiché à côté du champ concerné.
    pub fn message(&self, devise: Devise) -> String {
        match self {
            Alerte::SommeDesLignesDifferente { somme, total } => format!(
                "La somme des articles ({}) ne correspond pas au total ({}).",
                somme.formater(devise),
                total.formater(devise)
            ),
            Alerte::DateDansLeFutur(d) => format!("La date lue ({d}) est dans le futur."),
            Alerte::DateTropAncienne(d) => format!("La date lue ({d}) a plus d'un an."),
            Alerte::TotalNulOuNegatif => "Le total lu est nul ou négatif.".into(),
        }
    }
}

/// Contrôles de cohérence (§ 7.2) : somme des lignes = total, date plausible.
pub fn verifier_coherence(ticket: &TicketExtrait, aujourd_hui: Date) -> Vec<Alerte> {
    let mut alertes = Vec::new();
    if !ticket.total_ttc.est_credit() {
        alertes.push(Alerte::TotalNulOuNegatif);
    }
    if !ticket.articles.is_empty() {
        let somme: Montant = ticket.articles.iter().map(|a| a.prix).sum();
        if somme != ticket.total_ttc {
            alertes.push(Alerte::SommeDesLignesDifferente {
                somme,
                total: ticket.total_ttc,
            });
        }
    }
    if let Some(date) = ticket.date {
        if date > aujourd_hui {
            alertes.push(Alerte::DateDansLeFutur(date));
        } else if pointo_core::date::jours_entre(date, aujourd_hui) > 365 {
            alertes.push(Alerte::DateTropAncienne(date));
        }
    }
    alertes
}

/// Erreurs d'appel au modèle. En cas d'échec, l'opération s'ouvre vide avec la photo (F-63).
#[derive(Debug, thiserror::Error)]
pub enum ErreurIa {
    #[error("l'IA est désactivée")]
    Desactivee,
    #[error("réglage à corriger : {0}")]
    Configuration(String),
    #[error("le service d'IA ne répond pas : {0}")]
    Injoignable(String),
    #[error("réponse illisible du modèle : {0}")]
    ReponseInvalide(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(2026, m, j).unwrap()
    }

    fn article(prix: i64) -> ArticleExtrait {
        ArticleExtrait {
            libelle: "x".into(),
            quantite: Some(1),
            prix: Montant::centimes(prix),
            categorie_proposee: None,
        }
    }

    #[test]
    fn ticket_coherent_sans_alerte() {
        let t = TicketExtrait {
            commercant: Some("Carrefour".into()),
            date: Some(date(11, 28)),
            total_ttc: Montant::centimes(6_150),
            devise: Devise::EUR,
            moyen_paiement: None,
            articles: vec![article(4_210), article(1_290), article(650)],
            confiance: vec![],
        };
        assert!(verifier_coherence(&t, date(11, 29)).is_empty());
    }

    #[test]
    fn somme_fausse_et_date_future_signalees() {
        let t = TicketExtrait {
            commercant: None,
            date: Some(date(12, 25)),
            total_ttc: Montant::centimes(6_150),
            devise: Devise::EUR,
            moyen_paiement: None,
            articles: vec![article(4_210)],
            confiance: vec![],
        };
        let alertes = verifier_coherence(&t, date(11, 29));
        assert_eq!(alertes.len(), 2);
    }

    #[test]
    fn reglages_par_defaut_desactives() {
        assert_eq!(ReglagesIa::default(), ReglagesIa::Desactivee);
        let json = serde_json::to_string(&ReglagesIa::default()).unwrap();
        assert_eq!(json, r#"{"fournisseur":"desactivee"}"#);
    }
}

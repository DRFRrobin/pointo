//! # pointo-ia — étape 2
//!
//! L'IA est **optionnelle** et ne fait que **proposer** (§ 7). Ce crate contient :
//! - [`client`] : les requêtes vers un modèle local (LM Studio, Ollama), un service compatible
//!   OpenAI (Gemini, Groq, OpenRouter… avec leurs offres gratuites) ou Claude (API Anthropic),
//!   sans réseau : c'est l'application qui les envoie. Les clés d'API restent dans le
//!   gestionnaire d'identifiants de Windows ;
//! - [`categorisation`] : tiers lisible et catégorie proposés pour les lignes importées ;
//! - [`photo`] : la préparation de la photo (redressement, contraste, réduction) ;
//! - le schéma structuré d'un ticket extrait ([`TicketExtrait`]) ;
//! - les contrôles de cohérence avant l'écran de validation ([`verifier_coherence`]).

pub mod acp;
pub mod assistant;
pub mod balisage;
pub mod categorisation;
pub mod client;
pub mod langue;
pub mod node;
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
    /// Un service à l'API compatible OpenAI (`/chat/completions`) : Ollama sur le PC, ou une
    /// offre en ligne (Gemini, Groq, OpenRouter, autre). `adresse` est la racine de l'API
    /// (`…/v1`). La clé éventuelle n'est jamais stockée ici.
    Compatible {
        service: Service,
        adresse: String,
        modele: String,
    },
    /// L'agent Claude par l'Agent Client Protocol : l'adaptateur
    /// `@agentclientprotocol/claude-agent-acp` lancé sur le PC par `npx` (Node.js requis), qui
    /// envoie les demandes à Anthropic avec la clé Claude. `modele` vide : celui de
    /// l'adaptateur. Voir [`acp`].
    AgentAcp {
        #[serde(default)]
        modele: String,
    },
}

/// Services compatibles OpenAI proposés dans les Paramètres, avec leurs valeurs par défaut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    /// Ollama, sur le PC : gratuit, rien ne quitte l'ordinateur.
    Ollama,
    /// Google Gemini (AI Studio), offre gratuite avec une clé.
    Gemini,
    /// Groq, offre gratuite avec une clé.
    Groq,
    /// OpenRouter, modèles « :free » gratuits avec une clé.
    #[serde(rename = "openrouter")]
    OpenRouter,
    /// Toute autre API compatible OpenAI ; clé facultative.
    Autre,
}

impl Service {
    pub const TOUS: [Service; 5] = [
        Service::Ollama,
        Service::Gemini,
        Service::Groq,
        Service::OpenRouter,
        Service::Autre,
    ];

    /// Nom affiché.
    pub fn nom(self) -> &'static str {
        match self {
            Service::Ollama => "Ollama",
            Service::Gemini => "Google Gemini",
            Service::Groq => "Groq",
            Service::OpenRouter => "OpenRouter",
            Service::Autre => "le service",
        }
    }

    /// Racine de l'API compatible OpenAI.
    pub fn adresse_par_defaut(self) -> &'static str {
        match self {
            Service::Ollama => "http://localhost:11434/v1",
            Service::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            Service::Groq => "https://api.groq.com/openai/v1",
            Service::OpenRouter => "https://openrouter.ai/api/v1",
            Service::Autre => "",
        }
    }

    /// Modèle proposé tant que « Tester la connexion » n'a pas donné la liste.
    pub fn modele_par_defaut(self) -> &'static str {
        match self {
            Service::Gemini => "gemini-flash-latest",
            Service::Groq => "meta-llama/llama-4-scout-17b-16e-instruct",
            Service::OpenRouter => "openrouter/free",
            Service::Ollama | Service::Autre => "",
        }
    }

    /// Une clé d'API est obligatoire (Ollama n'en a pas, elle est facultative pour « autre »).
    pub fn cle_requise(self) -> bool {
        matches!(self, Service::Gemini | Service::Groq | Service::OpenRouter)
    }

    /// Nom de la clé dans le gestionnaire d'identifiants de Windows.
    pub fn nom_coffre(self) -> Option<&'static str> {
        match self {
            Service::Ollama => None,
            Service::Gemini => Some("cle-api-gemini"),
            Service::Groq => Some("cle-api-groq"),
            Service::OpenRouter => Some("cle-api-openrouter"),
            Service::Autre => Some("cle-api-compatible"),
        }
    }
}

/// IA de secours (Paramètres › Intelligence artificielle › Ordre d'utilisation) : si l'IA
/// par défaut (`ia.json`, inchangé) ne répond pas, Pointo essaie celles-ci dans l'ordre.
/// Rangé à part (`ia-secours.json`) pour que les anciennes versions lisent toujours `ia.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReglagesSecours {
    /// Basculer sur la suivante quand une IA échoue (désactivé : seule l'IA par défaut sert).
    pub bascule: bool,
    /// IA de secours, dans l'ordre où les essayer.
    pub secours: Vec<ReglagesIa>,
}

impl ReglagesSecours {
    /// IA à essayer, dans l'ordre : l'IA par défaut, puis les secours si la bascule est
    /// activée. Les entrées « désactivée » et les doublons sont écartés.
    pub fn candidats(&self, principale: &ReglagesIa) -> Vec<ReglagesIa> {
        let mut liste: Vec<ReglagesIa> = Vec::new();
        let secours = if self.bascule { &self.secours[..] } else { &[] };
        for r in std::iter::once(principale).chain(secours) {
            if *r != ReglagesIa::Desactivee && !liste.contains(r) {
                liste.push(r.clone());
            }
        }
        liste
    }
}

/// Nom de la clé Claude dans le gestionnaire d'identifiants de Windows.
pub const COFFRE_CLAUDE: &str = "cle-api-claude";

impl ReglagesIa {
    /// Nom de la clé d'API à lire dans le gestionnaire d'identifiants (aucune : modèle local).
    pub fn nom_coffre(&self) -> Option<&'static str> {
        match self {
            // L'agent ACP lit la même clé que Claude.
            ReglagesIa::Claude { .. } | ReglagesIa::AgentAcp { .. } => Some(COFFRE_CLAUDE),
            ReglagesIa::Compatible { service, .. } => service.nom_coffre(),
            ReglagesIa::Desactivee | ReglagesIa::LmStudio { .. } => None,
        }
    }

    /// Nom affiché (messages de bascule, ordre d'utilisation).
    pub fn nom(&self) -> &'static str {
        match self {
            ReglagesIa::Desactivee => "IA désactivée",
            ReglagesIa::LmStudio { .. } => "LM Studio",
            ReglagesIa::Claude { .. } => "Claude",
            ReglagesIa::AgentAcp { .. } => "Agent ACP (Claude)",
            ReglagesIa::Compatible {
                service: Service::Autre,
                ..
            } => "Autre service",
            ReglagesIa::Compatible { service, .. } => service.nom(),
        }
    }

    /// Les données restent sur le PC (modèle local).
    pub fn local(&self) -> bool {
        match self {
            ReglagesIa::Desactivee => true,
            // LM Studio ou Ollama peuvent être réglés sur une autre machine.
            ReglagesIa::LmStudio { adresse, .. } => client::adresse_locale(adresse),
            ReglagesIa::Claude { .. } | ReglagesIa::AgentAcp { .. } => false,
            ReglagesIa::Compatible {
                service, adresse, ..
            } => {
                let adresse = Some(adresse.trim())
                    .filter(|a| !a.is_empty())
                    .unwrap_or(service.adresse_par_defaut());
                client::adresse_locale(adresse)
            }
        }
    }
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
    /// Chèque photographié : son numéro (chiffres seulement). `commercant` est alors le
    /// bénéficiaire (« à l'ordre de »), `total_ttc` le montant en chiffres, `date` celle
    /// d'émission. Absent des exemples enregistrés avant lui.
    #[serde(default)]
    pub numero_cheque: Option<String>,
    /// Chèque : le titulaire du compte imprimé sur le chèque (celui qui paie).
    #[serde(default)]
    pub emetteur_cheque: Option<String>,
}

impl TicketExtrait {
    /// Le document lu est un chèque (numéro lu, ou « Chèque » comme moyen de paiement sans
    /// article).
    pub fn est_un_cheque(&self) -> bool {
        self.numero_cheque.is_some()
            || self.emetteur_cheque.is_some()
            || (self.articles.is_empty()
                && self
                    .moyen_paiement
                    .as_deref()
                    .and_then(pointo_core::MoyenPaiement::depuis_ticket)
                    == Some(pointo_core::MoyenPaiement::Cheque))
    }
}

/// Numéro de chèque propre : les chiffres lus, 1 à 12 (un chèque français en a 7).
pub fn numero_de_cheque(texte: &str) -> Option<String> {
    let chiffres: String = texte.chars().filter(char::is_ascii_digit).collect();
    (1..=12).contains(&chiffres.len()).then_some(chiffres)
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
            // Le total imprimé est gardé : l'écart vient souvent de frais ou d'une remise que la
            // lecture n'a pas mis en ligne (commande en ligne : expédition après le sous-total).
            Alerte::SommeDesLignesDifferente { somme, total } => {
                let ecart = Montant::centimes((total.en_centimes() - somme.en_centimes()).abs());
                if somme.en_centimes() < total.en_centimes() {
                    format!(
                        "Les articles font {}, soit {} de moins que le total payé ({}) : \
                         frais de livraison ou de service non détaillés ? Le total payé est gardé.",
                        somme.formater(devise),
                        ecart.formater(devise),
                        total.formater(devise)
                    )
                } else {
                    format!(
                        "Les articles font {}, soit {} de plus que le total payé ({}) : \
                         remise ou réduction non détaillée ? Le total payé est gardé.",
                        somme.formater(devise),
                        ecart.formater(devise),
                        total.formater(devise)
                    )
                }
            }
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
    fn ecart_avec_le_total_explique() {
        let m = |somme, total| {
            Alerte::SommeDesLignesDifferente {
                somme: Montant::centimes(somme),
                total: Montant::centimes(total),
            }
            .message(Devise::EUR)
        };
        // Commande en ligne : 31,92 € d'articles, 3,90 € d'expédition, 35,82 € payés.
        let texte = m(3_192, 3_582);
        assert!(texte.contains("3,90"), "{texte}");
        assert!(texte.contains("livraison"), "{texte}");
        assert!(m(4_000, 3_500).contains("remise"));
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
            numero_cheque: None,
            emetteur_cheque: None,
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
            numero_cheque: None,
            emetteur_cheque: None,
        };
        let alertes = verifier_coherence(&t, date(11, 29));
        assert_eq!(alertes.len(), 2);
    }

    #[test]
    fn cheque_reconnu_et_numero_nettoye() {
        let mut t = TicketExtrait {
            commercant: Some("Garage Martin".into()),
            date: Some(date(12, 10)),
            total_ttc: Montant::centimes(12_550),
            devise: Devise::EUR,
            moyen_paiement: Some("Chèque".into()),
            articles: vec![],
            confiance: vec![],
            numero_cheque: None,
            emetteur_cheque: None,
        };
        assert!(t.est_un_cheque());
        t.moyen_paiement = Some("CB".into());
        assert!(!t.est_un_cheque());
        t.numero_cheque = numero_de_cheque("N° 1 234 567");
        assert_eq!(t.numero_cheque.as_deref(), Some("1234567"));
        assert!(t.est_un_cheque());
        assert_eq!(numero_de_cheque("illisible"), None);
        assert_eq!(numero_de_cheque("1234567890123"), None);
        // Un exemple enregistré avant les chèques se relit.
        let ancien = r#"{"commercant":null,"date":null,"total_ttc":100,"devise":"EUR",
            "moyen_paiement":null,"articles":[],"confiance":[]}"#;
        let lu: TicketExtrait = serde_json::from_str(ancien).unwrap();
        assert_eq!(lu.numero_cheque, None);
    }

    #[test]
    fn candidats_dans_l_ordre_sans_doublon_ni_desactivee() {
        let lm = ReglagesIa::LmStudio {
            adresse: "http://localhost:1234/v1".into(),
            modele: "m".into(),
        };
        let gemini = ReglagesIa::Compatible {
            service: Service::Gemini,
            adresse: Service::Gemini.adresse_par_defaut().into(),
            modele: "g".into(),
        };
        let claude = ReglagesIa::Claude { modele: "c".into() };
        let mut s = ReglagesSecours {
            bascule: true,
            secours: vec![
                gemini.clone(),
                ReglagesIa::Desactivee,
                lm.clone(),
                claude.clone(),
            ],
        };
        assert_eq!(
            s.candidats(&lm),
            vec![lm.clone(), gemini.clone(), claude.clone()]
        );
        // L'IA par défaut désactivée : seules les IA de secours servent.
        assert_eq!(
            s.candidats(&ReglagesIa::Desactivee),
            vec![gemini.clone(), lm.clone(), claude]
        );
        // Bascule désactivée : l'IA par défaut seule, comme avant.
        s.bascule = false;
        assert_eq!(s.candidats(&lm), vec![lm]);
        assert!(s.candidats(&ReglagesIa::Desactivee).is_empty());
    }

    #[test]
    fn secours_absents_ou_anciens_lus_sans_erreur() {
        let vide: ReglagesSecours = serde_json::from_str("{}").unwrap();
        assert_eq!(vide, ReglagesSecours::default());
        assert!(!vide.bascule);
        let json = r#"{"bascule":true,"secours":[{"fournisseur":"claude","modele":"x"}]}"#;
        let s: ReglagesSecours = serde_json::from_str(json).unwrap();
        assert_eq!(s.secours, vec![ReglagesIa::Claude { modele: "x".into() }]);
        assert_eq!(s.secours[0].nom(), "Claude");
    }

    #[test]
    fn reglages_par_defaut_desactives() {
        assert_eq!(ReglagesIa::default(), ReglagesIa::Desactivee);
        let json = serde_json::to_string(&ReglagesIa::default()).unwrap();
        assert_eq!(json, r#"{"fournisseur":"desactivee"}"#);
    }

    #[test]
    fn reglages_compatibles_serialises_et_cles_separees() {
        let r = ReglagesIa::Compatible {
            service: Service::OpenRouter,
            adresse: Service::OpenRouter.adresse_par_defaut().into(),
            modele: "openrouter/free".into(),
        };
        let json = serde_json::to_string(&r).unwrap();
        assert!(
            json.contains(r#""fournisseur":"compatible","service":"openrouter""#),
            "{json}"
        );
        assert_eq!(serde_json::from_str::<ReglagesIa>(&json).unwrap(), r);
        assert_eq!(r.nom_coffre(), Some("cle-api-openrouter"));
        assert!(!r.local());
        let claude = ReglagesIa::Claude { modele: "x".into() };
        assert_eq!(claude.nom_coffre(), Some(COFFRE_CLAUDE));
        // Une clé par service, jamais partagée.
        let noms: std::collections::HashSet<_> = Service::TOUS
            .iter()
            .filter_map(|s| s.nom_coffre())
            .collect();
        assert_eq!(noms.len(), 4);
        assert!(!noms.contains(COFFRE_CLAUDE));
        let ollama = ReglagesIa::Compatible {
            service: Service::Ollama,
            adresse: Service::Ollama.adresse_par_defaut().into(),
            modele: String::new(),
        };
        assert!(ollama.local() && ollama.nom_coffre().is_none());
        let autre_local = ReglagesIa::Compatible {
            service: Service::Autre,
            adresse: "http://127.0.0.1:8080".into(),
            modele: String::new(),
        };
        assert!(autre_local.local());
    }

    #[test]
    fn agent_acp_reglages_et_cle_de_claude() {
        let r = ReglagesIa::AgentAcp {
            modele: String::new(),
        };
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(json, r#"{"fournisseur":"agent_acp","modele":""}"#);
        assert_eq!(serde_json::from_str::<ReglagesIa>(&json).unwrap(), r);
        // Modèle facultatif dans ia.json.
        assert_eq!(
            serde_json::from_str::<ReglagesIa>(r#"{"fournisseur":"agent_acp"}"#).unwrap(),
            r
        );
        // Même clé que Claude, et les données partent sur Internet.
        assert_eq!(r.nom_coffre(), Some(COFFRE_CLAUDE));
        assert!(!r.local());
        // Les réglages déjà enregistrés se relisent sans changement.
        for ancien in [
            r#"{"fournisseur":"desactivee"}"#,
            r#"{"fournisseur":"claude","modele":"claude-opus-5-5"}"#,
            r#"{"fournisseur":"lm_studio","adresse":"http://localhost:1234","modele":"qwen"}"#,
            r#"{"fournisseur":"compatible","service":"groq","adresse":"https://api.groq.com/openai/v1","modele":"m"}"#,
        ] {
            let lu: ReglagesIa = serde_json::from_str(ancien).unwrap();
            assert_eq!(serde_json::to_string(&lu).unwrap(), ancien);
        }
    }
}

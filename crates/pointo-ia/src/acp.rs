//! Fournisseur « Agent ACP (Claude) » : Pointo parle à l'adaptateur
//! `@agentclientprotocol/claude-agent-acp`, lancé sur le PC par `npx`, avec le protocole
//! [Agent Client Protocol](https://agentclientprotocol.com) (JSON-RPC 2.0, un message par
//! ligne sur l'entrée et la sortie standard du processus).
//!
//! Déroulé d'une demande : `initialize` (une fois par processus), `session/new`,
//! `session/set_mode` (mode « default » : toute action demande une autorisation),
//! éventuellement `session/set_config_option` (modèle), `session/prompt`, lecture des
//! notifications `session/update` jusqu'à la réponse, puis `session/close`.
//!
//! **Sécurité**
//! - La commande est fixe ([`commande_adaptateur`]) : aucun texte venu de l'utilisateur ou du
//!   fichier n'est passé à un shell. Sous Windows, `cmd /c` ne sert qu'à lancer `npx`, qui est
//!   un script `.cmd`.
//! - La clé d'API passe **uniquement** par la variable d'environnement `ANTHROPIC_API_KEY` du
//!   processus : jamais dans la ligne de commande, les messages d'erreur ou les réglages.
//! - La clé est **facultative** : sans clé enregistrée, la variable est retirée de
//!   l'environnement du processus et l'adaptateur (moteur de Claude Code) utilise la connexion
//!   Claude Code déjà faite sur ce PC (`claude`, puis « /login »), donc l'abonnement Claude de
//!   l'utilisateur. Réservé à un usage personnel, selon les conditions d'Anthropic.
//! - L'agent n'a aucun outil : outils intégrés retirés (`tools: []`), réglages de
//!   l'utilisateur ignorés (`settingSources: []`), aucun serveur MCP branché, Pointo ne
//!   déclare ni lecture/écriture de fichiers ni terminal. Toute demande d'autorisation est
//!   refusée ([`Politique`]), sauf, si on les branche un jour et que le réglage l'autorise
//!   explicitement, les outils MCP de Pointo (`mcp__pointo__…`). Toute autre méthode appelée
//!   par l'agent (`fs/…`, `terminal/…`) reçoit une erreur.
//!
//! Le module se divise en deux : construction et lecture des messages (pur, testé sans
//! processus) et transport ([`Agent`], [`Connexion`]) avec des fils d'exécution et des délais,
//! appelé par l'application hors du fil de l'interface.

use std::collections::hash_map::DefaultHasher;
use std::ffi::OsString;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::client::RequeteHttp;
use crate::ErreurIa;

/// Paquet npm de l'adaptateur.
pub const PAQUET: &str = "@agentclientprotocol/claude-agent-acp";
/// Version de l'adaptateur, épinglée : `npx -y` prendrait sinon la dernière publiée, et une
/// version compromise s'exécuterait avec la clé d'API et la session Claude de l'utilisateur.
/// À monter volontairement, après vérification.
pub const VERSION_ADAPTATEUR: &str = "0.116.0";
/// Paquet et version passés à `npx`.
const PAQUET_EPINGLE: &str = "@agentclientprotocol/claude-agent-acp@0.116.0";
/// Variable d'environnement qui porte la clé d'API jusqu'à l'adaptateur.
pub const VARIABLE_CLE: &str = "ANTHROPIC_API_KEY";
/// Valeur de [`RequeteHttp::methode`] pour une demande à l'agent ACP (rien ne part en HTTP).
pub const METHODE: &str = "ACP";
/// Adresse fictive d'une question posée à l'agent.
pub const URL_QUESTION: &str = "acp:session/prompt";
/// Adresse fictive de « Tester la connexion ».
pub const URL_TEST: &str = "acp:test";
/// Nom du serveur MCP de Pointo, le seul dont les outils peuvent être autorisés.
pub const SERVEUR_MCP_POINTO: &str = "pointo";
/// Version du protocole ACP parlée par Pointo.
pub const VERSION_PROTOCOLE: u64 = 1;
/// Mode de session où chaque action de l'agent demande une autorisation.
const MODE_PRUDENT: &str = "default";
/// Erreur JSON-RPC « méthode inconnue », renvoyée à toute demande de l'agent autre qu'une
/// autorisation.
const METHODE_REFUSEE: i64 = -32601;

/// Programme et arguments qui lancent l'adaptateur. Fixes : rien n'y est ajouté.
pub fn commande_adaptateur() -> (&'static str, &'static [&'static str]) {
    if cfg!(windows) {
        ("cmd", &["/c", "npx", "-y", PAQUET_EPINGLE])
    } else {
        ("npx", &["-y", PAQUET_EPINGLE])
    }
}

// --- Messages envoyés à l'agent ---------------------------------------------------------------

/// `initialize` : Pointo ne propose ni fichiers ni terminal à l'agent.
pub fn message_initialisation(id: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "initialize",
        "params": {
            "protocolVersion": VERSION_PROTOCOLE,
            "clientCapabilities": {
                "fs": {"readTextFile": false, "writeTextFile": false},
                "terminal": false
            },
            "clientInfo": {"name": "pointo", "title": "Pointo", "version": env!("CARGO_PKG_VERSION")}
        }
    })
}

/// `session/new` : dossier de travail vide, aucun serveur MCP, aucun outil intégré, réglages
/// de l'utilisateur ignorés, consigne de Pointo à la place de celle d'un agent de code.
pub fn message_nouvelle_session(id: u64, dossier: &str, consigne: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "session/new",
        "params": {
            "cwd": dossier,
            "mcpServers": [],
            "_meta": {
                "systemPrompt": consigne,
                "disableBuiltInTools": true,
                "claudeCode": {"options": {
                    "tools": [],
                    "settingSources": [],
                    "allowDangerouslySkipPermissions": false
                }}
            }
        }
    })
}

pub fn message_mode(id: u64, session: &str, mode: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/set_mode",
           "params": {"sessionId": session, "modeId": mode}})
}

pub fn message_modele(id: u64, session: &str, modele: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/set_config_option",
           "params": {"sessionId": session, "configId": "model", "value": modele}})
}

pub fn message_question(id: u64, session: &str, blocs: &[Value]) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/prompt",
           "params": {"sessionId": session, "prompt": blocs}})
}

/// Notification `session/cancel` (Stop, délai dépassé).
pub fn message_annulation(session: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}})
}

pub fn message_fermeture(id: u64, session: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/close",
           "params": {"sessionId": session}})
}

/// Réponse à une demande de l'agent.
pub fn message_resultat(id: &Value, resultat: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": resultat})
}

/// Refus d'une méthode que Pointo n'offre pas (`fs/…`, `terminal/…`, etc.).
pub fn message_methode_refusee(id: &Value, methode: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {
        "code": METHODE_REFUSEE,
        "message": format!("Pointo n'autorise pas « {methode} »")
    }})
}

/// Bloc de texte d'une question.
pub fn bloc_texte(texte: &str) -> Value {
    json!({"type": "text", "text": texte})
}

/// Bloc d'image d'une question (photo de ticket).
pub fn bloc_image_jpeg(base64: &str) -> Value {
    json!({"type": "image", "mimeType": "image/jpeg", "data": base64})
}

// --- Messages reçus ---------------------------------------------------------------------------

/// Erreur JSON-RPC renvoyée par l'agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErreurRpc {
    pub code: i64,
    pub message: String,
}

/// Un message lu sur la sortie de l'agent.
#[derive(Debug, Clone, PartialEq)]
pub enum Entrant {
    /// Réponse à une de nos demandes.
    Reponse {
        id: u64,
        resultat: Result<Value, ErreurRpc>,
    },
    /// Notification (`session/update`…).
    Notification { methode: String, params: Value },
    /// Demande de l'agent (`session/request_permission`, `fs/…`, `terminal/…`).
    Demande {
        id: Value,
        methode: String,
        params: Value,
    },
}

/// Lit une ligne de la sortie de l'agent. `None` : ce n'est pas un message JSON-RPC (ligne
/// vide, avertissement imprimé par `npx`…), elle est ignorée.
pub fn lire_message(ligne: &str) -> Option<Entrant> {
    let v: Value = serde_json::from_str(ligne.trim()).ok()?;
    let objet = v.as_object()?;
    let methode = objet.get("method").and_then(Value::as_str);
    let id = objet.get("id").filter(|i| !i.is_null());
    let params = objet.get("params").cloned().unwrap_or(Value::Null);
    match (methode, id) {
        (Some(m), Some(id)) => Some(Entrant::Demande {
            id: id.clone(),
            methode: m.to_owned(),
            params,
        }),
        (Some(m), None) => Some(Entrant::Notification {
            methode: m.to_owned(),
            params,
        }),
        (None, Some(id)) => {
            let id = id.as_u64()?;
            let resultat = match objet.get("error") {
                Some(e) => Err(ErreurRpc {
                    code: e.get("code").and_then(Value::as_i64).unwrap_or(0),
                    message: e
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                }),
                None => Ok(objet.get("result").cloned().unwrap_or(Value::Null)),
            };
            Some(Entrant::Reponse { id, resultat })
        }
        (None, None) => None,
    }
}

/// Texte de la réponse de l'agent, accumulé au fil des notifications.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReponseAgent {
    pub texte: String,
    /// `stopReason` de `session/prompt` : `end_turn`, `max_tokens`, `refusal`, `cancelled`…
    pub arret: String,
}

impl ReponseAgent {
    /// Ajoute un morceau de réponse (`agent_message_chunk`) de la session `session` ; les
    /// autres mises à jour (réflexion, plan, commandes disponibles) sont ignorées.
    pub fn absorber(&mut self, session: &str, params: &Value) {
        if params.get("sessionId").and_then(Value::as_str) != Some(session) {
            return;
        }
        let Some(maj) = params.get("update") else {
            return;
        };
        if maj.get("sessionUpdate").and_then(Value::as_str) != Some("agent_message_chunk") {
            return;
        }
        if maj.pointer("/content/type").and_then(Value::as_str) == Some("text") {
            if let Some(t) = maj.pointer("/content/text").and_then(Value::as_str) {
                self.texte.push_str(t);
            }
        }
    }
}

// --- Autorisations ----------------------------------------------------------------------------

/// Ce que l'agent a le droit de faire. Par défaut : **rien**. Le seul assouplissement possible
/// est explicite : autoriser les outils du serveur MCP de Pointo, s'il est branché.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Politique {
    pub outils_pointo: bool,
}

/// Décision prise pour une demande `session/request_permission`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Option « autoriser une fois » choisie.
    Autoriser { option: String },
    /// Option « refuser une fois » choisie, ou demande annulée s'il n'y en a pas.
    Refuser { option: Option<String> },
}

/// Nom de l'outil demandé : `mcp__serveur__outil` pour un outil MCP, sinon nom de l'outil
/// intégré (Read, Write, Bash…). Lu dans les métadonnées de l'adaptateur.
fn nom_outil(params: &Value) -> Option<&str> {
    params
        .pointer("/toolCall/_meta/claudeCode/toolName")
        .and_then(Value::as_str)
}

/// L'outil vient du serveur MCP de Pointo : nom `mcp__pointo__…`, et le serveur déclaré, s'il
/// l'est, est bien `pointo`.
pub fn outil_de_pointo(params: &Value) -> bool {
    let prefixe = format!("mcp__{SERVEUR_MCP_POINTO}__");
    let nom_ok =
        nom_outil(params).is_some_and(|n| n.starts_with(&prefixe) && n.len() > prefixe.len());
    let serveur = params.pointer("/toolCall/_meta/claudeCode/mcpServer/name");
    let serveur_ok = serveur.is_none_or(|s| s.as_str() == Some(SERVEUR_MCP_POINTO));
    nom_ok && serveur_ok
}

/// Option proposée par l'agent du genre voulu (`allow_once`, `reject_once`).
fn option_de_genre(params: &Value, genre: &str) -> Option<String> {
    params
        .get("options")?
        .as_array()?
        .iter()
        .find(|o| o.get("kind").and_then(Value::as_str) == Some(genre))?
        .get("optionId")?
        .as_str()
        .map(str::to_owned)
}

/// Répond à une demande d'autorisation : refus par défaut ; autorisation unique (jamais
/// « toujours ») d'un outil MCP de Pointo si la politique le permet.
pub fn decider(params: &Value, politique: Politique) -> Decision {
    if politique.outils_pointo && outil_de_pointo(params) {
        if let Some(option) = option_de_genre(params, "allow_once") {
            return Decision::Autoriser { option };
        }
    }
    Decision::Refuser {
        option: option_de_genre(params, "reject_once"),
    }
}

/// Résultat JSON de la décision, à renvoyer à l'agent.
pub fn resultat_decision(decision: &Decision) -> Value {
    match decision {
        Decision::Autoriser { option }
        | Decision::Refuser {
            option: Some(option),
        } => json!({"outcome": {"outcome": "selected", "optionId": option}}),
        Decision::Refuser { option: None } => json!({"outcome": {"outcome": "cancelled"}}),
    }
}

/// Réponse à toute demande venue de l'agent : décision pour une autorisation, refus pour le
/// reste (fichiers, terminal, méthodes inconnues).
pub fn repondre_a_demande(
    id: &Value,
    methode: &str,
    params: &Value,
    politique: Politique,
) -> Value {
    if methode == "session/request_permission" {
        message_resultat(id, resultat_decision(&decider(params, politique)))
    } else {
        message_methode_refusee(id, methode)
    }
}

// --- Demandes de Pointo (vues comme des requêtes) -------------------------------------------

/// Question à poser à l'agent : consigne, blocs (texte, image) et modèle éventuel. La clé,
/// si elle existe, voyage avec la demande comme les en-têtes des autres fournisseurs, puis
/// seulement dans l'environnement du processus. Sans clé, l'agent utilise la connexion
/// Claude Code du PC (abonnement).
pub fn requete(
    cle: Option<&str>,
    modele: &str,
    consigne: &str,
    blocs: Vec<Value>,
) -> Result<RequeteHttp, ErreurIa> {
    Ok(RequeteHttp {
        methode: METHODE,
        url: URL_QUESTION.into(),
        entetes: entete_cle(cle)?,
        corps: Some(json!({"modele": modele.trim(), "consigne": consigne, "prompt": blocs})),
    })
}

/// « Tester la connexion » : démarrage, session et une très courte question.
pub fn requete_test(cle: Option<&str>, modele: &str) -> Result<RequeteHttp, ErreurIa> {
    Ok(RequeteHttp {
        methode: METHODE,
        url: URL_TEST.into(),
        entetes: entete_cle(cle)?,
        corps: Some(json!({
            "modele": modele.trim(),
            "consigne": "Tu vérifies une connexion. Réponds uniquement par le mot OK.",
            "prompt": [bloc_texte("Réponds OK.")]
        })),
    })
}

/// En-tête portant la clé, ou aucun : la clé est facultative (connexion par abonnement).
fn entete_cle(cle: Option<&str>) -> Result<Vec<(String, String)>, ErreurIa> {
    Ok(cle
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(|c| vec![(VARIABLE_CLE.into(), c.into())])
        .unwrap_or_default())
}

/// Corps renvoyé à l'application après une demande : texte de l'agent et raison de l'arrêt.
pub fn corps_reponse(r: &ReponseAgent, info: &InfoAgent) -> String {
    json!({
        "texte": r.texte,
        "arret": r.arret,
        "agent": info.nom,
        "version": info.version,
        "modeles": info.modeles,
    })
    .to_string()
}

/// Texte de l'agent dans un corps produit par [`corps_reponse`].
pub fn texte_du_corps(corps: &str) -> Result<String, ErreurIa> {
    let v: Value =
        serde_json::from_str(corps).map_err(|e| ErreurIa::ReponseInvalide(e.to_string()))?;
    match v.get("arret").and_then(Value::as_str) {
        Some("refusal") => {
            return Err(ErreurIa::ReponseInvalide(
                "le modèle a refusé de répondre".into(),
            ))
        }
        Some("max_tokens" | "max_turn_requests") => {
            return Err(ErreurIa::ReponseInvalide("réponse tronquée".into()))
        }
        Some("cancelled") => return Err(ErreurIa::ReponseInvalide("réponse interrompue".into())),
        _ => {}
    }
    let texte = v
        .get("texte")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if texte.is_empty() {
        return Err(ErreurIa::ReponseInvalide("l'agent n'a rien répondu".into()));
    }
    Ok(texte.to_owned())
}

// --- Erreurs du transport ---------------------------------------------------------------------

/// Panne de l'agent ACP, avec un message pour l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErreurAcp {
    /// `npx` introuvable : Node.js n'est pas installé (ou pas dans le PATH).
    NodeAbsent,
    /// Le processus s'est arrêté (code de sortie, dernière ligne d'erreur, déjà nettoyée).
    ProcessusTermine { code: Option<i32>, detail: String },
    /// Rien n'est venu à l'étape indiquée dans le délai.
    PasDeReponse { etape: &'static str, secondes: u64 },
    /// La réponse à la question a dépassé le délai maximal.
    DelaiDepasse { secondes: u64 },
    /// Clé d'API refusée par Anthropic.
    CleRefusee,
    /// Pas de clé, et Claude Code n'est pas connecté sur ce PC (abonnement).
    ConnexionRequise,
    /// L'agent ne parle pas le protocole attendu, ou a renvoyé une erreur.
    Protocole(String),
    /// Réglage à corriger (modèle inconnu, image non prise en charge…).
    Configuration(String),
    /// Demande arrêtée par l'utilisateur (Stop, Échap).
    Annulee,
}

impl std::fmt::Display for ErreurAcp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurAcp::NodeAbsent => write!(
                f,
                "Node.js est introuvable : l'agent ACP se lance avec « npx », fourni avec \
                 Node.js. Installez Node.js (version LTS, nodejs.org) depuis Paramètres › \
                 Intelligence artificielle › Agent ACP, puis réessayez."
            ),
            ErreurAcp::ProcessusTermine { code, detail } => {
                write!(f, "L'agent ACP s'est arrêté")?;
                if let Some(c) = code {
                    write!(f, " (code {c})")?;
                }
                if detail.is_empty() {
                    write!(f, ".")
                } else {
                    write!(f, " : {detail}")
                }
            }
            ErreurAcp::PasDeReponse { etape, secondes } => write!(
                f,
                "L'agent ACP ne répond pas ({etape}, rien reçu en {secondes} s). Au premier \
                 lancement, npx télécharge l'adaptateur : vérifiez la connexion Internet et \
                 réessayez."
            ),
            ErreurAcp::DelaiDepasse { secondes } => write!(
                f,
                "L'agent ACP n'a pas fini de répondre en {secondes} s : la demande est \
                 abandonnée. Réessayez, ou choisissez un modèle plus rapide."
            ),
            ErreurAcp::CleRefusee => write!(
                f,
                "Clé d'API refusée par Anthropic : vérifiez la clé Claude enregistrée (même \
                 clé que le fournisseur Claude)."
            ),
            ErreurAcp::ConnexionRequise => write!(
                f,
                "Claude n'est pas connecté sur ce PC. Pour utiliser votre abonnement Claude \
                 (usage personnel) : installez Claude Code, ouvrez un terminal, tapez « claude » \
                 et connectez-vous avec votre compte Claude, puis réessayez. Ou enregistrez une \
                 clé d'API Claude (payante à l'usage)."
            ),
            ErreurAcp::Protocole(m) => write!(f, "Réponse inattendue de l'agent ACP : {m}"),
            ErreurAcp::Configuration(m) => write!(f, "{m}"),
            ErreurAcp::Annulee => write!(f, "Demande arrêtée."),
        }
    }
}

impl std::error::Error for ErreurAcp {}

/// Retire toute trace de la clé d'un texte destiné à l'utilisateur ou aux journaux.
pub fn masquer(texte: &str, cle: &str) -> String {
    let cle = cle.trim();
    if cle.len() < 8 {
        return texte.to_owned();
    }
    texte.replace(cle, "•••")
}

/// Classe l'arrêt du processus : `npx` introuvable (Windows : code 9009 et message « n'est pas
/// reconnu »), ou autre arrêt avec la dernière ligne d'erreur.
pub fn erreur_de_sortie(code: Option<i32>, erreurs: &str) -> ErreurAcp {
    let bas = erreurs.to_lowercase();
    let introuvable = code == Some(9009)
        || (bas.contains("npx")
            && (bas.contains("n'est pas reconnu")
                || bas.contains("is not recognized")
                || bas.contains("not found")
                || bas.contains("introuvable")));
    if introuvable {
        return ErreurAcp::NodeAbsent;
    }
    let detail = erreurs
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or_default();
    let detail: String = detail.chars().take(300).collect();
    ErreurAcp::ProcessusTermine { code, detail }
}

/// Erreur JSON-RPC due à l'authentification (clé refusée, ou pas de connexion Claude Code) :
/// elle se reconnaît à son message, à n'importe quelle étape.
fn erreur_d_authentification(e: &ErreurRpc) -> bool {
    let m = e.message.to_lowercase();
    m.contains("authentication")
        || m.contains("auth required")
        || m.contains("api key")
        || m.contains("401")
        || m.contains("/login")
}

/// Erreur JSON-RPC de `session/prompt` : la clé refusée se reconnaît à son message.
fn erreur_de_question(e: &ErreurRpc) -> ErreurAcp {
    if erreur_d_authentification(e) {
        ErreurAcp::CleRefusee
    } else {
        ErreurAcp::Protocole(e.message.chars().take(300).collect())
    }
}

// --- Transport --------------------------------------------------------------------------------

/// Délais maximaux de chaque étape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delais {
    /// Démarrage et `initialize` (premier lancement : téléchargement par npx).
    pub demarrage: Duration,
    /// `session/new`, choix du mode et du modèle, fermeture.
    pub session: Duration,
}

impl Default for Delais {
    fn default() -> Self {
        Self {
            demarrage: Duration::from_secs(120),
            session: Duration::from_secs(60),
        }
    }
}

/// Comment lancer l'adaptateur : programme, arguments et dossier de travail. Les tests y
/// mettent un faux adaptateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lanceur {
    pub programme: OsString,
    pub arguments: Vec<OsString>,
    /// Dossier de travail de l'agent : vide, sans fichier de l'utilisateur.
    pub dossier: PathBuf,
    /// Autre façon de le lancer si celle-ci échoue au démarrage (lancement direct par Node.js
    /// d'un adaptateur déjà téléchargé : `npx` en secours).
    pub secours: Option<Box<Lanceur>>,
}

impl Lanceur {
    /// L'adaptateur Claude via `npx`, dans `dossier`.
    pub fn npx(dossier: PathBuf) -> Self {
        let (programme, arguments) = commande_adaptateur();
        Self {
            programme: programme.into(),
            arguments: arguments.iter().map(OsString::from).collect(),
            dossier,
            secours: None,
        }
    }

    /// L'adaptateur Claude, dans `dossier`. Déjà téléchargé par `npx` (cache de npm), il est
    /// lancé directement par Node.js : `npx` resterait sinon en mémoire tout du long (un
    /// second Node.js d'environ 80 Mo qui ne fait qu'attendre). Sinon, ou si ce lancement
    /// direct échoue, `npx` le télécharge et le lance comme avant.
    pub fn adaptateur_claude(dossier: PathBuf) -> Self {
        let npx = Self::npx(dossier.clone());
        match adaptateur_en_cache(&caches_npm()) {
            Some(script) => Self {
                programme: "node".into(),
                arguments: vec![script.into_os_string()],
                dossier,
                secours: Some(Box::new(npx)),
            },
            None => npx,
        }
    }
}

/// Dossiers de cache de npm où `npx` range les paquets qu'il télécharge (`_npx`).
fn caches_npm() -> Vec<PathBuf> {
    let mut caches: Vec<PathBuf> = ["npm_config_cache", "NPM_CONFIG_CACHE"]
        .iter()
        .filter_map(std::env::var_os)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .collect();
    let defaut = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("npm-cache"))
    } else {
        std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".npm"))
    };
    caches.extend(defaut);
    caches
}

/// Script de l'adaptateur déjà téléchargé par `npx` dans l'un des `caches` de npm
/// (`<cache>/_npx/<empreinte>/node_modules/<paquet>`, programme déclaré par `bin` dans son
/// `package.json`). Plusieurs copies : la plus récemment installée, comme celle qu'utiliserait
/// `npx`.
pub fn adaptateur_en_cache(caches: &[PathBuf]) -> Option<PathBuf> {
    let mut trouves: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for cache in caches {
        let Ok(entrees) = std::fs::read_dir(cache.join("_npx")) else {
            continue;
        };
        for entree in entrees.flatten() {
            let paquet = entree.path().join("node_modules").join(PAQUET);
            let manifeste = paquet.join("package.json");
            let Ok(texte) = std::fs::read_to_string(&manifeste) else {
                continue;
            };
            // Seule la version épinglée est lancée directement ; une autre passe par `npx`.
            if version_du_paquet(&texte).as_deref() != Some(VERSION_ADAPTATEUR) {
                continue;
            }
            let Some(script) = script_du_paquet(&texte).map(|s| paquet.join(s)) else {
                continue;
            };
            if !script.is_file() {
                continue;
            }
            let date = std::fs::metadata(&manifeste)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            trouves.push((date, script));
        }
    }
    trouves.into_iter().max_by_key(|(d, _)| *d).map(|(_, s)| s)
}

/// Champ `version` d'un `package.json`.
fn version_du_paquet(package_json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(package_json).ok()?;
    v.get("version")?.as_str().map(str::to_owned)
}

/// Programme déclaré par le `package.json` de l'adaptateur (`bin`, texte ou table : celle du
/// nom du paquet, sinon la seule entrée). Chemin relatif au paquet, sans remontée.
pub fn script_du_paquet(package_json: &str) -> Option<PathBuf> {
    let v: Value = serde_json::from_str(package_json).ok()?;
    let bin = v.get("bin")?;
    let chemin = match bin {
        Value::String(s) => s.as_str(),
        Value::Object(o) => {
            let nom = PAQUET.rsplit('/').next().unwrap_or(PAQUET);
            match o.get(nom).and_then(Value::as_str) {
                Some(s) => s,
                None if o.len() == 1 => o.values().next()?.as_str()?,
                None => return None,
            }
        }
        _ => return None,
    };
    let chemin = PathBuf::from(chemin.trim());
    let sur = !chemin.as_os_str().is_empty()
        && chemin.components().all(|c| {
            matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        });
    sur.then_some(chemin)
}

/// Ce que l'agent a dit de lui à l'initialisation et à la dernière session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InfoAgent {
    pub nom: String,
    pub version: String,
    pub images: bool,
    pub fermeture: bool,
    /// Modèles proposés par la dernière session (`configOptions`, identifiant `model`).
    pub modeles: Vec<String>,
}

/// Lignes d'erreur gardées (les dernières), pour expliquer un arrêt.
const TAILLE_ERREURS: usize = 4_000;
/// Pas d'attente : l'arrêt demandé est vu au plus tard après ce délai.
const PAS: Duration = Duration::from_millis(100);

/// Un processus d'adaptateur démarré et initialisé.
pub struct Connexion {
    enfant: Child,
    entree: Option<ChildStdin>,
    sortie: Receiver<String>,
    erreurs: Arc<Mutex<String>>,
    prochain_id: u64,
    delais: Delais,
    dossier: String,
    pub info: InfoAgent,
}

impl Connexion {
    /// Lance l'adaptateur avec la clé dans son environnement (sans clé : variable retirée,
    /// l'adaptateur utilise la connexion Claude Code du PC), puis `initialize`.
    pub fn demarrer(
        lanceur: &Lanceur,
        cle: Option<&str>,
        delais: Delais,
        arret: &AtomicBool,
    ) -> Result<Self, ErreurAcp> {
        std::fs::create_dir_all(&lanceur.dossier).map_err(|e| {
            ErreurAcp::Configuration(format!(
                "Dossier de travail de l'agent impossible à créer : {e}"
            ))
        })?;
        let programme =
            crate::node::programme_complet(&lanceur.programme).ok_or(ErreurAcp::NodeAbsent)?;
        let mut commande = Command::new(programme);
        commande
            // `cmd` cherche sinon `npx` dans le dossier courant avant le PATH.
            .env("NoDefaultCurrentDirectoryInExePath", "1")
            .args(&lanceur.arguments)
            .current_dir(&lanceur.dossier)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        match cle {
            Some(c) => commande.env(VARIABLE_CLE, c),
            // Une variable héritée du système ne doit pas remplacer l'abonnement en silence.
            None => commande.env_remove(VARIABLE_CLE),
        };
        // Node.js installé après le lancement de Pointo : son dossier n'est pas encore dans le
        // PATH hérité, on l'ajoute pour que « Réessayer » marche sans redémarrer.
        if let Some(path) = crate::node::path_pour_processus() {
            commande.env("PATH", path);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Pas de fenêtre de console qui s'ouvre derrière Pointo.
            const SANS_FENETRE: u32 = 0x0800_0000;
            commande.creation_flags(SANS_FENETRE);
        }
        let mut enfant = commande.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => ErreurAcp::NodeAbsent,
            _ => ErreurAcp::ProcessusTermine {
                code: None,
                detail: masquer(&e.to_string(), cle.unwrap_or_default()),
            },
        })?;
        let entree = enfant.stdin.take();
        let sortie = enfant.stdout.take().map(lire_lignes);
        let erreurs = Arc::new(Mutex::new(String::new()));
        if let Some(e) = enfant.stderr.take() {
            garder_erreurs(e, erreurs.clone());
        }
        let (Some(entree), Some(sortie)) = (entree, sortie) else {
            let _ = enfant.kill();
            return Err(ErreurAcp::Protocole(
                "canaux du processus indisponibles".into(),
            ));
        };
        let mut c = Self {
            enfant,
            entree: Some(entree),
            sortie,
            erreurs,
            prochain_id: 0,
            delais,
            dossier: lanceur.dossier.to_string_lossy().into_owned(),
            info: InfoAgent::default(),
        };
        let r = c.demander(
            message_initialisation,
            "démarrage",
            delais.demarrage,
            None,
            arret,
            Politique::default(),
            None,
        )?;
        let version = r.get("protocolVersion").and_then(Value::as_u64);
        if version != Some(VERSION_PROTOCOLE) {
            return Err(ErreurAcp::Protocole(format!(
                "version du protocole {} au lieu de {VERSION_PROTOCOLE}",
                version.map_or("absente".into(), |v| v.to_string())
            )));
        }
        let texte = |p: &str| {
            r.pointer(p)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        c.info = InfoAgent {
            nom: texte("/agentInfo/name"),
            version: texte("/agentInfo/version"),
            images: r
                .pointer("/agentCapabilities/promptCapabilities/image")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            fermeture: r
                .pointer("/agentCapabilities/sessionCapabilities/close")
                .is_some_and(|v| !v.is_null()),
            modeles: Vec::new(),
        };
        Ok(c)
    }

    /// Le processus tourne encore.
    pub fn vivant(&mut self) -> bool {
        matches!(self.enfant.try_wait(), Ok(None))
    }

    fn ecrire(&mut self, message: &Value) -> Result<(), ErreurAcp> {
        let ligne = format!("{message}\n");
        let ok = self.entree.as_mut().is_some_and(|e| {
            e.write_all(ligne.as_bytes())
                .and_then(|()| e.flush())
                .is_ok()
        });
        if ok {
            Ok(())
        } else {
            Err(self.arret_du_processus())
        }
    }

    /// Pourquoi le processus ne répond plus : attend brièvement sa fin pour lire son code.
    fn arret_du_processus(&mut self) -> ErreurAcp {
        let fin = Instant::now() + Duration::from_secs(2);
        let code = loop {
            match self.enfant.try_wait() {
                Ok(Some(s)) => break s.code(),
                Ok(None) if Instant::now() < fin => std::thread::sleep(Duration::from_millis(20)),
                _ => break None,
            }
        };
        // Laisse le fil des erreurs finir de lire.
        std::thread::sleep(Duration::from_millis(50));
        let erreurs = self.erreurs.lock().map(|e| e.clone()).unwrap_or_default();
        erreur_de_sortie(code, &erreurs)
    }

    /// Envoie une demande et attend sa réponse, en répondant entre-temps aux demandes de
    /// l'agent selon `politique` et en accumulant le texte de `session` dans `reponse`.
    #[allow(clippy::too_many_arguments)]
    fn demander(
        &mut self,
        message: impl FnOnce(u64) -> Value,
        etape: &'static str,
        delai: Duration,
        session: Option<&str>,
        arret: &AtomicBool,
        politique: Politique,
        mut reponse: Option<&mut ReponseAgent>,
    ) -> Result<Value, ErreurAcp> {
        self.prochain_id += 1;
        let id = self.prochain_id;
        self.ecrire(&message(id))?;
        let fin = Instant::now() + delai;
        loop {
            if arret.load(Ordering::Relaxed) {
                if let Some(s) = session {
                    let _ = self.ecrire(&message_annulation(s));
                }
                return Err(ErreurAcp::Annulee);
            }
            let reste = fin.saturating_duration_since(Instant::now());
            if reste.is_zero() {
                if let Some(s) = session {
                    let _ = self.ecrire(&message_annulation(s));
                }
                let secondes = delai.as_secs();
                return Err(if etape == "réponse" {
                    ErreurAcp::DelaiDepasse { secondes }
                } else {
                    ErreurAcp::PasDeReponse { etape, secondes }
                });
            }
            let ligne = match self.sortie.recv_timeout(reste.min(PAS)) {
                Ok(l) => l,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err(self.arret_du_processus()),
            };
            match lire_message(&ligne) {
                Some(Entrant::Reponse { id: recu, resultat }) if recu == id => {
                    return resultat.map_err(|e| {
                        if etape == "réponse" || erreur_d_authentification(&e) {
                            erreur_de_question(&e)
                        } else {
                            ErreurAcp::Protocole(format!(
                                "{etape} : {}",
                                e.message.chars().take(300).collect::<String>()
                            ))
                        }
                    });
                }
                Some(Entrant::Demande {
                    id: d,
                    methode,
                    params,
                }) => {
                    let r = repondre_a_demande(&d, &methode, &params, politique);
                    self.ecrire(&r)?;
                }
                Some(Entrant::Notification { methode, params }) if methode == "session/update" => {
                    if let (Some(r), Some(s)) = (reponse.as_deref_mut(), session) {
                        r.absorber(s, &params);
                    }
                }
                _ => {}
            }
        }
    }

    /// Pose une question dans une nouvelle session, puis la ferme. `modele` vide : celui de
    /// l'adaptateur.
    pub fn poser(
        &mut self,
        consigne: &str,
        modele: &str,
        blocs: &[Value],
        delai: Duration,
        arret: &AtomicBool,
        politique: Politique,
    ) -> Result<ReponseAgent, ErreurAcp> {
        let a_image = blocs
            .iter()
            .any(|b| b.get("type").and_then(Value::as_str) == Some("image"));
        if a_image && !self.info.images {
            return Err(ErreurAcp::Configuration(
                "Cet agent ACP ne lit pas les images : il ne peut pas lire les tickets.".into(),
            ));
        }
        let dossier = self.dossier.clone();
        let d = self.delais.session;
        let s = self.demander(
            |id| message_nouvelle_session(id, &dossier, consigne),
            "création de la session",
            d,
            None,
            arret,
            politique,
            None,
        )?;
        let session = s
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| ErreurAcp::Protocole("session sans identifiant".into()))?
            .to_owned();
        self.info.modeles = modeles_proposes(&s);
        let resultat = self.dans_session(&session, &s, modele, blocs, delai, arret, politique);
        let mort = matches!(
            resultat,
            Err(ErreurAcp::ProcessusTermine { .. } | ErreurAcp::NodeAbsent)
        );
        if self.info.fermeture && !mort {
            let fermer = AtomicBool::new(false);
            let _ = self.demander(
                |id| message_fermeture(id, &session),
                "fermeture de la session",
                Duration::from_secs(5).min(d),
                None,
                &fermer,
                politique,
                None,
            );
        }
        resultat
    }

    #[allow(clippy::too_many_arguments)]
    fn dans_session(
        &mut self,
        session: &str,
        creation: &Value,
        modele: &str,
        blocs: &[Value],
        delai: Duration,
        arret: &AtomicBool,
        politique: Politique,
    ) -> Result<ReponseAgent, ErreurAcp> {
        let d = self.delais.session;
        // Mode prudent : toute action demande une autorisation (que Pointo refuse).
        if mode_a_choisir(creation) {
            self.demander(
                |id| message_mode(id, session, MODE_PRUDENT),
                "choix du mode",
                d,
                None,
                arret,
                politique,
                None,
            )?;
        }
        let modele = modele.trim();
        if !modele.is_empty() {
            if !self.info.modeles.iter().any(|m| m == modele) {
                return Err(ErreurAcp::Configuration(format!(
                    "Modèle « {modele} » inconnu de l'agent ACP : cliquez sur « Tester la \
                     connexion » et choisissez-en un dans la liste."
                )));
            }
            self.demander(
                |id| message_modele(id, session, modele),
                "choix du modèle",
                d,
                None,
                arret,
                politique,
                None,
            )?;
        }
        let mut reponse = ReponseAgent::default();
        let r = self.demander(
            |id| message_question(id, session, blocs),
            "réponse",
            delai,
            Some(session),
            arret,
            politique,
            Some(&mut reponse),
        )?;
        reponse.arret = r
            .get("stopReason")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        Ok(reponse)
    }
}

impl Drop for Connexion {
    /// Fin propre : l'entrée fermée, l'adaptateur s'arrête de lui-même (et ses propres
    /// processus avec lui) ; sinon il est tué au bout de 2 s.
    fn drop(&mut self) {
        drop(self.entree.take());
        let fin = Instant::now() + Duration::from_secs(2);
        while Instant::now() < fin {
            if !matches!(self.enfant.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        tuer_arbre(&mut self.enfant);
    }
}

/// Tue le processus et, sous Windows, tous ceux qu'il a lancés : `kill` n'y arrête que le
/// premier (`cmd` ou `node`), et ses Node.js resteraient en mémoire, orphelins.
fn tuer_arbre(enfant: &mut Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const SANS_FENETRE: u32 = 0x0800_0000;
        let _ = Command::new(pointo_core::programmes::outil_windows("taskkill.exe"))
            .args(["/PID", &enfant.id().to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(SANS_FENETRE)
            .status();
    }
    let _ = enfant.kill();
    let _ = enfant.wait();
}

/// Lit la sortie ligne par ligne dans un fil à part ; le canal se ferme avec le processus.
fn lire_lignes(sortie: impl Read + Send + 'static) -> Receiver<String> {
    let (envoi, reception) = mpsc::channel();
    std::thread::spawn(move || {
        for ligne in BufReader::new(sortie).lines() {
            match ligne {
                Ok(l) => {
                    if envoi.send(l).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    reception
}

/// Garde la fin de la sortie d'erreur (bornée), pour expliquer un arrêt.
fn garder_erreurs(erreurs: impl Read + Send + 'static, place: Arc<Mutex<String>>) {
    std::thread::spawn(move || {
        let mut lecteur = BufReader::new(erreurs);
        let mut ligne = Vec::new();
        loop {
            ligne.clear();
            match lecteur.read_until(b'\n', &mut ligne) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let Ok(mut p) = place.lock() else { break };
                    p.push_str(&String::from_utf8_lossy(&ligne));
                    if p.len() > TAILLE_ERREURS {
                        let mut coupe = p.len() - TAILLE_ERREURS;
                        while !p.is_char_boundary(coupe) {
                            coupe += 1;
                        }
                        p.drain(..coupe);
                    }
                }
            }
        }
    });
}

/// La session propose le mode prudent et n'y est pas déjà.
fn mode_a_choisir(creation: &Value) -> bool {
    let Some(modes) = creation.get("modes") else {
        return false;
    };
    let actuel = modes.get("currentModeId").and_then(Value::as_str);
    let propose = modes
        .get("availableModes")
        .and_then(Value::as_array)
        .is_some_and(|l| {
            l.iter()
                .any(|m| m.get("id").and_then(Value::as_str) == Some(MODE_PRUDENT))
        });
    propose && actuel != Some(MODE_PRUDENT)
}

/// Modèles proposés par la session (`configOptions`, réglage `model`).
pub fn modeles_proposes(creation: &Value) -> Vec<String> {
    creation
        .get("configOptions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|o| o.get("id").and_then(Value::as_str) == Some("model"))
        .and_then(|o| o.get("options")?.as_array())
        .into_iter()
        .flatten()
        .filter_map(|o| o.get("value")?.as_str().map(str::to_owned))
        .collect()
}

// --- Agent partagé ----------------------------------------------------------------------------

/// Adaptateur gardé en marche entre deux demandes (le lancer coûte quelques secondes), une
/// demande à la fois. Relancé s'il s'est arrêté ou si la clé a changé, arrêté après une panne
/// et quand il reste inutilisé ([`Agent::liberer_si_inactif`]).
pub struct Agent {
    lanceur: Lanceur,
    delais: Delais,
    actif: Mutex<Option<Actif>>,
}

struct Actif {
    connexion: Connexion,
    /// Empreinte (en mémoire seulement) de la clé passée au processus.
    empreinte: u64,
    dernier_usage: Instant,
}

fn empreinte(cle: &str) -> u64 {
    let mut h = DefaultHasher::new();
    cle.hash(&mut h);
    h.finish()
}

impl Agent {
    pub fn nouveau(lanceur: Lanceur, delais: Delais) -> Self {
        Self {
            lanceur,
            delais,
            actif: Mutex::new(None),
        }
    }

    /// Exécute une demande préparée par [`requete`] ou [`requete_test`] et renvoie le corps
    /// de la réponse ([`corps_reponse`]). Bloquant : à appeler hors du fil de l'interface.
    /// `arret` passé à vrai interrompt l'attente (la question est annulée chez l'agent).
    pub fn executer(
        &self,
        demande: &RequeteHttp,
        delai: Duration,
        arret: &AtomicBool,
        politique: Politique,
    ) -> Result<String, ErreurAcp> {
        // Clé facultative : sans elle, l'adaptateur utilise la connexion Claude Code du PC.
        let cle_facultative = demande
            .entetes
            .iter()
            .find(|(n, _)| n == VARIABLE_CLE)
            .map(|(_, v)| v.as_str())
            .filter(|c| !c.trim().is_empty());
        let cle = cle_facultative.unwrap_or_default();
        let sans_cle = |err: ErreurAcp| match err {
            ErreurAcp::CleRefusee if cle_facultative.is_none() => ErreurAcp::ConnexionRequise,
            autre => autre,
        };
        let corps = demande.corps.clone().unwrap_or(Value::Null);
        let consigne = corps
            .get("consigne")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let modele = corps
            .get("modele")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let blocs = corps
            .get("prompt")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut place = self.actif.lock().unwrap_or_else(|e| e.into_inner());
        let e = empreinte(cle);
        let garder = match place.as_mut() {
            Some(a) => a.empreinte == e && a.connexion.vivant(),
            None => false,
        };
        if !garder {
            *place = None;
            let mut demarrage =
                Connexion::demarrer(&self.lanceur, cle_facultative, self.delais, arret);
            // Lancement direct impossible (copie de l'adaptateur abîmée, Node.js trop ancien…) :
            // `npx` s'en charge. Une clé refusée ou un arrêt demandé le seraient aussi.
            if let (Err(err), Some(secours)) = (&demarrage, &self.lanceur.secours) {
                if !matches!(
                    err,
                    ErreurAcp::CleRefusee | ErreurAcp::ConnexionRequise | ErreurAcp::Annulee
                ) && !arret.load(Ordering::Relaxed)
                {
                    demarrage = Connexion::demarrer(secours, cle_facultative, self.delais, arret);
                }
            }
            let connexion = demarrage.map_err(|err| sans_cle(nettoyer(err, cle)))?;
            *place = Some(Actif {
                connexion,
                empreinte: e,
                dernier_usage: Instant::now(),
            });
        }
        let Some(actif) = place.as_mut() else {
            return Err(ErreurAcp::Protocole("agent indisponible".into()));
        };
        let resultat = actif
            .connexion
            .poser(consigne, modele, &blocs, delai, arret, politique);
        actif.dernier_usage = Instant::now();
        match resultat {
            Ok(r) => Ok(corps_reponse(&r, &actif.connexion.info)),
            Err(err) => {
                // Après une panne, un délai ou un arrêt, on repart d'un processus neuf.
                if !matches!(err, ErreurAcp::Configuration(_) | ErreurAcp::CleRefusee) {
                    *place = None;
                }
                Err(sans_cle(nettoyer(err, cle)))
            }
        }
    }

    /// Arrête l'adaptateur s'il n'a pas servi depuis `duree` (sans attendre une demande en
    /// cours). Renvoie vrai s'il a été arrêté.
    pub fn liberer_si_inactif(&self, duree: Duration) -> bool {
        let Ok(mut place) = self.actif.try_lock() else {
            return false;
        };
        if place
            .as_ref()
            .is_some_and(|a| a.dernier_usage.elapsed() >= duree)
        {
            *place = None;
            return true;
        }
        false
    }

    /// Arrête l'adaptateur (fermeture de Pointo, changement de fournisseur).
    pub fn arreter(&self) {
        let mut place = self.actif.lock().unwrap_or_else(|e| e.into_inner());
        *place = None;
    }

    /// Un adaptateur tourne en ce moment.
    pub fn en_marche(&self) -> bool {
        self.actif
            .try_lock()
            .map(|mut p| p.as_mut().is_some_and(|a| a.connexion.vivant()))
            .unwrap_or(true)
    }
}

/// Message d'erreur sans la clé.
fn nettoyer(err: ErreurAcp, cle: &str) -> ErreurAcp {
    match err {
        ErreurAcp::ProcessusTermine { code, detail } => ErreurAcp::ProcessusTermine {
            code,
            detail: masquer(&detail, cle),
        },
        ErreurAcp::Protocole(m) => ErreurAcp::Protocole(masquer(&m, cle)),
        ErreurAcp::Configuration(m) => ErreurAcp::Configuration(masquer(&m, cle)),
        autre => autre,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programme_de_l_adaptateur_lu_dans_son_package_json() {
        let lu = |t: &str| script_du_paquet(t);
        assert_eq!(
            lu(r#"{"bin":{"claude-agent-acp":"dist/index.js"}}"#),
            Some(PathBuf::from("dist/index.js"))
        );
        assert_eq!(
            lu(r#"{"bin":"./dist/index.js"}"#),
            Some(PathBuf::from("./dist/index.js"))
        );
        assert_eq!(
            lu(r#"{"bin":{"autre":"cli.js"}}"#),
            Some(PathBuf::from("cli.js"))
        );
        assert_eq!(lu(r#"{"bin":{"a":"a.js","b":"b.js"}}"#), None);
        assert_eq!(lu(r#"{"bin":"../../ailleurs.js"}"#), None);
        assert_eq!(
            lu(r#"{"bin":"C:/ailleurs.js"}"#).filter(|_| cfg!(windows)),
            None
        );
        assert_eq!(lu(r#"{"name":"x"}"#), None);
        assert_eq!(lu("pas du json"), None);
    }

    #[test]
    fn commande_fixe_sans_texte_variable() {
        let (programme, arguments) = commande_adaptateur();
        if cfg!(windows) {
            assert_eq!(programme, "cmd");
            assert_eq!(arguments, ["/c", "npx", "-y", PAQUET_EPINGLE]);
        } else {
            assert_eq!(programme, "npx");
            assert_eq!(arguments, ["-y", PAQUET_EPINGLE]);
        }
        // Le lancement par `npx` (quand l'adaptateur est en cache, Node.js le lance
        // directement et `npx` devient son secours : le test ne dépend pas du PC).
        let l = Lanceur::npx(PathBuf::from("/tmp/x"));
        assert_eq!(l.programme, OsString::from(programme));
        assert_eq!(l.arguments.len(), arguments.len());
    }

    #[test]
    fn messages_construits() {
        let init = message_initialisation(1);
        assert_eq!(init["jsonrpc"], "2.0");
        assert_eq!(init["id"], 1);
        assert_eq!(init["method"], "initialize");
        assert_eq!(init["params"]["protocolVersion"], 1);
        assert_eq!(
            init["params"]["clientCapabilities"],
            json!({"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false})
        );
        assert_eq!(init["params"]["clientInfo"]["name"], "pointo");

        let s = message_nouvelle_session(2, "C:\\Temp\\pointo-agent-acp", "Consigne");
        assert_eq!(s["method"], "session/new");
        assert_eq!(s["params"]["cwd"], "C:\\Temp\\pointo-agent-acp");
        assert_eq!(s["params"]["mcpServers"], json!([]));
        assert_eq!(s["params"]["_meta"]["systemPrompt"], "Consigne");
        assert_eq!(s["params"]["_meta"]["disableBuiltInTools"], true);
        let o = &s["params"]["_meta"]["claudeCode"]["options"];
        assert_eq!(o["tools"], json!([]));
        assert_eq!(o["settingSources"], json!([]));
        assert_eq!(o["allowDangerouslySkipPermissions"], false);

        assert_eq!(
            message_mode(3, "s1", "default")["params"],
            json!({"sessionId": "s1", "modeId": "default"})
        );
        assert_eq!(
            message_modele(4, "s1", "sonnet")["params"],
            json!({"sessionId": "s1", "configId": "model", "value": "sonnet"})
        );
        let q = message_question(5, "s1", &[bloc_texte("Bonjour"), bloc_image_jpeg("QUJD")]);
        assert_eq!(q["method"], "session/prompt");
        assert_eq!(
            q["params"]["prompt"],
            json!([{"type": "text", "text": "Bonjour"},
                   {"type": "image", "mimeType": "image/jpeg", "data": "QUJD"}])
        );
        let c = message_annulation("s1");
        assert_eq!(c["method"], "session/cancel");
        assert!(
            c.get("id").is_none(),
            "une notification n'a pas d'identifiant"
        );
        assert_eq!(message_fermeture(6, "s1")["method"], "session/close");
        // Une ligne par message : jamais de retour à la ligne dans le JSON produit.
        let avec_saut = message_question(7, "s1", &[bloc_texte("ligne 1\nligne 2")]);
        assert!(!avec_saut.to_string().contains('\n'));
    }

    #[test]
    fn messages_lus() {
        assert_eq!(lire_message(""), None);
        assert_eq!(lire_message("npm warn exec …"), None);
        assert_eq!(lire_message("[1, 2]"), None);
        assert_eq!(
            lire_message(r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}"#),
            Some(Entrant::Reponse {
                id: 3,
                resultat: Ok(json!({"stopReason": "end_turn"}))
            })
        );
        assert_eq!(
            lire_message(
                r#"{"jsonrpc":"2.0","id":4,"error":{"code":-32000,"message":"Authentication required"}}"#
            ),
            Some(Entrant::Reponse {
                id: 4,
                resultat: Err(ErreurRpc {
                    code: -32000,
                    message: "Authentication required".into()
                })
            })
        );
        assert_eq!(
            lire_message(r#"{"jsonrpc":"2.0","method":"session/update","params":{"a":1}}"#),
            Some(Entrant::Notification {
                methode: "session/update".into(),
                params: json!({"a": 1})
            })
        );
        assert_eq!(
            lire_message(
                r#"{"jsonrpc":"2.0","id":"x-1","method":"fs/read_text_file","params":{}}"#
            ),
            Some(Entrant::Demande {
                id: json!("x-1"),
                methode: "fs/read_text_file".into(),
                params: json!({})
            })
        );
    }

    #[test]
    fn texte_accumule_pour_la_seule_session() {
        let morceau = |s: &str, genre: &str, t: &str| {
            json!({"sessionId": s, "update": {"sessionUpdate": genre,
                   "content": {"type": "text", "text": t}}})
        };
        let mut r = ReponseAgent::default();
        r.absorber("s1", &morceau("s1", "agent_message_chunk", "Bon"));
        r.absorber("s1", &morceau("s2", "agent_message_chunk", "INTRUS"));
        r.absorber("s1", &morceau("s1", "agent_thought_chunk", "PENSÉE"));
        r.absorber("s1", &morceau("s1", "agent_message_chunk", "jour"));
        r.absorber(
            "s1",
            &json!({"sessionId": "s1", "update": {"sessionUpdate": "agent_message_chunk",
                                  "content": {"type": "image", "data": "x"}}}),
        );
        assert_eq!(r.texte, "Bonjour");
    }

    fn demande_permission(outil: &str, serveur: Option<&str>) -> Value {
        let mut meta = json!({"claudeCode": {"toolName": outil}});
        if let Some(s) = serveur {
            meta["claudeCode"]["mcpServer"] = json!({"name": s});
        }
        json!({
            "sessionId": "s1",
            "toolCall": {"toolCallId": "t1", "_meta": meta},
            "options": [
                {"optionId": "toujours", "kind": "allow_always"},
                {"optionId": "oui", "kind": "allow_once"},
                {"optionId": "non", "kind": "reject_once"}
            ]
        })
    }

    #[test]
    fn autorisations_refusees_par_defaut() {
        let refus = Decision::Refuser {
            option: Some("non".into()),
        };
        for outil in [
            "Bash",
            "Read",
            "Write",
            "Edit",
            "WebFetch",
            "mcp__pointo__lister_comptes",
        ] {
            assert_eq!(
                decider(&demande_permission(outil, None), Politique::default()),
                refus,
                "{outil}"
            );
        }
        // Sans option de refus : la demande est annulée, jamais acceptée.
        let sans_refus =
            json!({"toolCall": {}, "options": [{"optionId": "oui", "kind": "allow_once"}]});
        let d = decider(&sans_refus, Politique::default());
        assert_eq!(d, Decision::Refuser { option: None });
        assert_eq!(
            resultat_decision(&d),
            json!({"outcome": {"outcome": "cancelled"}})
        );
        assert_eq!(
            resultat_decision(&refus),
            json!({"outcome": {"outcome": "selected", "optionId": "non"}})
        );
    }

    #[test]
    fn outils_de_pointo_seulement_si_autorises() {
        let ouvert = Politique {
            outils_pointo: true,
        };
        let oui = Decision::Autoriser {
            option: "oui".into(),
        };
        assert_eq!(
            decider(
                &demande_permission("mcp__pointo__total_operations", Some("pointo")),
                ouvert
            ),
            oui
        );
        assert_eq!(
            decider(
                &demande_permission("mcp__pointo__total_operations", None),
                ouvert
            ),
            oui
        );
        for (outil, serveur) in [
            ("Bash", None),
            ("mcp__pointo__", None),
            ("mcp__pointo_faux__x", None),
            ("mcp__autre__lire", Some("autre")),
            ("mcp__pointo__lire", Some("autre")),
            ("xmcp__pointo__lire", None),
        ] {
            assert!(
                matches!(
                    decider(&demande_permission(outil, serveur), ouvert),
                    Decision::Refuser { .. }
                ),
                "{outil}"
            );
        }
        // Jamais « toujours autoriser » : sans option unique, refus.
        let toujours_seul = json!({
            "toolCall": {"_meta": {"claudeCode": {"toolName": "mcp__pointo__x"}}},
            "options": [{"optionId": "toujours", "kind": "allow_always"}]
        });
        assert_eq!(
            decider(&toujours_seul, ouvert),
            Decision::Refuser { option: None }
        );
    }

    #[test]
    fn autres_demandes_de_l_agent_refusees() {
        for methode in [
            "fs/read_text_file",
            "fs/write_text_file",
            "terminal/create",
            "inconnue",
        ] {
            let r = repondre_a_demande(
                &json!(7),
                methode,
                &json!({}),
                Politique {
                    outils_pointo: true,
                },
            );
            assert_eq!(r["id"], 7);
            assert_eq!(r["error"]["code"], METHODE_REFUSEE, "{methode}");
            assert!(r.get("result").is_none());
        }
        let r = repondre_a_demande(
            &json!("a"),
            "session/request_permission",
            &demande_permission("Bash", None),
            Politique::default(),
        );
        assert_eq!(r["result"]["outcome"]["optionId"], "non");
    }

    #[test]
    fn requetes_sans_cle_dans_le_corps() {
        let cle = "sk-ant-secret-123456789";
        let r = requete(Some(cle), " sonnet ", "Consigne", vec![bloc_texte("Q")]).unwrap();
        assert_eq!(r.methode, METHODE);
        assert_eq!(r.url, URL_QUESTION);
        assert_eq!(r.entetes, vec![(VARIABLE_CLE.to_owned(), cle.to_owned())]);
        let corps = r.corps.unwrap();
        assert!(!corps.to_string().contains(cle));
        assert_eq!(corps["modele"], "sonnet");
        assert_eq!(corps["consigne"], "Consigne");
        let t = requete_test(Some(cle), "").unwrap();
        assert_eq!(t.url, URL_TEST);
        assert!(!t.corps.unwrap().to_string().contains(cle));
        // Sans clé : aucune variable, l'agent utilise la connexion Claude Code (abonnement).
        for vide in [None, Some(""), Some("  ")] {
            assert!(requete(vide, "", "c", vec![]).unwrap().entetes.is_empty());
            assert!(requete_test(vide, "").unwrap().entetes.is_empty());
        }
    }

    #[test]
    fn corps_de_reponse_lu() {
        let info = InfoAgent {
            nom: "agent".into(),
            version: "1".into(),
            ..InfoAgent::default()
        };
        let ok = ReponseAgent {
            texte: "  {\"a\":1}  ".into(),
            arret: "end_turn".into(),
        };
        assert_eq!(
            texte_du_corps(&corps_reponse(&ok, &info)).unwrap(),
            "{\"a\":1}"
        );
        for (arret, attendu) in [
            ("refusal", "refusé"),
            ("max_tokens", "tronquée"),
            ("cancelled", "interrompue"),
        ] {
            let r = ReponseAgent {
                texte: "x".into(),
                arret: arret.into(),
            };
            let e = texte_du_corps(&corps_reponse(&r, &info)).unwrap_err();
            assert!(e.to_string().contains(attendu), "{arret} : {e}");
        }
        let vide = ReponseAgent {
            texte: " ".into(),
            arret: "end_turn".into(),
        };
        assert!(texte_du_corps(&corps_reponse(&vide, &info)).is_err());
        assert!(texte_du_corps("pas du json").is_err());
    }

    #[test]
    fn pannes_expliquees_en_francais() {
        // Windows : « npx » inconnu de cmd (code 9009).
        assert_eq!(
            erreur_de_sortie(
                Some(1),
                "'npx' n'est pas reconnu en tant que commande interne\nou externe, un programme exécutable ou un fichier de commandes.\n"
            ),
            ErreurAcp::NodeAbsent
        );
        assert_eq!(erreur_de_sortie(Some(9009), ""), ErreurAcp::NodeAbsent);
        assert_eq!(
            erreur_de_sortie(Some(127), "sh: 1: npx: not found"),
            ErreurAcp::NodeAbsent
        );
        let e = erreur_de_sortie(
            Some(1),
            "npm error code ENOTFOUND\nnpm error network request failed\n\n",
        );
        assert_eq!(
            e,
            ErreurAcp::ProcessusTermine {
                code: Some(1),
                detail: "npm error network request failed".into()
            }
        );
        assert_eq!(
            e.to_string(),
            "L'agent ACP s'est arrêté (code 1) : npm error network request failed"
        );
        assert!(ErreurAcp::NodeAbsent
            .to_string()
            .contains("Installez Node.js"));
        assert!(ErreurAcp::DelaiDepasse { secondes: 180 }
            .to_string()
            .contains("180 s"));
        assert!(ErreurAcp::PasDeReponse {
            etape: "démarrage",
            secondes: 120
        }
        .to_string()
        .contains("ne répond pas (démarrage"));
        assert!(
            erreur_de_question(&ErreurRpc {
                code: -32000,
                message: "Authentication required".into()
            }) == ErreurAcp::CleRefusee
        );
        let texte = ErreurAcp::ConnexionRequise.to_string();
        assert!(texte.contains("claude") && texte.contains("abonnement"));
    }

    #[test]
    fn cle_jamais_dans_un_message() {
        let cle = "sk-ant-api03-abcdefghijklmnop";
        assert_eq!(
            masquer(&format!("invalid x-api-key {cle} rejected"), cle),
            "invalid x-api-key ••• rejected"
        );
        let e = nettoyer(
            ErreurAcp::ProcessusTermine {
                code: Some(1),
                detail: format!("ANTHROPIC_API_KEY={cle}"),
            },
            cle,
        );
        assert!(!e.to_string().contains(cle));
        // Une « clé » trop courte n'efface pas des mots au hasard.
        assert_eq!(masquer("le mot a", "a"), "le mot a");
    }

    #[test]
    fn session_mode_et_modeles() {
        let creation = json!({
            "sessionId": "s1",
            "modes": {"currentModeId": "auto", "availableModes": [{"id": "default"}, {"id": "auto"}]},
            "configOptions": [
                {"id": "effort", "options": [{"value": "low"}]},
                {"id": "model", "options": [{"value": "default"}, {"value": "haiku"}]}
            ]
        });
        assert!(mode_a_choisir(&creation));
        assert_eq!(modeles_proposes(&creation), vec!["default", "haiku"]);
        assert!(!mode_a_choisir(
            &json!({"modes": {"currentModeId": "default",
            "availableModes": [{"id": "default"}]}})
        ));
        assert!(!mode_a_choisir(&json!({})));
        assert!(modeles_proposes(&json!({})).is_empty());
    }
}

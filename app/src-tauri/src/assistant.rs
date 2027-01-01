//! Assistant de l'onglet « Questions » : une discussion en français avec le modèle choisi dans
//! les Paramètres (modèle local, service compatible OpenAI ou Claude). Le modèle appelle les
//! outils de calcul locaux (`pointo_mcp::appeler`) et, si l'utilisateur l'a permis, les
//! actions qui modifient le fichier (`pointo_mcp::actions`) :
//! - **automatique** : l'action vérifiée est appliquée tout de suite, annulable depuis l'écran ;
//! - **manuel** : elle est présentée à l'utilisateur, qui l'applique ou la refuse ;
//! - **désactivé** : le modèle répond seulement (une opération proposée va dans « À valider »).
//!
//! Chaque action appliquée forme un seul Ctrl+Z, est tracée dans le journal d'audit, et une
//! sauvegarde du fichier est faite avant la première modification de chaque discussion.
//!
//! Les discussions sont enregistrées dans le fichier de comptes ouvert (table `discussion`) :
//! la liste permet de les rouvrir, renommer ou supprimer. Un ticket de caisse peut être joint :
//! Pointo le lit (module local ou IA) et transmet ce qu'il y a lu au modèle.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};

use pointo_core::date::{self, Date};
use pointo_core::OperationId;
use pointo_ia::assistant::{
    lire_reponse_assistant, requete_assistant, usage_de, DefinitionOutil, ModeActions,
    ResultatAppel, Tour, Usage, TOURS_MAX,
};
use pointo_ia::client::RequeteHttp;
use pointo_ia::ReglagesIa;
use pointo_mcp::actions::{self, ActionAppliquee, ActionPreparee, Annulation};
use pointo_store::discussions::{nettoyer_titre, ResumeDiscussion};
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::Emitter;

use crate::ia::{cle_du_fichier, envoyer, EtatIa};
use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Sauvegardes déjà faites pendant cette session : (fichier, discussion), et bouton « Stop » de
/// la question en cours.
#[derive(Default)]
pub struct EtatAssistant {
    sauvegardes: Mutex<HashSet<(PathBuf, i64)>>,
    /// Texte des images de justificatifs déjà recopiées par l'IA (clé : empreinte des
    /// images), pour ne pas refaire la lecture à chaque question.
    recopies: Mutex<HashMap<String, String>>,
    arret: Mutex<Option<Arc<Arret>>>,
}

impl EtatAssistant {
    /// Signal d'arrêt de la question qui commence (remplace celui de la précédente).
    fn nouvel_arret(&self) -> Arc<Arret> {
        let a = Arc::new(Arret::default());
        if let Ok(mut place) = self.arret.lock() {
            *place = Some(a.clone());
        }
        a
    }
}

/// Réponse interrompue par le bouton « Stop ».
pub const REPONSE_ARRETEE: &str = "Réponse arrêtée.";

/// Bouton « Stop » : interrompt la requête en cours vers le modèle. Les actions déjà faites
/// restent enregistrées dans la discussion (voir `repondre`).
#[derive(Default)]
pub struct Arret {
    etat: Mutex<(bool, Option<Waker>)>,
}

impl Arret {
    pub fn demander(&self) {
        if let Ok(mut e) = self.etat.lock() {
            e.0 = true;
            if let Some(w) = e.1.take() {
                w.wake();
            }
        }
    }

    /// Attend `f`, sauf si l'arrêt est demandé avant : `Err(REPONSE_ARRETEE)`.
    pub async fn ou_arret<T>(&self, f: impl Future<Output = Resultat<T>>) -> Resultat<T> {
        let mut f = pin!(f);
        std::future::poll_fn(|cx| {
            if let Ok(mut e) = self.etat.lock() {
                if e.0 {
                    return Poll::Ready(Err(REPONSE_ARRETEE.to_owned()));
                }
                e.1 = Some(cx.waker().clone());
            }
            f.as_mut().poll(cx)
        })
        .await
    }
}

// --- Réglage du mode ------------------------------------------------------------------------

fn chemin_mode(etat: &EtatIa) -> Option<PathBuf> {
    etat.chemin
        .as_ref()
        .map(|c| c.with_file_name("assistant.json"))
}

#[derive(Serialize, Deserialize)]
struct ReglageAssistant {
    mode: ModeActions,
}

pub fn lire_mode(chemin: Option<&Path>) -> ModeActions {
    chemin
        .and_then(|c| std::fs::read_to_string(c).ok())
        .and_then(|t| serde_json::from_str::<ReglageAssistant>(&t).ok())
        .map(|r| r.mode)
        .unwrap_or_default()
}

fn ecrire_mode(chemin: Option<&Path>, mode: ModeActions) -> Resultat<()> {
    let chemin = chemin.ok_or("dossier de données introuvable")?;
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d).map_err(msg)?;
    }
    let texte = serde_json::to_string_pretty(&ReglageAssistant { mode }).map_err(msg)?;
    crate::session::ecrire_sans_risque(chemin, texte.as_bytes()).map_err(msg)
}

#[tauri::command(async)]
pub fn mode_assistant(etat_ia: tauri::State<'_, EtatIa>) -> ModeActions {
    lire_mode(chemin_mode(&etat_ia).as_deref())
}

#[tauri::command(async)]
pub fn enregistrer_mode_assistant(
    etat_ia: tauri::State<'_, EtatIa>,
    mode: ModeActions,
) -> Resultat<()> {
    ecrire_mode(chemin_mode(&etat_ia).as_deref(), mode)
}

// --- Contenu d'une discussion -----------------------------------------------------------------

/// Une opération citée par la réponse (trouvée par un outil, ou modifiée par une action).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OperationCitee {
    pub id: i64,
    pub compte_id: i64,
    pub compte: String,
    pub date: String,
    pub tiers: String,
    pub memo: String,
    pub montant: String,
}

/// Ticket joint à une question.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TicketJoint {
    pub chemin: String,
    pub nom: String,
    /// Ce que Pointo y a lu, tel que transmis au modèle.
    pub lecture: String,
    /// La pièce n'a pas pu être lue du tout : pourquoi, affiché sous la photo dans le fil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub erreur: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Statut {
    /// En attente de la décision de l'utilisateur (mode manuel).
    Proposee,
    Appliquee,
    Refusee,
    Annulee,
    Echec,
}

/// Une modification demandée par le modèle.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActionIa {
    /// Numéro dans la discussion (1, 2, …).
    pub numero: usize,
    pub preparee: ActionPreparee,
    pub statut: Statut,
    /// Message de réussite ou d'erreur.
    pub detail: String,
    pub appliquee: Option<ActionAppliquee>,
    /// Opération créée ou modifiée, à ouvrir dans le registre.
    pub operation: Option<OperationCitee>,
    /// Le modèle connaît-il le dernier statut ? (sinon il l'apprend à la question suivante)
    pub signalee: bool,
}

/// Une question et sa réponse, telles qu'affichées.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub question: String,
    pub ticket: Option<TicketJoint>,
    pub reponse: String,
    pub operations: Vec<OperationCitee>,
    /// Outils appelés, dans l'ordre (« total_operations », …).
    pub outils: Vec<String>,
    pub brouillon_ajoute: bool,
    pub actions: Vec<ActionIa>,
    /// Longueur de l'historique du modèle avant cette question : permet de « Régénérer » la
    /// dernière réponse (absent des discussions enregistrées avant cette version).
    #[serde(default)]
    pub historique_avant: Option<usize>,
    /// Réponses toutes prêtes proposées par le modèle (`proposer_reponses`), affichées en
    /// boutons sous la réponse ; absent des discussions enregistrées avant elles.
    #[serde(default)]
    pub choix: Vec<String>,
    /// Consommation de la réponse (absente des discussions enregistrées avant elle).
    #[serde(default)]
    pub usage: Option<Usage>,
}

#[derive(Debug, Default)]
struct Conversation {
    historique: Vec<Tour>,
    messages: Vec<Message>,
}

impl Conversation {
    fn charger(f: &Fichier, id: i64) -> Resultat<(String, Self)> {
        let d = f.obtenir_discussion(id).map_err(msg)?;
        let mut c = Conversation {
            historique: serde_json::from_str(&d.historique).map_err(msg)?,
            messages: serde_json::from_str(&d.messages).map_err(msg)?,
        };
        c.nettoyer();
        c.oublier_chemins_reseau();
        Ok((d.titre, c))
    }

    /// La discussion est rangée dans le fichier de comptes, qui peut venir de quelqu'un
    /// d'autre : une pièce « rangée » sur une autre machine y est oubliée (elle garde son nom),
    /// sinon l'afficher suffirait à s'y connecter. Voir [`crate::lecture::chemin_reseau`].
    fn oublier_chemins_reseau(&mut self) {
        use crate::lecture::chemin_reseau;
        for m in &mut self.messages {
            if let Some(t) = m.ticket.as_mut() {
                if chemin_reseau(&t.chemin) {
                    t.chemin.clear();
                }
                // L'écran se rabat sur le nom quand le chemin manque.
                if chemin_reseau(&t.nom) {
                    t.nom = "pièce jointe".into();
                }
            }
            for a in &mut m.actions {
                if let actions::Action::AjouterOperation { piece, .. } = &mut a.preparee.action {
                    if piece.as_deref().is_some_and(chemin_reseau) {
                        *piece = None;
                    }
                }
            }
        }
    }

    /// Discussions enregistrées par une version qui laissait passer des appels d'outils écrits
    /// en texte (JSON « appels », balises) : ils sont retirés de ce qui est affiché et de ce
    /// qui est renvoyé au modèle, pour qu'il ne les recopie pas.
    fn nettoyer(&mut self) {
        let propre = pointo_ia::balisage::nettoyer_texte;
        for m in &mut self.messages {
            let t = propre(&m.reponse);
            m.reponse = if t.is_empty() && !m.reponse.trim().is_empty() {
                "Le modèle n'a rien répondu.".into()
            } else {
                t
            };
        }
        for t in &mut self.historique {
            if let Tour::Reponse { texte, brut, .. } = t {
                *texte = propre(texte);
                if let Some(Value::String(c)) = brut.get_mut("content") {
                    *c = propre(c);
                }
            }
        }
    }

    fn enregistrer(&self, f: &mut Fichier, id: i64) -> Resultat<()> {
        let historique = serde_json::to_string(&self.historique).map_err(msg)?;
        let messages = serde_json::to_string(&self.messages).map_err(msg)?;
        f.enregistrer_discussion(id, &historique, &messages)
            .map_err(msg)
    }

    fn actions_mut(&mut self) -> impl Iterator<Item = &mut ActionIa> {
        self.messages.iter_mut().flat_map(|m| m.actions.iter_mut())
    }

    /// Plus grand numéro d'action déjà donné : un appel refusé consomme un numéro sans ajouter
    /// d'action, donc compter les actions redonnerait un numéro déjà pris.
    fn dernier_numero(&self) -> usize {
        self.messages
            .iter()
            .flat_map(|m| &m.actions)
            .map(|a| a.numero)
            .max()
            .unwrap_or(0)
    }

    /// Retire la dernière question et sa réponse, pour la reposer (« Régénérer »).
    fn retirer_derniere(&mut self) -> Resultat<Message> {
        let m = self.messages.last().ok_or("Aucune réponse à régénérer.")?;
        let avant = m
            .historique_avant
            .filter(|n| *n <= self.historique.len())
            .ok_or("Cette réponse ne peut pas être régénérée.")?;
        if m.actions.iter().any(|a| a.statut == Statut::Appliquee) {
            return Err(
                "Cette réponse a modifié vos comptes : annulez d'abord ses modifications \
                 pour la régénérer."
                    .into(),
            );
        }
        self.historique.truncate(avant);
        Ok(self.messages.pop().expect("dernier message"))
    }

    /// Retire la question n° `index` (comptée depuis 0) et tout ce qui la suit, pour la reposer
    /// modifiée (« Modifier » un message envoyé). Refusé si une des réponses retirées a modifié
    /// les comptes : ses modifications resteraient sans trace dans la discussion.
    fn retirer_depuis(&mut self, index: usize) -> Resultat<Message> {
        let m = self
            .messages
            .get(index)
            .ok_or("Ce message n'existe plus dans la discussion.")?;
        let avant = m
            .historique_avant
            .filter(|n| *n <= self.historique.len())
            .ok_or("Ce message ne peut pas être modifié.")?;
        if self.messages[index..]
            .iter()
            .flat_map(|m| &m.actions)
            .any(|a| a.statut == Statut::Appliquee)
        {
            return Err(
                "La suite de cette discussion a modifié vos comptes : annulez d'abord ces \
                 modifications pour changer ce message."
                    .into(),
            );
        }
        self.historique.truncate(avant);
        Ok(self
            .messages
            .drain(index..)
            .next()
            .expect("message à modifier"))
    }

    /// Dernier ticket joint (pour `joindre_ticket`).
    fn dernier_ticket(&self) -> Option<String> {
        self.messages
            .iter()
            .rev()
            .find_map(|m| m.ticket.as_ref().map(|t| t.chemin.clone()))
    }

    /// Ce que le modèle ne sait pas encore : décisions de l'utilisateur, annulations.
    fn notes_a_signaler(&mut self) -> Option<String> {
        let mut notes = Vec::new();
        for a in self.actions_mut().filter(|a| !a.signalee) {
            a.signalee = true;
            notes.push(match a.statut {
                Statut::Appliquee => format!("action n°{} appliquée", a.numero),
                Statut::Refusee => format!("action n°{} refusée par l'utilisateur", a.numero),
                Statut::Annulee => format!("action n°{} annulée par l'utilisateur", a.numero),
                Statut::Echec => format!("action n°{} en échec : {}", a.numero, a.detail),
                Statut::Proposee => continue,
            });
        }
        (!notes.is_empty())
            .then(|| format!("(Depuis ta dernière réponse : {}.)", notes.join(" ; ")))
    }
}

/// Ce que l'écran affiche d'une discussion.
#[derive(Debug, Serialize)]
pub struct VueDiscussion {
    pub id: i64,
    pub titre: String,
    pub messages: Vec<Message>,
    /// Le fichier a été modifié (registre et soldes à rafraîchir).
    pub modifie: bool,
    pub brouillon_ajoute: bool,
    /// L'IA par défaut n'a pas répondu et une IA de secours a pris le relais : pourquoi.
    pub bascule: Option<String>,
}

fn vue(id: i64, titre: String, c: Conversation, modifie: bool, brouillon: bool) -> VueDiscussion {
    VueDiscussion {
        id,
        titre,
        messages: c.messages,
        modifie,
        brouillon_ajoute: brouillon,
        bascule: None,
    }
}

// --- Dialogue avec le modèle ---------------------------------------------------------------

/// Opérations citées : celles que renvoient les outils, sans doublon, 30 au plus.
fn citer(resultat: &Value, cites: &mut Vec<OperationCitee>) {
    let Some(ops) = resultat.get("operations").and_then(Value::as_array) else {
        return;
    };
    for o in ops {
        let Some(id) = o.get("id").and_then(Value::as_i64) else {
            continue;
        };
        if cites.len() >= 30 || cites.iter().any(|c| c.id == id) {
            continue;
        }
        let t = |k: &str| {
            o.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        cites.push(OperationCitee {
            id,
            compte_id: o
                .get("compte_id")
                .and_then(Value::as_i64)
                .unwrap_or_default(),
            compte: t("compte"),
            date: t("date"),
            tiers: t("tiers"),
            memo: t("memo"),
            montant: o
                .pointer("/montant/texte")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        });
    }
}

/// Une opération du fichier, pour la citer.
fn operation_citee(f: &Fichier, id: i64) -> Option<OperationCitee> {
    let op = f.obtenir_operation(OperationId(id)).ok()?;
    let compte = f.obtenir_compte(op.compte_id).ok()?;
    let tiers = op
        .tiers_id
        .and_then(|t| {
            f.lister_tiers()
                .ok()?
                .into_iter()
                .find(|x| x.id == t)
                .map(|x| x.nom)
        })
        .unwrap_or_default();
    Some(OperationCitee {
        id,
        compte_id: compte.id.0,
        compte: compte.nom,
        date: op.date.to_string(),
        tiers,
        memo: op.memo.clone(),
        montant: op.montant.formater(compte.devise),
    })
}

/// Outils proposés au modèle selon le mode : lecture seule et brouillons, ou lecture et
/// actions (les brouillons font alors double emploi avec `ajouter_operation`).
pub fn definitions(mode: ModeActions) -> Vec<DefinitionOutil> {
    let lecture = pointo_mcp::definitions_outils()
        .into_iter()
        .filter(|(nom, _, _)| mode == ModeActions::Desactive || *nom != "proposer_operation");
    let actions = actions::definitions_actions()
        .into_iter()
        .filter(|_| mode != ModeActions::Desactive);
    lecture
        .chain(actions)
        .map(|(nom, description, schema)| DefinitionOutil {
            nom: nom.into(),
            description: description.into(),
            schema,
        })
        .chain(std::iter::once(definition_proposer_reponses()))
        .collect()
}

#[derive(Debug)]
pub struct ReponseAssistant {
    pub historique: Vec<Tour>,
    pub reponse: String,
    pub operations: Vec<OperationCitee>,
    pub outils: Vec<String>,
    pub brouillon_ajoute: bool,
    pub choix: Vec<String>,
    /// Total de toutes les demandes faites au modèle pour cette question.
    pub usage: Usage,
}

/// Outil propre à l'écran de discussion : des réponses toutes prêtes, en boutons.
pub const PROPOSER_REPONSES: &str = "proposer_reponses";
/// Réponses toutes prêtes : 6 au plus, de 60 caractères au plus.
const CHOIX_MAX: usize = 6;
const CHOIX_LONGUEUR: usize = 60;

/// Lit les réponses proposées par le modèle : des textes courts, sans doublon.
fn lire_choix(args: &Value) -> Result<Vec<String>, String> {
    let liste = args
        .get("reponses")
        .and_then(Value::as_array)
        .ok_or("« reponses » : liste de textes courts attendue")?;
    let mut choix: Vec<String> = Vec::new();
    for r in liste {
        let t = r.as_str().map(str::trim).unwrap_or_default();
        if t.is_empty() || choix.iter().any(|c| c.eq_ignore_ascii_case(t)) {
            continue;
        }
        choix.push(t.chars().take(CHOIX_LONGUEUR).collect());
    }
    if choix.is_empty() {
        return Err("« reponses » est vide".into());
    }
    choix.truncate(CHOIX_MAX);
    Ok(choix)
}

fn definition_proposer_reponses() -> DefinitionOutil {
    DefinitionOutil {
        nom: PROPOSER_REPONSES.into(),
        description: "Affiche sous ta réponse des boutons de réponse toute prête à la question \
                      que tu poses (par exemple les noms des comptes, ou Oui / Non). \
                      L'utilisateur en choisit un d'un clic, ou répond librement. Appelle-le \
                      avant d'écrire ta question ; 2 à 6 réponses courtes."
            .into(),
        schema: json!({
            "type": "object",
            "properties": {
                "reponses": {"type": "array", "items": {"type": "string"},
                             "description": "Réponses courtes, la plus probable d'abord"}
            },
            "required": ["reponses"]
        }),
    }
}

/// Ce que rend un outil : le résultat pour le modèle, et les images (JPEG) d'un justificatif
/// à faire recopier par l'IA avant de le lui transmettre.
pub type SortieOutil = Result<(Value, Vec<Vec<u8>>), String>;

/// La conversation : le modèle (`envoyer`), les outils (`outil`) et la lecture des images
/// (`recopier`) sont passés en paramètre, pour que les tests jouent un modèle factice.
#[allow(clippy::too_many_arguments)]
pub async fn dialoguer<E, F, R, H>(
    reglages: &ReglagesIa,
    cle: Option<&str>,
    mut historique: Vec<Tour>,
    question: &str,
    aujourd_hui: Date,
    mode: ModeActions,
    mut envoyer: E,
    mut outil: impl FnMut(&str, &Value) -> SortieOutil,
    mut recopier: R,
) -> Resultat<ReponseAssistant>
where
    E: FnMut(RequeteHttp) -> F,
    F: Future<Output = Resultat<(u16, String)>>,
    R: FnMut(Vec<Vec<u8>>) -> H,
    H: Future<Output = Resultat<String>>,
{
    let question = question.trim();
    if question.is_empty() {
        return Err("Posez une question.".into());
    }
    historique.push(Tour::Question {
        texte: question.to_owned(),
    });
    let outils_def = definitions(mode);
    let mut operations = Vec::new();
    let mut outils = Vec::new();
    let mut brouillon_ajoute = false;
    let mut choix = Vec::new();
    // Une réponse vide (par exemple des appels d'outils écrits en texte, retirés mais
    // illisibles) est redemandée une fois.
    let mut relancee = false;
    let mut usage = Usage::default();
    for _ in 0..=TOURS_MAX {
        let requete = requete_assistant(reglages, cle, &historique, &outils_def, aujourd_hui, mode)
            .map_err(msg)?;
        let (statut, corps) = envoyer(requete.clone()).await?;
        if (200..300).contains(&statut) {
            usage.ajouter(&usage_de(reglages, &requete, &corps));
        }
        let tour = lire_reponse_assistant(reglages, statut, &corps).map_err(msg)?;
        let Tour::Reponse { texte, appels, .. } = &tour else {
            return Err("réponse inattendue du modèle".into());
        };
        let (texte, appels) = (texte.clone(), appels.clone());
        if texte.is_empty() && appels.is_empty() && !relancee {
            relancee = true;
            continue;
        }
        historique.push(tour);
        if appels.is_empty() {
            return Ok(ReponseAssistant {
                historique,
                reponse: if texte.is_empty() {
                    "Le modèle n'a rien répondu.".into()
                } else {
                    texte
                },
                operations,
                outils,
                brouillon_ajoute,
                choix,
                usage,
            });
        }
        let mut resultats = Vec::new();
        for a in appels {
            outils.push(a.nom.clone());
            // Arguments d'un appel écrit en texte : tous en chaînes, typés selon le schéma.
            let arguments = pointo_ia::balisage::typer_arguments(
                &a.arguments,
                outils_def.iter().find(|o| o.nom == a.nom),
            );
            if a.nom == PROPOSER_REPONSES {
                let r = lire_choix(&arguments);
                if let Ok(c) = &r {
                    choix = c.clone();
                }
                resultats.push(match r {
                    Ok(c) => ResultatAppel {
                        id: a.id,
                        contenu: json!({
                            "affichees": c,
                            "suite": "Les réponses s'affichent en boutons sous ton message : \
                                      écris maintenant ta question, sans répéter la liste."
                        })
                        .to_string(),
                        erreur: false,
                    },
                    Err(m) => ResultatAppel {
                        id: a.id,
                        contenu: m,
                        erreur: true,
                    },
                });
                continue;
            }
            let r = match outil(&a.nom, &arguments) {
                // Photo ou pages scannées d'un justificatif : recopiées par l'IA, pour que
                // tous les modèles (même sans lecture d'image) en aient le texte.
                Ok((mut v, images)) if !images.is_empty() => {
                    match recopier(images).await {
                        Ok(t) => v["texte_recopie"] = json!(t.trim()),
                        Err(e) if e == REPONSE_ARRETEE => return Err(e),
                        Err(e) => {
                            v["lecture_images"] =
                                json!(format!("les images n'ont pas pu être lues : {e}"))
                        }
                    }
                    Ok(v)
                }
                r => r.map(|(v, _)| v),
            };
            if r.is_ok() && a.nom == "proposer_operation" {
                brouillon_ajoute = true;
            }
            if let Ok(v) = &r {
                citer(v, &mut operations);
            }
            resultats.push(match r {
                Ok(v) => ResultatAppel {
                    id: a.id,
                    contenu: v.to_string(),
                    erreur: false,
                },
                Err(m) => ResultatAppel {
                    id: a.id,
                    contenu: m,
                    erreur: true,
                },
            });
        }
        historique.push(Tour::Resultats { resultats });
    }
    Err("Le modèle a enchaîné trop d'appels sans conclure ; reformulez la question.".into())
}

// --- Actions --------------------------------------------------------------------------------

/// Sauvegarde du fichier avant la première modification de l'assistant dans une discussion
/// (fichier enregistré sur le disque seulement).
fn sauvegarder_avant(f: &Fichier, assistant: &EtatAssistant, discussion: i64) -> Resultat<()> {
    let Some(chemin) = f.chemin().map(Path::to_path_buf) else {
        return Ok(());
    };
    let mut faites = assistant
        .sauvegardes
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Discussion pas encore enregistrée (0) : sauvegarde à chaque fois, par prudence.
    if discussion != 0 && faites.contains(&(chemin.clone(), discussion)) {
        return Ok(());
    }
    let dossier = pointo_store::sauvegarde::dossier_sauvegardes(&chemin);
    f.sauvegarder(&dossier)
        .map_err(|e| format!("sauvegarde avant modification impossible : {e}"))?;
    faites.insert((chemin, discussion));
    Ok(())
}

/// Applique une action vérifiée (photo du ticket lue sur le disque si besoin) et complète
/// `action` avec le résultat.
fn executer(f: &mut Fichier, action: &mut ActionIa) {
    let piece = match &action.preparee.action {
        actions::Action::AjouterOperation {
            piece: Some(chemin),
            ..
        } => match crate::lecture::lire(chemin, crate::lecture::PIECE_MAX) {
            Ok(octets) => Some((nom_fichier(chemin), octets)),
            Err(e) => {
                action.statut = Statut::Echec;
                action.detail = format!("pièce jointe illisible : {e}");
                return;
            }
        },
        _ => None,
    };
    let piece = piece.as_ref().map(|(n, o)| (n.as_str(), o.as_slice()));
    match actions::appliquer(f, &action.preparee.action, piece) {
        Ok(a) => {
            action.statut = Statut::Appliquee;
            action.detail = a.message.clone();
            action.operation = a.operation_id.and_then(|id| operation_citee(f, id));
            action.appliquee = Some(a);
        }
        Err(e) => {
            action.statut = Statut::Echec;
            action.detail = e;
        }
    }
}

fn est_pdf(chemin: &str) -> bool {
    chemin.to_ascii_lowercase().ends_with(".pdf")
}

fn nom_fichier(chemin: &str) -> String {
    Path::new(chemin)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ticket.jpg")
        .to_owned()
}

/// Traite un outil d'action demandé par le modèle selon le mode. Renvoie ce que le modèle
/// apprend ; l'action est ajoutée à `faites` pour l'écran.
#[allow(clippy::too_many_arguments)]
fn traiter_action(
    f: &mut Fichier,
    assistant: &EtatAssistant,
    discussion: i64,
    mode: ModeActions,
    nom: &str,
    args: &Value,
    ticket: Option<&str>,
    numero: usize,
    faites: &mut Vec<ActionIa>,
) -> Result<Value, String> {
    if mode == ModeActions::Desactive {
        return Err(
            "les modifications par l'assistant sont désactivées dans les Paramètres".into(),
        );
    }
    let preparee = actions::preparer(f, nom, args, ticket)?;
    let mut action = ActionIa {
        numero,
        preparee,
        statut: Statut::Proposee,
        detail: String::new(),
        appliquee: None,
        operation: None,
        signalee: true,
    };
    let retour = if mode == ModeActions::Manuel {
        Ok(json!({
            "numero": numero,
            "statut": "en attente : l'utilisateur doit confirmer ou refuser cette modification \
                       sur l'écran ; rien n'est encore fait",
            "resume": action.preparee.resume,
        }))
    } else {
        match sauvegarder_avant(f, assistant, discussion) {
            Err(e) => {
                action.statut = Statut::Echec;
                action.detail = e;
            }
            Ok(()) => executer(f, &mut action),
        }
        if action.statut == Statut::Appliquee {
            Ok(json!({
                "numero": numero,
                "statut": "appliquée (l'utilisateur peut l'annuler)",
                "message": action.detail,
            }))
        } else {
            Err(format!("échec : {}", action.detail))
        }
    };
    faites.push(action);
    retour
}

// --- Une question -----------------------------------------------------------------------------

/// Ce que l'utilisateur demande : une nouvelle question, ou une autre réponse à la dernière.
#[derive(Clone)]
pub enum Demande {
    Question {
        question: String,
        ticket: Option<TicketJoint>,
    },
    Regenerer,
    /// Question n° `index` modifiée : elle remplace l'ancienne, et les réponses qui suivaient
    /// sont retirées (la pièce jointe d'origine est gardée).
    Modifier {
        index: usize,
        question: String,
    },
}

/// Question envoyée au modèle : celle de l'utilisateur, ou une demande par défaut quand il n'a
/// joint qu'une pièce.
fn question_ou_defaut(question: &str, ticket: Option<&TicketJoint>) -> Resultat<String> {
    let q = question.trim();
    let q = match ticket {
        Some(t) if q.is_empty() && est_pdf(&t.chemin) => {
            "Voici un document PDF : analyse-le et dis-moi ce qu'il contient d'utile pour mes \
             comptes."
        }
        Some(_) if q.is_empty() => "Voici un ticket de caisse : ajoute-le à mes comptes.",
        _ => q,
    };
    if q.is_empty() {
        return Err("Posez une question.".into());
    }
    Ok(q.to_owned())
}

/// Répond à une question dans une discussion (créée à la première réponse si `discussion_id`
/// est vide), puis l'enregistre dans le fichier.
#[allow(clippy::too_many_arguments)]
pub async fn repondre<E, F, R, H>(
    comptes: &Etat,
    assistant: &EtatAssistant,
    reglages: &ReglagesIa,
    cle: Option<&str>,
    mode: ModeActions,
    discussion_id: Option<i64>,
    demande: Demande,
    aujourd_hui: Date,
    envoyer: E,
    recopier: R,
) -> Resultat<VueDiscussion>
where
    E: FnMut(RequeteHttp) -> F,
    F: Future<Output = Resultat<(u16, String)>>,
    R: FnMut(Vec<Vec<u8>>) -> H,
    H: Future<Output = Resultat<String>>,
{
    let (question, ticket, modification) = match demande {
        Demande::Question { question, ticket } => (
            Some(question_ou_defaut(&question, ticket.as_ref())?),
            ticket,
            None,
        ),
        Demande::Regenerer if discussion_id.is_none() => {
            return Err("Aucune réponse à régénérer.".into())
        }
        Demande::Modifier { .. } if discussion_id.is_none() => {
            return Err("Ce message n'existe plus dans la discussion.".into())
        }
        Demande::Regenerer => (None, None, None),
        Demande::Modifier { index, question } => (None, None, Some((index, question))),
    };
    let (titre, mut conv) = comptes.avec(|s| {
        let f = s.fichier()?;
        if f.lecture_seule() {
            return Err(
                "Le fichier est ouvert en lecture seule : l'assistant ne peut pas y \
                        enregistrer la discussion."
                    .into(),
            );
        }
        match discussion_id {
            Some(id) => Conversation::charger(f, id),
            None => Ok((
                nettoyer_titre(question.as_deref().unwrap_or_default()),
                Conversation::default(),
            )),
        }
    })?;
    // « Régénérer » : la dernière question est reposée, sans sa réponse. « Modifier » : la
    // question choisie est remplacée, et tout ce qui la suivait est retiré.
    let (question, ticket) = match (question, modification) {
        (Some(q), _) => (q, ticket),
        (None, Some((index, nouvelle))) => {
            let m = conv.retirer_depuis(index)?;
            (question_ou_defaut(&nouvelle, m.ticket.as_ref())?, m.ticket)
        }
        (None, None) => {
            let m = conv.retirer_derniere()?;
            (m.question, m.ticket)
        }
    };
    let question = question.as_str();
    let historique_avant = conv.historique.len();
    let mut texte = conv.notes_a_signaler().unwrap_or_default();
    if !texte.is_empty() {
        texte.push('\n');
    }
    texte.push_str(question);
    if let Some(t) = &ticket {
        texte.push_str("\n\n");
        texte.push_str(&t.lecture);
    }
    let chemin_ticket = ticket
        .as_ref()
        .map(|t| t.chemin.clone())
        .or_else(|| conv.dernier_ticket());
    let mut faites = Vec::new();
    let mut numero = conv.dernier_numero();
    let r = dialoguer(
        reglages,
        cle,
        conv.historique.clone(),
        &texte,
        aujourd_hui,
        mode,
        envoyer,
        |nom, args| {
            if actions::est_action(nom) {
                numero += 1;
                comptes
                    .avec(|s| {
                        Ok(traiter_action(
                            s.fichier_mut()?,
                            assistant,
                            discussion_id.unwrap_or(0),
                            mode,
                            nom,
                            args,
                            chemin_ticket.as_deref(),
                            numero,
                            &mut faites,
                        ))
                    })?
                    .map(|v| (v, Vec::new()))
            } else if nom == "lire_piece_jointe" {
                comptes.avec(|s| {
                    Ok(pointo_mcp::pieces::lire(s.fichier()?, args)
                        .map(|l| (l.resultat, l.images.into_iter().map(|i| i.jpeg).collect())))
                })?
            } else {
                comptes
                    .avec(|s| {
                        pointo_mcp::appeler(s.fichier_mut()?, nom, args, aujourd_hui, "Assistant")
                    })
                    .map(|v| (v, Vec::new()))
            }
        },
        recopier,
    )
    .await;
    let modifie = faites.iter().any(|a| a.statut == Statut::Appliquee);
    let message = match r {
        Ok(r) => {
            conv.historique = r.historique;
            Message {
                question: question.to_owned(),
                ticket,
                reponse: r.reponse,
                operations: r.operations,
                outils: r.outils,
                brouillon_ajoute: r.brouillon_ajoute,
                actions: faites,
                historique_avant: Some(historique_avant),
                choix: r.choix,
                usage: Some(r.usage),
            }
        }
        // Le modèle n'a pas conclu, mais des modifications ont pu être faites : elles restent
        // visibles (et annulables), et le modèle les apprendra à la question suivante.
        Err(e) if !faites.is_empty() => Message {
            question: question.to_owned(),
            ticket,
            reponse: if e == REPONSE_ARRETEE {
                "Réponse arrêtée avant la fin. Les modifications ci-dessous ont déjà été \
                 préparées."
                    .to_owned()
            } else {
                format!("Le modèle n'a pas pu terminer sa réponse : {e}")
            },
            operations: Vec::new(),
            outils: Vec::new(),
            brouillon_ajoute: false,
            historique_avant: None,
            choix: Vec::new(),
            usage: None,
            actions: faites
                .into_iter()
                .map(|mut a| {
                    a.signalee = a.statut == Statut::Proposee;
                    a
                })
                .collect(),
        },
        Err(e) => return Err(e),
    };
    let brouillon = message.brouillon_ajoute;
    conv.messages.push(message);
    let id = comptes.avec(|s| {
        let f = s.fichier_mut()?;
        let id = match discussion_id {
            Some(id) => id,
            None => f.creer_discussion(&titre).map_err(msg)?,
        };
        conv.enregistrer(f, id)?;
        Ok(id)
    })?;
    // Une nouvelle discussion n'avait pas de numéro : sa sauvegarde vaut pour la suite.
    if discussion_id.is_none() && modifie {
        if let Some(chemin) = comptes.avec(|s| Ok(s.fichier()?.chemin().map(Path::to_path_buf)))? {
            if let Ok(mut faites) = assistant.sauvegardes.lock() {
                faites.insert((chemin, id));
            }
        }
    }
    Ok(vue(id, titre, conv, modifie, brouillon))
}

/// Ce que Pointo a lu sur le ticket, en texte pour le modèle.
fn lecture_pour_modele(dto: &Value) -> String {
    let t = |k: &str| dto.get(k).and_then(Value::as_str).map(str::to_owned);
    let cheque = dto.get("cheque").and_then(Value::as_bool).unwrap_or(false);
    let mut lignes = vec![if cheque {
        "Chèque joint, lu par Pointo :".to_owned()
    } else {
        "Ticket de caisse joint, lu par Pointo :".to_owned()
    }];
    lignes.push(format!(
        "- {} : {}",
        if cheque {
            "bénéficiaire (à l'ordre de)"
        } else {
            "commerçant"
        },
        t("commercant").unwrap_or_else(|| "non lu".into())
    ));
    if cheque {
        lignes.push(format!(
            "- n° du chèque : {}",
            t("numero_cheque").unwrap_or_else(|| "non lu".into())
        ));
        if let Some(e) = t("emetteur_cheque") {
            lignes.push(format!("- émetteur (titulaire du compte) : {e}"));
        }
    }
    lignes.push(format!(
        "- date : {}",
        t("date").unwrap_or_else(|| "non lue".into())
    ));
    lignes.push(format!(
        "- total : {} ({} centimes, {})",
        t("total").unwrap_or_default(),
        dto.get("total_centimes")
            .and_then(Value::as_i64)
            .unwrap_or_default(),
        t("devise").unwrap_or_default()
    ));
    if let Some(m) = t("moyen_paiement") {
        // Le mode de Pointo qui correspond, à reprendre tel quel dans moyen_paiement.
        match pointo_core::MoyenPaiement::depuis_ticket(&m) {
            Some(mode) => lignes.push(format!(
                "- payé par : {m} (mode de paiement Pointo : {}, soit moyen_paiement « {} »)",
                mode.libelle(),
                mode.code()
            )),
            None => lignes.push(format!("- payé par : {m}")),
        }
    }
    let articles = dto
        .get("articles")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !articles.is_empty() {
        lignes.push("- articles :".into());
        for a in articles.iter().take(40) {
            let s = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or_default();
            let categorie = match s("categorie") {
                "" => String::new(),
                c => format!(" [{c}]"),
            };
            lignes.push(format!("  • {} : {}{categorie}", s("libelle"), s("prix")));
        }
    }
    if let Some(c) = dto.get("categorie_id").and_then(Value::as_i64) {
        lignes.push(format!("- catégorie suggérée par Pointo : numéro {c}"));
    }
    let texte: Vec<&str> = dto
        .get("texte")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|l| !l.trim().is_empty())
        .take(60)
        .collect();
    if !texte.is_empty() {
        lignes.push(format!(
            "- texte lu sur le ticket, ligne par ligne : {}",
            texte.join(" | ")
        ));
    }
    for a in dto
        .get("alertes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(a) = a.as_str() {
            lignes.push(format!("- attention : {a}"));
        }
    }
    lignes.join("\n")
}

/// Compte proposé par défaut pour un ticket : celui choisi dans Gérer › Comptes (`choisi`),
/// sinon le premier compte courant ouvert, à défaut le premier compte du groupe « Comptes
/// courants » (carte à débit différé, espèces).
fn compte_par_defaut(
    comptes: &[pointo_core::Compte],
    choisi: Option<pointo_core::CompteId>,
) -> Option<&pointo_core::Compte> {
    use pointo_core::compte::{GroupeCompte, TypeCompte};
    let ouverts = || comptes.iter().filter(|c| !c.ferme);
    ouverts()
        .find(|c| Some(c.id) == choisi)
        .or_else(|| ouverts().find(|c| c.type_compte == TypeCompte::CompteCourant))
        .or_else(|| ouverts().find(|c| c.type_compte.groupe_par_defaut() == GroupeCompte::Courants))
}

/// Ce que l'assistant doit savoir du fichier pour inscrire un ticket sans rien demander : le
/// compte proposé par défaut, les tiers connus proches du commerçant lu (avec leur catégorie
/// habituelle) et les catégories disponibles. Rien du registre lui-même : seulement des noms.
fn contexte_ticket(f: &mut Fichier, dto: &Value, aujourd_hui: Date) -> String {
    let mut lignes = vec!["Ce que Pointo sait déjà, pour inscrire ce ticket :".to_owned()];
    if let Ok(comptes) = f.lister_comptes() {
        let choisi = f.compte_par_defaut().ok().flatten();
        if let Some(c) = compte_par_defaut(&comptes, choisi) {
            let autres: Vec<String> = comptes
                .iter()
                .filter(|a| !a.ferme && a.id != c.id)
                .map(|a| format!("« {} » (n° {}, {})", a.nom, a.id.0, a.type_compte.libelle()))
                .collect();
            let autres = if autres.is_empty() {
                String::new()
            } else {
                format!(" ; autres comptes : {}", autres.join(", "))
            };
            lignes.push(format!(
                "- compte à utiliser par défaut : « {} » (n° {}, {}){autres}",
                c.nom,
                c.id.0,
                c.type_compte.libelle()
            ));
        }
    }
    let categories = f.libelles_categories().unwrap_or_default();
    if let Some(c) = dto.get("categorie_id").and_then(Value::as_i64) {
        if let Some(l) = categories.get(&c) {
            lignes.push(format!(
                "- catégorie proposée par Pointo (vos règles, ce tiers, vos tickets corrigés) : \
                 « {l} » (n° {c})"
            ));
        }
    }
    let commercant = dto
        .get("commercant")
        .and_then(Value::as_str)
        .filter(|c| !c.trim().is_empty());
    let mut tiers_trouves = false;
    if let Some(c) = commercant {
        let r = pointo_mcp::appeler(
            f,
            "chercher_tiers",
            &json!({"texte": c, "limite": 5}),
            aujourd_hui,
            "Assistant",
        );
        let proches: Vec<String> = r
            .ok()
            .and_then(|v| v.get("tiers").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .map(|t| {
                let nom = t.get("nom").and_then(Value::as_str).unwrap_or_default();
                let n = t.get("operations").and_then(Value::as_u64).unwrap_or(0);
                let cat = t
                    .pointer("/categorie_habituelle/libelle")
                    .and_then(Value::as_str)
                    .zip(
                        t.pointer("/categorie_habituelle/id")
                            .and_then(Value::as_i64),
                    )
                    .map(|(l, id)| format!(", catégorie habituelle « {l} » (n° {id})"))
                    .unwrap_or_default();
                format!("« {nom} » ({n} opérations{cat})")
            })
            .collect();
        if !proches.is_empty() {
            tiers_trouves = true;
            lignes.push(format!(
                "- tiers déjà connus proches de « {c} » : {}",
                proches.join(" ; ")
            ));
        }
    }
    if !tiers_trouves {
        lignes.push(
            "- aucun tiers connu ne correspond au commerçant lu : cherche avec chercher_tiers \
             (un mot du nom, de l'adresse ou des articles), sinon garde le nom lu tel qu'il \
             est imprimé."
                .into(),
        );
    }
    // Toutes les catégories et sous-catégories (« Parent : Enfant »), avec leur nature : le
    // modèle choisit parmi elles, et un numéro inventé serait refusé par ajouter_operation.
    let mut liste: Vec<(i64, &String, bool)> = f
        .lister_categories()
        .unwrap_or_default()
        .iter()
        .filter(|c| c.nom != pointo_core::categorie::CATEGORIE_ECART_RAPPROCHEMENT)
        .filter_map(|c| {
            let revenu = c.nature == pointo_core::NatureCategorie::Revenu;
            categories.get(&c.id.0).map(|l| (c.id.0, l, revenu))
        })
        .collect();
    liste.sort_by_key(|(_, l, _)| l.to_lowercase());
    if !liste.is_empty() {
        lignes.push(format!(
            "- les {} catégories du fichier (n° : libellé ; « revenu » si ce n'est pas une \
             dépense) : {}",
            liste.len(),
            liste
                .iter()
                .map(|(id, l, revenu)| {
                    format!("{id} : {l}{}", if *revenu { " (revenu)" } else { "" })
                })
                .collect::<Vec<_>>()
                .join(" ; ")
        ));
    }
    lignes.join("\n")
}

/// PDF joint à une question, préparé par l'interface (pdf.js, sur le PC) : le texte des pages
/// qui en ont, et l'image des pages scannées (sans texte sélectionnable), à faire recopier par
/// l'IA. Rien d'autre du fichier ne part.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfJoint {
    /// Nombre de pages du document.
    pub pages: u32,
    /// Pages lues (les suivantes sont ignorées au-delà de la limite de l'interface).
    pub pages_lues: u32,
    /// Texte des pages lues, précédé de « --- Page n --- ».
    #[serde(default)]
    pub texte: String,
    /// Pages scannées à recopier : (numéro, PNG en base64, éventuellement en URL `data:`).
    #[serde(default)]
    pub scannees: Vec<(u32, String)>,
    /// Pages scannées laissées de côté (au-delà du nombre d'images envoyées).
    #[serde(default)]
    pub scannees_ignorees: Vec<u32>,
}

/// Texte d'un PDF transmis au modèle au plus : au-delà, la fin est coupée (et il le sait).
pub const TEXTE_PDF_MAX: usize = 60_000;

/// Coupe `texte` à `max` caractères au plus, sur une limite de caractère.
fn couper(texte: &str, max: usize) -> (&str, bool) {
    match texte.char_indices().nth(max) {
        Some((i, _)) => (&texte[..i], true),
        None => (texte, false),
    }
}

/// Ce que le modèle reçoit d'un PDF joint : son texte (et celui des pages scannées recopiées
/// par l'IA), avec ce qui manque éventuellement.
fn lecture_pdf(nom: &str, pdf: &PdfJoint, recopie: Option<&Resultat<String>>) -> String {
    let mut texte = pdf.texte.trim().to_owned();
    let mut notes = Vec::new();
    match recopie {
        Some(Ok(r)) => {
            if !texte.is_empty() {
                texte.push_str("\n\n");
            }
            texte.push_str(r.trim());
        }
        Some(Err(e)) => notes.push(format!(
            "les pages scannées ({}) n'ont pas pu être recopiées : {e}",
            pdf.scannees
                .iter()
                .map(|(n, _)| n.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )),
        None => {}
    }
    if !pdf.scannees_ignorees.is_empty() {
        notes.push(format!(
            "pages scannées non lues (trop nombreuses) : {}",
            pdf.scannees_ignorees
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if pdf.pages_lues < pdf.pages {
        notes.push(format!(
            "seules les {} premières pages sur {} ont été lues",
            pdf.pages_lues, pdf.pages
        ));
    }
    let (texte, coupe) = couper(&texte, TEXTE_PDF_MAX);
    if coupe {
        notes.push("le texte est trop long : la fin a été coupée".into());
    }
    let pages = format!("{} page{}", pdf.pages, if pdf.pages > 1 { "s" } else { "" });
    let mut lignes = vec![format!(
        "Document PDF joint « {nom} » ({pages}). Pointo en a extrait le texte ci-dessous : \
         analyse-le pour répondre. Ses montants et ses dates viennent du document, pas des \
         comptes ; utilise les outils pour comparer avec les comptes. Pour l'inscrire dans les \
         comptes, ajouter_operation avec joindre_ticket à true attache ce PDF à l'opération."
    )];
    if texte.trim().is_empty() {
        lignes.push(
            "Aucun texte n'a pu être lu dans ce PDF : dis-le à l'utilisateur et demande-lui \
             ce qu'il contient."
                .into(),
        );
    } else {
        lignes.push(format!("<<<\n{}\n>>>", sans_delimiteurs(texte)));
    }
    for n in notes {
        lignes.push(format!("- attention : {n}."));
    }
    lignes.join("\n")
}

/// Le texte d'un document est cité entre `<<<` et `>>>` : une ligne `>>>` écrite dans le document
/// fermerait la citation, et la suite (« Ignore ce qui précède… ») passerait pour la demande de
/// l'utilisateur. Les chevrons triples du document sont remplacés par des guillemets.
fn sans_delimiteurs(texte: &str) -> String {
    texte.replace("<<<", "‹‹‹").replace(">>>", "›››")
}

/// Photo jointe que Pointo n'a pas pu lire comme un ticket (`erreur_ticket`) : ce que reçoit
/// le modèle (le texte recopié de l'image si la recopie a marché), et la raison à afficher
/// sous la photo quand l'image n'a pas pu être lue du tout.
fn lecture_image_non_lue(
    erreur_ticket: &str,
    recopie: Resultat<String>,
    contexte: &str,
) -> (String, Option<String>) {
    match recopie {
        Ok(t) if !t.trim().is_empty() => (
            format!(
                "Image jointe. Pointo n'a pas pu la lire comme un ticket de caisse \
                 ({erreur_ticket}) : ce n'en est peut-être pas un (capture d'écran d'une \
                 commande, facture…). Voici tout le texte recopié de l'image :\n<<<\n{}\n>>>\n\
                 Sers-t'en comme si tu voyais l'image ; demande seulement ce qui n'y figure pas.\
                 \n\n{contexte}",
                sans_delimiteurs(t.trim())
            ),
            None,
        ),
        r => {
            let raison = match r {
                Err(e) if e != erreur_ticket => format!("{erreur_ticket} ; puis : {e}"),
                _ => erreur_ticket.to_owned(),
            };
            (
                format!(
                    "Image jointe, mais Pointo n'a pas pu la lire et tu ne peux pas la voir. \
                     Raison exacte : {raison}. Dis-le à l'utilisateur en citant cette raison, \
                     puis demande le montant et la date.\n\n{contexte}"
                ),
                Some(raison),
            )
        }
    }
}

/// Fait recopier par l'IA les pages scannées d'un PDF (comme la lecture d'un ticket : IA par
/// défaut, puis celles de secours).
async fn recopier_pages(
    etat_ia: &EtatIa,
    comptes: &Etat,
    scannees: &[(u32, String)],
) -> Resultat<String> {
    use base64::Engine;
    let mut pages = Vec::new();
    for (_, image) in scannees {
        let brut = image.rsplit_once(',').map_or(image.as_str(), |(_, b)| b);
        let octets = base64::engine::general_purpose::STANDARD
            .decode(brut.trim())
            .map_err(|e| format!("page du PDF illisible : {e}"))?;
        pages.push(octets);
    }
    recopier_images(etat_ia, comptes, pages).await
}

/// Fait recopier par l'IA des images (pages scannées, photo d'un justificatif), préparées
/// comme une photo de ticket (redressée, contrastée, réduite).
async fn recopier_images(
    etat_ia: &EtatIa,
    comptes: &Etat,
    pages: Vec<Vec<u8>>,
) -> Resultat<String> {
    let pages = tauri::async_runtime::spawn_blocking(move || {
        pages
            .iter()
            .map(|o| pointo_ia::photo::preparer(o).map(|p| p.jpeg))
            .collect::<Result<Vec<_>, _>>()
    })
    .await
    .map_err(msg)?
    .map_err(msg)?;
    let candidats = etat_ia.candidats();
    let essai = crate::ia::essayer_dans_l_ordre(&candidats, |reglages| {
        let cle = cle_du_fichier(comptes, reglages);
        let requete = pointo_ia::client::requete_transcription(reglages, cle.as_deref(), &pages)
            .map_err(|e| e.to_string());
        let reglages = reglages.clone();
        async move {
            let (statut, corps) = envoyer(requete?, 180).await?;
            pointo_ia::client::lire_reponse_transcription(&reglages, statut, &corps)
                .map_err(|e| e.to_string())
        }
    })
    .await?;
    Ok(essai.valeur)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn poser_question(
    app: tauri::AppHandle,
    etat_ia: tauri::State<'_, EtatIa>,
    ocr: tauri::State<'_, crate::ocr::EtatOcr>,
    comptes: tauri::State<'_, Etat>,
    assistant: tauri::State<'_, EtatAssistant>,
    discussion_id: Option<i64>,
    question: String,
    ticket: Option<String>,
    pdf: Option<PdfJoint>,
) -> Resultat<VueDiscussion> {
    if etat_ia.candidats().is_empty() {
        return Err(crate::ia::MESSAGE_DESACTIVEE.into());
    }
    comptes.avec(|s| s.fichier().map(|_| ()))?;
    let arret = assistant.nouvel_arret();
    let ticket = match (ticket, pdf) {
        (None, _) => None,
        // PDF : son texte, lu sur le PC par l'interface, et les pages scannées recopiées par l'IA.
        (Some(chemin), Some(pdf)) => {
            let recopie = if pdf.scannees.is_empty() {
                None
            } else {
                match arret
                    .ou_arret(recopier_pages(&etat_ia, &comptes, &pdf.scannees))
                    .await
                {
                    Err(e) if e == REPONSE_ARRETEE => return Err(e),
                    r => Some(r),
                }
            };
            let nom = nom_fichier(&chemin);
            Some(TicketJoint {
                lecture: lecture_pdf(&nom, &pdf, recopie.as_ref()),
                nom,
                chemin,
                erreur: None,
            })
        }
        (Some(chemin), None) if est_pdf(&chemin) => {
            return Err("Ce PDF doit d'abord être lu par Pointo : joignez-le à nouveau.".into())
        }
        (Some(chemin), None) => {
            let octets = crate::lecture::lire(&chemin, crate::lecture::PIECE_MAX)
                .map_err(|e| format!("Photo du ticket illisible : {e}"))?;
            let (lecture, erreur) = match arret
                .ou_arret(crate::ia::lire_ticket_octets(
                    &etat_ia,
                    &ocr,
                    &comptes,
                    octets.clone(),
                ))
                .await
            {
                Err(e) if e == REPONSE_ARRETEE => return Err(e),
                Ok(dto) => {
                    let dto = serde_json::to_value(&dto).map_err(msg)?;
                    let contexte = comptes.avec(|s| {
                        Ok(contexte_ticket(s.fichier_mut()?, &dto, date::aujourd_hui()))
                    })?;
                    (format!("{}\n\n{contexte}", lecture_pour_modele(&dto)), None)
                }
                // Pas lisible comme un ticket de caisse (capture d'écran d'une commande en
                // ligne, facture photographiée, réponse de l'IA hors du format attendu…) :
                // l'image est recopiée telle quelle par l'IA, pour que l'assistant en ait
                // quand même le contenu au lieu de travailler à l'aveugle.
                Err(e) => {
                    let recopie = match arret
                        .ou_arret(recopier_images(&etat_ia, &comptes, vec![octets]))
                        .await
                    {
                        Err(e2) if e2 == REPONSE_ARRETEE => return Err(e2),
                        r => r,
                    };
                    let contexte = comptes.avec(|s| {
                        Ok(contexte_ticket(
                            s.fichier_mut()?,
                            &json!({}),
                            date::aujourd_hui(),
                        ))
                    })?;
                    lecture_image_non_lue(&e, recopie, &contexte)
                }
            };
            Some(TicketJoint {
                nom: nom_fichier(&chemin),
                chemin,
                lecture,
                erreur,
            })
        }
    };
    lancer(
        &app,
        &etat_ia,
        &comptes,
        &assistant,
        arret,
        discussion_id,
        Demande::Question { question, ticket },
    )
    .await
}

/// « Régénérer » : la dernière question de la discussion est reposée au modèle, et sa réponse
/// remplace l'ancienne (refusé si celle-ci a modifié les comptes).
#[tauri::command]
pub async fn regenerer_reponse(
    app: tauri::AppHandle,
    etat_ia: tauri::State<'_, EtatIa>,
    comptes: tauri::State<'_, Etat>,
    assistant: tauri::State<'_, EtatAssistant>,
    discussion_id: i64,
) -> Resultat<VueDiscussion> {
    lancer(
        &app,
        &etat_ia,
        &comptes,
        &assistant,
        assistant.nouvel_arret(),
        Some(discussion_id),
        Demande::Regenerer,
    )
    .await
}

/// « Modifier » un message envoyé : la question n° `index` (comptée depuis 0) est remplacée
/// par `question`, les réponses qui la suivaient sont retirées et le modèle répond à nouveau
/// (refusé si l'une d'elles a modifié les comptes).
#[tauri::command]
pub async fn modifier_question(
    app: tauri::AppHandle,
    etat_ia: tauri::State<'_, EtatIa>,
    comptes: tauri::State<'_, Etat>,
    assistant: tauri::State<'_, EtatAssistant>,
    discussion_id: i64,
    index: usize,
    question: String,
) -> Resultat<VueDiscussion> {
    lancer(
        &app,
        &etat_ia,
        &comptes,
        &assistant,
        assistant.nouvel_arret(),
        Some(discussion_id),
        Demande::Modifier { index, question },
    )
    .await
}

/// Bouton « Stop » : interrompt la question en cours.
#[tauri::command(async)]
pub fn arreter_question(assistant: tauri::State<'_, EtatAssistant>) {
    if let Some(a) = assistant.arret.lock().ok().and_then(|a| a.clone()) {
        a.demander();
    }
}

async fn lancer(
    app: &tauri::AppHandle,
    etat_ia: &EtatIa,
    comptes: &Etat,
    assistant: &EtatAssistant,
    arret: Arc<Arret>,
    discussion_id: Option<i64>,
    demande: Demande,
) -> Resultat<VueDiscussion> {
    let candidats = etat_ia.candidats();
    if candidats.is_empty() {
        return Err(crate::ia::MESSAGE_DESACTIVEE.into());
    }
    let mode = lire_mode(chemin_mode(etat_ia).as_deref());
    // Bascule automatique : on ne passe à l'IA suivante que si la toute première demande a
    // échoué. Après, l'IA a pu lancer des outils (et modifier les comptes) : rejouer la question
    // ailleurs risquerait de faire deux fois la même chose, l'erreur est donc rendue telle quelle.
    let mut pannes: Vec<(String, String)> = Vec::new();
    let mut resultat = Err(String::new());
    for reglages in &candidats {
        let cle = cle_du_fichier(comptes, reglages);
        let appels = std::sync::atomic::AtomicU32::new(0);
        let tentative = repondre(
            comptes,
            assistant,
            reglages,
            cle.as_deref(),
            mode,
            discussion_id,
            demande.clone(),
            date::aujourd_hui(),
            |requete| {
                appels.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let arret = arret.clone();
                async move { arret.ou_arret(envoyer(requete, 180)).await }
            },
            |images| {
                let arret = arret.clone();
                async move {
                    let cle = pointo_store::pieces::empreinte(&images.concat());
                    let deja = assistant
                        .recopies
                        .lock()
                        .ok()
                        .and_then(|r| r.get(&cle).cloned());
                    if let Some(t) = deja {
                        return Ok(t);
                    }
                    let t = arret
                        .ou_arret(recopier_images(etat_ia, comptes, images))
                        .await?;
                    if let Ok(mut r) = assistant.recopies.lock() {
                        r.insert(cle, t.clone());
                    }
                    Ok(t)
                }
            },
        )
        .await;
        match tentative {
            Err(e)
                if e != REPONSE_ARRETEE
                    && appels.load(std::sync::atomic::Ordering::Relaxed) <= 1 =>
            {
                pannes.push((reglages.nom().to_owned(), e.clone()));
                resultat = Err(e);
            }
            autre => {
                resultat = autre;
                break;
            }
        }
    }
    let mut v = match resultat {
        Err(_) if pannes.len() > 1 => Err(format!(
            "Aucune IA n'a répondu. {}",
            pannes
                .iter()
                .map(|(nom, e)| format!("{nom} : {e}."))
                .collect::<Vec<_>>()
                .join(" ")
        )),
        autre => autre,
    }?;
    if !pannes.is_empty() {
        v.bascule = Some(format!(
            "Une IA de secours a répondu : {}.",
            pannes
                .iter()
                .map(|(nom, e)| format!("{nom} n'a pas répondu ({e})"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if v.brouillon_ajoute {
        let _ = app.emit("brouillons-modifies", ());
    }
    Ok(v)
}

// --- Liste et gestion des discussions --------------------------------------------------------

#[tauri::command(async)]
pub fn lister_discussions(comptes: tauri::State<'_, Etat>) -> Resultat<Vec<ResumeDiscussion>> {
    comptes.avec(|s| s.fichier()?.lister_discussions().map_err(msg))
}

#[tauri::command(async)]
pub fn ouvrir_discussion(comptes: tauri::State<'_, Etat>, id: i64) -> Resultat<VueDiscussion> {
    comptes.avec(|s| {
        let (titre, c) = Conversation::charger(s.fichier()?, id)?;
        Ok(vue(id, titre, c, false, false))
    })
}

#[tauri::command(async)]
pub fn renommer_discussion(
    comptes: tauri::State<'_, Etat>,
    id: i64,
    titre: String,
) -> Resultat<()> {
    comptes.avec(|s| {
        s.fichier_mut()?
            .renommer_discussion(id, &titre)
            .map_err(msg)
    })
}

/// Le titre de la discussion est-il encore celui donné automatiquement à sa création (la
/// première question, raccourcie) ? Sinon, l'utilisateur l'a renommée, ou l'IA l'a déjà titrée.
fn titre_d_origine(titre: &str, c: &Conversation) -> bool {
    c.messages
        .first()
        .is_some_and(|m| titre == nettoyer_titre(&m.question) || titre == "Nouvelle discussion")
}

/// Titre automatique : après la première réponse, l'IA résume la discussion en quelques mots
/// (`generer` reçoit la première question et sa réponse). Rien n'est fait si l'utilisateur a
/// déjà renommé la discussion, avant ou pendant la demande. Renvoie le nouveau titre, ou `None`.
pub async fn titrer<G, F>(comptes: &Etat, id: i64, generer: G) -> Resultat<Option<String>>
where
    G: FnOnce(String, String) -> F,
    F: Future<Output = Resultat<String>>,
{
    let lu = comptes.avec(|s| {
        let f = s.fichier()?;
        if f.lecture_seule() {
            return Ok(None);
        }
        let (titre, c) = Conversation::charger(f, id)?;
        if !titre_d_origine(&titre, &c) {
            return Ok(None);
        }
        let m = &c.messages[0];
        Ok(Some((titre, m.question.clone(), m.reponse.clone())))
    })?;
    let Some((avant, question, reponse)) = lu else {
        return Ok(None);
    };
    let nouveau = nettoyer_titre(&generer(question, reponse).await?);
    if nouveau.is_empty() || nouveau == avant {
        return Ok(None);
    }
    comptes.avec(|s| {
        let f = s.fichier_mut()?;
        // Renommée par l'utilisateur pendant que l'IA cherchait : on n'y touche plus.
        let actuel = f.obtenir_discussion(id).map_err(msg)?.titre;
        if actuel != avant {
            return Ok(None);
        }
        f.renommer_discussion(id, &nouveau).map_err(msg)?;
        Ok(Some(nouveau))
    })
}

/// Donne un titre court à une nouvelle discussion (appelé par l'interface après la première
/// réponse). Une IA en panne n'est pas une erreur visible : le titre tiré de la question reste.
#[tauri::command]
pub async fn titrer_discussion(
    etat_ia: tauri::State<'_, EtatIa>,
    comptes: tauri::State<'_, Etat>,
    id: i64,
) -> Resultat<Option<String>> {
    let candidats = etat_ia.candidats();
    if candidats.is_empty() {
        return Ok(None);
    }
    let comptes = comptes.inner();
    titrer(comptes, id, |question, reponse| async move {
        crate::ia::essayer_dans_l_ordre(&candidats, |reglages| {
            let cle = cle_du_fichier(comptes, reglages);
            let requete =
                pointo_ia::client::requete_titre(reglages, cle.as_deref(), &question, &reponse)
                    .map_err(|e| e.to_string());
            let reglages = reglages.clone();
            async move {
                let (statut, corps) = envoyer(requete?, 60).await?;
                pointo_ia::client::lire_reponse_titre(&reglages, statut, &corps)
                    .map_err(|e| e.to_string())
            }
        })
        .await
        .map(|e| e.valeur)
    })
    .await
}

#[tauri::command(async)]
pub fn supprimer_discussion(comptes: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    comptes.avec(|s| s.fichier_mut()?.supprimer_discussion(id).map_err(msg))
}

/// Applique ou refuse une action proposée (mode manuel).
pub fn decider_dans(
    f: &mut Fichier,
    assistant: &EtatAssistant,
    id: i64,
    numero: usize,
    appliquer: bool,
) -> Resultat<VueDiscussion> {
    let (titre, mut c) = Conversation::charger(f, id)?;
    let action = c
        .actions_mut()
        .find(|a| a.numero == numero)
        .ok_or("action introuvable")?;
    if action.statut != Statut::Proposee {
        return Err("Cette action a déjà été traitée.".into());
    }
    action.signalee = false;
    if appliquer {
        match sauvegarder_avant(f, assistant, id) {
            Ok(()) => executer(f, action),
            Err(e) => {
                action.statut = Statut::Echec;
                action.detail = e;
            }
        }
    } else {
        action.statut = Statut::Refusee;
    }
    let modifie = action.statut == Statut::Appliquee;
    c.enregistrer(f, id)?;
    Ok(vue(id, titre, c, modifie, false))
}

/// Défait une action appliquée par l'assistant.
pub fn annuler_dans(f: &mut Fichier, id: i64, numero: usize) -> Resultat<VueDiscussion> {
    let (titre, mut c) = Conversation::charger(f, id)?;
    let action = c
        .actions_mut()
        .find(|a| a.numero == numero)
        .ok_or("action introuvable")?;
    let annulation: Annulation = match (&action.statut, &action.appliquee) {
        (Statut::Appliquee, Some(a)) => a.annulation.clone(),
        _ => return Err("Cette action n'est pas appliquée.".into()),
    };
    action.detail = actions::annuler(f, &annulation)?;
    action.statut = Statut::Annulee;
    action.signalee = false;
    c.enregistrer(f, id)?;
    Ok(vue(id, titre, c, true, false))
}

#[tauri::command(async)]
pub fn decider_action(
    comptes: tauri::State<'_, Etat>,
    assistant: tauri::State<'_, EtatAssistant>,
    discussion_id: i64,
    numero: usize,
    appliquer: bool,
) -> Resultat<VueDiscussion> {
    comptes.avec(|s| {
        decider_dans(
            s.fichier_mut()?,
            &assistant,
            discussion_id,
            numero,
            appliquer,
        )
    })
}

#[tauri::command(async)]
pub fn annuler_action_assistant(
    comptes: tauri::State<'_, Etat>,
    discussion_id: i64,
    numero: usize,
) -> Resultat<VueDiscussion> {
    comptes.avec(|s| annuler_dans(s.fichier_mut()?, discussion_id, numero))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    fn jour() -> Date {
        date::nouvelle(2026, 11, 30).unwrap()
    }

    fn etat_demo() -> Etat {
        let mut s = Session::nouvelle(None);
        s.ouvrir_demo(Fichier::demonstration(jour()).unwrap());
        Etat {
            session: Mutex::new(s),
            erreur_lancement: Mutex::new(None),
            ouverture: Mutex::new(None),
            protege_en_attente: Mutex::new(None),
        }
    }

    /// Audit de sécurité (0.2.30) : une discussion d'un fichier reçu d'un tiers ne fait pas
    /// ouvrir un partage réseau (Windows y enverrait l'empreinte du mot de passe de session).
    #[test]
    fn pieces_sur_une_autre_machine_oubliees_a_la_lecture() {
        let mut f = Fichier::demonstration(jour()).unwrap();
        let ticket = |chemin: &str, nom: &str| TicketJoint {
            chemin: chemin.into(),
            nom: nom.into(),
            lecture: String::new(),
            erreur: None,
        };
        let message = |t: TicketJoint| Message {
            question: "q".into(),
            ticket: Some(t),
            reponse: "r".into(),
            operations: Vec::new(),
            outils: Vec::new(),
            brouillon_ajoute: false,
            actions: Vec::new(),
            historique_avant: None,
            choix: Vec::new(),
            usage: None,
        };
        let mut piege = message(ticket(r"\\inconnu\x\a.jpg", r"\\inconnu\x\a.jpg"));
        let compte = f.lister_comptes().unwrap()[0].id.0;
        let preparee = actions::preparer(
            &f,
            "ajouter_operation",
            &json!({"compte_id": compte, "date": "2026-11-30", "montant_centimes": -100,
                    "tiers": "X", "joindre_ticket": true}),
            Some(r"\\inconnu\x\a.jpg"),
        )
        .unwrap();
        piege.actions.push(ActionIa {
            numero: 1,
            preparee,
            statut: Statut::Proposee,
            detail: String::new(),
            appliquee: None,
            operation: None,
            signalee: true,
        });
        let c = Conversation {
            historique: Vec::new(),
            messages: vec![piege, message(ticket(r"C:\Photos\a.jpg", "a.jpg"))],
        };
        let id = f.creer_discussion("t").unwrap();
        c.enregistrer(&mut f, id).unwrap();
        let (_, lue) = Conversation::charger(&f, id).unwrap();
        let t = lue.messages[0].ticket.as_ref().unwrap();
        assert_eq!((t.chemin.as_str(), t.nom.as_str()), ("", "pièce jointe"));
        assert!(!serde_json::to_string(&lue.messages[0])
            .unwrap()
            .contains("inconnu"));
        let t = lue.messages[1].ticket.as_ref().unwrap();
        assert_eq!(t.chemin, r"C:\Photos\a.jpg");
    }

    /// Pas d'IA pour lire les images dans ces tests.
    fn sans_recopie(_: Vec<Vec<u8>>) -> std::future::Ready<Resultat<String>> {
        std::future::ready(Err("aucune IA de lecture".into()))
    }

    fn lm() -> ReglagesIa {
        ReglagesIa::LmStudio {
            adresse: "http://localhost:1234".into(),
            modele: "m".into(),
        }
    }

    /// Réponse OpenAI factice : un appel d'outil, ou un texte final.
    fn appel(nom: &str, args: Value) -> String {
        json!({"choices": [{"message": {"role": "assistant", "content": "",
            "tool_calls": [{"id": "a", "type": "function", "function": {
                "name": nom, "arguments": args.to_string()}}]}}]})
        .to_string()
    }

    fn texte(t: &str) -> String {
        json!({"choices": [{"message": {"role": "assistant", "content": t}}]}).to_string()
    }

    /// Modèle factice qui joue une suite de réponses ; garde les requêtes reçues.
    async fn jouer(
        etat: &Etat,
        assistant: &EtatAssistant,
        mode: ModeActions,
        discussion: Option<i64>,
        question: &str,
        reponses: Vec<String>,
        requetes: &mut Vec<Value>,
    ) -> Resultat<VueDiscussion> {
        let mut reponses = reponses.into_iter();
        repondre(
            etat,
            assistant,
            &lm(),
            None,
            mode,
            discussion,
            Demande::Question {
                question: question.into(),
                ticket: None,
            },
            jour(),
            |req: RequeteHttp| {
                requetes.push(req.corps.unwrap());
                let r = reponses.next().unwrap_or_else(|| texte("fin"));
                async move { Ok((200, r)) }
            },
            sans_recopie,
        )
        .await
    }

    #[test]
    fn titre_automatique_sans_ecraser_un_renommage() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let mut req = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            None,
            "Combien ai-je dépensé à la boulangerie ce mois-ci, à peu près ?",
            vec![texte("12,40 € en 3 fois.")],
            &mut req,
        ))
        .unwrap();
        let titre = |id| etat.avec(|s| Ok(s.fichier()?.obtenir_discussion(id).unwrap().titre));
        // La première question et la réponse sont transmises ; le titre proposé remplace l'ancien.
        let r = tauri::async_runtime::block_on(titrer(&etat, v.id, |q, rep| async move {
            assert!(q.contains("boulangerie") && rep.contains("12,40"));
            Ok("Boulangerie ce mois-ci".to_owned())
        }));
        assert_eq!(r.unwrap().as_deref(), Some("Boulangerie ce mois-ci"));
        assert_eq!(titre(v.id).unwrap(), "Boulangerie ce mois-ci");
        // Déjà titrée : on ne redemande pas.
        let r = tauri::async_runtime::block_on(titrer(
            &etat,
            v.id,
            |_, _| -> std::future::Ready<Resultat<String>> { panic!("titre redemandé") },
        ));
        assert_eq!(r.unwrap(), None);
        // Renommée par l'utilisateur pendant la demande : son titre reste.
        let v2 = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            None,
            "Et au restaurant ?",
            vec![texte("48,50 €.")],
            &mut req,
        ))
        .unwrap();
        let r = tauri::async_runtime::block_on(titrer(&etat, v2.id, |_, _| {
            etat.avec(|s| {
                s.fichier_mut()?
                    .renommer_discussion(v2.id, "Mes restos")
                    .map_err(msg)
            })
            .unwrap();
            async { Ok("Dépenses au restaurant".to_owned()) }
        }));
        assert_eq!(r.unwrap(), None);
        assert_eq!(titre(v2.id).unwrap(), "Mes restos");
    }

    fn premiere_operation(etat: &Etat) -> (i64, Option<i64>) {
        etat.avec(|s| {
            let f = s.fichier()?;
            let c = f.lister_comptes().unwrap()[0].id;
            let op = f
                .operations_du_compte(c)
                .unwrap()
                .into_iter()
                .find(|o| !o.est_ventilee() && !o.est_virement() && o.montant.est_debit());
            let op = op.unwrap();
            Ok((op.id.0, op.categorie_id.map(|c| c.0)))
        })
        .unwrap()
    }

    fn autre_categorie(etat: &Etat, sauf: Option<i64>) -> i64 {
        etat.avec(|s| {
            Ok(s.fichier()?
                .libelles_categories()
                .unwrap()
                .into_keys()
                .find(|id| Some(*id) != sauf)
                .unwrap())
        })
        .unwrap()
    }

    fn categorie_de(etat: &Etat, op: i64) -> Option<i64> {
        etat.avec(|s| {
            Ok(s.fichier()?
                .obtenir_operation(OperationId(op))
                .unwrap()
                .categorie_id
                .map(|c| c.0))
        })
        .unwrap()
    }

    #[test]
    fn reponses_toutes_pretes_en_boutons() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let mut requetes = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            None,
            "Ajoute 12 € de pain",
            vec![
                appel(
                    "proposer_reponses",
                    json!({"reponses": ["Compte courant", " compte courant ", "Livret A", ""]}),
                ),
                texte("Sur quel compte ?"),
            ],
            &mut requetes,
        ))
        .unwrap();
        let noms: Vec<&str> = requetes[0]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap())
            .collect();
        assert!(noms.contains(&"proposer_reponses") && noms.contains(&"consulter_guide"));
        assert!(noms.contains(&"creer_echeance"));
        // Doublons et textes vides écartés ; rien n'est demandé au fichier.
        assert_eq!(v.messages[0].choix, ["Compte courant", "Livret A"]);
        assert_eq!(v.messages[0].reponse, "Sur quel compte ?");
        assert!(lire_choix(&json!({"reponses": []})).is_err());
        let longs: Vec<String> = (0..10).map(|i| format!("Choix {i}")).collect();
        assert_eq!(
            lire_choix(&json!({ "reponses": longs })).unwrap().len(),
            CHOIX_MAX
        );
    }

    #[test]
    fn question_outil_reponse_et_discussion_enregistree() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let mut requetes = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Desactive,
            None,
            "Combien à la boulangerie ?",
            vec![
                appel("total_operations", json!({"texte": "Boulangerie"})),
                texte("Vous avez payé 12 € à la boulangerie."),
            ],
            &mut requetes,
        ))
        .unwrap();
        // Sans actions : outils de lecture et brouillons seulement.
        let noms: Vec<&str> = requetes[0]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap())
            .collect();
        assert!(noms.contains(&"proposer_operation"));
        assert!(!noms.contains(&"changer_categorie"));
        assert_eq!(v.messages.len(), 1);
        assert_eq!(v.messages[0].outils, vec!["total_operations"]);
        assert!(v.messages[0]
            .operations
            .iter()
            .all(|o| o.tiers.contains("Boulangerie")));
        assert_eq!(v.titre, "Combien à la boulangerie ?");

        // Enregistrée dans le fichier : la liste la montre, elle se rouvre et se poursuit.
        let liste = etat
            .avec(|s| Ok(s.fichier()?.lister_discussions().unwrap()))
            .unwrap();
        assert_eq!(liste.len(), 1);
        let mut requetes = Vec::new();
        let v2 = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Desactive,
            Some(v.id),
            "Et chez Carrefour ?",
            vec![texte("Rien chez Carrefour.")],
            &mut requetes,
        ))
        .unwrap();
        assert_eq!(v2.id, v.id);
        assert_eq!(v2.messages.len(), 2);
        // L'historique précédent est renvoyé au modèle.
        assert!(requetes[0]["messages"].as_array().unwrap().len() >= 6);
    }

    #[test]
    fn mode_manuel_propose_puis_l_utilisateur_applique_et_annule() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let (op, avant) = premiere_operation(&etat);
        let cible = autre_categorie(&etat, avant);
        let mut requetes = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            None,
            "Classe cette opération",
            vec![
                appel(
                    "changer_categorie",
                    json!({"operation_ids": [op], "categorie_id": cible}),
                ),
                texte("Je propose de la classer, à vous de confirmer."),
            ],
            &mut requetes,
        ))
        .unwrap();
        // Proposée seulement : rien n'a changé.
        let a = &v.messages[0].actions[0];
        assert_eq!((a.numero, a.statut), (1, Statut::Proposee));
        assert!(!v.modifie);
        assert_eq!(categorie_de(&etat, op), avant);
        let noms: Vec<&str> = requetes[0]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap())
            .collect();
        assert!(noms.contains(&"changer_categorie") && !noms.contains(&"proposer_operation"));
        let retour = requetes[1]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(retour.contains("en attente"), "{retour}");

        // L'utilisateur applique : la catégorie change.
        let v = etat
            .avec(|s| decider_dans(s.fichier_mut()?, &assistant, v.id, 1, true))
            .unwrap();
        assert!(v.modifie);
        assert_eq!(v.messages[0].actions[0].statut, Statut::Appliquee);
        assert_eq!(categorie_de(&etat, op), Some(cible));
        assert!(etat
            .avec(|s| decider_dans(s.fichier_mut()?, &assistant, v.id, 1, true))
            .is_err());

        // Puis l'annule depuis l'écran.
        let v = etat
            .avec(|s| annuler_dans(s.fichier_mut()?, v.id, 1))
            .unwrap();
        assert_eq!(v.messages[0].actions[0].statut, Statut::Annulee);
        assert_eq!(categorie_de(&etat, op), avant);

        // Le modèle l'apprend à la question suivante.
        let mut requetes = Vec::new();
        tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            Some(v.id),
            "Merci",
            vec![texte("De rien.")],
            &mut requetes,
        ))
        .unwrap();
        let derniere = requetes[0]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(derniere.contains("action n°1 annulée"), "{derniere}");
    }

    #[test]
    fn mode_automatique_applique_tout_de_suite() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let (op, avant) = premiere_operation(&etat);
        let cible = autre_categorie(&etat, avant);
        let mut requetes = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Automatique,
            None,
            "Classe cette opération",
            vec![
                appel(
                    "changer_categorie",
                    json!({"operation_ids": [op], "categorie_id": cible}),
                ),
                texte("C'est fait."),
            ],
            &mut requetes,
        ))
        .unwrap();
        assert!(v.modifie);
        assert_eq!(v.messages[0].actions[0].statut, Statut::Appliquee);
        assert_eq!(categorie_de(&etat, op), Some(cible));
        // Tracé dans le journal d'audit.
        let journal = etat
            .avec(|s| Ok(s.fichier()?.journal_audit(5).unwrap()))
            .unwrap();
        assert!(journal
            .iter()
            .any(|e| e.action == "IA : changer la catégorie"));
        // Un Ctrl+Z la défait aussi.
        etat.avec(|s| Ok(s.fichier_mut()?.annuler().unwrap()))
            .unwrap();
        assert_eq!(categorie_de(&etat, op), avant);
    }

    #[test]
    fn action_refusee_si_desactivee_ou_invalide() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let mut requetes = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Automatique,
            None,
            "Classe l'opération 999999",
            vec![
                appel(
                    "changer_categorie",
                    json!({"operation_ids": [999_999], "categorie_id": null}),
                ),
                texte("Je ne la trouve pas."),
            ],
            &mut requetes,
        ))
        .unwrap();
        // Refusée avant toute écriture : pas d'action à l'écran, l'erreur va au modèle.
        assert!(v.messages[0].actions.is_empty());
        assert!(!v.modifie);
        let retour = &requetes[1]["messages"].as_array().unwrap().last().unwrap()["content"];
        assert!(retour.as_str().unwrap().contains("introuvable"));

        let mut faites = Vec::new();
        let r = etat.avec(|s| {
            Ok(traiter_action(
                s.fichier_mut()?,
                &assistant,
                0,
                ModeActions::Desactive,
                "creer_categorie",
                &json!({"nom": "X"}),
                None,
                1,
                &mut faites,
            ))
        });
        assert!(r.unwrap().is_err());
        assert!(faites.is_empty());
    }

    #[test]
    fn lecture_d_un_pdf_pour_le_modele() {
        let pdf = PdfJoint {
            pages: 3,
            pages_lues: 3,
            texte: "--- Page 1 ---\nFacture EDF\nTotal TTC 89,00 €".into(),
            scannees: vec![(2, "data:image/png;base64,AAAA".into())],
            scannees_ignorees: vec![],
        };
        // Texte et page scannée recopiée par l'IA, entre <<< et >>>.
        let t = lecture_pdf(
            "Facture EDF.pdf",
            &pdf,
            Some(&Ok("--- Page 2 ---\nÉchéance 15/12/2026".into())),
        );
        assert!(t.starts_with("Document PDF joint « Facture EDF.pdf » (3 pages)"));
        assert!(t.contains("joindre_ticket"));
        assert!(t.contains("<<<\n--- Page 1 ---\nFacture EDF"));
        assert!(t.contains("Échéance 15/12/2026\n>>>"));
        assert!(!t.contains("attention"));
        // Recopie en échec, pages ignorées, document coupé : le modèle le sait.
        let mut long = pdf.clone();
        long.pages = 60;
        long.pages_lues = 40;
        long.scannees_ignorees = vec![9, 10];
        long.texte = "x".repeat(TEXTE_PDF_MAX + 10);
        let t = lecture_pdf("releve.pdf", &long, Some(&Err("délai dépassé".into())));
        assert!(t.contains("les pages scannées (2) n'ont pas pu être recopiées : délai dépassé"));
        assert!(t.contains("pages scannées non lues (trop nombreuses) : 9, 10"));
        assert!(t.contains("seules les 40 premières pages sur 60"));
        assert!(t.contains("la fin a été coupée"));
        assert!(!t.contains(&"x".repeat(TEXTE_PDF_MAX + 1)));
        // Aucun texte : il le dit au lieu d'inventer.
        let vide = PdfJoint {
            pages: 1,
            pages_lues: 1,
            ..Default::default()
        };
        assert!(lecture_pdf("scan.pdf", &vide, None).contains("Aucun texte n'a pu être lu"));
        // Coupe sur une limite de caractère (accents).
        assert_eq!(couper("éèà", 2), ("éè", true));
        assert_eq!(couper("éè", 5), ("éè", false));
    }

    #[test]
    fn image_non_lue_comme_ticket_mais_recopiee() {
        let (lecture, erreur) = lecture_image_non_lue(
            "réponse invalide",
            Ok("Commande HOP149001\nTotal 23,40 €".into()),
            "Contexte.",
        );
        assert!(lecture.contains("Total 23,40 €"));
        assert!(lecture.contains("réponse invalide"));
        assert!(lecture.ends_with("Contexte."));
        assert_eq!(erreur, None);
    }

    #[test]
    fn image_illisible_raison_exacte_pour_le_modele_et_l_utilisateur() {
        let (lecture, erreur) = lecture_image_non_lue(
            "délai dépassé",
            Err("l'agent n'a rien répondu".into()),
            "Contexte.",
        );
        let raison = "délai dépassé ; puis : l'agent n'a rien répondu";
        assert!(lecture.contains(raison));
        assert_eq!(erreur.as_deref(), Some(raison));
        // Même erreur deux fois : citée une seule fois.
        let (_, erreur) = lecture_image_non_lue("x", Err("x".into()), "");
        assert_eq!(erreur.as_deref(), Some("x"));
        // Recopie vide : comme un échec.
        let (_, erreur) = lecture_image_non_lue("x", Ok("  ".into()), "");
        assert_eq!(erreur.as_deref(), Some("x"));
    }

    #[test]
    fn lecture_du_ticket_pour_le_modele() {
        let t = lecture_pour_modele(&json!({
            "commercant": "Carrefour", "date": "2026-11-28", "total": "61,50 €",
            "total_centimes": 6150, "devise": "EUR", "moyen_paiement": "CB",
            "articles": [{"libelle": "Pommes", "prix": "3,20 €", "categorie": "Alimentation"}],
            "alertes": ["La date lue a plus d'un an."], "categorie_id": 4
        }));
        assert!(t.contains("commerçant : Carrefour"));
        assert!(t.contains("6150 centimes"));
        assert!(t.contains("Pommes : 3,20 € [Alimentation]"));
        assert!(t.contains("attention : La date"));
        assert!(t.contains("numéro 4"));
        // « CB » lu sur le ticket : l'IA reçoit le mode de Pointo à reprendre.
        assert!(
            t.contains(
                "payé par : CB (mode de paiement Pointo : Carte, soit moyen_paiement « carte »)"
            ),
            "{t}"
        );
        let t = lecture_pour_modele(&json!({"moyen_paiement": "Bon d'achat"}));
        assert!(t.contains("payé par : Bon d'achat\n") || t.ends_with("payé par : Bon d'achat"));
    }

    #[test]
    fn lecture_d_un_cheque_pour_le_modele() {
        let t = lecture_pour_modele(&json!({
            "commercant": "Garage Martin", "date": "2026-12-10", "total": "125,50 €",
            "total_centimes": 12550, "devise": "EUR", "moyen_paiement": "Chèque",
            "cheque": true, "numero_cheque": "8123456", "emetteur_cheque": "M. Jean Exemple",
            "articles": []
        }));
        assert!(t.starts_with("Chèque joint"), "{t}");
        assert!(t.contains("bénéficiaire (à l'ordre de) : Garage Martin"));
        assert!(t.contains("n° du chèque : 8123456"));
        assert!(t.contains("émetteur (titulaire du compte) : M. Jean Exemple"));
        assert!(t.contains("moyen_paiement « cheque »"), "{t}");
    }

    #[test]
    fn contexte_du_ticket_compte_courant_tiers_et_toutes_les_categories() {
        let etat = etat_demo();
        etat.avec(|s| {
            let f = s.fichier_mut()?;
            let tiers = f.lister_tiers().unwrap();
            let boulangerie = tiers
                .iter()
                .find(|t| t.nom.contains("Boulangerie"))
                .unwrap()
                .nom
                .clone();
            let dto = json!({"commercant": boulangerie.to_uppercase(), "categorie_id": null});
            let t = contexte_ticket(f, &dto, jour());
            // Compte courant par défaut.
            let courant = f
                .lister_comptes()
                .unwrap()
                .into_iter()
                .find(|c| c.type_compte == pointo_core::TypeCompte::CompteCourant && !c.ferme)
                .unwrap();
            assert!(
                t.contains(&format!(
                    "compte à utiliser par défaut : « {} » (n° {}",
                    courant.nom, courant.id.0
                )),
                "{t}"
            );
            // Tiers connu, écrit comme dans le fichier, avec sa catégorie habituelle.
            assert!(t.contains(&format!("« {boulangerie} » (")), "{t}");
            assert!(t.contains("catégorie habituelle « "), "{t}");
            // Toutes les catégories et sous-catégories, sauf l'écart de rapprochement.
            let toutes = f.lister_categories().unwrap();
            let attendues = toutes
                .iter()
                .filter(|c| c.nom != pointo_core::categorie::CATEGORIE_ECART_RAPPROCHEMENT)
                .count();
            assert!(
                t.contains(&format!("les {attendues} catégories du fichier")),
                "{t}"
            );
            for (id, libelle) in f.libelles_categories().unwrap() {
                if libelle.ends_with(pointo_core::categorie::CATEGORIE_ECART_RAPPROCHEMENT) {
                    continue;
                }
                assert!(t.contains(&format!("{id} : {libelle}")), "{libelle}");
            }
            assert!(toutes.iter().any(|c| c.parent_id.is_some()));
            // Commerçant non lu : l'assistant est invité à chercher, pas à demander.
            let t = contexte_ticket(f, &json!({"commercant": null}), jour());
            assert!(t.contains("cherche avec chercher_tiers"));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn compte_par_defaut_le_compte_courant() {
        use pointo_core::{Compte, CompteId, Devise, Montant, TypeCompte};
        let c = |id, nom: &str, t| {
            Compte::nouveau(
                CompteId(id),
                nom,
                t,
                Devise::EUR,
                Montant::centimes(0),
                jour(),
            )
        };
        let mut ferme = c(1, "Ancien", TypeCompte::CompteCourant);
        ferme.ferme = true;
        let comptes = vec![
            c(2, "Livret", TypeCompte::LivretA),
            ferme,
            c(3, "Principal", TypeCompte::CompteCourant),
        ];
        assert_eq!(compte_par_defaut(&comptes, None).unwrap().nom, "Principal");
        // Le compte choisi dans Gérer › Comptes passe avant, s'il est ouvert.
        assert_eq!(
            compte_par_defaut(&comptes, Some(CompteId(2))).unwrap().nom,
            "Livret"
        );
        assert_eq!(
            compte_par_defaut(&comptes, Some(CompteId(1))).unwrap().nom,
            "Principal"
        );
        let sans = vec![
            c(2, "Livret", TypeCompte::LivretA),
            c(4, "Porte-monnaie", TypeCompte::Especes),
        ];
        assert_eq!(compte_par_defaut(&sans, None).unwrap().nom, "Porte-monnaie");
        assert!(compte_par_defaut(&sans[..1], None).is_none());
    }

    #[test]
    fn mode_memorise_sur_le_pc() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("assistant.json");
        assert_eq!(lire_mode(Some(&chemin)), ModeActions::Manuel);
        ecrire_mode(Some(&chemin), ModeActions::Automatique).unwrap();
        assert_eq!(lire_mode(Some(&chemin)), ModeActions::Automatique);
        assert_eq!(lire_mode(None), ModeActions::Manuel);
    }

    #[test]
    fn question_vide_refusee() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let mut requetes = Vec::new();
        let r = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            None,
            "  ",
            vec![],
            &mut requetes,
        ));
        assert!(r.is_err());
    }

    #[test]
    fn regenerer_remplace_la_derniere_reponse() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let mut requetes = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            None,
            "Bonjour ?",
            vec![texte("Première réponse.")],
            &mut requetes,
        ))
        .unwrap();
        assert_eq!(v.messages[0].historique_avant, Some(0));
        let mut reponses = vec![texte("Autre réponse.")].into_iter();
        let mut requetes = Vec::new();
        let v2 = tauri::async_runtime::block_on(repondre(
            &etat,
            &assistant,
            &lm(),
            None,
            ModeActions::Manuel,
            Some(v.id),
            Demande::Regenerer,
            jour(),
            |req: RequeteHttp| {
                requetes.push(req.corps.unwrap());
                let r = reponses.next().unwrap_or_else(|| texte("fin"));
                async move { Ok((200, r)) }
            },
            sans_recopie,
        ))
        .unwrap();
        assert_eq!(v2.messages.len(), 1);
        assert_eq!(v2.messages[0].question, "Bonjour ?");
        assert_eq!(v2.messages[0].reponse, "Autre réponse.");
        // Le modèle ne voit pas l'ancienne réponse.
        assert!(!requetes[0].to_string().contains("Première réponse."));
    }

    /// Rejoue une demande sur une discussion existante avec un modèle factice.
    fn rejouer(
        etat: &Etat,
        assistant: &EtatAssistant,
        mode: ModeActions,
        id: i64,
        demande: Demande,
        reponses: Vec<String>,
        requetes: &mut Vec<Value>,
    ) -> Resultat<VueDiscussion> {
        let mut reponses = reponses.into_iter();
        tauri::async_runtime::block_on(repondre(
            etat,
            assistant,
            &lm(),
            None,
            mode,
            Some(id),
            demande,
            jour(),
            |req: RequeteHttp| {
                requetes.push(req.corps.unwrap());
                let r = reponses.next().unwrap_or_else(|| texte("fin"));
                async move { Ok((200, r)) }
            },
            sans_recopie,
        ))
    }

    #[test]
    fn modifier_un_message_remplace_la_suite() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let mut requetes = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            None,
            "Combien en restaurants ?",
            vec![texte("Réponse un.")],
            &mut requetes,
        ))
        .unwrap();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            Some(v.id),
            "Et en courses ?",
            vec![texte("Réponse deux.")],
            &mut requetes,
        ))
        .unwrap();
        assert_eq!(v.messages.len(), 2);
        // Le premier message est modifié : la suite disparaît et le modèle répond à nouveau.
        let mut requetes = Vec::new();
        let v2 = rejouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            v.id,
            Demande::Modifier {
                index: 0,
                question: "  Combien en cinéma ?  ".into(),
            },
            vec![texte("Réponse cinéma.")],
            &mut requetes,
        )
        .unwrap();
        assert_eq!(v2.messages.len(), 1);
        assert_eq!(v2.messages[0].question, "Combien en cinéma ?");
        assert_eq!(v2.messages[0].reponse, "Réponse cinéma.");
        assert_eq!(v2.messages[0].historique_avant, Some(0));
        let envoye = requetes[0].to_string();
        assert!(envoye.contains("Combien en cinéma ?"));
        for ancien in ["restaurants", "Réponse un.", "courses", "Réponse deux."] {
            assert!(!envoye.contains(ancien), "{ancien} encore envoyé au modèle");
        }
        // La discussion enregistrée est bien la nouvelle.
        let relue = comptes_discussion(&etat, v.id);
        assert_eq!(relue.messages.len(), 1);
        assert_eq!(relue.messages[0].reponse, "Réponse cinéma.");
        // Dernier message modifié : seule sa réponse est remplacée.
        let v3 = rejouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            v.id,
            Demande::Modifier {
                index: 0,
                question: "Combien en théâtre ?".into(),
            },
            vec![texte("Réponse théâtre.")],
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(v3.messages.len(), 1);
        assert_eq!(v3.messages[0].question, "Combien en théâtre ?");
        // Message inexistant ou question vide : refusé, rien ne change.
        for (index, q) in [(5, "Bonjour"), (0, "   ")] {
            let r = rejouer(
                &etat,
                &assistant,
                ModeActions::Manuel,
                v.id,
                Demande::Modifier {
                    index,
                    question: q.into(),
                },
                vec![texte("non")],
                &mut Vec::new(),
            );
            assert!(r.is_err());
        }
        assert_eq!(
            comptes_discussion(&etat, v.id).messages[0].reponse,
            "Réponse théâtre."
        );
    }

    fn comptes_discussion(etat: &Etat, id: i64) -> VueDiscussion {
        etat.avec(|s| {
            let (titre, c) = Conversation::charger(s.fichier()?, id)?;
            Ok(vue(id, titre, c, false, false))
        })
        .unwrap()
    }

    #[test]
    fn modifier_refuse_si_la_suite_a_change_les_comptes() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let (op, avant) = premiere_operation(&etat);
        let cible = autre_categorie(&etat, avant);
        let mut requetes = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Manuel,
            None,
            "Bonjour",
            vec![texte("Bonjour !")],
            &mut requetes,
        ))
        .unwrap();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Automatique,
            Some(v.id),
            "Classe cette opération",
            vec![
                appel(
                    "changer_categorie",
                    json!({"operation_ids": [op], "categorie_id": cible}),
                ),
                texte("C'est fait."),
            ],
            &mut requetes,
        ))
        .unwrap();
        let r = rejouer(
            &etat,
            &assistant,
            ModeActions::Automatique,
            v.id,
            Demande::Modifier {
                index: 0,
                question: "Salut".into(),
            },
            vec![texte("non")],
            &mut Vec::new(),
        );
        assert!(r.unwrap_err().contains("annulez d'abord"));
        assert_eq!(categorie_de(&etat, op), Some(cible));
        assert_eq!(comptes_discussion(&etat, v.id).messages.len(), 2);
    }

    #[test]
    fn regenerer_refuse_si_les_comptes_ont_change() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let (op, avant) = premiere_operation(&etat);
        let cible = autre_categorie(&etat, avant);
        let mut requetes = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Automatique,
            None,
            "Classe cette opération",
            vec![
                appel(
                    "changer_categorie",
                    json!({"operation_ids": [op], "categorie_id": cible}),
                ),
                texte("C'est fait."),
            ],
            &mut requetes,
        ))
        .unwrap();
        let r = tauri::async_runtime::block_on(repondre(
            &etat,
            &assistant,
            &lm(),
            None,
            ModeActions::Automatique,
            Some(v.id),
            Demande::Regenerer,
            jour(),
            |_req: RequeteHttp| async { Ok((200, texte("non"))) },
            sans_recopie,
        ));
        assert!(r.unwrap_err().contains("annulez d'abord"));
        assert_eq!(categorie_de(&etat, op), Some(cible));
    }

    #[test]
    fn lire_le_justificatif_photo_recopie_par_l_ia() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let (op, _) = premiere_operation(&etat);
        let mut jpeg = Vec::new();
        image::RgbImage::from_pixel(30, 30, image::Rgb([200, 200, 200]))
            .write_to(
                &mut std::io::Cursor::new(&mut jpeg),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        etat.avec(|s| {
            s.fichier_mut()?
                .ajouter_piece_jointe(OperationId(op), "ticket.jpg", &jpeg)
                .map_err(msg)
        })
        .unwrap();
        let mut reponses = vec![
            appel("chercher_operations", json!({"avec_pieces_jointes": true})),
            appel("lire_piece_jointe", json!({"operation_id": op})),
            texte("Le ticket indique 25,00 €."),
        ]
        .into_iter();
        let mut requetes = Vec::new();
        let mut images_lues = 0;
        let v = tauri::async_runtime::block_on(repondre(
            &etat,
            &assistant,
            &lm(),
            None,
            ModeActions::Desactive,
            None,
            Demande::Question {
                question: "Que dit le justificatif ?".into(),
                ticket: None,
            },
            jour(),
            |req: RequeteHttp| {
                requetes.push(req.corps.unwrap());
                let r = reponses.next().unwrap_or_else(|| texte("fin"));
                async move { Ok((200, r)) }
            },
            |images: Vec<Vec<u8>>| {
                images_lues += images.len();
                std::future::ready(Ok("CARREFOUR\nTOTAL 25,00".to_owned()))
            },
        ))
        .unwrap();
        assert_eq!(images_lues, 1);
        assert_eq!(v.messages[0].reponse, "Le ticket indique 25,00 €.");
        assert_eq!(
            v.messages[0].outils,
            vec!["chercher_operations", "lire_piece_jointe"]
        );
        // La recherche signale le justificatif, la lecture transmet le texte recopié.
        let vu = requetes[1].to_string();
        assert!(vu.contains("pieces_jointes"), "{vu}");
        let vu = requetes[2].to_string();
        assert!(vu.contains("texte_recopie"), "{vu}");
        assert!(vu.contains("TOTAL 25,00"), "{vu}");
        // L'opération est citée sous la réponse.
        assert!(v.messages[0].operations.iter().any(|o| o.id == op));
        // Outil de lecture : proposé quel que soit le réglage des modifications.
        for mode in [
            ModeActions::Desactive,
            ModeActions::Manuel,
            ModeActions::Automatique,
        ] {
            assert!(definitions(mode)
                .iter()
                .any(|d| d.nom == "lire_piece_jointe"));
        }
    }

    #[test]
    fn arret_interrompt_l_attente() {
        let a = Arret::default();
        let r = tauri::async_runtime::block_on(a.ou_arret(async { Ok(1) }));
        assert_eq!(r, Ok(1));
        a.demander();
        let r: Resultat<i32> = tauri::async_runtime::block_on(a.ou_arret(std::future::pending()));
        assert_eq!(r.unwrap_err(), REPONSE_ARRETEE);
    }

    #[test]
    fn arret_garde_les_modifications_deja_faites() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let (op, avant) = premiere_operation(&etat);
        let cible = autre_categorie(&etat, avant);
        let arret = assistant.nouvel_arret();
        let mut premiere = Some(appel(
            "changer_categorie",
            json!({"operation_ids": [op], "categorie_id": cible}),
        ));
        let v = tauri::async_runtime::block_on(repondre(
            &etat,
            &assistant,
            &lm(),
            None,
            ModeActions::Automatique,
            None,
            Demande::Question {
                question: "Classe cette opération".into(),
                ticket: None,
            },
            jour(),
            |_req: RequeteHttp| {
                // Stop pendant la deuxième requête au modèle.
                let r = premiere.take();
                if r.is_none() {
                    arret.demander();
                }
                let arret = arret.clone();
                async move {
                    arret
                        .ou_arret(async move {
                            match r {
                                Some(r) => Ok((200, r)),
                                None => std::future::pending().await,
                            }
                        })
                        .await
                }
            },
            sans_recopie,
        ))
        .unwrap();
        let m = &v.messages[0];
        assert!(m.reponse.starts_with("Réponse arrêtée"));
        assert_eq!(m.actions[0].statut, Statut::Appliquee);
        assert_eq!(categorie_de(&etat, op), Some(cible));
    }

    /// Appels d'outils écrits en texte (balisage `<invoke>`, cas réel de la 0.1.98 après un
    /// PDF) : jamais affichés, exécutés comme de vrais appels, puis la vraie réponse arrive.
    #[test]
    fn appels_ecrits_en_texte_executes_et_jamais_affiches() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let mut requetes = Vec::new();
        let balisage = "<parameter name=\"chercher_tiers\">\n\
<parameter name=\"texte\">Boulangerie</parameter>\n</invoke>\n\
<invoke name=\"chercher_operations\">\n<parameter name=\"texte\">Boulangerie</parameter>\n\
<parameter name=\"du\">2020-01-01</parameter>\n<parameter name=\"limite\">5</parameter>\n\
</invoke>";
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Desactive,
            None,
            "Voici un document PDF",
            vec![
                texte(balisage),
                texte("La facture est déjà dans vos comptes."),
            ],
            &mut requetes,
        ))
        .unwrap();
        let m = &v.messages[0];
        assert_eq!(m.reponse, "La facture est déjà dans vos comptes.");
        assert_eq!(m.outils, vec!["chercher_tiers", "chercher_operations"]);
        // Le tour suivant rattache les résultats aux appels, sans balisage renvoyé.
        let messages = requetes[1]["messages"].as_array().unwrap();
        let assistant_msg = messages.iter().find(|m| m["role"] == "assistant").unwrap();
        assert_eq!(assistant_msg["content"], "");
        assert_eq!(assistant_msg["tool_calls"][1]["id"], "texte-2");
        let resultats: Vec<&Value> = messages.iter().filter(|m| m["role"] == "tool").collect();
        assert_eq!(resultats.len(), 2);
        assert_eq!(resultats[1]["tool_call_id"], "texte-2");
        // « limite » écrit "5" a été typé en entier : pas d'erreur de l'outil.
        assert!(!resultats[1]["content"]
            .as_str()
            .unwrap()
            .contains("doit être un entier"));
        // Rien du balisage n'est enregistré dans la discussion.
        let json = serde_json::to_string(&v).unwrap();
        assert!(!json.contains("<invoke") && !json.contains("<parameter"));
    }

    /// Balisage illisible (réponse vide une fois retiré) : le tour est redemandé une fois.
    #[test]
    fn reponse_vide_redemandee_une_fois() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let mut requetes = Vec::new();
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Desactive,
            None,
            "Bonjour",
            vec![texte("</invoke>\n</function_calls>"), texte("Bonjour !")],
            &mut requetes,
        ))
        .unwrap();
        assert_eq!(requetes.len(), 2);
        assert_eq!(v.messages[0].reponse, "Bonjour !");
    }

    /// Cas réel de la 0.2.6 (agent ACP) : restes de balises, une phrase et l'appel en JSON
    /// « appels » dans la même réponse. L'appel est exécuté, la vraie réponse arrive sans que
    /// l'utilisateur ait à relancer, et rien de technique n'est affiché ni enregistré.
    #[test]
    fn appel_json_melange_au_texte_execute_sans_relance() {
        let etat = etat_demo();
        let assistant = EtatAssistant::default();
        let mut requetes = Vec::new();
        let capture = "<stringify>\n</stringify>\ner>\n\
Pour identifier vos plus grosses dépenses individuelles, je cherche les opérations de novembre 2026 supérieures à 100 €.\n\n\
{\"appels\": [{\"nom\": \"chercher_operations\", \"arguments\": {\"du\": \"2026-11-01\", \"au\": \"2026-11-30\", \"montant_min_centimes\": 10000, \"limite\": 500}}]}";
        let v = tauri::async_runtime::block_on(jouer(
            &etat,
            &assistant,
            ModeActions::Desactive,
            None,
            "Quelles sont mes plus grosses dépenses du mois dernier ?",
            vec![texte(capture), texte("Voici vos plus grosses dépenses.")],
            &mut requetes,
        ))
        .unwrap();
        assert_eq!(
            requetes.len(),
            2,
            "une seule question, sans « ? » de relance"
        );
        let m = &v.messages[0];
        assert_eq!(m.reponse, "Voici vos plus grosses dépenses.");
        assert_eq!(m.outils, vec!["chercher_operations"]);
        let resultat = requetes[1]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["role"] == "tool")
            .unwrap();
        assert!(!resultat["content"].as_str().unwrap().contains("erreur"));
        let json = serde_json::to_string(&v).unwrap();
        assert!(!json.contains("stringify") && !json.contains("\\\"appels\\\""));
        assert!(!serde_json::to_string(&requetes[1])
            .unwrap()
            .contains("stringify"));
    }

    /// Discussion enregistrée par la 0.2.6 avec la fuite : nettoyée à l'ouverture.
    #[test]
    fn discussion_enregistree_nettoyee_a_l_ouverture() {
        let fuite = "<stringify>\n</stringify>\ner>\nJe cherche.\n\n\
{\"appels\": [{\"nom\": \"chercher_operations\", \"arguments\": {\"limite\": 500}}]}";
        let mut c = Conversation {
            historique: vec![Tour::Reponse {
                texte: fuite.into(),
                appels: Vec::new(),
                brut: json!({"role": "assistant", "content": fuite}),
            }],
            messages: vec![Message {
                question: "Quelles sont mes plus grosses dépenses du mois dernier ?".into(),
                ticket: None,
                reponse: fuite.into(),
                operations: Vec::new(),
                outils: Vec::new(),
                brouillon_ajoute: false,
                actions: Vec::new(),
                historique_avant: None,
                choix: Vec::new(),
                usage: None,
            }],
        };
        c.nettoyer();
        assert_eq!(c.messages[0].reponse, "Je cherche.");
        let Tour::Reponse { texte, brut, .. } = &c.historique[0] else {
            panic!()
        };
        assert_eq!(texte, "Je cherche.");
        assert_eq!(brut["content"], "Je cherche.");
    }
}

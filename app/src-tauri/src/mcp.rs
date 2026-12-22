//! Serveur MCP de Pointo (2.5, F-64, F-65) : transport des messages traités par `pointo-mcp`.
//!
//! - **HTTP local** : quand l'option est cochée, Pointo écoute sur `127.0.0.1` (port 7311 par
//!   défaut) et répond aux requêtes `POST /mcp` (transport « HTTP streamable » de MCP, réponses
//!   JSON simples). Seules les connexions de ce PC sont acceptées, et une page web ne peut pas
//!   s'y adresser (contrôle de l'en-tête `Origin`). Chaque requête doit porter le jeton d'accès
//!   du fichier de comptes ouvert (`Authorization: Bearer …`) : tiré au hasard, il est rangé
//!   dans le fichier lui-même (table `cle_api`, chiffré avec lui s'il est protégé, hors de
//!   l'export et d'« annuler »). Un programme du PC qui ne le connaît pas est refusé (401), et
//!   sans fichier ouvert, tout est refusé. LM Studio s'y branche par son adresse, avec le jeton
//!   dans ses en-têtes.
//! - **Pont stdio** : `Pointo.exe --mcp` relaie l'entrée et la sortie standard vers ce serveur ;
//!   c'est la forme qu'attend Claude Desktop. Le bouton « Connecter Claude Desktop » écrit le
//!   jeton du fichier ouvert dans sa configuration (variable `POINTO_JETON_MCP`), que le pont
//!   joint à chaque requête : Claude Desktop n'accède qu'à ce fichier-là. Pointo doit être ouvert
//!   sur un fichier : c'est lui qui tient le verrou du fichier et en connaît le mot de passe,
//!   jamais le pont. Si Pointo est fermé, le pont répond seul à la présentation et, au premier
//!   outil appelé, ouvre Pointo.
//!
//! Selon le réglage ([`ModeEcriture`]), l'assistant lit seulement, ou peut aussi modifier le
//! fichier (catégoriser, ajouter une opération, créer ou renommer une catégorie) : chaque
//! modification est vérifiée, confirmée par l'utilisateur dans la fenêtre de Pointo si le mode
//! le demande, précédée d'une sauvegarde du fichier (une par connexion), faite en un seul lot
//! tracé dans le journal d'audit, et annulable depuis le bandeau qui l'annonce.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pointo_mcp::actions::{self, Annulation};
use pointo_mcp::{DemandeAction, ModeEcriture, Traitement};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::claude_desktop::{self, EtatClaudeDesktop};
use crate::session::{Etat, Resultat};

pub const PORT_DEFAUT: u16 = 7311;
const TAILLE_MAX: usize = 1 << 20;
const SOURCE: &str = "assistant (MCP)";
/// Délai laissé à l'utilisateur pour confirmer une modification : Claude Desktop abandonne
/// une requête au bout d'une minute environ.
const DELAI_CONFIRMATION: Duration = Duration::from_secs(50);
/// Actions annulables gardées pour le bandeau.
const ANNULABLES_MAX: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReglagesMcp {
    pub actif: bool,
    pub port: u16,
    /// Ce que l'assistant peut modifier.
    pub mode: ModeEcriture,
}

impl Default for ReglagesMcp {
    fn default() -> Self {
        ReglagesMcp {
            actif: false,
            port: PORT_DEFAUT,
            mode: ModeEcriture::default(),
        }
    }
}

/// Une modification qui attend la réponse de l'utilisateur (mode « à confirmer »).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ConfirmationMcp {
    pub numero: u64,
    pub resume: String,
}

/// Une modification faite par l'assistant, annoncée dans un bandeau avec « Annuler ».
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ActionMcp {
    pub numero: u64,
    pub message: String,
}

struct Serveur {
    arret: Arc<AtomicBool>,
    fil: JoinHandle<()>,
    port: u16,
}

/// Réglages (`mcp.json` dans le dossier de données) et serveur en marche.
pub struct EtatMcp {
    pub chemin: Option<PathBuf>,
    serveur: Mutex<Option<Serveur>>,
    erreur: Mutex<Option<String>>,
    numero: AtomicU64,
    /// Fichiers déjà sauvegardés depuis la dernière connexion d'un assistant (`initialize`).
    sauvegardes: Mutex<HashSet<PathBuf>>,
    /// Confirmations en attente : ce qu'on montre, et où envoyer la réponse.
    attentes: Mutex<HashMap<u64, (ConfirmationMcp, mpsc::Sender<bool>)>>,
    /// Modifications faites, de quoi les défaire.
    // Avec le fichier où l'action a été faite : « Annuler » ne s'applique qu'à lui (sinon la
    // catégorie n° 57 d'un autre fichier serait supprimée).
    annulables: Mutex<Vec<(u64, Option<PathBuf>, Annulation)>>,
    /// Requêtes refusées faute de bon jeton depuis le lancement, et heure de la dernière.
    refus: Arc<RefusMcp>,
}

type RefusMcp = Mutex<(u64, Option<String>)>;

impl EtatMcp {
    pub fn nouveau(chemin: Option<PathBuf>) -> Self {
        EtatMcp {
            chemin,
            serveur: Mutex::new(None),
            erreur: Mutex::new(None),
            numero: AtomicU64::new(1),
            sauvegardes: Mutex::new(HashSet::new()),
            attentes: Mutex::new(HashMap::new()),
            annulables: Mutex::new(Vec::new()),
            refus: Arc::new(Mutex::new((0, None))),
        }
    }

    fn suivant(&self) -> u64 {
        self.numero.fetch_add(1, Ordering::Relaxed)
    }

    fn mode(&self) -> ModeEcriture {
        lire_reglages(self.chemin.as_deref()).mode
    }
}

fn lire_reglages(chemin: Option<&std::path::Path>) -> ReglagesMcp {
    chemin
        .and_then(|c| std::fs::read_to_string(c).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Nouveau jeton d'accès : 32 octets aléatoires du système, en hexadécimal.
fn nouveau_jeton() -> Result<String, String> {
    let mut octets = [0u8; 32];
    getrandom::fill(&mut octets).map_err(|e| format!("jeton impossible à créer ({e})"))?;
    Ok(octets.iter().map(|o| format!("{o:02x}")).collect())
}

/// Nom du jeton dans la table `cle_api` du fichier de comptes.
const NOM_JETON: &str = "jeton-mcp";
/// Variable d'environnement par laquelle Claude Desktop passe le jeton au pont.
pub const VARIABLE_JETON: &str = "POINTO_JETON_MCP";

/// Jeton du fichier ouvert, s'il y en a un.
fn jeton_du_fichier(comptes: &Etat) -> Option<String> {
    comptes
        .avec(|s| Ok(s.fichier()?.cle_api(NOM_JETON).ok().flatten()))
        .ok()
        .flatten()
}

/// Jeton du fichier ouvert, créé (et rangé dans le fichier) s'il n'en a pas encore.
fn assurer_jeton(comptes: &Etat) -> Resultat<String> {
    comptes.avec(|s| {
        let f = s.fichier_mut()?;
        if let Some(j) = f.cle_api(NOM_JETON).map_err(|e| e.to_string())? {
            return Ok(j);
        }
        let j = nouveau_jeton()?;
        f.ecrire_cle_api(NOM_JETON, Some(&j))
            .map_err(|e| format!("jeton impossible à enregistrer dans le fichier ({e})"))?;
        Ok(j)
    })
}

/// Comparaison en temps constant : la durée de la réponse ne trahit pas le début du jeton.
fn jeton_valide(recu: &str, attendu: &str) -> bool {
    if attendu.is_empty() || recu.len() != attendu.len() {
        return false;
    }
    recu.bytes()
        .zip(attendu.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// Jeton porté par la requête : `Authorization: Bearer <jeton>`.
fn jeton_de(requete: &Requete) -> Option<&str> {
    let valeur = requete.entete("authorization")?.trim();
    let (schema, jeton) = valeur.split_once(' ')?;
    schema
        .eq_ignore_ascii_case("bearer")
        .then_some(jeton.trim())
}

// --- HTTP minimal -------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
pub struct Requete {
    pub methode: String,
    pub chemin: String,
    pub entetes: Vec<(String, String)>,
    pub corps: Vec<u8>,
}

impl Requete {
    fn entete(&self, nom: &str) -> Option<&str> {
        self.entetes
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(nom))
            .map(|(_, v)| v.as_str())
    }
}

/// Lit une requête HTTP/1.1 (en-têtes puis corps de `Content-Length` octets).
pub fn lire_requete(flux: &mut impl Read) -> Result<Requete, String> {
    const ENTETES_MAX: usize = 32 * 1024;
    let mut lecteur = std::io::BufReader::new(flux);
    // Chaque ligne est lue dans la limite de ce qui reste des 32 Kio : sans cela, un programme
    // qui envoie des Go sans retour à la ligne ferait grossir la ligne jusqu'à saturer la
    // mémoire, avant le contrôle de taille.
    let lire_ligne =
        |lecteur: &mut std::io::BufReader<_>, reste: usize| -> Result<String, String> {
            let mut l = String::new();
            Read::by_ref(lecteur)
                .take(reste as u64)
                .read_line(&mut l)
                .map_err(|e| e.to_string())?;
            if !l.is_empty() && !l.ends_with('\n') {
                return Err("en-têtes invalides".into());
            }
            Ok(l)
        };
    let ligne = lire_ligne(&mut lecteur, ENTETES_MAX)?;
    let mut morceaux = ligne.split_whitespace();
    let methode = morceaux.next().ok_or("requête vide")?.to_owned();
    let chemin = morceaux.next().ok_or("chemin manquant")?.to_owned();
    let mut entetes = Vec::new();
    let mut taille_entetes = ligne.len();
    loop {
        let l = lire_ligne(&mut lecteur, ENTETES_MAX.saturating_sub(taille_entetes))?;
        let n = l.len();
        taille_entetes += n;
        if n == 0 || taille_entetes > ENTETES_MAX {
            return Err("en-têtes invalides".into());
        }
        let l = l.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((nom, valeur)) = l.split_once(':') {
            entetes.push((nom.trim().to_owned(), valeur.trim().to_owned()));
        }
    }
    let mut requete = Requete {
        methode,
        chemin,
        entetes,
        corps: Vec::new(),
    };
    let longueur: usize = requete
        .entete("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if longueur > TAILLE_MAX {
        return Err("requête trop grande".into());
    }
    requete.corps = vec![0; longueur];
    lecteur
        .read_exact(&mut requete.corps)
        .map_err(|e| e.to_string())?;
    Ok(requete)
}

/// Une page web ouverte dans un navigateur ne doit pas pouvoir parler au serveur (attaque par
/// « DNS rebinding ») : seule une origine locale, ou aucune (client natif), est acceptée.
fn origine_acceptee(origine: Option<&str>) -> bool {
    let Some(o) = origine else { return true };
    let hote = o
        .strip_prefix("http://")
        .or_else(|| o.strip_prefix("https://"))
        .unwrap_or("");
    hote_local(hote)
}

/// `localhost`, `127.0.0.1` ou `[::1]`, avec ou sans port.
fn hote_local(hote: &str) -> bool {
    let hote = hote.rsplit_once(':').map_or(hote, |(h, port)| {
        if port.chars().all(|c| c.is_ascii_digit()) {
            h
        } else {
            hote
        }
    });
    matches!(hote, "localhost" | "127.0.0.1" | "[::1]")
}

/// Réponse : statut, type de contenu, corps.
pub type Reponse = (u16, &'static str, Vec<u8>);

/// Aiguille une requête ; `traiter` reçoit le message JSON-RPC et renvoie la réponse, ou
/// `None` pour une notification. Sans le bon `jeton`, rien n'est lu ni traité.
pub fn repondre(
    requete: &Requete,
    jeton: &str,
    traiter: impl FnOnce(&Value) -> Option<Value>,
) -> Reponse {
    let texte = |statut, t: &str| (statut, "text/plain; charset=utf-8", t.as_bytes().to_vec());
    if !origine_acceptee(requete.entete("origin")) {
        return texte(403, "origine refusée");
    }
    // Défense en profondeur contre le « DNS rebinding » : le nom demandé doit être local.
    if !requete.entete("host").is_none_or(hote_local) {
        return texte(403, "hôte refusé");
    }
    if requete.chemin.split('?').next() != Some("/mcp") {
        return texte(404, "Pointo : serveur MCP à l'adresse /mcp");
    }
    if !jeton_de(requete).is_some_and(|j| jeton_valide(j, jeton)) {
        return texte(
            401,
            "jeton d'accès absent ou incorrect pour le fichier ouvert dans Pointo : copiez-le \
             depuis Pointo › Paramètres › Assistants (en-tête Authorization: \
             Bearer …)",
        );
    }
    if requete.methode != "POST" {
        return texte(405, "seul POST est accepté");
    }
    let message: Value = match serde_json::from_slice(&requete.corps) {
        Ok(v) => v,
        Err(_) => {
            let e = json!({"jsonrpc": "2.0", "id": null,
                           "error": {"code": -32700, "message": "JSON illisible"}});
            return (400, "application/json", e.to_string().into_bytes());
        }
    };
    match traiter(&message) {
        Some(v) => (200, "application/json", v.to_string().into_bytes()),
        None => (202, "text/plain; charset=utf-8", Vec::new()),
    }
}

fn ecrire_reponse(flux: &mut impl Write, (statut, type_contenu, corps): Reponse) {
    let raison = match statut {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Method Not Allowed",
    };
    let defi = if statut == 401 {
        "WWW-Authenticate: Bearer realm=\"pointo\"\r\n"
    } else {
        ""
    };
    let _ = write!(
        flux,
        "HTTP/1.1 {statut} {raison}\r\nContent-Type: {type_contenu}\r\nContent-Length: {}\r\n\
         {defi}Connection: close\r\n\r\n",
        corps.len()
    );
    let _ = flux.write_all(&corps);
    let _ = flux.flush();
}

/// Traite un message JSON-RPC reçu par le serveur : lecture sous le verrou de la session ;
/// une modification est appliquée par [`executer_action`], hors du verrou pendant la
/// confirmation de l'utilisateur.
///
/// `jeton` est celui que la requête a présenté : il est comparé à nouveau sous le verrou qui
/// donne accès au fichier, pour qu'un changement de fichier entre-temps ne livre pas les
/// comptes du second avec le jeton du premier.
fn traiter_message(app: &AppHandle, jeton: &str, message: &Value) -> Option<Value> {
    let mcp = app.state::<EtatMcp>();
    if message.get("method").and_then(Value::as_str) == Some("initialize") {
        if let Ok(mut s) = mcp.sauvegardes.lock() {
            s.clear();
        }
    }
    let mode = mcp.mode();
    let etat = app.state::<Etat>();
    let (traitement, chemin) = etat
        .avec(|s| {
            let fichier = s.fichier_mut().ok().filter(|f| {
                let attendu = f.cle_api(NOM_JETON).ok().flatten().unwrap_or_default();
                jeton_valide(jeton, &attendu)
            });
            let chemin = fichier
                .as_ref()
                .and_then(|f| f.chemin().map(Path::to_path_buf));
            Ok((
                pointo_mcp::traiter_avec(
                    fichier,
                    message,
                    pointo_core::date::aujourd_hui(),
                    SOURCE,
                    mode,
                ),
                chemin,
            ))
        })
        .unwrap_or((
            Traitement::Reponse(None, pointo_mcp::Effets::default()),
            None,
        ));
    match traitement {
        Traitement::Reponse(reponse, effets) => {
            if effets.brouillon_ajoute {
                let _ = app.emit("brouillons-modifies", ());
            }
            reponse
        }
        Traitement::Action(demande) => {
            let resultat = executer_action(app, &mcp, &demande, mode, chemin.as_deref());
            Some(pointo_mcp::reponse_action(&demande.id, resultat))
        }
    }
}

/// Montre la modification dans la fenêtre de Pointo et attend « Appliquer » ou « Refuser ».
fn demander_confirmation(app: &AppHandle, mcp: &EtatMcp, resume: &str) -> Result<(), String> {
    let confirmation = ConfirmationMcp {
        numero: mcp.suivant(),
        resume: resume.to_owned(),
    };
    let (envoi, reception) = mpsc::channel();
    mcp.attentes
        .lock()
        .map_err(|e| e.to_string())?
        .insert(confirmation.numero, (confirmation.clone(), envoi));
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
    let _ = app.emit("mcp-confirmation", &confirmation);
    let reponse = reception.recv_timeout(DELAI_CONFIRMATION);
    if let Ok(mut a) = mcp.attentes.lock() {
        a.remove(&confirmation.numero);
    }
    let _ = app.emit("mcp-confirmation-fin", confirmation.numero);
    match reponse {
        Ok(true) => Ok(()),
        Ok(false) => Err(
            "l'utilisateur a refusé cette modification dans Pointo : rien n'a \
                          été modifié"
                .into(),
        ),
        Err(_) => Err(
            "l'utilisateur n'a pas répondu à temps dans la fenêtre de Pointo : rien \
                       n'a été modifié. Demandez-lui s'il veut réessayer."
                .into(),
        ),
    }
}

/// Sauvegarde du fichier avant la première modification de chaque connexion.
fn sauvegarder_avant(f: &pointo_store::Fichier, mcp: &EtatMcp) -> Result<(), String> {
    let Some(chemin) = f.chemin().map(Path::to_path_buf) else {
        return Ok(()); // fichier de démonstration, en mémoire
    };
    // Un verrou empoisonné (panique pendant une sauvegarde) ne doit pas bloquer toutes les
    // actions jusqu'au redémarrage.
    let mut faites = mcp
        .sauvegardes
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if faites.contains(&chemin) {
        return Ok(());
    }
    let dossier = pointo_store::sauvegarde::dossier_sauvegardes(&chemin);
    f.sauvegarder(&dossier)
        .map_err(|e| format!("sauvegarde avant modification impossible : {e}"))?;
    faites.insert(chemin);
    Ok(())
}

/// Confirme si besoin, puis applique une action vérifiée : sauvegarde, un seul lot, journal
/// d'audit. Renvoie ce que le modèle apprend.
fn executer_action(
    app: &AppHandle,
    mcp: &EtatMcp,
    demande: &DemandeAction,
    mode: ModeEcriture,
    chemin: Option<&Path>,
) -> Result<Value, String> {
    if mode == ModeEcriture::Confirmation {
        demander_confirmation(app, mcp, &demande.preparee.resume)?;
    }
    let etat = app.state::<Etat>();
    let (resume, appliquee) = etat.avec(|s| {
        let f = s.fichier_mut()?;
        if f.chemin() != chemin {
            return Err(
                "le fichier ouvert dans Pointo a changé entre-temps : rien n'a été \
                        modifié"
                    .into(),
            );
        }
        // Vérifiée à nouveau : le registre a pu changer pendant la confirmation.
        let preparee = actions::preparer(f, &demande.nom, &demande.arguments, None)?;
        sauvegarder_avant(f, mcp)?;
        let appliquee = actions::appliquer(f, &preparee.action, None)?;
        Ok((preparee.resume, appliquee))
    })?;
    let numero = mcp.suivant();
    if let Ok(mut a) = mcp.annulables.lock() {
        a.push((
            numero,
            chemin.map(Path::to_path_buf),
            appliquee.annulation.clone(),
        ));
        let trop = a.len().saturating_sub(ANNULABLES_MAX);
        a.drain(..trop);
    }
    let _ = app.emit(
        "mcp-action",
        ActionMcp {
            numero,
            message: resume,
        },
    );
    Ok(json!({
        "statut": "appliquée (l'utilisateur peut l'annuler dans Pointo)",
        "message": appliquee.message,
        "operation_id": appliquee.operation_id,
    }))
}

/// Délai laissé à un programme pour envoyer **toute** sa requête, puis pour lire la réponse.
const DELAI_ECHANGE: Duration = Duration::from_secs(10);

/// Lecture d'une connexion avec une heure limite commune à toutes les lectures. Un délai par
/// lecture ne suffit pas : un programme qui envoie un octet toutes les 9 secondes occuperait
/// le serveur sans fin.
struct LectureLimitee<'a> {
    flux: &'a TcpStream,
    fin: Instant,
}

impl Read for LectureLimitee<'_> {
    fn read(&mut self, tampon: &mut [u8]) -> std::io::Result<usize> {
        let reste = self.fin.saturating_duration_since(Instant::now());
        if reste.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.flux.set_read_timeout(Some(reste))?;
        self.flux.read(tampon)
    }
}

fn servir(app: &AppHandle, refus: &RefusMcp, mut flux: TcpStream) {
    let _ = flux.set_write_timeout(Some(DELAI_ECHANGE));
    let requete = lire_requete(&mut LectureLimitee {
        flux: &flux,
        fin: Instant::now() + DELAI_ECHANGE,
    });
    // Le jeton est lu une fois la requête reçue : c'est celui du fichier ouvert maintenant, pas
    // celui du fichier ouvert au moment de la connexion.
    let reponse = match requete {
        Ok(requete) => {
            let attendu = jeton_du_fichier(&app.state::<Etat>()).unwrap_or_default();
            repondre(&requete, &attendu, |message| {
                traiter_message(app, &attendu, message)
            })
        }
        Err(e) => (400, "text/plain; charset=utf-8", e.into_bytes()),
    };
    if reponse.0 == 401 {
        if let Ok(mut r) = refus.lock() {
            r.0 += 1;
            r.1 = Some(
                jiff::ZonedDateTime::now()
                    .strftime("%d/%m à %H:%M")
                    .to_string(),
            );
        }
    }
    ecrire_reponse(&mut flux, reponse);
}

fn demarrer(app: &AppHandle, port: u16, refus: Arc<RefusMcp>) -> Result<Serveur, String> {
    let ecoute = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("le port {port} est indisponible ({e})"))?;
    ecoute.set_nonblocking(true).map_err(|e| e.to_string())?;
    let arret = Arc::new(AtomicBool::new(false));
    let drapeau = arret.clone();
    let app = app.clone();
    let fil = std::thread::spawn(move || {
        while !drapeau.load(Ordering::Relaxed) {
            match ecoute.accept() {
                Ok((flux, _)) => {
                    let _ = flux.set_nonblocking(false);
                    servir(&app, &refus, flux);
                }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    });
    Ok(Serveur { arret, fil, port })
}

/// Applique les réglages : arrête le serveur en marche, puis le relance s'il est actif.
fn appliquer(app: &AppHandle, etat: &EtatMcp, reglages: &ReglagesMcp) {
    if let Some(s) = etat.serveur.lock().ok().and_then(|mut s| s.take()) {
        s.arret.store(true, Ordering::Relaxed);
        let _ = s.fil.join();
    }
    let mut erreur = None;
    if reglages.actif {
        match demarrer(app, reglages.port, etat.refus.clone()) {
            Ok(s) => {
                if let Ok(mut place) = etat.serveur.lock() {
                    *place = Some(s);
                }
            }
            Err(e) => erreur = Some(e),
        }
    }
    if let Ok(mut place) = etat.erreur.lock() {
        *place = erreur;
    }
}

/// Au lancement de Pointo.
pub fn brancher(app: &tauri::App) {
    let etat = app.state::<EtatMcp>();
    let reglages = lire_reglages(etat.chemin.as_deref());
    appliquer(app.handle(), &etat, &reglages);
}

#[derive(Serialize)]
pub struct VueMcp {
    reglages: ReglagesMcp,
    en_marche: bool,
    erreur: Option<String>,
    /// Chemin de Pointo.exe, pour la configuration de Claude Desktop.
    executable: String,
    /// Arguments de la ligne de commande du pont (`--mcp`, et le port s'il a changé).
    arguments: Vec<String>,
    claude_desktop: EtatClaudeDesktop,
    /// Requêtes refusées (jeton absent ou faux) depuis le lancement de Pointo.
    refus: u64,
    /// Date et heure de la dernière, « 05/12 à 17:02 ».
    dernier_refus: Option<String>,
    /// Jeton du fichier ouvert (créé à la première ouverture de la carte) ; `None` sans
    /// fichier, ou si le fichier, en lecture seule, n'en a pas encore.
    jeton: Option<String>,
    /// Nom du fichier ouvert, auquel le jeton est rattaché.
    fichier: Option<String>,
    /// Pourquoi il n'y a pas de jeton.
    jeton_absent: Option<String>,
}

fn executable() -> String {
    std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
}

fn arguments_pont(port: u16) -> Vec<String> {
    let mut a = vec!["--mcp".to_owned()];
    if port != PORT_DEFAUT {
        a.extend(["--port".to_owned(), port.to_string()]);
    }
    a
}

fn vue(etat: &EtatMcp, comptes: &Etat) -> VueMcp {
    let reglages = lire_reglages(etat.chemin.as_deref());
    let executable = executable();
    let (refus, dernier_refus) = etat.refus.lock().map(|r| r.clone()).unwrap_or_default();
    let (jeton, jeton_absent) = match assurer_jeton(comptes) {
        Ok(j) => (Some(j), None),
        Err(e) => (None, Some(e)),
    };
    let fichier = comptes
        .avec(|s| Ok(s.etat()))
        .ok()
        .filter(|e| e.ouvert)
        .map(|e| e.nom);
    VueMcp {
        refus,
        dernier_refus,
        arguments: arguments_pont(reglages.port),
        claude_desktop: claude_desktop::etat(&executable, jeton.as_deref()),
        jeton,
        fichier,
        jeton_absent,
        reglages,
        en_marche: etat.serveur.lock().map(|s| s.is_some()).unwrap_or(false),
        erreur: etat.erreur.lock().ok().and_then(|e| e.clone()),
        executable,
    }
}

#[tauri::command(async)]
pub fn reglages_mcp(etat: tauri::State<'_, EtatMcp>, comptes: tauri::State<'_, Etat>) -> VueMcp {
    vue(&etat, &comptes)
}

#[tauri::command(async)]
pub fn enregistrer_reglages_mcp(
    app: AppHandle,
    etat: tauri::State<'_, EtatMcp>,
    comptes: tauri::State<'_, Etat>,
    reglages: ReglagesMcp,
) -> Resultat<VueMcp> {
    ecrire_reglages(&etat, &reglages)?;
    let port_change = lire_port_en_marche(&etat) != Some(reglages.port);
    let en_marche = lire_port_en_marche(&etat).is_some();
    if port_change || reglages.actif != en_marche {
        appliquer(&app, &etat, &reglages);
    }
    // Claude Desktop lance le pont avec le port : sa configuration suit (jeton inchangé).
    let executable = executable();
    if claude_desktop::etat(&executable, None).connecte {
        claude_desktop::connecter(&executable, &arguments_pont(reglages.port), None)?;
    }
    Ok(vue(&etat, &comptes))
}

fn ecrire_reglages(etat: &EtatMcp, reglages: &ReglagesMcp) -> Resultat<()> {
    let chemin = etat
        .chemin
        .as_deref()
        .ok_or("dossier de données introuvable")?;
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let texte = serde_json::to_string_pretty(reglages).map_err(|e| e.to_string())?;
    crate::session::ecrire_sans_risque(chemin, texte.as_bytes()).map_err(|e| e.to_string())
}

fn lire_port_en_marche(etat: &EtatMcp) -> Option<u16> {
    etat.serveur
        .lock()
        .ok()
        .and_then(|s| s.as_ref().map(|s| s.port))
}

/// Bouton « Connecter Claude Desktop » : active le serveur et écrit la configuration de
/// Claude Desktop.
#[tauri::command(async)]
pub fn connecter_claude_desktop(
    app: AppHandle,
    etat: tauri::State<'_, EtatMcp>,
    comptes: tauri::State<'_, Etat>,
) -> Resultat<VueMcp> {
    let jeton = assurer_jeton(&comptes).map_err(|e| {
        format!("ouvrez d'abord le fichier de comptes à relier à Claude Desktop ({e})")
    })?;
    let mut reglages = lire_reglages(etat.chemin.as_deref());
    claude_desktop::connecter(&executable(), &arguments_pont(reglages.port), Some(&jeton))?;
    if !reglages.actif || lire_port_en_marche(&etat).is_none() {
        reglages.actif = true;
        ecrire_reglages(&etat, &reglages)?;
        appliquer(&app, &etat, &reglages);
    }
    Ok(vue(&etat, &comptes))
}

/// Bouton « Régénérer » : un nouveau jeton remplace l'ancien dans le fichier ouvert, refusé dès
/// maintenant. Si Claude Desktop était relié à ce fichier, sa configuration reçoit le nouveau
/// (effectif à son prochain démarrage) ; LM Studio doit le recevoir à la main.
#[tauri::command(async)]
pub fn regenerer_jeton_mcp(
    etat: tauri::State<'_, EtatMcp>,
    comptes: tauri::State<'_, Etat>,
) -> Resultat<VueMcp> {
    let ancien = jeton_du_fichier(&comptes);
    let jeton = nouveau_jeton()?;
    comptes.avec(|s| {
        s.fichier_mut()?
            .ecrire_cle_api(NOM_JETON, Some(&jeton))
            .map_err(|e| format!("jeton impossible à enregistrer dans le fichier ({e})"))
    })?;
    let executable = executable();
    if claude_desktop::etat(&executable, ancien.as_deref()).jeton_a_jour {
        let port = lire_reglages(etat.chemin.as_deref()).port;
        claude_desktop::connecter(&executable, &arguments_pont(port), Some(&jeton))?;
    }
    Ok(vue(&etat, &comptes))
}

/// Retire Pointo de la configuration de Claude Desktop.
#[tauri::command(async)]
pub fn deconnecter_claude_desktop(
    etat: tauri::State<'_, EtatMcp>,
    comptes: tauri::State<'_, Etat>,
) -> Resultat<VueMcp> {
    claude_desktop::deconnecter()?;
    Ok(vue(&etat, &comptes))
}

/// Confirmations en attente (fenêtre ouverte après l'annonce, par exemple).
#[tauri::command(async)]
pub fn confirmations_mcp(etat: tauri::State<'_, EtatMcp>) -> Vec<ConfirmationMcp> {
    let mut v: Vec<_> = etat
        .attentes
        .lock()
        .map(|a| a.values().map(|(c, _)| c.clone()).collect())
        .unwrap_or_default();
    v.sort_by_key(|c| c.numero);
    v
}

/// Réponse de l'utilisateur à une modification demandée par l'assistant.
#[tauri::command(async)]
pub fn repondre_confirmation_mcp(
    etat: tauri::State<'_, EtatMcp>,
    numero: u64,
    accepte: bool,
) -> Resultat<()> {
    let attente = etat
        .attentes
        .lock()
        .map_err(|e| e.to_string())?
        .remove(&numero);
    match attente {
        Some((_, envoi)) => envoi
            .send(accepte)
            .map_err(|_| "la demande n'attend plus de réponse".into()),
        None => Err("cette demande a expiré : l'assistant a déjà été prévenu".into()),
    }
}

/// Défait une modification faite par l'assistant, si rien n'a changé depuis.
#[tauri::command(async)]
pub fn annuler_action_mcp(
    comptes: tauri::State<'_, Etat>,
    etat: tauri::State<'_, EtatMcp>,
    numero: u64,
) -> Resultat<String> {
    let annulation = etat
        .annulables
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .find(|(n, _, _)| *n == numero)
        .map(|(_, c, a)| (c.clone(), a.clone()))
        .ok_or("cette modification n'est plus annulable ici (utilisez Ctrl+Z)")?;
    let (chemin, annulation) = annulation;
    let message = comptes.avec(|s| {
        let f = s.fichier_mut()?;
        if f.chemin() != chemin.as_deref() {
            return Err(
                "cette modification a été faite dans un autre fichier : rien n'a été \
                        annulé"
                    .into(),
            );
        }
        actions::annuler(f, &annulation)
    })?;
    if let Ok(mut a) = etat.annulables.lock() {
        a.retain(|(n, _, _)| *n != numero);
    }
    Ok(message)
}

// --- Pont stdio (Pointo.exe --mcp) ------------------------------------------------------------

fn transmettre(port: u16, jeton: &str, message: &str) -> Result<(u16, String), String> {
    let mut flux = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    // Laisse le temps à l'utilisateur de confirmer une modification dans Pointo.
    let _ = flux.set_read_timeout(Some(Duration::from_secs(120)));
    write!(
        flux,
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n\
         Authorization: Bearer {jeton}\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{message}",
        message.len()
    )
    .map_err(|e| e.to_string())?;
    let mut brut = Vec::new();
    flux.read_to_end(&mut brut).map_err(|e| e.to_string())?;
    let texte = String::from_utf8_lossy(&brut);
    let (tete, corps) = texte
        .split_once("\r\n\r\n")
        .ok_or("réponse HTTP invalide")?;
    let statut = tete
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or("réponse HTTP invalide")?;
    Ok((statut, corps.to_owned()))
}

/// Réglages lus par le pont, qui tourne sans Tauri : même dossier que `app_data_dir`.
fn reglages_du_pont() -> ReglagesMcp {
    let dossier = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    lire_reglages(
        dossier
            .map(|d| d.join("fr.pointo.app").join("mcp.json"))
            .as_deref(),
    )
}

/// Ouvre la fenêtre de Pointo (le pont tourne sans fenêtre). Un Pointo déjà ouvert reçoit
/// simplement le lancement (instance unique).
fn lancer_pointo() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let mut commande = std::process::Command::new(exe);
    commande
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        // Hors du « job » de Claude Desktop si possible : Pointo reste ouvert quand il se ferme.
        commande.creation_flags(
            DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB,
        );
        if commande.spawn().is_ok() {
            return true;
        }
        commande.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    commande.spawn().is_ok()
}

const JETON_REFUSE: &str = "Pointo a refusé l'accès : le fichier de comptes ouvert dans Pointo \
                            n'est pas celui relié à Claude Desktop, ou il n'est pas encore \
                            déverrouillé. Demandez à l'utilisateur d'ouvrir le bon fichier, ou, \
                            dans Pointo › Paramètres › Assistants, de \
                            cliquer « Connecter Claude Desktop » puis de redémarrer Claude Desktop.";

/// Jeton que Claude Desktop passe au pont (écrit dans sa configuration par Pointo).
fn jeton_du_pont() -> String {
    std::env::var(VARIABLE_JETON).unwrap_or_default()
}

const POINTO_INJOIGNABLE: &str = "Pointo n'est pas ouvert, ou son serveur MCP est désactivé \
                                  (Pointo › Paramètres › Assistants). Demandez à l'utilisateur \
                                  d'ouvrir Pointo sur son fichier de comptes, puis réessayez.";

/// Réponse du pont quand Pointo ne répond pas : la présentation et la liste des outils sont
/// données sur place (Claude Desktop les demande à son démarrage, sans qu'il faille ouvrir
/// Pointo) ; un appel d'outil ouvre Pointo puis lui est transmis.
fn sans_pointo(port: u16, message: &Value, ligne: &str) -> Option<String> {
    let methode = message.get("method").and_then(Value::as_str).unwrap_or("");
    let id = message.get("id").cloned();
    if methode == "tools/call" {
        if lancer_pointo() {
            // Pointo s'ouvre : on attend son serveur (au plus 40 s).
            for _ in 0..80 {
                std::thread::sleep(Duration::from_millis(500));
                // 401 : Pointo est ouvert mais le fichier pas encore (mot de passe à saisir).
                if let Ok(r) = transmettre(port, &jeton_du_pont(), ligne) {
                    if r.0 != 401 {
                        return reponse_du_serveur(id, r);
                    }
                }
            }
        }
        return id
            .map(|id| pointo_mcp::reponse_action(&id, Err(POINTO_INJOIGNABLE.into())).to_string());
    }
    let (reponse, _) = match pointo_mcp::traiter_avec(
        None,
        message,
        pointo_core::date::aujourd_hui(),
        SOURCE,
        reglages_du_pont().mode,
    ) {
        Traitement::Reponse(r, e) => (r, e),
        Traitement::Action(_) => (None, pointo_mcp::Effets::default()),
    };
    reponse.map(|r| r.to_string())
}

fn reponse_du_serveur(id: Option<Value>, (statut, corps): (u16, String)) -> Option<String> {
    match statut {
        200 => Some(corps),
        202 => None,
        401 => id.map(|id| {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32001,
                   "message": JETON_REFUSE}})
            .to_string()
        }),
        _ => id.map(|id| {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000,
                   "message": format!("Pointo a répondu {statut} : {corps}")}})
            .to_string()
        }),
    }
}

/// Relaie chaque message reçu sur l'entrée standard (une ligne JSON) vers Pointo, et écrit
/// sa réponse sur la sortie standard. Renvoie le code de sortie du processus.
pub fn pont(port: u16) -> i32 {
    let jeton = jeton_du_pont();
    let entree = std::io::stdin();
    let mut sortie = std::io::stdout();
    for ligne in entree.lock().lines() {
        let Ok(ligne) = ligne else { break };
        let ligne = ligne.trim();
        if ligne.is_empty() {
            continue;
        }
        let message = match serde_json::from_str::<Value>(ligne) {
            Ok(v) => v,
            Err(_) => {
                let e = json!({"jsonrpc": "2.0", "id": null,
                               "error": {"code": -32700, "message": "JSON illisible"}});
                let _ = writeln!(sortie, "{e}").and_then(|_| sortie.flush());
                continue;
            }
        };
        let id = message.get("id").cloned();
        let reponse = match transmettre(port, &jeton, ligne) {
            Ok(r) => reponse_du_serveur(id, r),
            Err(_) => sans_pointo(port, &message, ligne),
        };
        if let Some(r) = reponse {
            // Une réponse par ligne : on la réécrit sans retour à la ligne interne.
            let r = serde_json::from_str::<Value>(&r).map_or(r, |v| v.to_string());
            if writeln!(sortie, "{r}")
                .and_then(|_| sortie.flush())
                .is_err()
            {
                break;
            }
        }
    }
    0
}

/// `--mcp [--port N]` sur la ligne de commande : port à utiliser par le pont.
pub fn port_du_pont(arguments: &[String]) -> Option<u16> {
    let i = arguments.iter().position(|a| a == "--mcp")?;
    let port = arguments
        .iter()
        .skip(i)
        .position(|a| a == "--port")
        .and_then(|j| arguments.get(i + j + 1))
        .and_then(|p| p.parse().ok());
    Some(port.unwrap_or(PORT_DEFAUT))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requete(brut: &str) -> Requete {
        lire_requete(&mut brut.as_bytes()).unwrap()
    }

    const JETON: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn post_avec(corps: &str, origine: Option<&str>, autorisation: Option<&str>) -> String {
        let origine = origine
            .map(|o| format!("Origin: {o}\r\n"))
            .unwrap_or_default();
        let autorisation = autorisation
            .map(|a| format!("Authorization: {a}\r\n"))
            .unwrap_or_default();
        format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\n{origine}{autorisation}Content-Length: {}\r\n\r\n{corps}",
            corps.len()
        )
    }

    fn post(corps: &str, origine: Option<&str>) -> String {
        post_avec(corps, origine, Some(&format!("Bearer {JETON}")))
    }

    fn repondre_t(r: &Requete, traiter: impl FnOnce(&Value) -> Option<Value>) -> Reponse {
        repondre(r, JETON, traiter)
    }

    #[test]
    fn jeton_exige() {
        let echo = |v: &Value| Some(json!({"recu": v}));
        let statut = |autorisation: Option<&str>| {
            repondre_t(&requete(&post_avec("{}", None, autorisation)), echo).0
        };
        assert_eq!(statut(None), 401);
        assert_eq!(statut(Some("Bearer ")), 401);
        assert_eq!(statut(Some(&format!("Bearer {}", &JETON[1..]))), 401);
        assert_eq!(statut(Some(&format!("Bearer {}0", &JETON[1..]))), 401);
        assert_eq!(statut(Some(&format!("Basic {JETON}"))), 401);
        assert_eq!(statut(Some(&format!("bearer {JETON}"))), 200);
        // Un serveur sans jeton connu refuse tout.
        let r = requete(&post_avec("{}", None, Some("Bearer ")));
        assert_eq!(repondre(&r, "", echo).0, 401);
        // Le message n'est jamais traité sans le bon jeton.
        let r = requete(&post_avec("{}", None, None));
        repondre(&r, JETON, |_| panic!("message traité sans jeton"));
    }

    #[test]
    fn jetons_tires_au_hasard() {
        let a = nouveau_jeton().unwrap();
        let b = nouveau_jeton().unwrap();
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
        assert!(jeton_valide(&a, &a) && !jeton_valide(&a, &b) && !jeton_valide("", ""));
    }

    /// Audit de sécurité (0.2.30) : un programme du PC qui envoie sa requête au compte-gouttes
    /// ne bloque plus le serveur au-delà du délai, même si chaque octet arrive « à temps ».
    #[test]
    fn requete_au_compte_gouttes_abandonnee() {
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = ecoute.local_addr().unwrap();
        let client = std::thread::spawn(move || {
            let mut f = TcpStream::connect(adresse).unwrap();
            while f.write_all(b"P").is_ok() {
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let (flux, _) = ecoute.accept().unwrap();
        let debut = Instant::now();
        let r = lire_requete(&mut LectureLimitee {
            flux: &flux,
            fin: debut + Duration::from_millis(200),
        });
        assert!(r.is_err());
        assert!(debut.elapsed() < Duration::from_secs(5));
        drop(flux);
        client.join().unwrap();
    }

    #[test]
    fn requete_lue_avec_son_corps() {
        let r = requete(&post(r#"{"a":1}"#, None));
        assert_eq!((r.methode.as_str(), r.chemin.as_str()), ("POST", "/mcp"));
        assert_eq!(r.corps, br#"{"a":1}"#);
        assert!(lire_requete(&mut "".as_bytes()).is_err());
    }

    #[test]
    fn aiguillage_et_protections() {
        let echo = |v: &Value| Some(json!({"recu": v}));
        let r = repondre_t(&requete(&post(r#"{"id":1}"#, None)), echo);
        assert_eq!(r.0, 200);
        assert_eq!(r.1, "application/json");
        // Notification : 202 sans corps.
        assert_eq!(repondre_t(&requete(&post("{}", None)), |_| None).0, 202);
        // Origines.
        let local = repondre_t(&requete(&post("{}", Some("http://localhost:5173"))), echo);
        assert_eq!(local.0, 200);
        let page = repondre_t(&requete(&post("{}", Some("https://exemple.com"))), echo);
        assert_eq!(page.0, 403);
        let piege = repondre_t(
            &requete(&post("{}", Some("http://localhost.exemple.com"))),
            echo,
        );
        assert_eq!(piege.0, 403);
        // Mauvais chemin, mauvaise méthode, JSON illisible.
        assert_eq!(repondre_t(&requete("GET / HTTP/1.1\r\n\r\n"), echo).0, 404);
        assert_eq!(
            repondre_t(
                &requete(&format!(
                    "GET /mcp HTTP/1.1\r\nAuthorization: Bearer {JETON}\r\n\r\n"
                )),
                echo
            )
            .0,
            405
        );
        assert_eq!(
            repondre_t(&requete(&post("pas du json", None)), echo).0,
            400
        );
    }

    #[test]
    fn port_lu_sur_la_ligne_de_commande() {
        let a = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(port_du_pont(&a(&["pointo"])), None);
        assert_eq!(port_du_pont(&a(&["pointo", "--mcp"])), Some(PORT_DEFAUT));
        assert_eq!(
            port_du_pont(&a(&["pointo", "--mcp", "--port", "9000"])),
            Some(9000)
        );
    }

    #[test]
    fn sans_pointo_le_pont_se_presente_seul() {
        // Port fermé : Claude Desktop qui démarre reçoit quand même la présentation et les outils.
        let port = TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {}});
        let r: Value =
            serde_json::from_str(&sans_pointo(port, &init, &init.to_string()).unwrap()).unwrap();
        assert_eq!(r["result"]["serverInfo"]["name"], "pointo");
        let liste = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
        let r: Value =
            serde_json::from_str(&sans_pointo(port, &liste, &liste.to_string()).unwrap()).unwrap();
        assert!(r["result"]["tools"].as_array().unwrap().len() >= 6);
        // Une notification n'attend pas de réponse.
        let notif = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert_eq!(sans_pointo(port, &notif, &notif.to_string()), None);
        assert_eq!(arguments_pont(PORT_DEFAUT), vec!["--mcp".to_owned()]);
        assert_eq!(arguments_pont(9000), ["--mcp", "--port", "9000"]);
    }

    #[test]
    fn pont_et_serveur_se_parlent() {
        // Serveur de test qui répond comme Pointo à une seule requête.
        let ecoute = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = ecoute.local_addr().unwrap().port();
        let fil = std::thread::spawn(move || {
            let (mut flux, _) = ecoute.accept().unwrap();
            let r = lire_requete(&mut flux).unwrap();
            let rep = repondre(&r, JETON, |v| {
                Some(json!({"jsonrpc": "2.0", "id": v["id"], "result": {}}))
            });
            ecrire_reponse(&mut flux, rep);
        });
        let (statut, corps) =
            transmettre(port, JETON, r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#).unwrap();
        fil.join().unwrap();
        assert_eq!(statut, 200);
        assert_eq!(serde_json::from_str::<Value>(&corps).unwrap()["id"], 5);
    }
}

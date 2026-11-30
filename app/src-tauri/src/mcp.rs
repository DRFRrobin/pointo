//! Serveur MCP de Pointo (2.5, F-64, F-65) : transport des messages traités par `pointo-mcp`.
//!
//! - **HTTP local** : quand l'option est cochée, Pointo écoute sur `127.0.0.1` (port 7311 par
//!   défaut) et répond aux requêtes `POST /mcp` (transport « HTTP streamable » de MCP, réponses
//!   JSON simples). Seules les connexions de ce PC sont acceptées, et une page web ne peut pas
//!   s'y adresser (contrôle de l'en-tête `Origin`). LM Studio s'y branche par son adresse.
//! - **Pont stdio** : `Pointo.exe --mcp` relaie l'entrée et la sortie standard vers ce serveur ;
//!   c'est la forme qu'attend Claude Desktop. Le pont ne tourne que si Pointo est ouvert.

use std::io::{BufRead, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::session::{Etat, Resultat};

pub const PORT_DEFAUT: u16 = 7311;
const TAILLE_MAX: usize = 1 << 20;
const SOURCE: &str = "assistant (MCP)";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReglagesMcp {
    pub actif: bool,
    pub port: u16,
}

impl Default for ReglagesMcp {
    fn default() -> Self {
        ReglagesMcp {
            actif: false,
            port: PORT_DEFAUT,
        }
    }
}

struct Serveur {
    arret: Arc<AtomicBool>,
    fil: JoinHandle<()>,
}

/// Réglages (`mcp.json` dans le dossier de données) et serveur en marche.
pub struct EtatMcp {
    pub chemin: Option<PathBuf>,
    serveur: Mutex<Option<Serveur>>,
    erreur: Mutex<Option<String>>,
}

impl EtatMcp {
    pub fn nouveau(chemin: Option<PathBuf>) -> Self {
        EtatMcp {
            chemin,
            serveur: Mutex::new(None),
            erreur: Mutex::new(None),
        }
    }
}

fn lire_reglages(chemin: Option<&std::path::Path>) -> ReglagesMcp {
    chemin
        .and_then(|c| std::fs::read_to_string(c).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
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
    let mut lecteur = std::io::BufReader::new(flux);
    let mut ligne = String::new();
    lecteur.read_line(&mut ligne).map_err(|e| e.to_string())?;
    let mut morceaux = ligne.split_whitespace();
    let methode = morceaux.next().ok_or("requête vide")?.to_owned();
    let chemin = morceaux.next().ok_or("chemin manquant")?.to_owned();
    let mut entetes = Vec::new();
    let mut taille_entetes = ligne.len();
    loop {
        let mut l = String::new();
        let n = lecteur.read_line(&mut l).map_err(|e| e.to_string())?;
        taille_entetes += n;
        if n == 0 || taille_entetes > 32 * 1024 {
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
/// `None` pour une notification.
pub fn repondre(requete: &Requete, traiter: impl FnOnce(&Value) -> Option<Value>) -> Reponse {
    let texte = |statut, t: &str| (statut, "text/plain; charset=utf-8", t.as_bytes().to_vec());
    if !origine_acceptee(requete.entete("origin")) {
        return texte(403, "origine refusée");
    }
    if requete.chemin.split('?').next() != Some("/mcp") {
        return texte(404, "Pointo : serveur MCP à l'adresse /mcp");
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
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Method Not Allowed",
    };
    let _ = write!(
        flux,
        "HTTP/1.1 {statut} {raison}\r\nContent-Type: {type_contenu}\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n",
        corps.len()
    );
    let _ = flux.write_all(&corps);
    let _ = flux.flush();
}

fn servir(app: &AppHandle, mut flux: TcpStream) {
    let _ = flux.set_read_timeout(Some(Duration::from_secs(10)));
    let reponse = match lire_requete(&mut flux) {
        Ok(requete) => repondre(&requete, |message| {
            let etat = app.state::<Etat>();
            let (reponse, effets) = etat
                .avec(|s| {
                    let fichier = s.fichier_mut().ok();
                    Ok(pointo_mcp::traiter(
                        fichier,
                        message,
                        pointo_core::date::aujourd_hui(),
                        SOURCE,
                    ))
                })
                .unwrap_or((None, pointo_mcp::Effets::default()));
            if effets.brouillon_ajoute {
                let _ = app.emit("brouillons-modifies", ());
            }
            reponse
        }),
        Err(e) => (400, "text/plain; charset=utf-8", e.into_bytes()),
    };
    ecrire_reponse(&mut flux, reponse);
}

fn demarrer(app: &AppHandle, port: u16) -> Result<Serveur, String> {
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
                    servir(&app, flux);
                }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    });
    Ok(Serveur { arret, fil })
}

/// Applique les réglages : arrête le serveur en marche, puis le relance s'il est actif.
fn appliquer(app: &AppHandle, etat: &EtatMcp, reglages: &ReglagesMcp) {
    if let Some(s) = etat.serveur.lock().ok().and_then(|mut s| s.take()) {
        s.arret.store(true, Ordering::Relaxed);
        let _ = s.fil.join();
    }
    let mut erreur = None;
    if reglages.actif {
        match demarrer(app, reglages.port) {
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
}

fn vue(etat: &EtatMcp) -> VueMcp {
    VueMcp {
        reglages: lire_reglages(etat.chemin.as_deref()),
        en_marche: etat.serveur.lock().map(|s| s.is_some()).unwrap_or(false),
        erreur: etat.erreur.lock().ok().and_then(|e| e.clone()),
        executable: std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
    }
}

#[tauri::command]
pub fn reglages_mcp(etat: tauri::State<'_, EtatMcp>) -> VueMcp {
    vue(&etat)
}

#[tauri::command]
pub fn enregistrer_reglages_mcp(
    app: AppHandle,
    etat: tauri::State<'_, EtatMcp>,
    reglages: ReglagesMcp,
) -> Resultat<VueMcp> {
    let chemin = etat
        .chemin
        .as_deref()
        .ok_or("dossier de données introuvable")?;
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let texte = serde_json::to_string_pretty(&reglages).map_err(|e| e.to_string())?;
    std::fs::write(chemin, texte).map_err(|e| e.to_string())?;
    appliquer(&app, &etat, &reglages);
    Ok(vue(&etat))
}

// --- Pont stdio (Pointo.exe --mcp) ------------------------------------------------------------

fn transmettre(port: u16, message: &str) -> Result<(u16, String), String> {
    let mut flux = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    let _ = flux.set_read_timeout(Some(Duration::from_secs(120)));
    write!(
        flux,
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\nContent-Length: {}\r\n\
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

/// Relaie chaque message reçu sur l'entrée standard (une ligne JSON) vers Pointo, et écrit
/// sa réponse sur la sortie standard. Renvoie le code de sortie du processus.
pub fn pont(port: u16) -> i32 {
    let entree = std::io::stdin();
    let mut sortie = std::io::stdout();
    for ligne in entree.lock().lines() {
        let Ok(ligne) = ligne else { break };
        let ligne = ligne.trim();
        if ligne.is_empty() {
            continue;
        }
        let id = serde_json::from_str::<Value>(ligne)
            .ok()
            .and_then(|v| v.get("id").cloned());
        let reponse = match transmettre(port, ligne) {
            Ok((200, corps)) => Some(corps),
            Ok((202, _)) => None,
            Ok((statut, corps)) => id.map(|id| {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000,
                       "message": format!("Pointo a répondu {statut} : {corps}")}})
                .to_string()
            }),
            Err(_) => id.map(|id| {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000,
                       "message": "Pointo n'est pas ouvert, ou son serveur MCP est désactivé \
                                   (Paramètres > Assistants)."}})
                .to_string()
            }),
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

    fn post(corps: &str, origine: Option<&str>) -> String {
        let origine = origine
            .map(|o| format!("Origin: {o}\r\n"))
            .unwrap_or_default();
        format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\n{origine}Content-Length: {}\r\n\r\n{corps}",
            corps.len()
        )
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
        let r = repondre(&requete(&post(r#"{"id":1}"#, None)), echo);
        assert_eq!(r.0, 200);
        assert_eq!(r.1, "application/json");
        // Notification : 202 sans corps.
        assert_eq!(repondre(&requete(&post("{}", None)), |_| None).0, 202);
        // Origines.
        let local = repondre(&requete(&post("{}", Some("http://localhost:5173"))), echo);
        assert_eq!(local.0, 200);
        let page = repondre(&requete(&post("{}", Some("https://exemple.com"))), echo);
        assert_eq!(page.0, 403);
        let piege = repondre(
            &requete(&post("{}", Some("http://localhost.exemple.com"))),
            echo,
        );
        assert_eq!(piege.0, 403);
        // Mauvais chemin, mauvaise méthode, JSON illisible.
        assert_eq!(repondre(&requete("GET / HTTP/1.1\r\n\r\n"), echo).0, 404);
        assert_eq!(repondre(&requete("GET /mcp HTTP/1.1\r\n\r\n"), echo).0, 405);
        assert_eq!(repondre(&requete(&post("pas du json", None)), echo).0, 400);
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
    fn pont_et_serveur_se_parlent() {
        // Serveur de test qui répond comme Pointo à une seule requête.
        let ecoute = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = ecoute.local_addr().unwrap().port();
        let fil = std::thread::spawn(move || {
            let (mut flux, _) = ecoute.accept().unwrap();
            let r = lire_requete(&mut flux).unwrap();
            let rep = repondre(&r, |v| {
                Some(json!({"jsonrpc": "2.0", "id": v["id"], "result": {}}))
            });
            ecrire_reponse(&mut flux, rep);
        });
        let (statut, corps) =
            transmettre(port, r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#).unwrap();
        fil.join().unwrap();
        assert_eq!(statut, 200);
        assert_eq!(serde_json::from_str::<Value>(&corps).unwrap()["id"], 5);
    }
}

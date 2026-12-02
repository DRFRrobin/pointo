//! Envoi de photos de tickets depuis un téléphone (QR code ou code à taper).
//!
//! Pointo tire un code, publie une annonce chiffrée dans la boîte aux lettres (ntfy) puis s'y
//! abonne le temps de la session. Chaque photo déposée par le téléphone est téléchargée,
//! déchiffrée et vérifiée par `pointo-telephone`, puis rangée dans la file des tickets reçus
//! (`tickets-recus` dans le dossier de données) : le registre la propose ensuite à la
//! validation, comme une photo choisie sur le PC. Aucun port du PC n'est ouvert.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pointo_telephone::ntfy::{self, Ligne};
use pointo_telephone::{file, Session, DUREE_SECONDES, PHOTOS_MAX, TAILLE_MAX};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::session::Resultat;

const EVENEMENT: &str = "envoi-telephone";
/// Sans rien recevoir du flux pendant ce temps (ntfy envoie un signe de vie toutes les 45 s),
/// la connexion est relancée.
const SILENCE_MAX: Duration = Duration::from_secs(100);

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Reglages {
    /// Boîte aux lettres personnelle (serveur ntfy) ; vide : ntfy.sh.
    serveur: Option<String>,
}

#[derive(Default)]
struct Compteurs {
    recues: AtomicU32,
    refusees: AtomicU32,
    connecte: AtomicBool,
    erreur: Mutex<Option<String>>,
}

impl Compteurs {
    fn erreur(&self, e: Option<String>) {
        if let Ok(mut place) = self.erreur.lock() {
            *place = e;
        }
    }
}

struct EnCours {
    session: Session,
    arret: Arc<AtomicBool>,
    expire: i64,
    compteurs: Arc<Compteurs>,
}

/// File des tickets reçus, réglages et session en cours.
pub struct EtatTelephone {
    dossier: Option<PathBuf>,
    reglages: Option<PathBuf>,
    en_cours: Mutex<Option<EnCours>>,
}

impl EtatTelephone {
    pub fn nouveau(donnees: Option<&Path>) -> Self {
        EtatTelephone {
            dossier: donnees.map(|d| d.join("tickets-recus")),
            reglages: donnees.map(|d| d.join("telephone.json")),
            en_cours: Mutex::new(None),
        }
    }

    fn lire_reglages(&self) -> Reglages {
        self.reglages
            .as_ref()
            .and_then(|c| std::fs::read_to_string(c).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn serveur(&self) -> String {
        self.lire_reglages()
            .serveur
            .unwrap_or_else(|| pointo_telephone::SERVEUR_DEFAUT.to_owned())
    }

    fn dossier(&self) -> Resultat<&Path> {
        self.dossier
            .as_deref()
            .ok_or_else(|| "Dossier de données de Pointo introuvable.".to_owned())
    }
}

/// Ce que montre la fenêtre « Envoyer depuis le téléphone ».
#[derive(Debug, Serialize)]
pub struct VueTelephone {
    en_marche: bool,
    code: Option<String>,
    url: Option<String>,
    qr: Option<String>,
    restant_s: i64,
    recues: u32,
    refusees: u32,
    photos_max: u32,
    /// Abonné à la boîte aux lettres en ce moment.
    connecte: bool,
    erreur: Option<String>,
    serveur: String,
    serveur_personnel: bool,
    /// Photos reçues qui attendent d'être validées (chemins).
    en_attente: Vec<String>,
}

fn maintenant() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn vue(etat: &EtatTelephone) -> VueTelephone {
    let en_attente = etat
        .dossier
        .as_deref()
        .map(file::en_attente)
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.display().to_string())
        .collect();
    let garde = etat.en_cours.lock().ok();
    let en_cours = garde
        .as_ref()
        .and_then(|g| g.as_ref())
        .filter(|e| !e.arret.load(Ordering::Relaxed));
    let serveur = etat.serveur();
    VueTelephone {
        en_marche: en_cours.is_some(),
        code: en_cours.map(|e| e.session.code_affiche()),
        url: en_cours.map(|e| e.session.url_telephone()),
        qr: en_cours.and_then(|e| pointo_telephone::qr::svg(&e.session.url_telephone())),
        restant_s: en_cours.map_or(0, |e| (e.expire - maintenant()).max(0)),
        recues: en_cours.map_or(0, |e| e.compteurs.recues.load(Ordering::Relaxed)),
        refusees: en_cours.map_or(0, |e| e.compteurs.refusees.load(Ordering::Relaxed)),
        photos_max: PHOTOS_MAX,
        connecte: en_cours.is_some_and(|e| e.compteurs.connecte.load(Ordering::Relaxed)),
        erreur: en_cours.and_then(|e| e.compteurs.erreur.lock().ok().and_then(|x| x.clone())),
        serveur_personnel: serveur != pointo_telephone::SERVEUR_DEFAUT,
        serveur,
        en_attente,
    }
}

fn client() -> Resultat<reqwest::Client> {
    // Même fournisseur cryptographique que le module de mise à jour.
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .user_agent(concat!("Pointo/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())
}

/// Publie une annonce chiffrée (session ouverte, ou terminée) dans la boîte aux lettres.
async fn annoncer(
    client: &reqwest::Client,
    session: &Session,
    ouverte: bool,
    expire: i64,
) -> Resultat<()> {
    let corps = session
        .annonce(ouverte, expire)
        .ok_or("Chiffrement impossible.")?;
    let r = client
        .post(format!("{}?firebase=no", session.url_publication()))
        .timeout(Duration::from_secs(20))
        .body(corps)
        .send()
        .await
        .map_err(|e| {
            format!(
                "Boîte aux lettres injoignable ({}) : {e}",
                session.serveur()
            )
        })?;
    if !r.status().is_success() {
        return Err(format!("Boîte aux lettres : réponse {}", r.status()));
    }
    Ok(())
}

/// Télécharge une photo déposée, sans dépasser la taille permise.
async fn telecharger(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let mut r = client
        .get(url)
        .timeout(Duration::from_secs(120))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("réponse {}", r.status()));
    }
    let mut octets = Vec::new();
    while let Some(morceau) = r.chunk().await.map_err(|e| e.to_string())? {
        if (octets.len() + morceau.len()) as u64 > TAILLE_MAX {
            return Err("photo trop volumineuse".into());
        }
        octets.extend_from_slice(&morceau);
    }
    Ok(octets)
}

struct Releve {
    app: AppHandle,
    client: reqwest::Client,
    session: Session,
    dossier: PathBuf,
    arret: Arc<AtomicBool>,
    expire: i64,
    compteurs: Arc<Compteurs>,
    depuis: Option<String>,
    vus: HashSet<String>,
}

impl Releve {
    fn termine(&self) -> bool {
        self.arret.load(Ordering::Relaxed)
            || maintenant() >= self.expire
            || self.compteurs.recues.load(Ordering::Relaxed) >= PHOTOS_MAX
    }

    fn signaler(&self) {
        let _ = self.app.emit(EVENEMENT, ());
    }

    async fn traiter_ligne(&mut self, ligne: &[u8]) {
        let Ok(ligne) = std::str::from_utf8(ligne) else {
            return;
        };
        match ntfy::lire_ligne(self.session.serveur(), ligne) {
            Ligne::Rien => {}
            Ligne::Ignore { id } => {
                if !id.is_empty() {
                    self.depuis = Some(id);
                }
            }
            Ligne::Depot(depot) => {
                self.depuis = Some(depot.id.clone());
                if !self.vus.insert(depot.id.clone()) {
                    return;
                }
                let resultat = match telecharger(&self.client, &depot.url).await {
                    Ok(octets) => {
                        let session = self.session.clone();
                        let dossier = self.dossier.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            session
                                .recevoir(&octets, &dossier)
                                .map_err(|e| e.to_string())
                        })
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                    }
                    Err(e) => Err(e),
                };
                match resultat {
                    Ok(_) => self.compteurs.recues.fetch_add(1, Ordering::Relaxed),
                    Err(_) => self.compteurs.refusees.fetch_add(1, Ordering::Relaxed),
                };
                self.signaler();
            }
        }
    }

    /// Une connexion au flux de la boîte aux lettres, jusqu'à sa coupure ou la fin de session.
    async fn ecouter(&mut self) -> Result<(), String> {
        let mut r = self
            .client
            .get(self.session.url_abonnement(self.depuis.as_deref()))
            .send()
            .await
            .map_err(|e| format!("Boîte aux lettres injoignable : {e}"))?;
        if !r.status().is_success() {
            return Err(format!("Boîte aux lettres : réponse {}", r.status()));
        }
        self.compteurs.connecte.store(true, Ordering::Relaxed);
        self.compteurs.erreur(None);
        self.signaler();
        let mut tampon: Vec<u8> = Vec::new();
        let mut silence = Duration::ZERO;
        while !self.termine() && silence < SILENCE_MAX {
            match tokio::time::timeout(Duration::from_secs(1), r.chunk()).await {
                Err(_) => silence += Duration::from_secs(1),
                Ok(Ok(Some(morceau))) => {
                    silence = Duration::ZERO;
                    tampon.extend_from_slice(&morceau);
                    while let Some(fin) = tampon.iter().position(|o| *o == b'\n') {
                        let ligne: Vec<u8> = tampon.drain(..=fin).collect();
                        self.traiter_ligne(&ligne).await;
                    }
                    if tampon.len() > 64 * 1024 {
                        return Err("Boîte aux lettres : réponse inattendue".into());
                    }
                }
                Ok(Ok(None)) => break,
                Ok(Err(e)) => return Err(format!("Connexion coupée : {e}")),
            }
        }
        Ok(())
    }

    async fn tourner(mut self) {
        while !self.termine() {
            let resultat = self.ecouter().await;
            self.compteurs.connecte.store(false, Ordering::Relaxed);
            if let Err(e) = resultat {
                self.compteurs.erreur(Some(e));
            }
            self.signaler();
            for _ in 0..3 {
                if self.termine() {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
        // Fin de session (durée écoulée, nombre de photos atteint) : le téléphone en est averti.
        if !self.arret.swap(true, Ordering::Relaxed) {
            let _ = annoncer(&self.client, &self.session, false, self.expire).await;
        }
        self.signaler();
    }
}

fn prendre(etat: &EtatTelephone) -> Option<EnCours> {
    let e = etat.en_cours.lock().ok()?.take()?;
    e.arret.store(true, Ordering::Relaxed);
    Some(e)
}

/// Nouveau code et nouvelle session (l'éventuelle session en cours est arrêtée).
#[tauri::command]
pub async fn demarrer_envoi_telephone(
    app: AppHandle,
    etat: tauri::State<'_, EtatTelephone>,
) -> Resultat<VueTelephone> {
    let dossier = etat.dossier()?.to_path_buf();
    std::fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let client = client()?;
    if let Some(ancienne) = prendre(&etat) {
        let _ = annoncer(&client, &ancienne.session, false, ancienne.expire).await;
    }
    let session = Session::nouvelle(&etat.serveur(), pointo_telephone::PAGE_DEFAUT)
        .map_err(|e| e.to_string())?;
    let expire = maintenant() + DUREE_SECONDES as i64;
    annoncer(&client, &session, true, expire).await?;
    let arret = Arc::new(AtomicBool::new(false));
    let compteurs = Arc::new(Compteurs::default());
    let releve = Releve {
        app: app.clone(),
        client,
        session: session.clone(),
        dossier,
        arret: arret.clone(),
        expire,
        compteurs: compteurs.clone(),
        depuis: None,
        vus: HashSet::new(),
    };
    if let Ok(mut place) = etat.en_cours.lock() {
        *place = Some(EnCours {
            session,
            arret,
            expire,
            compteurs,
        });
    }
    tauri::async_runtime::spawn(releve.tourner());
    Ok(vue(&etat))
}

#[tauri::command]
pub fn etat_envoi_telephone(etat: tauri::State<'_, EtatTelephone>) -> VueTelephone {
    vue(&etat)
}

/// Arrête la réception : le téléphone est averti, le code ne sert plus.
#[tauri::command]
pub async fn arreter_envoi_telephone(
    etat: tauri::State<'_, EtatTelephone>,
) -> Resultat<VueTelephone> {
    if let Some(e) = prendre(&etat) {
        if let Ok(client) = client() {
            let _ = annoncer(&client, &e.session, false, e.expire).await;
        }
    }
    Ok(vue(&etat))
}

/// Retire une photo de la file une fois validée (elle est désormais jointe à l'opération) ou
/// écartée par l'utilisateur.
#[tauri::command]
pub fn retirer_photo_telephone(
    etat: tauri::State<'_, EtatTelephone>,
    chemin: String,
) -> Resultat<()> {
    file::retirer(etat.dossier()?, Path::new(&chemin)).map_err(|e| e.to_string())
}

/// Boîte aux lettres personnelle (serveur ntfy) ; vide pour revenir à ntfy.sh.
#[tauri::command]
pub fn enregistrer_serveur_telephone(
    etat: tauri::State<'_, EtatTelephone>,
    serveur: String,
) -> Resultat<VueTelephone> {
    let serveur = if serveur.trim().is_empty() {
        None
    } else {
        Some(pointo_telephone::normaliser_adresse(&serveur).map_err(|e| e.to_string())?)
    }
    .filter(|s| s != pointo_telephone::SERVEUR_DEFAUT);
    let chemin = etat
        .reglages
        .as_ref()
        .ok_or("Dossier de données de Pointo introuvable.")?;
    if let Some(parent) = chemin.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let texte = serde_json::to_string_pretty(&Reglages { serveur }).map_err(|e| e.to_string())?;
    std::fs::write(chemin, texte).map_err(|e| e.to_string())?;
    Ok(vue(&etat))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sans_session_la_file_reste_visible() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        let v = vue(&etat);
        assert!(!v.en_marche && v.code.is_none() && v.qr.is_none());
        assert!(v.en_attente.is_empty());
        assert_eq!(v.serveur, "https://ntfy.sh");
        std::fs::create_dir_all(d.path().join("tickets-recus")).unwrap();
        std::fs::write(d.path().join("tickets-recus/ticket-telephone-1.jpg"), b"x").unwrap();
        assert_eq!(vue(&etat).en_attente.len(), 1);
    }

    #[test]
    fn session_en_cours_affichee_puis_arretee() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        let session = Session::nouvelle("https://ntfy.sh", pointo_telephone::PAGE_DEFAUT).unwrap();
        *etat.en_cours.lock().unwrap() = Some(EnCours {
            session: session.clone(),
            arret: Arc::new(AtomicBool::new(false)),
            expire: maintenant() + 600,
            compteurs: Arc::new(Compteurs::default()),
        });
        let v = vue(&etat);
        assert!(v.en_marche);
        assert_eq!(v.code, Some(session.code_affiche()));
        assert!(v.qr.unwrap().starts_with("<svg"));
        assert!(v.restant_s > 590 && v.restant_s <= 600);
        let arretee = prendre(&etat).unwrap();
        assert!(arretee.arret.load(Ordering::Relaxed));
        assert!(!vue(&etat).en_marche);
    }
}

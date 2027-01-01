//! Module de lecture locale des tickets (facultatif) : téléchargement depuis les Paramètres,
//! avec reprise et vérification d'empreinte, activation par un interrupteur, suppression, et
//! recherche de mise à jour (au plus une fois par jour, au lancement).
//! Une fois activé, il lit les tickets sur le PC : la photo ne quitte jamais l'ordinateur.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pointo_ocr::commerce::Genre;
use pointo_ocr::module::{self, EtatModule, FichierModule, Manifeste, ReglagesOcr};
use pointo_ocr::moteur::Moteur;
use pointo_ocr::ErreurOcr;
use pointo_store::Fichier;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::session::Resultat;

/// Essais par fichier quand la connexion coupe (attente doublée à chaque fois).
const ESSAIS: u32 = 4;
const PREMIERE_ATTENTE: Duration = Duration::from_secs(2);
/// Intervalle minimal entre deux avancements envoyés à l'écran.
const PAS_PROGRESSION: u64 = 256 * 1024;
/// Délai de la recherche de mise à jour : hors ligne, on abandonne vite et sans rien dire.
const DELAI_RECHERCHE: Duration = Duration::from_secs(15);
/// Moteur inutilisé depuis ce délai : ses deux réseaux sont retirés de la mémoire (plusieurs
/// dizaines de Mo). Il se recharge tout seul, en une demi-seconde, au ticket suivant.
pub const INACTIVITE_MOTEUR: Duration = Duration::from_secs(5 * 60);

/// Moteur chargé, avec sa version et l'instant de sa dernière lecture.
struct MoteurCharge {
    version: u32,
    moteur: Arc<Moteur>,
    dernier_usage: Instant,
}

/// Le moteur peut quitter la mémoire : inutilisé depuis `delai`, et de la version en service.
/// Après une mise à jour (versions différentes), il reste chargé : ONNX Runtime ne se charge
/// qu'une fois par lancement, il ne pourrait pas démarrer la nouvelle version.
fn liberable(
    version: u32,
    dernier_usage: Instant,
    version_courante: u32,
    maintenant: Instant,
    delai: Duration,
) -> bool {
    version == version_courante && maintenant.saturating_duration_since(dernier_usage) >= delai
}

pub struct EtatOcr {
    donnees: Option<PathBuf>,
    /// Clé publique de la mise à jour de Pointo (base64), qui signe aussi le manifeste du
    /// module. Absente dans une version de développement : seule la version 1 est proposée.
    cle_publique: Option<String>,
    moteur: Mutex<Option<MoteurCharge>>,
    /// Version dont ONNX Runtime a été chargé (une seule fois par lancement), même si le
    /// moteur a depuis quitté la mémoire.
    runtime: Mutex<Option<u32>>,
    /// Mise à jour trouvée par la dernière recherche.
    maj: Mutex<Option<Manifeste>>,
    en_cours: AtomicBool,
    annuler: AtomicBool,
    /// Fils de calcul au plus, selon le profil du PC (Paramètres › Mémoire et processeur).
    fils_max: std::sync::atomic::AtomicUsize,
}

/// Lit la clé publique de la mise à jour dans la configuration de l'application.
pub fn cle_publique(app: &tauri::App) -> Option<String> {
    app.config()
        .plugins
        .0
        .get("updater")?
        .get("pubkey")?
        .as_str()
        .map(str::to_owned)
        .filter(|c| !c.trim().is_empty())
}

impl EtatOcr {
    pub fn nouveau(donnees: Option<PathBuf>, cle_publique: Option<String>) -> Self {
        let etat = EtatOcr {
            donnees,
            cle_publique,
            moteur: Mutex::new(None),
            runtime: Mutex::new(None),
            maj: Mutex::new(None),
            en_cours: AtomicBool::new(false),
            annuler: AtomicBool::new(false),
            fils_max: std::sync::atomic::AtomicUsize::new(pointo_ocr::moteur::FILS_MAX),
        };
        if let Some(d) = &etat.donnees {
            // Anciennes versions remplacées par une mise à jour, suppressions en attente.
            module::nettoyer(d, etat.reglages().version);
        }
        etat
    }

    fn donnees(&self) -> Resultat<&Path> {
        self.donnees
            .as_deref()
            .ok_or_else(|| "dossier de données introuvable".into())
    }

    fn reglages_chemin(&self) -> Option<PathBuf> {
        self.donnees.as_ref().map(|d| d.join("ocr.json"))
    }

    fn reglages(&self) -> ReglagesOcr {
        self.reglages_chemin()
            .map(|c| module::lire_reglages(&c))
            .unwrap_or_default()
    }

    fn ecrire(&self, r: &ReglagesOcr) -> Resultat<()> {
        let c = self
            .reglages_chemin()
            .ok_or("dossier de données introuvable")?;
        module::ecrire_reglages(&c, r).map_err(|e| e.to_string())
    }

    /// Version en service, son dossier et son manifeste.
    fn courant(&self) -> Option<(u32, PathBuf, Manifeste)> {
        let v = self.reglages().version;
        let dossier = module::dossier(self.donnees.as_deref()?, v);
        let m = module::manifeste_installe(&dossier, v)?;
        Some((v, dossier, m))
    }

    fn etat_module(&self) -> EtatModule {
        self.courant()
            .map(|(_, d, m)| module::etat(&d, &m))
            .unwrap_or(EtatModule::Absent)
    }

    /// Le module est installé et activé : c'est lui qui lit les tickets.
    pub fn actif(&self) -> bool {
        self.reglages().actif && self.etat_module() == EtatModule::Installe
    }

    fn vue(&self) -> VueOcr {
        let r = self.reglages();
        let taille = self
            .courant()
            .map(|(_, _, m)| m.taille_totale())
            .unwrap_or_else(|| Manifeste::integre().taille_totale());
        let charge = self.runtime.lock().ok().and_then(|v| *v);
        VueOcr {
            module: self.etat_module(),
            actif: self.actif(),
            taille,
            en_cours: self.en_cours.load(Ordering::SeqCst),
            version: r.version,
            redemarrage: charge.is_some_and(|v| v != r.version),
            maj: self
                .maj
                .lock()
                .ok()
                .and_then(|m| m.as_ref().map(VueMaj::de)),
        }
    }

    /// Moteur chargé une fois pour toutes (environ une demi-seconde), après vérification.
    /// Après une mise à jour, l'ancien moteur sert jusqu'au prochain lancement de Pointo
    /// (ONNX Runtime ne peut être chargé qu'une fois).
    fn moteur(&self) -> Resultat<Arc<Moteur>> {
        let mut garde = self.moteur.lock().map_err(|_| "moteur bloqué".to_owned())?;
        if let Some(c) = garde.as_mut() {
            c.dernier_usage = Instant::now();
            return Ok(Arc::clone(&c.moteur));
        }
        let (v, dossier, manifeste) = self
            .courant()
            .ok_or_else(|| texte(ErreurOcr::NonInstalle))?;
        module::verifier(&dossier, &manifeste).map_err(texte)?;
        let m = Arc::new(
            Moteur::charger(
                &dossier,
                &dossier.join(module::BIBLIOTHEQUE),
                self.fils_max.load(Ordering::Relaxed),
            )
            .map_err(texte)?,
        );
        *garde = Some(MoteurCharge {
            version: v,
            moteur: Arc::clone(&m),
            dernier_usage: Instant::now(),
        });
        if let Ok(mut r) = self.runtime.lock() {
            r.get_or_insert(v);
        }
        Ok(m)
    }

    /// Fils de calcul du prochain moteur chargé.
    pub fn definir_fils(&self, fils: usize) {
        self.fils_max.store(fils.max(1), Ordering::Relaxed);
    }

    /// Retire le moteur de la mémoire s'il n'a pas servi depuis `delai` (zéro : tout de suite,
    /// fenêtre réduite). Une lecture en cours garde le sien jusqu'à la fin. Vrai si retiré.
    pub fn liberer_si_inactif(&self, delai: Duration) -> bool {
        let version_courante = self.reglages().version;
        let Ok(mut garde) = self.moteur.lock() else {
            return false;
        };
        let retirer = garde.as_ref().is_some_and(|c| {
            liberable(
                c.version,
                c.dernier_usage,
                version_courante,
                Instant::now(),
                delai,
            )
        });
        if retirer {
            *garde = None;
        }
        retirer
    }
}

fn texte(e: ErreurOcr) -> String {
    let t = e.to_string();
    let mut c = t.chars();
    c.next()
        .map(|p| p.to_uppercase().chain(c).collect())
        .unwrap_or(t)
}

/// Mise à jour disponible, pour l'écran.
#[derive(Clone, Serialize)]
pub struct VueMaj {
    version: u32,
    /// Taille à télécharger, en octets.
    taille: u64,
}

impl VueMaj {
    fn de(m: &Manifeste) -> Self {
        VueMaj {
            version: m.version,
            taille: m.taille_totale(),
        }
    }
}

#[derive(Serialize)]
pub struct VueOcr {
    module: EtatModule,
    actif: bool,
    /// Taille à télécharger, en octets.
    taille: u64,
    en_cours: bool,
    /// Version installée (ou visée par le premier téléchargement).
    version: u32,
    /// Une mise à jour est installée, mais l'ancienne version sert jusqu'au prochain lancement.
    redemarrage: bool,
    maj: Option<VueMaj>,
}

#[derive(Clone, Serialize)]
struct Progression {
    recus: u64,
    total: u64,
}

#[tauri::command(async)]
pub fn etat_module_ocr(etat: tauri::State<'_, EtatOcr>) -> VueOcr {
    etat.vue()
}

fn client() -> Resultat<reqwest::Client> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .user_agent(concat!("Pointo/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())
}

/// Dernière version publiée : manifeste signé lu sur GitHub. `Ok(None)` sans clé publique
/// (version de développement). Rien d'autre n'est envoyé qu'une simple requête de lecture.
async fn derniere_version(cle: Option<&str>) -> Resultat<Option<Manifeste>> {
    let Some(cle) = cle else { return Ok(None) };
    let client = reqwest::Client::builder()
        .timeout(DELAI_RECHERCHE)
        .user_agent(concat!("Pointo/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
    let lire = |adresse: String| {
        let client = client.clone();
        async move {
            let r = client
                .get(&adresse)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !r.status().is_success() {
                return Err(format!("réponse {}", r.status().as_u16()));
            }
            crate::ia::lire_corps(r, 1024 * 1024).await
        }
    };
    let _ = rustls::crypto::ring::default_provider().install_default();
    let json = lire(module::ADRESSE_MANIFESTE.to_owned()).await?;
    let sig = lire(format!("{}.sig", module::ADRESSE_MANIFESTE)).await?;
    let sig = String::from_utf8_lossy(&sig).into_owned();
    module::manifeste_signe(&json, &sig, cle)
        .map(Some)
        .map_err(texte)
}

/// Ce qui peut arrêter le téléchargement d'un fichier.
enum Echec {
    /// Coupure ou serveur indisponible : on réessaie en reprenant où l'on en était.
    Reseau(String),
    /// Fichier reçu mais abîmé : on le reprend du début, une fois.
    Abime(String),
    /// Erreur définitive (disque plein, annulation…).
    Arret(String),
}

/// Télécharge un fichier dans `<nom>.part` en reprenant ce qui est déjà là, le vérifie, puis
/// le met à sa place. `avance` reçoit le nombre d'octets ajoutés.
async fn telecharger_fichier(
    client: &reqwest::Client,
    adresse: &str,
    f: &FichierModule,
    dossier: &Path,
    annuler: &AtomicBool,
    avance: &mut impl FnMut(i64),
) -> Result<(), Echec> {
    let final_ = dossier.join(&f.nom);
    let partiel = dossier.join(format!("{}{}", f.nom, module::SUFFIXE_PARTIEL));
    let mut deja = std::fs::metadata(&partiel).map(|m| m.len()).unwrap_or(0);
    if deja > f.taille {
        let _ = std::fs::remove_file(&partiel);
        deja = 0;
    }
    if deja < f.taille {
        let mut requete = client.get(adresse);
        if deja > 0 {
            requete = requete.header(reqwest::header::RANGE, format!("bytes={deja}-"));
        }
        let mut reponse = requete
            .send()
            .await
            .map_err(|e| Echec::Reseau(e.to_string()))?;
        let statut = reponse.status().as_u16();
        let reprise = match statut {
            206 => true,
            // Le serveur renvoie tout le fichier : on repart de zéro.
            200 => false,
            s if s >= 500 || s == 429 => {
                return Err(Echec::Reseau(format!("serveur indisponible ({s})")))
            }
            s => return Err(Echec::Arret(format!("fichier introuvable ({s})"))),
        };
        if !reprise && deja > 0 {
            avance(-(deja as i64));
            deja = 0;
        }
        let mut sortie = std::fs::OpenOptions::new()
            .create(true)
            .append(reprise)
            .write(true)
            .truncate(!reprise)
            .open(&partiel)
            .map_err(|e| Echec::Arret(e.to_string()))?;
        while let Some(morceau) = reponse
            .chunk()
            .await
            .map_err(|e| Echec::Reseau(e.to_string()))?
        {
            if annuler.load(Ordering::SeqCst) {
                return Err(Echec::Arret("Téléchargement interrompu.".into()));
            }
            deja += morceau.len() as u64;
            if deja > f.taille {
                return Err(Echec::Abime(format!("{} est plus gros que prévu", f.nom)));
            }
            sortie
                .write_all(&morceau)
                .map_err(|e| Echec::Arret(e.to_string()))?;
            avance(morceau.len() as i64);
        }
        sortie.flush().map_err(|e| Echec::Arret(e.to_string()))?;
        if deja < f.taille {
            return Err(Echec::Reseau("connexion coupée".into()));
        }
    }
    let chemin = partiel.clone();
    let attendu = f.clone();
    let verification =
        tauri::async_runtime::spawn_blocking(move || module::verifier_fichier(&chemin, &attendu))
            .await
            .map_err(|e| Echec::Arret(e.to_string()))?;
    if let Err(e) = verification {
        let _ = std::fs::remove_file(&partiel);
        return Err(Echec::Abime(e.to_string()));
    }
    std::fs::rename(&partiel, &final_).map_err(|e| Echec::Arret(e.to_string()))
}

/// Télécharge et vérifie tous les fichiers d'une version dans son propre dossier.
async fn telecharger_version(
    app: &AppHandle,
    etat: &EtatOcr,
    m: &Manifeste,
    dossier: &Path,
) -> Resultat<()> {
    std::fs::create_dir_all(dossier).map_err(|e| e.to_string())?;
    // Le manifeste d'abord : un téléchargement interrompu sait ce qu'il doit reprendre.
    module::ecrire_manifeste(dossier, m).map_err(|e| e.to_string())?;
    let client = client()?;
    let total = m.taille_totale();
    let presents = |d: &Path| -> u64 {
        m.fichiers
            .iter()
            .map(|f| module::octets_presents(d, f))
            .sum()
    };
    let mut recus = presents(dossier);
    let mut dernier_envoi = 0u64;
    let _ = app.emit("module-ocr-progression", Progression { recus, total });
    for f in &m.fichiers {
        // Déjà là et intact : rien à faire.
        let complet = dossier.join(&f.nom);
        if complet.is_file() && module::verifier_fichier(&complet, f).is_ok() {
            continue;
        }
        let _ = std::fs::remove_file(&complet);
        let adresse = m.adresse(f);
        let mut attente = PREMIERE_ATTENTE;
        let mut deja_abime = false;
        let mut essai = 1;
        loop {
            let mut avance = |n: i64| {
                recus = recus.saturating_add_signed(n);
                if recus.abs_diff(dernier_envoi) >= PAS_PROGRESSION || recus >= total {
                    dernier_envoi = recus;
                    let _ = app.emit("module-ocr-progression", Progression { recus, total });
                }
            };
            match telecharger_fichier(&client, &adresse, f, dossier, &etat.annuler, &mut avance)
                .await
            {
                Ok(()) => break,
                Err(Echec::Arret(e)) => return Err(e),
                Err(Echec::Abime(e)) if deja_abime => {
                    return Err(format!(
                        "Le fichier reçu est abîmé ({e}). Réessayez plus tard."
                    ))
                }
                Err(Echec::Abime(_)) => {
                    deja_abime = true;
                    recus = presents(dossier);
                }
                Err(Echec::Reseau(e)) if essai >= ESSAIS => {
                    return Err(format!(
                    "Le téléchargement n'a pas abouti ({e}). Vérifiez la connexion à Internet ; \
                         en recommençant, il reprendra où il s'est arrêté."
                ))
                }
                Err(Echec::Reseau(_)) => {
                    tokio_sleep(attente).await;
                    attente *= 2;
                    essai += 1;
                }
            }
        }
    }
    let _ = app.emit(
        "module-ocr-progression",
        Progression {
            recus: total,
            total,
        },
    );
    Ok(())
}

/// Premier téléchargement, ou mise à jour : vise la dernière version publiée (la version 1
/// écrite dans le programme si elle ne peut pas être lue). Une mise à jour se télécharge à
/// côté de la version en service, qui n'est remplacée qu'une fois tout vérifié : en cas
/// d'échec, rien ne change.
async fn telecharger_tout(app: &AppHandle, etat: &EtatOcr) -> Resultat<()> {
    let donnees = etat.donnees()?.to_path_buf();
    let mut reglages = etat.reglages();
    let installe = etat.etat_module() == EtatModule::Installe;
    let cible = match etat.maj.lock().ok().and_then(|m| m.clone()) {
        Some(m) => m,
        None => derniere_version(etat.cle_publique.as_deref())
            .await
            .ok()
            .flatten()
            .filter(|m| !installe || m.version > reglages.version)
            .unwrap_or_else(|| {
                if installe {
                    // Déjà installé et rien de plus récent : on ne fait que revérifier.
                    module::manifeste_installe(
                        &module::dossier(&donnees, reglages.version),
                        reglages.version,
                    )
                    .unwrap_or_else(Manifeste::integre)
                } else {
                    Manifeste::integre()
                }
            }),
    };
    if !installe && cible.version != reglages.version {
        // Rien en service : on vise directement cette version.
        reglages.version = cible.version;
        etat.ecrire(&reglages)?;
    }
    let dossier = module::dossier(&donnees, cible.version);
    telecharger_version(app, etat, &cible, &dossier).await?;
    if cible.version != reglages.version {
        // Mise à jour réussie : la nouvelle version prend le relais, l'ancienne est effacée
        // (au prochain lancement si son moteur est en service).
        let ancienne = module::dossier(&donnees, reglages.version);
        reglages.version = cible.version;
        etat.ecrire(&reglages)?;
        let _ = module::supprimer(&ancienne);
    }
    if let Ok(mut m) = etat.maj.lock() {
        *m = None;
    }
    Ok(())
}

async fn tokio_sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

/// Télécharge le module (bouton « Télécharger » des Paramètres) ou installe la mise à jour
/// trouvée. L'avancement arrive par l'évènement `module-ocr-progression`.
#[tauri::command]
pub async fn telecharger_module_ocr(
    app: AppHandle,
    etat: tauri::State<'_, EtatOcr>,
) -> Resultat<VueOcr> {
    if etat.en_cours.swap(true, Ordering::SeqCst) {
        return Err("Le téléchargement est déjà en cours.".into());
    }
    etat.annuler.store(false, Ordering::SeqCst);
    let resultat = telecharger_tout(&app, &etat).await;
    etat.en_cours.store(false, Ordering::SeqCst);
    resultat.map(|()| etat.vue())
}

#[tauri::command(async)]
pub fn annuler_module_ocr(etat: tauri::State<'_, EtatOcr>) {
    etat.annuler.store(true, Ordering::SeqCst);
}

/// Recherche une mise à jour du module. Sans `forcer` (au lancement), au plus une fois par
/// jour, et toute erreur (hors ligne…) est passée sous silence. Ne transmet rien d'autre
/// qu'une requête de lecture du manifeste public.
#[tauri::command]
pub async fn rechercher_maj_module_ocr(
    etat: tauri::State<'_, EtatOcr>,
    forcer: bool,
) -> Resultat<VueOcr> {
    if etat.etat_module() != EtatModule::Installe || etat.en_cours.load(Ordering::SeqCst) {
        return Ok(etat.vue());
    }
    let mut reglages = etat.reglages();
    let aujourd_hui = pointo_core::date::aujourd_hui().to_string();
    if !forcer && reglages.derniere_recherche.as_deref() == Some(aujourd_hui.as_str()) {
        return Ok(etat.vue());
    }
    if forcer && etat.cle_publique.is_none() {
        return Err("La recherche de mise à jour n'est pas disponible dans cette version.".into());
    }
    let trouve = match derniere_version(etat.cle_publique.as_deref()).await {
        Ok(m) => m,
        Err(e) if forcer => return Err(format!("Recherche impossible : {e}")),
        Err(_) => return Ok(etat.vue()),
    };
    reglages.derniere_recherche = Some(aujourd_hui);
    let _ = etat.ecrire(&reglages);
    if let Ok(mut m) = etat.maj.lock() {
        *m = trouve.filter(|m| m.version > reglages.version);
    }
    Ok(etat.vue())
}

/// Interrupteur « Lire les tickets avec le module local ». À l'activation, le module est
/// vérifié et le moteur démarré, pour signaler tout de suite un problème.
#[tauri::command]
pub async fn activer_module_ocr(etat: tauri::State<'_, EtatOcr>, actif: bool) -> Resultat<VueOcr> {
    if actif {
        if etat.etat_module() != EtatModule::Installe {
            return Err("Téléchargez d'abord le module.".into());
        }
        // Vérifie les fichiers et démarre le moteur (moins d'une seconde), hors de la fenêtre.
        etat.moteur()?;
    }
    let mut r = etat.reglages();
    r.actif = actif;
    etat.ecrire(&r)?;
    Ok(etat.vue())
}

/// Supprime le module du PC (toutes ses versions). Si le moteur a servi depuis le lancement,
/// Windows garde sa bibliothèque ouverte : elle est effacée au prochain démarrage.
#[tauri::command(async)]
pub fn supprimer_module_ocr(etat: tauri::State<'_, EtatOcr>) -> Resultat<VueOcr> {
    if etat.en_cours.load(Ordering::SeqCst) {
        return Err("Attendez la fin du téléchargement, ou interrompez-le.".into());
    }
    etat.ecrire(&ReglagesOcr::default())?;
    if let Ok(mut m) = etat.moteur.lock() {
        *m = None;
    }
    if let Ok(mut m) = etat.maj.lock() {
        *m = None;
    }
    module::supprimer_tout(etat.donnees()?).map_err(|e| e.to_string())?;
    Ok(etat.vue())
}

/// Noms déjà connus du fichier : tiers, et commerçants des tickets déjà corrigés.
fn noms_connus(f: &Fichier) -> Vec<String> {
    let mut noms: Vec<String> = f
        .lister_tiers()
        .unwrap_or_default()
        .into_iter()
        .map(|t| t.nom)
        .collect();
    noms.extend(
        crate::ticket::exemples_dans(f, 50)
            .into_iter()
            .filter_map(|t| t.commercant),
    );
    noms.sort();
    noms.dedup();
    noms
}

/// Catégorie choisie la dernière fois qu'un ticket de ce commerçant a été corrigé (celle des
/// articles qui pèsent le plus).
fn categorie_des_corrections(f: &Fichier, commercant: &str) -> Option<i64> {
    let cle = |s: &str| s.trim().to_lowercase();
    let exemple = crate::ticket::exemples_dans(f, 50)
        .into_iter()
        .find(|t| t.commercant.as_deref().map(cle) == Some(cle(commercant)))?;
    let mut totaux: Vec<(String, i64)> = Vec::new();
    for a in &exemple.articles {
        if let Some(c) = &a.categorie_proposee {
            match totaux.iter_mut().find(|(n, _)| n == c) {
                Some((_, t)) => *t += a.prix.en_centimes(),
                None => totaux.push((c.clone(), a.prix.en_centimes())),
            }
        }
    }
    totaux.sort_by_key(|(_, t)| -t);
    totaux
        .iter()
        .find_map(|(n, _)| f.categorie_par_chemin(n).ok().flatten())
        .map(|c| c.0)
}

/// Catégorie du fichier qui correspond au genre de commerce : la sous-catégorie (ou catégorie)
/// dont le nom est le premier de la liste du genre (« Carburant », sinon « Essence »…).
pub fn categorie_du_genre(f: &Fichier, genre: Genre) -> Option<i64> {
    let cle = |s: &str| pointo_ocr::extraction::normaliser(s.trim());
    let categories = f.lister_categories().ok()?;
    genre.categories().iter().find_map(|nom| {
        let nom = cle(nom);
        // Une sous-catégorie d'abord (« Alimentation : Supermarché »), puis une catégorie.
        categories
            .iter()
            .filter(|c| cle(&c.nom) == nom)
            .min_by_key(|c| c.parent_id.is_none())
            .map(|c| c.id.0)
    })
}

/// Catégorie proposée sans IA, du plus sûr au plus large :
/// 1. vos règles (« si le libellé contient X »), sur le nom du commerçant puis sur chaque ligne ;
/// 2. la catégorie de la dernière opération chez ce tiers (ou sa catégorie par défaut) ;
/// 3. celle de votre dernière correction d'un ticket de ce commerçant ;
/// 4. le genre de commerce (enseigne, métier ou produits lus) : carburant, pharmacie…
pub fn categorie_dans(
    f: &Fichier,
    commercant: Option<&str>,
    lignes: &[String],
    genre: Option<Genre>,
) -> Option<i64> {
    let regle = |texte: &str| {
        // Montant et compte pas encore choisis : seules les règles sur le texte s'appliquent.
        f.appliquer_regles(&pointo_core::regle::Sujet {
            libelles: &[texte],
            ..Default::default()
        })
        .ok()
        .flatten()
        .and_then(|a| a.categorie)
        .map(|c| c.0)
    };
    if let Some(c) = commercant.and_then(regle) {
        return Some(c);
    }
    if let Some(c) = lignes.iter().find_map(|l| regle(l)) {
        return Some(c);
    }
    if let Some(nom) = commercant {
        let cle = |s: &str| s.trim().to_lowercase();
        let suggestion = f
            .suggerer_tiers(nom)
            .unwrap_or_default()
            .into_iter()
            .find(|s| cle(&s.tiers.nom) == cle(nom));
        if let Some(c) = suggestion.and_then(|s| s.derniere_categorie) {
            return Some(c.0);
        }
        if let Some(c) = categorie_des_corrections(f, nom) {
            return Some(c);
        }
    }
    genre.and_then(|g| categorie_du_genre(f, g))
}

/// Ce que le fichier ajoute à une lecture de ticket.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Complement {
    /// Catégorie proposée sans IA ([`categorie_dans`]).
    pub categorie_id: Option<i64>,
    /// Mention générique lue à la place du nom du magasin (« Carte Bancaire »), écartée.
    pub mention_ecartee: Option<String>,
}

impl Complement {
    pub fn appliquer(self, dto: &mut crate::ia::LectureTicketDto) {
        dto.categorie_id = self.categorie_id;
        if let Some(m) = self.mention_ecartee {
            dto.alertes.push(format!(
                "« {m} » est une mention de paiement, pas le nom du magasin : à compléter."
            ));
        }
    }
}

/// Complète un ticket lu (par le module local ou par l'IA) avec ce que Pointo connaît déjà :
/// une mention générique (« Carte Bancaire ») n'est pas gardée comme commerçant, le nom lu est
/// rapproché d'un tiers existant (« CARREFOUR MKT » devient « Carrefour Market »), et une
/// catégorie est proposée d'après vos règles et les opérations passées de ce tiers.
pub fn completer_avec_le_fichier(
    f: &Fichier,
    ticket: &mut pointo_ia::TicketExtrait,
    lignes: &[String],
    genre: Option<Genre>,
) -> Complement {
    let mut complement = Complement::default();
    if let Some(c) = ticket
        .commercant
        .take_if(|c| pointo_ocr::extraction::mention_generique(c))
    {
        complement.mention_ecartee = Some(c);
        for c in &mut ticket.confiance {
            if c.0 == "commercant" {
                c.1 = 0;
            }
        }
    }
    let connus = noms_connus(f);
    if let Some(n) =
        pointo_ocr::extraction::nom_connu(ticket.commercant.as_deref(), lignes, &connus)
    {
        ticket.commercant = Some(n);
        for c in &mut ticket.confiance {
            if c.0 == "commercant" {
                c.1 = 90;
            }
        }
    }
    // Sans genre lu (lecture par l'IA), celui qu'indique le nom : « Pharmacie du Centre ».
    let genre = genre.or_else(|| {
        let n = pointo_ocr::extraction::normaliser(ticket.commercant.as_deref()?);
        pointo_ocr::commerce::enseigne(std::slice::from_ref(&n))
            .map(|(_, g)| g)
            .or_else(|| pointo_ocr::commerce::metier(&n))
    });
    complement.categorie_id = categorie_dans(f, ticket.commercant.as_deref(), lignes, genre);
    complement
}

/// Lecture par le module local, si l'utilisateur l'a activé. `None` : module inactif.
pub async fn lire_si_actif(
    etat: &EtatOcr,
    comptes: &crate::session::Etat,
    octets: Vec<u8>,
) -> Resultat<Option<crate::ia::LectureTicketDto>> {
    if !etat.actif() {
        return Ok(None);
    }
    let moteur = etat.moteur()?;
    let aujourd_hui = pointo_core::date::aujourd_hui();
    let debut = std::time::Instant::now();
    let lecture =
        tauri::async_runtime::spawn_blocking(move || moteur.lire_ticket(&octets, aujourd_hui))
            .await
            .map_err(|e| e.to_string())?
            .map_err(texte)?;
    let mut ticket = lecture.ticket;
    // Noms et catégories déjà appris par Pointo (fichier ouvert seulement).
    let complement = comptes
        .avec(|s| {
            Ok(completer_avec_le_fichier(
                s.fichier()?,
                &mut ticket,
                &lecture.lignes,
                lecture.genre,
            ))
        })
        .unwrap_or_default();
    let mut dto = crate::ia::vers_dto(&ticket, aujourd_hui);
    complement.appliquer(&mut dto);
    dto.source = "local";
    dto.texte = lecture.lignes;
    dto.duree_ms = u64::try_from(debut.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(Some(dto))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moteur_libere_apres_inactivite_et_garde_apres_mise_a_jour() {
        let t0 = Instant::now();
        let plus_tard = t0 + INACTIVITE_MOTEUR;
        // Pas encore assez longtemps inutilisé.
        assert!(!liberable(
            2,
            t0,
            2,
            t0 + Duration::from_secs(60),
            INACTIVITE_MOTEUR
        ));
        assert!(liberable(2, t0, 2, plus_tard, INACTIVITE_MOTEUR));
        // Fenêtre réduite : tout de suite.
        assert!(liberable(2, t0, 2, t0, Duration::ZERO));
        // Mise à jour installée : l'ancien moteur reste jusqu'au prochain lancement.
        assert!(!liberable(2, t0, 3, plus_tard, INACTIVITE_MOTEUR));
    }
    use pointo_core::regle::{ChampRegle, OperateurRegle, Regle};
    use pointo_core::{CategorieId, RegleId};

    fn categorie(f: &Fichier, chemin: &str) -> i64 {
        f.categorie_par_chemin(chemin).unwrap().unwrap().0
    }

    #[test]
    fn categorie_par_regle_puis_par_tiers_puis_par_genre() {
        let mut f = Fichier::en_memoire().unwrap();
        let courses = categorie(&f, "Alimentation:Supermarché");
        let boulangerie = categorie(&f, "Alimentation:Boulangerie");
        let carburant = categorie(&f, "Transport:Carburant");
        f.creer_regle(&Regle {
            id: RegleId(0),
            champ: ChampRegle::Libelle,
            operateur: OperateurRegle::Contient,
            valeur: "lidl".into(),
            categorie: Some(CategorieId(courses)),
            tiers: None,
            priorite: 10,
            montant_min: None,
            montant_max: None,
            compte: None,
        })
        .unwrap();
        // Règle sur le nom, ou sur une ligne du ticket (site web en pied).
        assert_eq!(categorie_dans(&f, Some("Lidl"), &[], None), Some(courses));
        let lignes = vec!["TOTAL 3,00".to_owned(), "www.lidl.fr".into()];
        assert_eq!(
            categorie_dans(&f, Some("Inconnu"), &lignes, None),
            Some(courses)
        );
        // Catégorie du tiers.
        let t = f.tiers_ou_creer("Boulangerie Ange").unwrap();
        f.definir_categorie_du_tiers(t, Some(CategorieId(boulangerie)))
            .unwrap();
        assert_eq!(
            categorie_dans(&f, Some("boulangerie ange"), &[], None),
            Some(boulangerie)
        );
        // Commerçant inconnu : le genre de commerce décide.
        assert_eq!(
            categorie_dans(&f, Some("Station du Pont"), &[], Some(Genre::Carburant)),
            Some(carburant)
        );
        assert_eq!(categorie_dans(&f, Some("Inconnu"), &[], None), None);
    }

    #[test]
    fn ticket_complete_mention_cb_ecartee_et_tiers_connu() {
        let mut f = Fichier::en_memoire().unwrap();
        let boulangerie = categorie(&f, "Alimentation:Boulangerie");
        let t = f.tiers_ou_creer("Boulangerie Ange").unwrap();
        f.definir_categorie_du_tiers(t, Some(CategorieId(boulangerie)))
            .unwrap();
        let ticket = |nom: &str| pointo_ia::TicketExtrait {
            commercant: Some(nom.into()),
            date: None,
            total_ttc: pointo_core::Montant::centimes(2_300),
            devise: pointo_core::Devise::EUR,
            moyen_paiement: Some("Carte bancaire".into()),
            articles: Vec::new(),
            confiance: vec![("commercant".into(), 60)],
            numero_cheque: None,
            emetteur_cheque: None,
        };
        // « Carte Bancaire » lu par l'IA : écarté, signalé, pas de catégorie au hasard.
        let mut t = ticket("Carte Bancaire");
        let c = completer_avec_le_fichier(&f, &mut t, &[], None);
        assert_eq!(t.commercant, None);
        assert_eq!(c.mention_ecartee.as_deref(), Some("Carte Bancaire"));
        assert_eq!(c.categorie_id, None);
        // Nom en capitales : rapproché du tiers connu, avec sa catégorie.
        let mut t = ticket("BOULANGERIE ANGE");
        let c = completer_avec_le_fichier(&f, &mut t, &[], None);
        assert_eq!(t.commercant.as_deref(), Some("Boulangerie Ange"));
        assert_eq!(t.confiance[0].1, 90);
        assert_eq!(c.categorie_id, Some(boulangerie));
        assert_eq!(c.mention_ecartee, None);
        // Commerçant inconnu : le métier du nom donne la catégorie.
        let mut t = ticket("Pharmacie du Centre");
        let c = completer_avec_le_fichier(&f, &mut t, &[], None);
        assert_eq!(c.categorie_id, Some(categorie(&f, "Santé:Pharmacie")));
    }

    #[test]
    fn genre_vers_categorie_du_fichier() {
        let f = Fichier::en_memoire().unwrap();
        assert_eq!(
            categorie_du_genre(&f, Genre::Pharmacie),
            Some(categorie(&f, "Santé:Pharmacie"))
        );
        assert_eq!(
            categorie_du_genre(&f, Genre::Restaurant),
            Some(categorie(&f, "Alimentation:Restaurant"))
        );
        // Pas de « Vêtements » dans les catégories par défaut.
        assert_eq!(categorie_du_genre(&f, Genre::Habillement), None);
    }

    #[test]
    fn module_absent_donc_inactif() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatOcr::nouveau(Some(d.path().to_path_buf()), None);
        let r = ReglagesOcr {
            actif: true,
            ..ReglagesOcr::default()
        };
        module::ecrire_reglages(&d.path().join("ocr.json"), &r).unwrap();
        // Activé dans les réglages, mais fichiers absents : les tickets passent par l'IA.
        assert!(!etat.actif());
        assert_eq!(etat.vue().module, EtatModule::Absent);
    }
}

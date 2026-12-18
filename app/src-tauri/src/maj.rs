//! Mise à jour automatique (F-77 à F-83, tâche 1d.11).
//!
//! Le plugin `tauri-plugin-updater` n'est branché que si `tauri.conf.json` (ou la configuration
//! ajoutée par le workflow Release quand les clés de signature existent) contient `plugins.updater`.
//! Sans cela, l'application démarre normalement et répond « inactive » : rien ne casse tant que la
//! clé de signature n'a pas été créée.
//!
//! **Version portable** (tâche 1d.12, `pointo.exe` seul) : le plugin lancerait l'installateur à la
//! place, ce qu'on évite. On lit à la place `latest-portable.json` (joint à la release avec
//! `Pointo_<version>_x64_portable.exe` et signé avec la même clé), on laisse le plugin télécharger
//! l'exécutable **et vérifier sa signature**, puis on remplace nous-mêmes `pointo.exe` : l'ancien est
//! renommé en `pointo.exe.ancien` (Windows autorise de renommer un exécutable en cours), le nouveau
//! prend sa place, et Pointo se relance. Rien n'est écrit en dehors du dossier de l'exécutable, et
//! seulement sur clic de l'utilisateur ; si ce dossier n'est pas modifiable, l'ancien exécutable
//! reste en place.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

use crate::session::{Etat, Reouverture};

/// Vrai quand le plugin de mise à jour a été branché au démarrage.
pub struct MiseAJourActive(pub bool);

/// Branche le plugin si la configuration le demande. Renvoie `true` s'il l'a fait.
pub fn brancher(app: &tauri::App) -> bool {
    if !app.config().plugins.0.contains_key("updater") {
        return false;
    }
    app.handle()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .is_ok()
}

/// Résultat d'une recherche de mise à jour, tel que l'interface l'affiche.
#[derive(Serialize)]
pub struct ResultatMaj {
    /// `inactive` (pas de clé de signature), `a_jour` ou `disponible` ; `portable` est la version
    /// portable qui ne sait pas se mettre à jour (adresse de mise à jour introuvable).
    statut: &'static str,
    version: Option<String>,
    notes: Option<String>,
    /// Vrai pour la version portable : l'exécutable sera remplacé au lieu de lancer un installateur.
    portable: bool,
}

impl ResultatMaj {
    fn simple(statut: &'static str) -> Self {
        Self {
            statut,
            version: None,
            notes: None,
            portable: false,
        }
    }
}

/// Plateforme écrite dans `latest-portable.json` par le workflow Release.
const CIBLE_PORTABLE: &str = "windows-x86_64";
const SUFFIXE_ANCIEN: &str = ".ancien";
const SUFFIXE_NOUVEAU: &str = ".nouveau";

/// Adresse de `latest-portable.json`, déduite de celle de `latest.json` (même dossier de release).
fn url_portable(endpoint: &str) -> Option<String> {
    let base = endpoint.strip_suffix("latest.json")?;
    Some(format!("{base}latest-portable.json"))
}

/// Cherche la mise à jour de la version portable. `Ok(None)` : à jour.
async fn verifier_portable(
    app: &AppHandle,
) -> Result<Option<tauri_plugin_updater::Update>, String> {
    let config = app.config().plugins.0.get("updater").cloned();
    let adresse = config
        .as_ref()
        .and_then(|c| c.get("endpoints")?.get(0)?.as_str().map(str::to_owned))
        .and_then(|e| url_portable(&e))
        .and_then(|u| u.parse::<tauri::Url>().ok())
        .ok_or("Adresse de mise à jour de la version portable introuvable.")?;
    app.updater_builder()
        .target(CIBLE_PORTABLE)
        .endpoints(vec![adresse])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())
}

/// Chemin voisin de `exe` avec un suffixe ajouté au nom (`pointo.exe` → `pointo.exe.ancien`).
fn voisin(exe: &Path, suffixe: &str) -> PathBuf {
    let mut nom = exe.as_os_str().to_owned();
    nom.push(suffixe);
    PathBuf::from(nom)
}

/// Remplace `exe` par `octets` (le nouvel exécutable, déjà vérifié par signature), dans le même
/// dossier uniquement. En cas d'échec, l'ancien exécutable est remis en place.
pub fn remplacer_executable(exe: &Path, octets: &[u8]) -> Result<(), String> {
    if octets.len() < 1024 || &octets[..2] != b"MZ" {
        return Err("Le fichier téléchargé n'est pas un exécutable Windows.".into());
    }
    let nouveau = voisin(exe, SUFFIXE_NOUVEAU);
    let ancien = voisin(exe, SUFFIXE_ANCIEN);
    let impossible = |e: std::io::Error| {
        format!(
            "Le dossier de Pointo n'est pas modifiable ({e}). Téléchargez la nouvelle version à la main."
        )
    };
    std::fs::write(&nouveau, octets).map_err(impossible)?;
    let _ = std::fs::remove_file(&ancien);
    if let Err(e) = std::fs::rename(exe, &ancien) {
        let _ = std::fs::remove_file(&nouveau);
        return Err(impossible(e));
    }
    if let Err(e) = std::fs::rename(&nouveau, exe) {
        let _ = std::fs::rename(&ancien, exe);
        let _ = std::fs::remove_file(&nouveau);
        return Err(impossible(e));
    }
    Ok(())
}

/// Au démarrage : supprime l'exécutable laissé par la mise à jour précédente (silencieux).
pub fn nettoyer_ancien() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(voisin(&exe, SUFFIXE_ANCIEN));
        let _ = std::fs::remove_file(voisin(&exe, SUFFIXE_NOUVEAU));
    }
}

/// Vrai si l'exécutable a été posé par un installateur (NSIS : `uninstall.exe` à côté ;
/// MSI : dossier « Program Files »). Faux pour la version portable.
pub fn est_installee(exe: &Path) -> bool {
    let Some(dossier) = exe.parent() else {
        return false;
    };
    dossier.join("uninstall.exe").is_file()
        || dossier
            .components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with("Program Files"))
}

fn installee() -> bool {
    std::env::current_exe().is_ok_and(|exe| est_installee(&exe))
}

#[tauri::command]
pub async fn verifier_mise_a_jour(app: AppHandle) -> Result<ResultatMaj, String> {
    if !app.state::<MiseAJourActive>().0 {
        return Ok(ResultatMaj::simple("inactive"));
    }
    if !installee() {
        return match verifier_portable(&app).await {
            Ok(Some(maj)) => Ok(ResultatMaj {
                statut: "disponible",
                version: Some(maj.version.clone()),
                notes: maj.body.clone(),
                portable: true,
            }),
            Ok(None) => Ok(ResultatMaj::simple("a_jour")),
            // Release sans `latest-portable.json` (publiée avant la 0.1.8) : pas d'erreur, on le dit.
            Err(_) => Ok(ResultatMaj::simple("portable")),
        };
    }
    let updater = app.updater().map_err(|e| e.to_string())?;
    match updater.check().await.map_err(|e| e.to_string())? {
        Some(maj) => Ok(ResultatMaj {
            statut: "disponible",
            version: Some(maj.version.clone()),
            notes: maj.body.clone(),
            portable: false,
        }),
        None => Ok(ResultatMaj::simple("a_jour")),
    }
}

#[tauri::command]
pub async fn installer_mise_a_jour(app: AppHandle) -> Result<(), String> {
    if !app.state::<MiseAJourActive>().0 {
        return Err("La mise à jour automatique n'est pas disponible ici.".into());
    }
    if !installee() {
        return installer_portable(&app).await;
    }
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(maj) = updater.check().await.map_err(|e| e.to_string())? else {
        return Err("Aucune mise à jour à installer.".into());
    };
    // Téléchargement d'abord (le fichier reste ouvert pendant ce temps), puis enregistrement
    // et fermeture du fichier, enfin installation : l'installateur arrête Pointo sans lui
    // laisser le temps de fermer quoi que ce soit.
    let octets = maj
        .download(suivi(&app), || {})
        .await
        .map_err(|e| e.to_string())?;
    let reouverture = fermer_fichier_ouvert(&app)?;
    if let Err(e) = maj.install(octets) {
        rouvrir_apres_echec(&app, reouverture);
        return Err(e.to_string());
    }
    app.restart()
}

/// Enregistre puis ferme le fichier ouvert avant de remplacer Pointo. Si l'enregistrement
/// échoue, rien n'est fermé et la mise à jour s'arrête là (message à l'utilisateur).
fn fermer_fichier_ouvert(app: &AppHandle) -> Result<Option<Reouverture>, String> {
    let r = app.state::<Etat>().avec(|s| s.fermer_pour_mise_a_jour())?;
    let _ = app.emit("fichier-ferme-pour-maj", ());
    Ok(r)
}

/// Installation échouée : le fichier fermé juste avant est rouvert comme il était.
fn rouvrir_apres_echec(app: &AppHandle, reouverture: Option<Reouverture>) {
    if let Some(r) = reouverture {
        let _ = app.state::<Etat>().avec(|s| s.rouvrir(r));
    }
}

/// Avancement du téléchargement, envoyé à l'interface (événement `maj-progression`) pour la barre
/// de chargement : au plus une fois par pour cent reçu.
#[derive(Clone, Serialize)]
struct Progression {
    recus: u64,
    total: Option<u64>,
}

fn suivi(app: &AppHandle) -> impl FnMut(usize, Option<u64>) {
    let app = app.clone();
    let mut recus: u64 = 0;
    let mut dernier: u64 = u64::MAX;
    move |morceau, total| {
        recus += morceau as u64;
        let palier = match total {
            Some(t) if t > 0 => recus * 100 / t,
            _ => recus / 1_000_000,
        };
        if palier != dernier {
            dernier = palier;
            let _ = app.emit("maj-progression", Progression { recus, total });
        }
    }
}

/// Télécharge la version portable plus récente (signature vérifiée par le plugin avant tout
/// remplacement), remplace l'exécutable, puis relance Pointo.
async fn installer_portable(app: &AppHandle) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let Some(maj) = verifier_portable(app).await? else {
        return Err("Aucune mise à jour à installer.".into());
    };
    let octets = maj
        .download(suivi(app), || {})
        .await
        .map_err(|e| e.to_string())?;
    // Fichier enregistré et fermé avant tout remplacement : la nouvelle version le rouvre libre.
    let reouverture = fermer_fichier_ouvert(app)?;
    if let Err(e) = remplacer_executable(&exe, &octets) {
        rouvrir_apres_echec(app, reouverture);
        return Err(e);
    }
    // On relance le chemin d'origine : après le renommage, `current_exe` peut désigner l'ancien fichier.
    std::process::Command::new(&exe)
        .args([ARGUMENT_APRES_MAJ, &std::process::id().to_string()])
        .spawn()
        .map_err(|e| format!("La mise à jour est installée, mais Pointo n'a pas pu se relancer ({e}). Relancez-le à la main."))?;
    app.exit(0);
    Ok(())
}

/// Argument passé à la version relancée après une mise à jour, suivi du numéro de processus
/// de l'ancienne version.
const ARGUMENT_APRES_MAJ: &str = "--apres-maj";

/// Attend (15 s au plus) la fin de l'ancienne version quand Pointo est relancé par une mise à
/// jour (`--apres-maj <pid>`). Rien sinon.
pub fn attendre_fin_ancienne_version(arguments: &[String]) {
    let Some(pid) = pid_apres_maj(arguments) else {
        return;
    };
    let mut systeme = sysinfo::System::new();
    let pid = sysinfo::Pid::from_u32(pid);
    let fin = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while std::time::Instant::now() < fin {
        systeme.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
        if systeme.process(pid).is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}

fn pid_apres_maj(arguments: &[String]) -> Option<u32> {
    let i = arguments.iter().position(|a| a == ARGUMENT_APRES_MAJ)?;
    arguments.get(i + 1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numero_de_l_ancienne_version() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            pid_apres_maj(&args(&["pointo.exe", "--apres-maj", "4242"])),
            Some(4242)
        );
        assert_eq!(pid_apres_maj(&args(&["pointo.exe", "compte.pointo"])), None);
        assert_eq!(pid_apres_maj(&args(&["pointo.exe", "--apres-maj"])), None);
        // Aucun processus à attendre : rend la main tout de suite.
        attendre_fin_ancienne_version(&args(&["pointo.exe"]));
    }

    #[test]
    fn version_portable_reconnue() {
        let dossier = tempfile::tempdir().unwrap();
        let exe = dossier.path().join("pointo.exe");
        assert!(!est_installee(&exe));
    }

    #[test]
    fn installation_nsis_reconnue() {
        let dossier = tempfile::tempdir().unwrap();
        std::fs::write(dossier.path().join("uninstall.exe"), b"").unwrap();
        assert!(est_installee(&dossier.path().join("pointo.exe")));
    }

    #[test]
    fn installation_msi_reconnue() {
        assert!(est_installee(Path::new(
            r"C:\Program Files\Pointo\pointo.exe"
        )));
        assert!(est_installee(Path::new(
            "/Program Files (x86)/Pointo/pointo.exe"
        )));
    }

    fn exe_factice(contenu: &[u8]) -> Vec<u8> {
        let mut v = b"MZ".to_vec();
        v.extend_from_slice(contenu);
        v.resize(2048, 0);
        v
    }

    #[test]
    fn adresse_du_fichier_portable() {
        assert_eq!(
            url_portable("https://github.com/x/pointo/releases/latest/download/latest.json")
                .as_deref(),
            Some("https://github.com/x/pointo/releases/latest/download/latest-portable.json")
        );
        assert_eq!(url_portable("https://exemple.fr/autre"), None);
    }

    #[test]
    fn remplacement_de_l_executable() {
        let dossier = tempfile::tempdir().unwrap();
        let exe = dossier.path().join("pointo.exe");
        std::fs::write(&exe, exe_factice(b"ancien")).unwrap();
        let neuf = exe_factice(b"nouveau");
        remplacer_executable(&exe, &neuf).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), neuf);
        assert_eq!(
            std::fs::read(voisin(&exe, SUFFIXE_ANCIEN)).unwrap(),
            exe_factice(b"ancien")
        );
        assert!(!voisin(&exe, SUFFIXE_NOUVEAU).exists());
        // Une deuxième mise à jour écrase l'ancien reste de la première.
        let encore = exe_factice(b"encore");
        remplacer_executable(&exe, &encore).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), encore);
    }

    #[test]
    fn fichier_invalide_refuse_sans_toucher_l_executable() {
        let dossier = tempfile::tempdir().unwrap();
        let exe = dossier.path().join("pointo.exe");
        std::fs::write(&exe, exe_factice(b"ancien")).unwrap();
        assert!(remplacer_executable(&exe, b"<html>erreur 404</html>").is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), exe_factice(b"ancien"));
        assert!(!voisin(&exe, SUFFIXE_ANCIEN).exists());
    }

    #[test]
    fn echec_remet_l_ancien_en_place() {
        let dossier = tempfile::tempdir().unwrap();
        let exe = dossier.path().join("absent.exe");
        // Pas d'exécutable à renommer : l'erreur est renvoyée, rien ne reste.
        assert!(remplacer_executable(&exe, &exe_factice(b"x")).is_err());
        assert!(!voisin(&exe, SUFFIXE_NOUVEAU).exists());
    }
}

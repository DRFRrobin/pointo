//! Mise à jour automatique (F-77 à F-83, tâche 1d.11).
//!
//! Le plugin `tauri-plugin-updater` n'est branché que si `tauri.conf.json` (ou la configuration
//! ajoutée par le workflow Release quand les clés de signature existent) contient `plugins.updater`.
//! Sans cela, l'application démarre normalement et répond « inactive » : rien ne casse tant que la
//! clé de signature n'a pas été créée. La version portable (exécutable seul) ne se met pas à jour
//! toute seule : l'installateur serait lancé à sa place, ce qu'on évite.

use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::UpdaterExt;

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
    /// `inactive` (pas de clé de signature), `portable`, `a_jour` ou `disponible`.
    statut: &'static str,
    version: Option<String>,
    notes: Option<String>,
}

impl ResultatMaj {
    fn simple(statut: &'static str) -> Self {
        Self {
            statut,
            version: None,
            notes: None,
        }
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
        return Ok(ResultatMaj::simple("portable"));
    }
    let updater = app.updater().map_err(|e| e.to_string())?;
    match updater.check().await.map_err(|e| e.to_string())? {
        Some(maj) => Ok(ResultatMaj {
            statut: "disponible",
            version: Some(maj.version.clone()),
            notes: maj.body.clone(),
        }),
        None => Ok(ResultatMaj::simple("a_jour")),
    }
}

#[tauri::command]
pub async fn installer_mise_a_jour(app: AppHandle) -> Result<(), String> {
    if !app.state::<MiseAJourActive>().0 || !installee() {
        return Err("La mise à jour automatique n'est pas disponible ici.".into());
    }
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(maj) = updater.check().await.map_err(|e| e.to_string())? else {
        return Err("Aucune mise à jour à installer.".into());
    };
    maj.download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}

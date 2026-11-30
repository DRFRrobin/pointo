//! Écran de démarrage : une petite fenêtre animée (`public/demarrage.html`) s'affiche dès le
//! lancement ; la fenêtre principale, cachée, se charge derrière. Quand l'interface est prête,
//! elle le signale ; l'écran de démarrage termine son animation, puis cède la place.

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

/// Étiquette de la fenêtre déclarée dans `tauri.conf.json`.
pub const FENETRE: &str = "demarrage";
/// Si l'interface ne se signale jamais, la fenêtre principale s'affiche quand même.
const DELAI_SECOURS: Duration = Duration::from_secs(15);

fn montrer_principale(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if !w.is_visible().unwrap_or(true) {
            let _ = w.show();
            crate::fenetre::appliquer_agrandissement(&w);
            let _ = w.set_focus();
        }
    }
}

/// Affiche la fenêtre principale puis ferme l'écran de démarrage (dans cet ordre, sans
/// clignotement : l'écran de démarrage reste au premier plan jusqu'à sa fermeture).
fn terminer(app: &AppHandle) {
    montrer_principale(app);
    if let Some(w) = app.get_webview_window(FENETRE) {
        let _ = w.close();
    }
}

/// Filet de sécurité, lancé au démarrage.
pub fn brancher(app: &tauri::App) {
    let app = app.handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(DELAI_SECOURS);
        terminer(&app);
    });
}

/// L'interface principale est prête : l'écran de démarrage est prévenu et finit son animation.
#[tauri::command]
pub async fn demarrage_pret(app: AppHandle) {
    if app.get_webview_window(FENETRE).is_some() {
        let _ = app.emit_to(FENETRE, "demarrage-fini", ());
    } else {
        montrer_principale(&app);
    }
}

/// Appelé par l'écran de démarrage à la fin de son fondu de sortie.
#[tauri::command]
pub async fn fermer_demarrage(app: AppHandle) {
    terminer(&app);
}

//! Mémoire rendue à Windows quand elle ne sert pas : le moteur de lecture des tickets quitte la
//! mémoire après quelques minutes sans ticket, et tout ce qui peut l'être est libéré quand la
//! fenêtre est réduite (cache du fichier de comptes, moteur des tickets). Rien n'est perdu :
//! chaque élément se recharge tout seul à la prochaine utilisation.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager, WindowEvent};

use crate::ocr::{EtatOcr, INACTIVITE_MOTEUR};
use crate::session::Etat;

/// Fréquence de la vérification du moteur des tickets inutilisé.
const VERIFICATION: Duration = Duration::from_secs(60);

/// Fenêtre réduite : cache du fichier ouvert et moteur des tickets rendus à Windows.
fn liberer(app: &AppHandle) {
    if let Some(etat) = app.try_state::<Etat>() {
        // Une commande en cours garde le fichier : on ne l'attend pas.
        if let Ok(session) = etat.session.try_lock() {
            if let Ok(f) = session.fichier() {
                let _ = f.liberer_memoire();
            }
        }
    }
    if let Some(ocr) = app.try_state::<EtatOcr>() {
        ocr.liberer_si_inactif(Duration::ZERO);
    }
}

pub fn brancher(app: &tauri::App) {
    let handle = app.handle().clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(VERIFICATION);
        if let Some(ocr) = handle.try_state::<EtatOcr>() {
            ocr.liberer_si_inactif(INACTIVITE_MOTEUR);
        }
    });

    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    let fenetre = w.clone();
    let reduite = Arc::new(AtomicBool::new(false));
    w.on_window_event(move |evenement| {
        if let WindowEvent::Resized(_) = evenement {
            let maintenant = fenetre.is_minimized().unwrap_or(false);
            // Seulement au moment où la fenêtre est réduite, et hors du fil de la fenêtre.
            if maintenant && !reduite.swap(true, Ordering::SeqCst) {
                let app = fenetre.app_handle().clone();
                std::thread::spawn(move || liberer(&app));
            } else if !maintenant {
                reduite.store(false, Ordering::SeqCst);
            }
        }
    });
}

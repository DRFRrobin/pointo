//! Mémoire rendue à Windows quand elle ne sert pas, selon le profil du PC (`ressources.rs`) :
//! l'agent ACP et le moteur de lecture des tickets quittent la mémoire après un délai sans
//! usage (court sur un PC modeste, long sur un PC bien doté), et tout ce qui peut l'être est
//! libéré quand la fenêtre est réduite ou quand la mémoire libre du PC devient rare (cache du
//! fichier de comptes, moteur des tickets, agent ACP) ; l'interface s'allège aussi (`affichage
//! léger`). Rien
//! n'est perdu : chaque élément se recharge tout seul à la prochaine utilisation.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, WindowEvent};

use crate::ocr::EtatOcr;
use crate::ressources::EtatRessources;
use crate::session::Etat;

/// Fréquence de la mesure de la mémoire libre et de la vérification des outils inutilisés.
const VERIFICATION: Duration = Duration::from_secs(15);
/// Fenêtre réduite ou mémoire rare : l'agent ACP est arrêté s'il n'a pas servi depuis ce délai
/// (une réponse en cours d'écriture n'est pas interrompue).
const AGENT_LIBERABLE: Duration = Duration::from_secs(30);

/// Délais du profil en vigueur appliqués : agent et moteur inutilisés arrêtés, fils de calcul.
pub fn appliquer_delais(app: &AppHandle) {
    let Some(res) = app.try_state::<EtatRessources>() else {
        return;
    };
    let limites = res.limites();
    if let Some(ocr) = app.try_state::<EtatOcr>() {
        ocr.definir_fils(limites.fils_ocr);
        ocr.liberer_si_inactif(limites.ocr_inactif);
    }
    crate::ia::liberer_agent_acp_si_inactif(limites.agent_inactif);
}

/// Tout ce qui peut l'être rendu à Windows : cache du fichier ouvert, moteur des tickets,
/// agent ACP inutilisé.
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
    crate::ia::liberer_agent_acp_si_inactif(AGENT_LIBERABLE);
}

/// Prévient l'interface (affichage allégé ou non, Paramètres).
fn signaler(app: &AppHandle) {
    if let Some(res) = app.try_state::<EtatRessources>() {
        let _ = app.emit("ressources", res.vue());
    }
}

pub fn brancher(app: &tauri::App) {
    let handle = app.handle().clone();
    appliquer_delais(&handle);
    std::thread::spawn(move || {
        let mut leger = None;
        loop {
            std::thread::sleep(VERIFICATION);
            let Some(res) = handle.try_state::<EtatRessources>() else {
                continue;
            };
            let avant = res.penurie();
            let (_, debut) = res.actualiser();
            if debut {
                // Un autre programme a besoin de mémoire : on rend tout de suite ce qu'on peut.
                liberer(&handle);
            }
            appliquer_delais(&handle);
            let maintenant = res.limites().affichage_leger;
            if leger != Some(maintenant) || avant != res.penurie() {
                if leger.is_some() {
                    signaler(&handle);
                }
                leger = Some(maintenant);
            }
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
            // Seulement au moment où la fenêtre est réduite, hors du fil de la fenêtre.
            if maintenant && !reduite.swap(true, Ordering::SeqCst) {
                let app = fenetre.app_handle().clone();
                std::thread::spawn(move || {
                    let res = app.try_state::<EtatRessources>();
                    let tout = res.as_ref().is_none_or(|r| r.limites().liberer_si_reduite);
                    if tout {
                        liberer(&app);
                    } else {
                        // PC bien doté : seul le cache du fichier (vite rempli de nouveau) est rendu.
                        if let Some(etat) = app.try_state::<Etat>() {
                            if let Ok(session) = etat.session.try_lock() {
                                if let Ok(f) = session.fichier() {
                                    let _ = f.liberer_memoire();
                                }
                            }
                        }
                    }
                });
            } else if !maintenant {
                reduite.store(false, Ordering::SeqCst);
            }
        }
    });
}

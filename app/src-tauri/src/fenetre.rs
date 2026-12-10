//! Fenêtre principale : elle se rouvre comme à la dernière fermeture (agrandie ou non, même
//! taille), mais toujours **sur l'écran principal**, centrée dans sa zone de travail : jamais
//! sur un écran débranché depuis.
//!
//! La fenêtre n'a pas de barre de titre Windows : ses boutons Réduire / Agrandir / Fermer sont
//! dans la barre bleue de l'interface (glisser, double-clic, ancrage aux bords et redimensionnement
//! sont assurés par Tauri ; le survol du bouton Agrandir ouvre les dispositions de Windows 11
//! grâce au module `tauri-plugin-snap-layout`). Le clic droit sur la barre ouvre le menu de la
//! fenêtre ci-dessous, comme le menu système de Windows.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::{
    LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewWindow,
    WindowEvent,
};

/// Taille minimale, comme dans `tauri.conf.json` (en pixels logiques).
const MINIMUM: (u32, u32) = (640, 600);
/// Taille de la première ouverture.
const DEFAUT: (u32, u32) = (1200, 800);

/// Ce qui est mémorisé (`fenetre.json` dans le dossier de données de Pointo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EtatFenetre {
    pub agrandie: bool,
    /// Taille « normale » (hors agrandissement), en pixels logiques.
    pub largeur: u32,
    pub hauteur: u32,
}

impl Default for EtatFenetre {
    fn default() -> Self {
        Self {
            agrandie: false,
            largeur: DEFAUT.0,
            hauteur: DEFAUT.1,
        }
    }
}

/// Lit l'état mémorisé ; un fichier absent ou abîmé donne l'état par défaut.
pub fn lire(chemin: &Path) -> EtatFenetre {
    std::fs::read_to_string(chemin)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Taille et position (en pixels physiques) dans la zone de travail de l'écran principal
/// (`zone` : x, y, largeur, hauteur). La taille est bornée entre le minimum et la zone, puis
/// la fenêtre est centrée.
pub fn placement(
    taille: (u32, u32),
    minimum: (u32, u32),
    zone: (i32, i32, u32, u32),
) -> ((i32, i32), (u32, u32)) {
    let (zx, zy, zl, zh) = zone;
    let borner = |v: u32, min: u32, max: u32| v.max(min.min(max)).min(max);
    let l = borner(taille.0, minimum.0, zl);
    let h = borner(taille.1, minimum.1, zh);
    let decalage = |reste: u32| i32::try_from(reste / 2).unwrap_or(0);
    ((zx + decalage(zl - l), zy + decalage(zh - h)), (l, h))
}

/// Une taille enregistrée doit être plausible ; sinon on reprend la taille par défaut.
fn valide(e: EtatFenetre) -> EtatFenetre {
    let plausible = |v: u32, min: u32| (min / 2..=20_000).contains(&v);
    if plausible(e.largeur, MINIMUM.0) && plausible(e.hauteur, MINIMUM.1) {
        e
    } else {
        EtatFenetre {
            agrandie: e.agrandie,
            ..EtatFenetre::default()
        }
    }
}

/// Suivi pendant l'exécution, enregistré à la fermeture.
pub struct SuiviFenetre {
    chemin: Option<PathBuf>,
    etat: Mutex<EtatFenetre>,
}

impl SuiviFenetre {
    pub fn agrandie(&self) -> bool {
        self.etat.lock().map(|e| e.agrandie).unwrap_or(false)
    }
}

/// Au lancement (fenêtre encore cachée) : taille mémorisée, centrée sur l'écran principal.
/// L'agrandissement éventuel est fait juste après l'affichage (`appliquer_agrandissement`).
pub fn brancher(app: &tauri::App, donnees: Option<&Path>) {
    let chemin = donnees.map(|d| d.join("fenetre.json"));
    let etat = valide(chemin.as_deref().map(lire).unwrap_or_default());
    app.manage(SuiviFenetre {
        chemin,
        etat: Mutex::new(etat),
    });
    if let Some(w) = app.get_webview_window("main") {
        placer(&w, etat);
        suivre(&w);
        brancher_menu(&w);
    }
    if let Some(w) = app.get_webview_window(crate::demarrage::FENETRE) {
        centrer_sur_principal(&w);
    }
}

fn ecran_principal(w: &WebviewWindow) -> Option<tauri::Monitor> {
    w.primary_monitor()
        .ok()
        .flatten()
        .or_else(|| w.current_monitor().ok().flatten())
}

fn placer(w: &WebviewWindow, etat: EtatFenetre) {
    let Some(ecran) = ecran_principal(w) else {
        return;
    };
    let echelle = ecran.scale_factor();
    let zone = ecran.work_area();
    let voulue: PhysicalSize<u32> =
        LogicalSize::new(etat.largeur, etat.hauteur).to_physical(echelle);
    let minimum: PhysicalSize<u32> = LogicalSize::new(MINIMUM.0, MINIMUM.1).to_physical(echelle);
    let ((x, y), (l, h)) = placement(
        (voulue.width, voulue.height),
        (minimum.width, minimum.height),
        (
            zone.position.x,
            zone.position.y,
            zone.size.width,
            zone.size.height,
        ),
    );
    let _ = w.set_size(PhysicalSize::new(l, h));
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

fn centrer_sur_principal(w: &WebviewWindow) {
    let (Some(ecran), Ok(taille)) = (ecran_principal(w), w.outer_size()) else {
        return;
    };
    let zone = ecran.work_area();
    let ((x, y), _) = placement(
        (taille.width, taille.height),
        (0, 0),
        (
            zone.position.x,
            zone.position.y,
            zone.size.width,
            zone.size.height,
        ),
    );
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

/// Une fois la fenêtre affichée : la réagrandit si elle l'était à la fermeture.
pub fn appliquer_agrandissement(w: &WebviewWindow) {
    if w.state::<SuiviFenetre>().agrandie() {
        let _ = w.maximize();
    }
}

/// Note la taille normale à chaque redimensionnement et l'agrandissement, puis enregistre le
/// tout à la fermeture.
fn suivre(w: &WebviewWindow) {
    let fenetre = w.clone();
    w.on_window_event(move |evenement| match evenement {
        WindowEvent::Resized(_) => noter(&fenetre),
        WindowEvent::CloseRequested { .. } => {
            noter(&fenetre);
            enregistrer(&fenetre);
        }
        _ => {}
    });
}

fn noter(w: &WebviewWindow) {
    // Fenêtre pas encore montrée (lancement) ou réduite : rien à retenir.
    if !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) {
        return;
    }
    let agrandie = w.is_maximized().unwrap_or(false) || w.is_fullscreen().unwrap_or(false);
    let suivi = w.state::<SuiviFenetre>();
    let Ok(mut etat) = suivi.etat.lock() else {
        return;
    };
    etat.agrandie = agrandie;
    if !agrandie {
        if let (Ok(taille), Ok(echelle)) = (w.inner_size(), w.scale_factor()) {
            let logique: LogicalSize<u32> = taille.to_logical(echelle);
            etat.largeur = logique.width;
            etat.hauteur = logique.height;
        }
    }
}

fn enregistrer(w: &WebviewWindow) {
    let suivi = w.state::<SuiviFenetre>();
    let (Some(chemin), Ok(etat)) = (&suivi.chemin, suivi.etat.lock()) else {
        return;
    };
    if let Ok(json) = serde_json::to_string(&*etat) {
        let _ = crate::session::ecrire_sans_risque(chemin, json.as_bytes());
    }
}

/// Libellés du menu de la fenêtre, dans la langue de l'interface.
#[derive(Debug, Deserialize)]
pub struct LibellesMenuFenetre {
    pub restaurer: String,
    pub reduire: String,
    pub agrandir: String,
    pub fermer: String,
}

const MENU_RESTAURER: &str = "fenetre-restaurer";
const MENU_REDUIRE: &str = "fenetre-reduire";
const MENU_AGRANDIR: &str = "fenetre-agrandir";
const MENU_FERMER: &str = "fenetre-fermer";

/// Menu de la fenêtre (clic droit sur une zone libre de la barre bleue), à la position du
/// pointeur (`x`, `y` en pixels de la page) : Restaurer, Réduire, Agrandir, Fermer, comme le
/// menu système d'une fenêtre Windows. Menu natif : il prend l'apparence de Windows.
#[tauri::command]
pub fn menu_fenetre(
    webview_window: WebviewWindow,
    x: f64,
    y: f64,
    libelles: LibellesMenuFenetre,
) -> Result<(), String> {
    let agrandie = webview_window.is_maximized().unwrap_or(false);
    let app = webview_window.app_handle();
    let element = |id: &str, texte: &str, actif: bool, raccourci: Option<&str>| {
        MenuItem::with_id(app, id, texte, actif, raccourci).map_err(|e| e.to_string())
    };
    let restaurer = element(MENU_RESTAURER, &libelles.restaurer, agrandie, None)?;
    let reduire = element(MENU_REDUIRE, &libelles.reduire, true, None)?;
    let agrandir = element(MENU_AGRANDIR, &libelles.agrandir, !agrandie, None)?;
    let separateur = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let fermer = element(MENU_FERMER, &libelles.fermer, true, Some("Alt+F4"))?;
    let menu = Menu::with_items(
        app,
        &[&restaurer, &reduire, &agrandir, &separateur, &fermer],
    )
    .map_err(|e| e.to_string())?;
    webview_window
        .popup_menu_at(&menu, LogicalPosition::new(x, y))
        .map_err(|e| e.to_string())
}

/// Actions du menu de la fenêtre.
fn brancher_menu(w: &WebviewWindow) {
    w.on_menu_event(|fenetre, evenement| {
        let _ = match evenement.id().as_ref() {
            MENU_RESTAURER => fenetre.unmaximize(),
            MENU_REDUIRE => fenetre.minimize(),
            MENU_AGRANDIR => fenetre.maximize(),
            MENU_FERMER => fenetre.close(),
            _ => Ok(()),
        };
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZONE: (i32, i32, u32, u32) = (0, 0, 1920, 1040);

    #[test]
    fn centree_dans_la_zone_de_travail() {
        assert_eq!(
            placement((1200, 800), MINIMUM, ZONE),
            ((360, 120), (1200, 800))
        );
        // Écran principal qui ne commence pas en (0, 0) (barre des tâches à gauche).
        assert_eq!(
            placement((1200, 800), MINIMUM, (60, 0, 1860, 1080)),
            ((390, 140), (1200, 800))
        );
    }

    #[test]
    fn taille_bornee_a_l_ecran_et_au_minimum() {
        // Plus grande que l'écran (ancien écran plus grand) : ramenée à la zone de travail.
        assert_eq!(
            placement((3000, 2000), MINIMUM, ZONE),
            ((0, 0), (1920, 1040))
        );
        // Trop petite : ramenée au minimum.
        assert_eq!(
            placement((300, 200), MINIMUM, ZONE),
            ((640, 220), (640, 600))
        );
        // Écran plus petit que le minimum : la zone l'emporte.
        assert_eq!(
            placement((1200, 800), MINIMUM, (0, 0, 800, 560)),
            ((0, 0), (800, 560))
        );
    }

    #[test]
    fn etat_lu_ou_par_defaut() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("fenetre.json");
        assert_eq!(lire(&chemin), EtatFenetre::default());
        std::fs::write(&chemin, "pas du json").unwrap();
        assert_eq!(lire(&chemin), EtatFenetre::default());
        std::fs::write(&chemin, r#"{"agrandie":true,"largeur":1400,"hauteur":900}"#).unwrap();
        let e = lire(&chemin);
        assert!(e.agrandie);
        assert_eq!((e.largeur, e.hauteur), (1400, 900));
        // Taille absurde : on garde l'agrandissement, avec la taille par défaut.
        let absurde = valide(EtatFenetre {
            agrandie: true,
            largeur: 0,
            hauteur: 4_000_000,
        });
        assert_eq!(
            absurde,
            EtatFenetre {
                agrandie: true,
                ..EtatFenetre::default()
            }
        );
    }
}

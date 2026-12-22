//! Ouvrir les fichiers `.pointo` avec la **version portable** (`pointo.exe` seul, sans
//! installateur). L'installateur (NSIS ou MSI) déclare lui-même l'association ; la version
//! portable ne déclarait rien, et Windows ne proposait alors que « Une seule fois » quand on la
//! choisissait pour ouvrir un `.pointo`.
//!
//! Paramètres › Fichiers .pointo écrit pour l'utilisateur courant (`HKCU\Software\Classes`, sans
//! droits d'administrateur) une classe à part, `Pointo.Portable`, qui ouvre les fichiers avec ce
//! `pointo.exe`, et la déclare à Windows comme application capable d'ouvrir les `.pointo`. Si
//! l'utilisateur avait déjà choisi une autre application (choix protégé par Windows, que Pointo
//! ne peut pas modifier), Pointo ouvre la page « Applications par défaut » de Windows sur
//! Pointo. La classe de la version installée (`Pointo.Fichier`) n'est jamais modifiée.

use serde::Serialize;
use std::path::Path;

/// Classe de fichier de la version portable (distincte de `Pointo.Fichier`, celle de
/// l'installateur, pour ne jamais casser une version installée).
pub const CLASSE: &str = "Pointo.Portable";
/// Classe déclarée par l'installateur (`tauri.conf.json` › fileAssociations).
pub const CLASSE_INSTALLEE: &str = "Pointo.Fichier";
/// Nom sous lequel Pointo portable est déclaré à Windows (`RegisteredApplications`).
pub const NOM_ENREGISTRE: &str = "PointoPortable";
/// Clé des « capacités » (types de fichiers que l'application sait ouvrir), sous HKCU.
pub const CLE_CAPACITES: &str = r"Software\Pointo\Portable\Capabilities";
/// Page « Applications par défaut » de Windows, ouverte sur Pointo portable.
pub const PAGE_PAR_DEFAUT: &str = "ms-settings:defaultapps?registeredAppUser=PointoPortable";

/// Commande d'ouverture écrite dans le registre : `"C:\…\pointo.exe" "%1"`.
pub fn commande_ouverture(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

/// Exécutable d'une commande d'ouverture (`"C:\…\pointo.exe" "%1"` → `C:\…\pointo.exe`).
pub fn exe_de_commande(commande: &str) -> Option<String> {
    let c = commande.trim();
    let exe = match c.strip_prefix('"') {
        Some(reste) => reste.split('"').next()?,
        None => c.split_whitespace().next()?,
    };
    (!exe.is_empty()).then(|| exe.to_string())
}

/// Même fichier ? (Windows ne distingue pas les majuscules.)
pub fn meme_chemin(a: &str, b: &Path) -> bool {
    let b = b.display().to_string();
    a.trim().replace('/', "\\").to_lowercase() == b.replace('/', "\\").to_lowercase()
}

/// Ce que Windows ouvre vraiment : le choix de l'utilisateur (`UserChoice`) l'emporte sur la
/// classe déclarée pour l'extension.
pub fn classe_effective<'a>(choix: Option<&'a str>, declaree: Option<&'a str>) -> Option<&'a str> {
    choix
        .filter(|c| !c.trim().is_empty())
        .or(declaree.filter(|c| !c.trim().is_empty()))
}

/// Classe à remettre sur `.pointo` quand on retire l'association de la version portable :
/// celle de la version installée si elle existe, sinon aucune.
pub fn classe_apres_retrait(
    actuelle: Option<&str>,
    installee_presente: bool,
) -> Option<Option<&'static str>> {
    if actuelle != Some(CLASSE) {
        return None; // on ne touche pas à une classe qui n'est pas la nôtre
    }
    Some(installee_presente.then_some(CLASSE_INSTALLEE))
}

/// État affiché dans Paramètres › Fichiers .pointo.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct EtatAssociation {
    /// Windows uniquement (ailleurs la carte ne s'affiche pas).
    pub disponible: bool,
    /// Version portable (pas d'installateur à côté de l'exécutable).
    pub portable: bool,
    /// Exécutable de cette instance de Pointo.
    pub exe: String,
    /// Exécutable enregistré pour la classe `Pointo.Portable`, s'il y en a un.
    pub enregistre: Option<String>,
    /// L'exécutable enregistré est bien celui-ci.
    pub ce_pointo: bool,
    /// Windows ouvre les `.pointo` avec `Pointo.Portable`.
    pub par_defaut: bool,
    /// Windows ouvre les `.pointo` avec la version installée.
    pub version_installee: bool,
}

/// Résultat de « Ouvrir les fichiers .pointo avec cette application ».
#[derive(Debug, Clone, Serialize)]
pub struct ResultatAssociation {
    pub etat: EtatAssociation,
    /// Windows garde un autre choix : la page « Applications par défaut » a été ouverte.
    pub page_ouverte: bool,
}

fn exe_courant() -> Result<std::path::PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("Emplacement de Pointo introuvable : {e}"))
}

#[tauri::command(async)]
pub fn association_fichiers() -> EtatAssociation {
    exe_courant()
        .map(|exe| systeme::etat(&exe))
        .unwrap_or_default()
}

#[tauri::command(async)]
pub fn associer_fichiers() -> Result<ResultatAssociation, String> {
    let exe = exe_courant()?;
    systeme::associer(&exe)?;
    let etat = systeme::etat(&exe);
    let page_ouverte = !etat.par_defaut && systeme::ouvrir_page_par_defaut();
    Ok(ResultatAssociation { etat, page_ouverte })
}

#[tauri::command(async)]
pub fn dissocier_fichiers() -> Result<EtatAssociation, String> {
    let exe = exe_courant()?;
    systeme::dissocier()?;
    Ok(systeme::etat(&exe))
}

#[tauri::command(async)]
pub fn ouvrir_applications_par_defaut() -> Result<(), String> {
    if systeme::ouvrir_page_par_defaut() {
        Ok(())
    } else {
        Err("Impossible d'ouvrir les Paramètres de Windows.".into())
    }
}

/// Au lancement, en arrière-plan : si les `.pointo` sont associés à une version portable qui
/// n'existe plus à son ancien emplacement (dossier déplacé, clé USB qui change de lettre), et
/// que ce Pointo est portable, l'association est mise à jour vers celui-ci.
pub fn verifier() {
    std::thread::spawn(|| {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        if crate::maj::est_installee(&exe) {
            return;
        }
        if let Some(ancien) = systeme::etat(&exe).enregistre {
            if !meme_chemin(&ancien, &exe) && !Path::new(&ancien).is_file() {
                let _ = systeme::associer(&exe);
            }
        }
    });
}

#[cfg(windows)]
mod systeme {
    use super::*;
    use std::os::windows::process::CommandExt;
    use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};
    use winreg::RegKey;

    const SANS_FENETRE: u32 = 0x0800_0000;
    const CLASSES: &str = r"Software\Classes";
    const CHOIX: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.pointo\UserChoice";

    fn lire(racine: &RegKey, cle: &str, nom: &str) -> Option<String> {
        racine
            .open_subkey(cle)
            .and_then(|k| k.get_value::<String, _>(nom))
            .ok()
    }

    fn ecrire(cle: &str, nom: &str, valeur: &str) -> std::io::Result<()> {
        let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(cle)?;
        k.set_value(nom, &valeur)
    }

    fn erreur(e: std::io::Error) -> String {
        format!("Windows a refusé l'enregistrement de l'association des fichiers .pointo : {e}")
    }

    /// L'Explorateur garde les associations et les icônes en cache : on lui demande de les
    /// relire (outil de Windows, sans fenêtre ; le code de Pointo n'appelle pas l'API en
    /// `unsafe`).
    fn prevenir_explorateur() {
        let _ = std::process::Command::new(pointo_core::programmes::outil_windows("ie4uinit.exe"))
            .arg("-show")
            .creation_flags(SANS_FENETRE)
            .status();
    }

    pub fn etat(exe: &Path) -> EtatAssociation {
        let hkcr = RegKey::predef(HKEY_CLASSES_ROOT);
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let enregistre = lire(
            &hkcu,
            &format!(r"{CLASSES}\{CLASSE}\shell\open\command"),
            "",
        )
        .and_then(|c| exe_de_commande(&c));
        let choix = lire(&hkcu, CHOIX, "ProgId");
        let declaree = lire(&hkcr, ".pointo", "");
        let effective = classe_effective(choix.as_deref(), declaree.as_deref());
        let ce_pointo = enregistre.as_deref().is_some_and(|e| meme_chemin(e, exe));
        EtatAssociation {
            disponible: true,
            portable: !crate::maj::est_installee(exe),
            exe: exe.display().to_string(),
            ce_pointo,
            par_defaut: enregistre.is_some() && effective == Some(CLASSE),
            version_installee: effective == Some(CLASSE_INSTALLEE),
            enregistre,
        }
    }

    pub fn associer(exe: &Path) -> Result<(), String> {
        let classe = format!(r"{CLASSES}\{CLASSE}");
        let icone = format!("\"{}\",0", exe.display());
        let commande = commande_ouverture(exe);
        let capacites = CLE_CAPACITES.to_string();
        let ecritures: Vec<(String, &str, &str)> = vec![
            (classe.clone(), "", "Fichier de comptes Pointo"),
            (format!(r"{classe}\DefaultIcon"), "", &icone),
            (format!(r"{classe}\shell"), "", "open"),
            (
                format!(r"{classe}\shell\open"),
                "FriendlyAppName",
                "Pointo (version portable)",
            ),
            (format!(r"{classe}\shell\open\command"), "", &commande),
            (format!(r"{CLASSES}\.pointo"), "", CLASSE),
            (format!(r"{CLASSES}\.pointo\OpenWithProgids"), CLASSE, ""),
            (
                capacites.clone(),
                "ApplicationName",
                "Pointo (version portable)",
            ),
            (
                capacites.clone(),
                "ApplicationDescription",
                "Tenir ses comptes, pointer, rapprocher.",
            ),
            (format!(r"{capacites}\FileAssociations"), ".pointo", CLASSE),
            (
                r"Software\RegisteredApplications".to_string(),
                NOM_ENREGISTRE,
                CLE_CAPACITES,
            ),
        ];
        for (cle, nom, valeur) in ecritures {
            ecrire(&cle, nom, valeur).map_err(erreur)?;
        }
        prevenir_explorateur();
        Ok(())
    }

    pub fn dissocier() -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let hkcr = RegKey::predef(HKEY_CLASSES_ROOT);
        let extension = format!(r"{CLASSES}\.pointo");
        let actuelle = lire(&hkcu, &extension, "");
        let installee = hkcr
            .open_subkey(format!(r"{CLASSE_INSTALLEE}\shell\open\command"))
            .is_ok();
        if let Ok(k) = hkcu.open_subkey_with_flags(&extension, winreg::enums::KEY_ALL_ACCESS) {
            match classe_apres_retrait(actuelle.as_deref(), installee) {
                Some(Some(c)) => k.set_value("", &c).map_err(erreur)?,
                Some(None) => {
                    let _ = k.delete_value("");
                }
                None => {}
            }
            if let Ok(p) =
                k.open_subkey_with_flags("OpenWithProgids", winreg::enums::KEY_ALL_ACCESS)
            {
                let _ = p.delete_value(CLASSE);
            }
        }
        let _ = hkcu.delete_subkey_all(format!(r"{CLASSES}\{CLASSE}"));
        let _ = hkcu.delete_subkey_all(r"Software\Pointo\Portable");
        if let Ok(k) = hkcu.open_subkey_with_flags(
            r"Software\RegisteredApplications",
            winreg::enums::KEY_ALL_ACCESS,
        ) {
            let _ = k.delete_value(NOM_ENREGISTRE);
        }
        prevenir_explorateur();
        Ok(())
    }

    /// Ouvre « Applications par défaut » sur Pointo portable (Windows 10 et 11).
    pub fn ouvrir_page_par_defaut() -> bool {
        std::process::Command::new(pointo_core::programmes::outil_windows("explorer.exe"))
            .arg(PAGE_PAR_DEFAUT)
            .spawn()
            .is_ok()
    }
}

#[cfg(not(windows))]
mod systeme {
    use super::*;

    pub fn etat(exe: &Path) -> EtatAssociation {
        EtatAssociation {
            exe: exe.display().to_string(),
            ..Default::default()
        }
    }

    pub fn associer(_exe: &Path) -> Result<(), String> {
        Err("Disponible uniquement sous Windows.".into())
    }

    pub fn dissocier() -> Result<(), String> {
        Err("Disponible uniquement sous Windows.".into())
    }

    pub fn ouvrir_page_par_defaut() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commande_et_exe_se_repondent() {
        let exe = Path::new(r"D:\Outils\Pointo\pointo.exe");
        let c = commande_ouverture(exe);
        assert_eq!(c, r#""D:\Outils\Pointo\pointo.exe" "%1""#);
        assert_eq!(
            exe_de_commande(&c).as_deref(),
            Some(r"D:\Outils\Pointo\pointo.exe")
        );
        assert_eq!(
            exe_de_commande(r"C:\P\pointo.exe %1").as_deref(),
            Some(r"C:\P\pointo.exe")
        );
        assert_eq!(exe_de_commande("  "), None);
        assert_eq!(exe_de_commande("\"\" \"%1\""), None);
    }

    #[test]
    fn chemins_compares_sans_la_casse() {
        assert!(meme_chemin(
            r"d:\outils\POINTO.exe",
            Path::new(r"D:\Outils\pointo.exe")
        ));
        assert!(!meme_chemin(r"E:\pointo.exe", Path::new(r"D:\pointo.exe")));
    }

    #[test]
    fn le_choix_de_l_utilisateur_l_emporte() {
        assert_eq!(classe_effective(Some("Autre"), Some(CLASSE)), Some("Autre"));
        assert_eq!(classe_effective(None, Some(CLASSE)), Some(CLASSE));
        assert_eq!(classe_effective(Some(""), Some(CLASSE)), Some(CLASSE));
        assert_eq!(classe_effective(None, None), None);
    }

    #[test]
    fn retrait_rend_la_main_a_la_version_installee() {
        assert_eq!(
            classe_apres_retrait(Some(CLASSE), true),
            Some(Some(CLASSE_INSTALLEE))
        );
        assert_eq!(classe_apres_retrait(Some(CLASSE), false), Some(None));
        // Classe d'un autre programme ou de l'installateur : on n'y touche pas.
        assert_eq!(classe_apres_retrait(Some(CLASSE_INSTALLEE), true), None);
        assert_eq!(classe_apres_retrait(None, false), None);
    }
}

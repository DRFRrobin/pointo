//! Icône des fichiers `.pointo` dans l'Explorateur de Windows. L'installateur NSIS la pose
//! lui-même (`installateur/hooks.nsh`) ; l'installateur MSI ne sait pas le faire : au
//! lancement, Pointo vérifie donc l'icône de la classe associée à `.pointo` et, s'il le faut,
//! l'écrit pour l'utilisateur (`HKCU\Software\Classes`) puis rafraîchit l'Explorateur.

use std::path::{Path, PathBuf};

/// Icône des fichiers, installée à côté de Pointo (ressource du paquet).
pub const ICONE: &str = "pointo-fichier.ico";

/// Valeur `DefaultIcon` voulue : l'icône des fichiers si elle est installée, sinon celle de
/// Pointo.exe (version portable).
pub fn icone_voulue(ressources: Option<&Path>, exe: &Path) -> (String, bool) {
    match ressources.map(|d| d.join(ICONE)).filter(|p| p.is_file()) {
        Some(ico) => (format!("\"{}\",0", ico.display()), true),
        None => (format!("\"{}\",0", exe.display()), false),
    }
}

/// À écrire ? Oui si l'icône diffère et que l'on a l'icône dédiée ; avec seulement celle de
/// l'exe (version portable), on ne comble qu'une icône absente, sans remplacer celle d'une
/// version installée.
#[cfg_attr(not(windows), allow(dead_code))] // utilisée sous Windows et par les tests
pub fn a_ecrire(actuelle: &str, voulue: &str, icone_dediee: bool) -> bool {
    actuelle != voulue && (icone_dediee || actuelle.trim().is_empty())
}

/// Lancé au démarrage, en arrière-plan : quelques lectures du registre, sans effet visible.
pub fn verifier(ressources: Option<PathBuf>) {
    std::thread::spawn(move || {
        if let Ok(exe) = std::env::current_exe() {
            let (voulue, dediee) = icone_voulue(ressources.as_deref(), &exe);
            systeme::mettre_a_jour(&voulue, dediee);
        }
    });
}

#[cfg(windows)]
mod systeme {
    use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};
    use winreg::RegKey;

    pub fn mettre_a_jour(voulue: &str, dediee: bool) {
        let classes = RegKey::predef(HKEY_CLASSES_ROOT);
        // Pas d'association (version portable jamais installée) : on ne crée rien.
        let Ok(classe) = classes
            .open_subkey(".pointo")
            .and_then(|k| k.get_value::<String, _>(""))
        else {
            return;
        };
        if classe.trim().is_empty() {
            return;
        }
        let actuelle: String = classes
            .open_subkey(format!(r"{classe}\DefaultIcon"))
            .and_then(|k| k.get_value(""))
            .unwrap_or_default();
        if !super::a_ecrire(&actuelle, voulue, dediee) {
            return;
        }
        let ecrit = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(format!(r"Software\Classes\{classe}\DefaultIcon"))
            .and_then(|(k, _)| k.set_value("", &voulue));
        if ecrit.is_ok() {
            // L'Explorateur garde les icônes en cache : on lui demande de les relire (outil de
            // Windows, sans fenêtre ; le code de Pointo n'a pas le droit d'appeler l'API en
            // `unsafe`).
            use std::os::windows::process::CommandExt;
            const SANS_FENETRE: u32 = 0x0800_0000;
            let _ =
                std::process::Command::new(pointo_core::programmes::outil_windows("ie4uinit.exe"))
                    .arg("-show")
                    .creation_flags(SANS_FENETRE)
                    .status();
        }
    }
}

#[cfg(not(windows))]
mod systeme {
    pub fn mettre_a_jour(_voulue: &str, _dediee: bool) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icone_dediee_si_installee_sinon_celle_de_l_exe() {
        let dossier = tempfile::tempdir().unwrap();
        let exe = dossier.path().join("pointo.exe");
        let (v, dediee) = icone_voulue(Some(dossier.path()), &exe);
        assert!(!dediee);
        assert!(v.ends_with("pointo.exe\",0"), "{v}");
        std::fs::write(dossier.path().join(ICONE), b"ico").unwrap();
        let (v, dediee) = icone_voulue(Some(dossier.path()), &exe);
        assert!(dediee);
        assert!(v.ends_with("pointo-fichier.ico\",0"), "{v}");
        assert!(v.starts_with('"'));
    }

    #[test]
    fn ecrite_seulement_quand_il_le_faut() {
        assert!(!a_ecrire("\"a.ico\",0", "\"a.ico\",0", true));
        assert!(a_ecrire("\"C:\\P\\pointo.exe\",0", "\"a.ico\",0", true));
        assert!(a_ecrire("", "\"a.ico\",0", true));
        // Version portable : ne remplace pas l'icône d'une version installée…
        assert!(!a_ecrire("\"a.ico\",0", "\"p.exe\",0", false));
        // … mais comble une icône absente.
        assert!(a_ecrire("", "\"p.exe\",0", false));
    }
}

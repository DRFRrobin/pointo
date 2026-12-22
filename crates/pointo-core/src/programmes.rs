//! Où trouver les programmes que Pointo lance.
//!
//! Sous Windows, lancer « explorer.exe » par son seul nom fait d'abord chercher ce fichier **à
//! côté de Pointo**. Pour la version portable, c'est souvent le dossier Téléchargements : un
//! faux `explorer.exe` déposé là par un site serait lancé à la place du vrai. Les programmes
//! sont donc toujours désignés par leur chemin complet.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Chemin complet d'un outil livré avec Windows (`explorer.exe`, `tasklist.exe`, `cmd.exe`…).
pub fn outil_windows(nom: &str) -> PathBuf {
    let racine = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|r| r.is_absolute())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    outil_dans(&racine, nom)
}

fn outil_dans(racine: &Path, nom: &str) -> PathBuf {
    if nom.eq_ignore_ascii_case("explorer.exe") {
        racine.join(nom)
    } else {
        racine.join("System32").join(nom)
    }
}

/// Cherche `fichier` dans les dossiers d'un PATH, sans jamais regarder à côté de Pointo
/// (`a_eviter`) ni dans un dossier relatif, qui dépendrait du dossier courant.
pub fn chercher(fichier: &str, path: &OsStr, a_eviter: Option<&Path>) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|d| d.is_absolute() && a_eviter != Some(d.as_path()))
        .map(|d| d.join(fichier))
        // Pas `is_file` : les raccourcis du Microsoft Store (winget) ne se laissent pas suivre.
        .find(|p| std::fs::symlink_metadata(p).is_ok_and(|m| !m.is_dir()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outils_de_windows_par_leur_chemin_complet() {
        let r = Path::new("racine");
        assert_eq!(outil_dans(r, "explorer.exe"), r.join("explorer.exe"));
        assert_eq!(
            outil_dans(r, "tasklist.exe"),
            r.join("System32").join("tasklist.exe")
        );
        assert!(outil_windows("cmd.exe").ends_with("cmd.exe"));
    }

    #[test]
    fn programme_jamais_pris_a_cote_de_pointo_ni_dans_un_dossier_relatif() {
        let base = std::env::temp_dir().join(format!("pointo-prog-{}", std::process::id()));
        let (pointo, vrai) = (base.join("pointo"), base.join("vrai"));
        for d in [&pointo, &vrai] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("node.exe"), b"x").unwrap();
        }
        let path = std::env::join_paths([Path::new("."), Path::new(""), &pointo, &vrai]).unwrap();
        assert_eq!(
            chercher("node.exe", &path, Some(&pointo)),
            Some(vrai.join("node.exe"))
        );
        assert_eq!(chercher("absent.exe", &path, None), None);
        std::fs::remove_dir_all(&base).unwrap();
    }
}

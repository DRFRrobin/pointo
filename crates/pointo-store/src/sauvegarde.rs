//! Sauvegardes automatiques horodatées (§ 2 et § 9) — étape 1d.
//!
//! Prévu : copie à la fermeture, avant chaque import et avant chaque migration de format ;
//! conserver les 10 dernières ; dossier au choix (OneDrive, Google Drive…).

use std::path::{Path, PathBuf};

use jiff::civil::DateTime;

/// Nombre de sauvegardes conservées par défaut.
pub const NOMBRE_CONSERVEES: usize = 10;

/// Nom de fichier d'une sauvegarde : `Comptes_2026-11-29_21-42-52.pointo`.
pub fn nom_sauvegarde(fichier: &Path, horodatage: DateTime) -> PathBuf {
    let base = fichier
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("comptes");
    PathBuf::from(format!(
        "{base}_{}.{}",
        horodatage.strftime("%Y-%m-%d_%H-%M-%S"),
        crate::EXTENSION
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nom_horodate() {
        let h = DateTime::strptime("%Y-%m-%d %H:%M:%S", "2026-11-29 21:42:52").unwrap();
        assert_eq!(
            nom_sauvegarde(Path::new("C:/Comptes/Famille.pointo"), h),
            PathBuf::from("Famille_2026-11-29_21-42-52.pointo")
        );
    }
}

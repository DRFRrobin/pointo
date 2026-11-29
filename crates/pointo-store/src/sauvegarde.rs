//! Sauvegardes horodatées (§ 2 et § 9). Faite ici : avant chaque import, 10 copies conservées.
//! À venir (étape 1d) : copie à la fermeture et avant migration, dossier au choix (OneDrive…).

use std::path::{Path, PathBuf};

use jiff::civil::DateTime;

use crate::{ErreurStockage, Fichier, ResultatStockage};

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

impl Fichier {
    /// Copie cohérente du fichier (`VACUUM INTO`) dans `dossier`, puis ne garde que les
    /// [`NOMBRE_CONSERVEES`] plus récentes. Retourne le chemin de la copie.
    pub fn sauvegarder(&self, dossier: &Path) -> ResultatStockage<PathBuf> {
        let Some(chemin) = self.chemin() else {
            return Err(ErreurStockage::DonneeInvalide(
                "un fichier en mémoire ne se sauvegarde pas".into(),
            ));
        };
        std::fs::create_dir_all(dossier)?;
        let nom = nom_sauvegarde(chemin, jiff::ZonedDateTime::now().datetime());
        let cible = dossier.join(&nom);
        self.connexion
            .execute("VACUUM INTO ?1", [cible.to_string_lossy().as_ref()])?;
        let base = chemin
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("comptes")
            .to_owned();
        let mut anciennes: Vec<PathBuf> = std::fs::read_dir(dossier)?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|e| e == crate::EXTENSION)
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with(&format!("{base}_")))
            })
            .collect();
        anciennes.sort();
        while anciennes.len() > NOMBRE_CONSERVEES {
            std::fs::remove_file(anciennes.remove(0))?;
        }
        Ok(cible)
    }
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

//! Sauvegardes horodatées (§ 2 et § 9) : avant chaque import, avant une migration du format,
//! et à la fermeture d'un fichier modifié. Les 10 plus récentes sont conservées, dans le dossier
//! `Sauvegardes` à côté du fichier. Restauration : [`restaurer`] (le fichier doit être fermé).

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

/// Dossier des sauvegardes d'un fichier : `Sauvegardes` à côté de lui.
pub fn dossier_sauvegardes(fichier: &Path) -> PathBuf {
    fichier
        .parent()
        .map_or_else(|| PathBuf::from("Sauvegardes"), |p| p.join("Sauvegardes"))
}

fn base_de(fichier: &Path) -> String {
    fichier
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("comptes")
        .to_owned()
}

/// Une sauvegarde disponible.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Sauvegarde {
    pub chemin: PathBuf,
    /// « 2026-11-29 21:42:52 », lu dans le nom du fichier.
    pub date: String,
    pub taille: u64,
}

/// Sauvegardes du fichier, la plus récente d'abord.
pub fn lister_sauvegardes(fichier: &Path) -> ResultatStockage<Vec<Sauvegarde>> {
    let dossier = dossier_sauvegardes(fichier);
    if !dossier.exists() {
        return Ok(Vec::new());
    }
    let prefixe = format!("{}_", base_de(fichier));
    let mut liste: Vec<Sauvegarde> = std::fs::read_dir(&dossier)?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let chemin = e.path();
            let nom = chemin.file_stem()?.to_str()?.to_owned();
            let horodatage = nom.strip_prefix(&prefixe)?;
            let date = DateTime::strptime("%Y-%m-%d_%H-%M-%S", horodatage).ok()?;
            (chemin.extension()? == crate::EXTENSION).then(|| Sauvegarde {
                date: date.strftime("%Y-%m-%d %H:%M:%S").to_string(),
                taille: e.metadata().map(|m| m.len()).unwrap_or(0),
                chemin,
            })
        })
        .collect();
    liste.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(liste)
}

/// Remplace `fichier` (fermé) par la `sauvegarde`. La sauvegarde est d'abord vérifiée
/// (contrôle d'intégrité) ; l'état actuel du fichier est lui-même sauvegardé avant d'être
/// remplacé, pour pouvoir revenir en arrière.
///
/// Une sauvegarde chiffrée demande le mot de passe qu'avait le fichier quand elle a été faite.
pub fn restaurer(
    fichier: &Path,
    sauvegarde: &Path,
    mot_de_passe: Option<&str>,
) -> ResultatStockage<()> {
    {
        let c = crate::connexion_sur(
            sauvegarde,
            Some(rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY),
            mot_de_passe.filter(|m| !m.is_empty()),
        )?;
        let resultat: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if resultat != "ok" {
            return Err(ErreurStockage::DonneeInvalide(format!(
                "la sauvegarde « {} » est endommagée",
                sauvegarde.display()
            )));
        }
    }
    let dossier = dossier_sauvegardes(fichier);
    std::fs::create_dir_all(&dossier)?;
    if fichier.exists() {
        let mut copie = dossier.join(nom_sauvegarde(
            fichier,
            jiff::ZonedDateTime::now().datetime(),
        ));
        if copie == sauvegarde {
            copie = copie.with_extension("avant-restauration.pointo");
        }
        std::fs::copy(fichier, &copie)?;
    }
    for suffixe in ["-wal", "-shm"] {
        let annexe = PathBuf::from(format!("{}{suffixe}", fichier.display()));
        if annexe.exists() {
            std::fs::remove_file(annexe)?;
        }
    }
    std::fs::copy(sauvegarde, fichier)?;
    Ok(())
}

impl Drop for Fichier {
    /// Sauvegarde à la fermeture d'un fichier modifié (erreurs ignorées : la fermeture ne doit
    /// jamais échouer ; la sauvegarde précédente reste disponible).
    fn drop(&mut self) {
        if self.modifie && !self.lecture_seule {
            if let Some(c) = self.chemin.clone() {
                let _ = self.sauvegarder(&dossier_sauvegardes(&c));
            }
        }
    }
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
        copier(&self.connexion, chemin, dossier)
    }
}

/// Copie cohérente (`VACUUM INTO`) de la base ouverte sur `connexion` (le fichier `chemin`)
/// dans `dossier`, puis ne garde que les [`NOMBRE_CONSERVEES`] plus récentes.
pub(crate) fn copier(
    connexion: &rusqlite::Connection,
    chemin: &Path,
    dossier: &Path,
) -> ResultatStockage<PathBuf> {
    std::fs::create_dir_all(dossier)?;
    let nom = nom_sauvegarde(chemin, jiff::ZonedDateTime::now().datetime());
    let cible = dossier.join(&nom);
    connexion.execute("VACUUM INTO ?1", [cible.to_string_lossy().as_ref()])?;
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

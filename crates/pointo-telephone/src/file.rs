//! File des tickets reçus du téléphone : un dossier dans les données de Pointo. Chaque photo y
//! reste jusqu'à ce qu'elle soit validée (elle est alors jointe à l'opération, dans le fichier de
//! comptes) ou écartée.

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::photo::Format;

const PREFIXE: &str = "ticket-telephone-";

/// Range une photo vérifiée : écrite à côté sous un nom temporaire, puis renommée, pour qu'une
/// photo à moitié écrite n'apparaisse jamais dans la file.
pub fn enregistrer(dossier: &Path, octets: &[u8], format: Format) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dossier)?;
    let horodatage = jiff::ZonedDateTime::now()
        .strftime("%Y%m%d-%H%M%S")
        .to_string();
    for n in 1..1000 {
        let nom = format!("{PREFIXE}{horodatage}-{n:02}.{}", format.extension());
        let chemin = dossier.join(&nom);
        let partiel = dossier.join(format!("{nom}.part"));
        if chemin.exists() {
            continue;
        }
        let mut f = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&partiel)
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let ecrit = f.write_all(octets).and_then(|_| f.sync_all());
        drop(f);
        if let Err(e) = ecrit.and_then(|_| std::fs::rename(&partiel, &chemin)) {
            let _ = std::fs::remove_file(&partiel);
            return Err(e);
        }
        return Ok(chemin);
    }
    Err(io::Error::other(
        "trop de photos reçues dans la même seconde",
    ))
}

fn est_dans_la_file(chemin: &Path) -> bool {
    let nom = chemin.file_name().and_then(|n| n.to_str()).unwrap_or("");
    nom.starts_with(PREFIXE) && (nom.ends_with(".jpg") || nom.ends_with(".png"))
}

/// Photos en attente, de la plus ancienne à la plus récente.
pub fn en_attente(dossier: &Path) -> Vec<PathBuf> {
    let mut chemins: Vec<PathBuf> = std::fs::read_dir(dossier)
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_file() && est_dans_la_file(p))
                .collect()
        })
        .unwrap_or_default();
    chemins.sort();
    chemins
}

/// Retire une photo de la file. Refuse tout chemin hors de la file : l'interface ne peut pas
/// s'en servir pour effacer un autre fichier.
pub fn retirer(dossier: &Path, chemin: &Path) -> io::Result<()> {
    let refuse = || io::Error::new(io::ErrorKind::PermissionDenied, "photo hors de la file");
    let parent = chemin.parent().ok_or_else(refuse)?;
    if !est_dans_la_file(chemin) || parent.canonicalize()? != dossier.canonicalize()? {
        return Err(refuse());
    }
    std::fs::remove_file(chemin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rangees_dans_l_ordre_puis_retirees() {
        let d = tempfile::tempdir().unwrap();
        let a = enregistrer(d.path(), b"a", Format::Jpeg).unwrap();
        let b = enregistrer(d.path(), b"b", Format::Png).unwrap();
        std::fs::write(d.path().join("autre.jpg"), b"x").unwrap();
        std::fs::write(d.path().join("ticket-telephone-x.jpg.part"), b"x").unwrap();
        assert_eq!(en_attente(d.path()), vec![a.clone(), b.clone()]);
        retirer(d.path(), &a).unwrap();
        assert_eq!(en_attente(d.path()), vec![b]);
    }

    #[test]
    fn retirer_hors_de_la_file_refuse() {
        let d = tempfile::tempdir().unwrap();
        let ailleurs = tempfile::tempdir().unwrap();
        let etranger = ailleurs.path().join("ticket-telephone-1.jpg");
        std::fs::write(&etranger, b"x").unwrap();
        assert!(retirer(d.path(), &etranger).is_err());
        assert!(etranger.exists());
        let autre = d.path().join("comptes.pointo");
        std::fs::write(&autre, b"x").unwrap();
        assert!(retirer(d.path(), &autre).is_err());
        assert!(autre.exists());
    }

    #[test]
    fn dossier_absent_file_vide() {
        assert!(en_attente(Path::new("/dossier/qui/n/existe/pas")).is_empty());
    }
}

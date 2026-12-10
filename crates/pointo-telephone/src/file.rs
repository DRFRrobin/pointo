//! File des tickets reçus du téléphone : un dossier dans les données de Pointo. Chaque photo (ou
//! PDF) y reste jusqu'à ce qu'elle soit validée (elle est alors jointe à l'opération, dans le fichier de
//! comptes) ou écartée.

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::photo::Format;

const PREFIXE: &str = "ticket-telephone-";
const EXTENSIONS: [&str; 3] = ["jpg", "png", "pdf"];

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
        // Numéro déjà pris, quelle que soit l'extension : la file reste dans l'ordre d'arrivée.
        if EXTENSIONS.iter().any(|e| {
            dossier
                .join(format!("{PREFIXE}{horodatage}-{n:02}.{e}"))
                .exists()
        }) {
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
    nom.starts_with(PREFIXE)
        && EXTENSIONS
            .iter()
            .any(|e| nom.strip_suffix(e).is_some_and(|n| n.ends_with('.')))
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
    verifier_dans_la_file(dossier, chemin)?;
    std::fs::remove_file(chemin)
}

fn verifier_dans_la_file(dossier: &Path, chemin: &Path) -> io::Result<()> {
    let refuse = || io::Error::new(io::ErrorKind::PermissionDenied, "photo hors de la file");
    let parent = chemin.parent().ok_or_else(refuse)?;
    if !est_dans_la_file(chemin) || parent.canonicalize()? != dossier.canonicalize()? {
        return Err(refuse());
    }
    Ok(())
}

/// Sort une photo de la file pour la confier ailleurs (l'assistant, qui la joint à la
/// discussion) : elle est déplacée dans `vers` sous le même nom et n'est plus proposée à la
/// validation dans le registre. Renvoie son nouveau chemin. Mêmes refus que [`retirer`].
pub fn sortir(dossier: &Path, chemin: &Path, vers: &Path) -> io::Result<PathBuf> {
    verifier_dans_la_file(dossier, chemin)?;
    std::fs::create_dir_all(vers)?;
    let nom = chemin
        .file_name()
        .ok_or_else(|| io::Error::other("photo sans nom"))?;
    let cible = vers.join(nom);
    if std::fs::rename(chemin, &cible).is_err() {
        // Autre disque : copie puis effacement.
        std::fs::copy(chemin, &cible)?;
        std::fs::remove_file(chemin)?;
    }
    Ok(cible)
}

/// Efface les photos sorties de la file depuis plus de `age` (elles ne servent plus : une photo
/// utilisée est copiée dans le fichier de comptes avec l'opération).
pub fn nettoyer(vers: &Path, age: std::time::Duration) {
    let Ok(entrees) = std::fs::read_dir(vers) else {
        return;
    };
    for p in entrees.filter_map(|e| e.ok().map(|e| e.path())) {
        let vieille = std::fs::metadata(&p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|d| d > age);
        if vieille && est_dans_la_file(&p) {
            let _ = std::fs::remove_file(&p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rangees_dans_l_ordre_puis_retirees() {
        let d = tempfile::tempdir().unwrap();
        let a = enregistrer(d.path(), b"a", Format::Jpeg).unwrap();
        let b = enregistrer(d.path(), b"b", Format::Png).unwrap();
        let c = enregistrer(d.path(), b"%PDF-", Format::Pdf).unwrap();
        assert!(c.to_string_lossy().ends_with(".pdf"));
        std::fs::write(d.path().join("autre.jpg"), b"x").unwrap();
        std::fs::write(d.path().join("ticket-telephone-x.jpg.part"), b"x").unwrap();
        assert_eq!(en_attente(d.path()), vec![a.clone(), b.clone(), c.clone()]);
        retirer(d.path(), &a).unwrap();
        retirer(d.path(), &c).unwrap();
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
    fn sortie_de_la_file_vers_l_assistant() {
        let d = tempfile::tempdir().unwrap();
        let vers = d.path().join("assistant");
        let file = d.path().join("file");
        let a = enregistrer(&file, b"a", Format::Jpeg).unwrap();
        let b = enregistrer(&file, b"b", Format::Jpeg).unwrap();
        let sortie = sortir(&file, &a, &vers).unwrap();
        assert_eq!(std::fs::read(&sortie).unwrap(), b"a");
        assert_eq!(sortie.file_name(), a.file_name());
        assert_eq!(en_attente(&file), vec![b]);
        // Déjà sortie (photo renvoyée), ou hors de la file : refusée, rien ne bouge.
        assert!(sortir(&file, &a, &vers).is_err());
        assert!(sortir(&file, &sortie, &vers).is_err());
        assert!(sortie.exists());
        nettoyer(&vers, std::time::Duration::from_secs(3600));
        assert!(sortie.exists());
        nettoyer(&vers, std::time::Duration::ZERO);
        assert!(!sortie.exists());
    }

    #[test]
    fn dossier_absent_file_vide() {
        assert!(en_attente(Path::new("/dossier/qui/n/existe/pas")).is_empty());
    }
}

//! Lecture des fichiers choisis par l'utilisateur, avec une taille maximale.
//!
//! Un fichier est lu en entier en mémoire : sans limite, un fichier énorme (glissé par erreur,
//! ou fabriqué exprès) bloquerait Pointo, voire le PC.

use std::io::Read;
use std::path::Path;

const MIO: u64 = 1024 * 1024;
/// Photo de ticket ou PDF joint.
pub const PIECE_MAX: u64 = 100 * MIO;
/// Relevé bancaire (OFX, QIF, CSV, XLSX).
pub const RELEVE_MAX: u64 = 100 * MIO;
/// Fichier Microsoft Money : vingt ans de comptes tiennent dans quelques dizaines de Mio.
pub const MONEY_MAX: u64 = 1024 * MIO;

/// Lit un fichier de `max` octets au plus.
pub fn lire(chemin: impl AsRef<Path>, max: u64) -> Result<Vec<u8>, String> {
    let impossible = |e: std::io::Error| format!("Lecture impossible : {e}");
    let fichier = std::fs::File::open(chemin).map_err(impossible)?;
    let mut octets = Vec::new();
    // La limite porte sur ce qui est lu, pas sur la taille annoncée.
    fichier
        .take(max + 1)
        .read_to_end(&mut octets)
        .map_err(impossible)?;
    if octets.len() as u64 > max {
        return Err(format!(
            "Ce fichier est trop gros ({} Mio au plus).",
            max / MIO
        ));
    }
    Ok(octets)
}

/// Le chemin désigne une autre machine (`\\serveur\partage`, `//serveur/partage`) ou un
/// périphérique (`\\.\…`, `\\?\…`).
///
/// Un tel chemin **lu dans un fichier `.pointo`** n'est jamais ouvert : sous Windows, le seul
/// fait d'afficher la vignette d'une photo « rangée » sur `\\serveur-inconnu\x` y enverrait
/// l'empreinte du mot de passe Windows de l'utilisateur.
pub fn chemin_reseau(chemin: &str) -> bool {
    let mut debut = chemin.trim_start().chars();
    let barre = |c: Option<char>| matches!(c, Some('\\' | '/'));
    barre(debut.next()) && barre(debut.next())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taille_maximale_respectee() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a");
        std::fs::write(&p, b"12345").unwrap();
        assert_eq!(lire(&p, 5).unwrap(), b"12345");
        assert!(lire(&p, 4).unwrap_err().contains("trop gros"));
        assert!(lire(d.path().join("absent"), 5).is_err());
    }

    #[test]
    fn chemins_vers_une_autre_machine() {
        for c in [
            r"\\serveur\partage\a.jpg",
            "//serveur/partage/a.jpg",
            r"\/serveur\a.jpg",
            r"\\?\UNC\serveur\a.jpg",
            r"  \\serveur\a.jpg",
        ] {
            assert!(chemin_reseau(c), "{c}");
        }
        for c in [r"C:\Users\a.jpg", "/home/a.jpg", "a.jpg", ""] {
            assert!(!chemin_reseau(c), "{c}");
        }
    }
}

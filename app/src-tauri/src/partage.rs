//! Partage d'une discussion de l'assistant en PDF : l'interface compose le document (aux
//! couleurs de Pointo, pièces jointes comprises) ; ce module lui donne les photos jointes telles
//! qu'elles sont sur le disque (pleine définition, sans réduction ni réencodage) et écrit le PDF
//! à l'endroit choisi dans la boîte « Enregistrer sous ».

use std::path::Path;

use tauri::ipc::{InvokeBody, Request, Response};

use crate::session::Resultat;

/// Taille maximale d'une photo lue, et du PDF écrit.
const TAILLE_MAX: u64 = 200 * 1024 * 1024;

/// Format reconnu d'après les premiers octets : seules les photos JPEG et PNG sont rendues.
fn est_photo(octets: &[u8]) -> bool {
    octets.starts_with(&[0xFF, 0xD8, 0xFF]) || octets.starts_with(b"\x89PNG\r\n\x1a\n")
}

/// Le chemin a-t-il l'extension .pdf (quelle que soit la casse) ?
fn chemin_pdf(chemin: &Path) -> bool {
    chemin
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// Lit une photo jointe à la discussion, telle quelle.
pub fn lire_photo(chemin: &Path) -> Resultat<Vec<u8>> {
    let taille = std::fs::metadata(chemin)
        .map_err(|e| format!("Photo introuvable : {e}"))?
        .len();
    if taille > TAILLE_MAX {
        return Err("Photo trop lourde pour être mise dans le PDF.".into());
    }
    let octets = std::fs::read(chemin).map_err(|e| format!("Photo illisible : {e}"))?;
    if !est_photo(&octets) {
        return Err("Ce fichier n'est pas une photo JPEG ou PNG.".into());
    }
    Ok(octets)
}

/// Écrit le PDF composé par l'interface (vérifie que c'en est bien un, et l'extension).
pub fn ecrire_pdf(chemin: &Path, octets: &[u8]) -> Resultat<()> {
    if !chemin_pdf(chemin) {
        return Err("Le fichier doit avoir l'extension .pdf.".into());
    }
    if !octets.starts_with(b"%PDF-") || octets.len() as u64 > TAILLE_MAX {
        return Err("Le PDF de la discussion n'a pas pu être créé.".into());
    }
    // Écrit à côté puis renommé : un PDF existant n'est jamais laissé à moitié écrit.
    let provisoire = chemin.with_extension("pdf.partiel");
    std::fs::write(&provisoire, octets).map_err(|e| format!("Enregistrement impossible : {e}"))?;
    std::fs::rename(&provisoire, chemin).map_err(|e| {
        let _ = std::fs::remove_file(&provisoire);
        format!("Enregistrement impossible : {e}")
    })
}

/// Photo jointe, en octets bruts (pleine définition).
#[tauri::command]
pub async fn photo_discussion(chemin: String) -> Resultat<Response> {
    tauri::async_runtime::spawn_blocking(move || lire_photo(Path::new(&chemin)))
        .await
        .map_err(|e| e.to_string())?
        .map(Response::new)
}

/// Corps : le PDF ; en-tête `x-chemin` : le chemin choisi, encodé pour une URL.
#[tauri::command]
pub async fn enregistrer_pdf_discussion(requete: Request<'_>) -> Resultat<()> {
    let chemin = requete
        .headers()
        .get("x-chemin")
        .and_then(|v| v.to_str().ok())
        .map(decoder_url)
        .filter(|c| !c.is_empty())
        .ok_or("Emplacement du PDF manquant.")?;
    let octets: Vec<u8> = match requete.body() {
        InvokeBody::Raw(o) => o.clone(),
        // Canal de secours de Tauri (postMessage) : le même tableau d'octets, en JSON.
        InvokeBody::Json(serde_json::Value::Array(v)) => v
            .iter()
            .map(|n| n.as_u64().and_then(|n| u8::try_from(n).ok()))
            .collect::<Option<Vec<u8>>>()
            .ok_or("PDF attendu en octets.")?,
        InvokeBody::Json(_) => return Err("PDF attendu en octets.".into()),
    };
    tauri::async_runtime::spawn_blocking(move || ecrire_pdf(Path::new(&chemin), &octets))
        .await
        .map_err(|e| e.to_string())?
}

/// Ouvre le PDF qui vient d'être enregistré, avec le lecteur de PDF du PC.
#[tauri::command(async)]
pub fn ouvrir_pdf_discussion(chemin: String) -> Resultat<()> {
    let chemin = Path::new(&chemin);
    if !chemin_pdf(chemin) || !chemin.is_file() {
        return Err("PDF introuvable.".into());
    }
    #[cfg(windows)]
    let mut commande =
        std::process::Command::new(pointo_core::programmes::outil_windows("explorer.exe"));
    #[cfg(target_os = "macos")]
    let mut commande = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut commande = std::process::Command::new("xdg-open");
    commande
        .arg(chemin)
        .spawn()
        .map_err(|e| format!("Aucun programme n'a pu ouvrir le PDF : {e}"))?;
    Ok(())
}

/// Décode un texte encodé par `encodeURIComponent` (UTF-8, %XX).
fn decoder_url(texte: &str) -> String {
    let o = texte.as_bytes();
    let mut sortie = Vec::with_capacity(o.len());
    let mut i = 0;
    while i < o.len() {
        let chiffre = |k: usize| o.get(k).and_then(|c| (*c as char).to_digit(16));
        if o[i] == b'%' {
            if let (Some(a), Some(b)) = (chiffre(i + 1), chiffre(i + 2)) {
                sortie.push(u8::try_from(a * 16 + b).unwrap_or(b'?'));
                i += 3;
                continue;
            }
        }
        sortie.push(o[i]);
        i += 1;
    }
    String::from_utf8_lossy(&sortie).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chemin_decode() {
        assert_eq!(
            decoder_url("C%3A%5CUsers%5CDamien%5CDiscussion%20%C3%A9t%C3%A9.pdf"),
            r"C:\Users\Damien\Discussion été.pdf"
        );
        assert_eq!(decoder_url("a%2"), "a%2");
        assert_eq!(decoder_url("100%"), "100%");
    }

    #[test]
    fn photo_lue_telle_quelle_et_format_verifie() {
        let d = tempfile::tempdir().unwrap();
        let jpeg = d.path().join("photo.jpg");
        let octets = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];
        std::fs::write(&jpeg, octets).unwrap();
        assert_eq!(lire_photo(&jpeg).unwrap(), octets);
        let texte = d.path().join("faux.jpg");
        std::fs::write(&texte, b"bonjour").unwrap();
        assert!(lire_photo(&texte).is_err());
        assert!(lire_photo(&d.path().join("absente.jpg")).is_err());
    }

    #[test]
    fn pdf_ecrit_seulement_si_c_en_est_un() {
        let d = tempfile::tempdir().unwrap();
        let cible = d.path().join("Discussion.PDF");
        ecrire_pdf(&cible, b"%PDF-1.7\n...").unwrap();
        assert_eq!(std::fs::read(&cible).unwrap(), b"%PDF-1.7\n...");
        assert!(!d.path().join("Discussion.pdf.partiel").exists());
        assert!(ecrire_pdf(&d.path().join("x.exe"), b"%PDF-1.7").is_err());
        assert!(ecrire_pdf(&d.path().join("x.pdf"), b"MZ").is_err());
    }
}

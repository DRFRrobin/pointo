//! QR code en SVG (affiché tel quel dans la fenêtre de Pointo).

use qrcode::{Color, EcLevel, QrCode};

/// Marge blanche autour du code, en modules (4 selon la norme).
const MARGE: usize = 4;

/// SVG du QR code, ou `None` si le texte est trop long pour un QR code.
pub fn svg(texte: &str) -> Option<String> {
    let code = QrCode::with_error_correction_level(texte.as_bytes(), EcLevel::M).ok()?;
    let largeur = code.width();
    let cote = largeur + 2 * MARGE;
    let mut chemin = String::new();
    for (i, couleur) in code.to_colors().into_iter().enumerate() {
        if couleur == Color::Dark {
            let (x, y) = (i % largeur + MARGE, i / largeur + MARGE);
            chemin.push_str(&format!("M{x} {y}h1v1h-1z"));
        }
    }
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {cote} {cote}\" \
         shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"QR code\">\
         <rect width=\"{cote}\" height=\"{cote}\" fill=\"#fff\"/>\
         <path fill=\"#000\" d=\"{chemin}\"/></svg>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_carre_avec_marge() {
        let url = "https://pointo-relais.exemple.workers.dev/e/AAAAAAAAAAAAAAAAAAAAAA#BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";
        let s = svg(url).unwrap();
        assert!(s.starts_with("<svg"));
        let code = QrCode::with_error_correction_level(url.as_bytes(), EcLevel::M).unwrap();
        let cote = code.width() + 8;
        assert!(s.contains(&format!("viewBox=\"0 0 {cote} {cote}\"")));
        // Les trois motifs de repérage commencent dans les coins, marge comprise.
        assert!(s.contains("M4 4h1v1h-1z"));
    }

    #[test]
    fn texte_trop_long() {
        assert!(svg(&"x".repeat(5000)).is_none());
    }
}

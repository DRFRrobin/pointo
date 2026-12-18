//! PDF minimal du récapitulatif (F-47), écrit à la main : texte Helvetica et barres, sans
//! bibliothèque. Les accents passent par l'encodage WinAnsi (Windows-1252).

// Les flottants ne servent qu'à la géométrie de la page (coordonnées, longueur des barres) ;
// aucun montant n'est calculé avec : les montants arrivent déjà formatés en texte.
#![allow(clippy::float_arithmetic)]

/// Une ligne du rapport : libellé, colonnes de texte, et valeur de la barre (montant absolu).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LignePdf {
    pub libelle: String,
    pub colonnes: Vec<String>,
    /// Longueur de la barre, en centimes (valeur absolue) ; 0 = pas de barre.
    pub barre: i64,
}

const LARGEUR: f32 = 595.0;
const HAUTEUR: f32 = 842.0;
const MARGE: f32 = 40.0;
const PAS: f32 = 16.0;

/// Caractères Unicode placés par Windows-1252 entre 0x80 et 0x9F (tirets, apostrophes et
/// guillemets typographiques, œ…), dans l'ordre de leur code : sans eux, « Pointo – page 1 »
/// s'imprimait « Pointo ? page 1 ».
const CP1252_80_9F: [Option<char>; 32] = [
    Some('€'),
    None,
    Some('‚'),
    Some('ƒ'),
    Some('„'),
    Some('…'),
    Some('†'),
    Some('‡'),
    Some('ˆ'),
    Some('‰'),
    Some('Š'),
    Some('‹'),
    Some('Œ'),
    None,
    Some('Ž'),
    None,
    None,
    Some('‘'),
    Some('’'),
    Some('“'),
    Some('”'),
    Some('•'),
    Some('–'),
    Some('—'),
    Some('˜'),
    Some('™'),
    Some('š'),
    Some('›'),
    Some('œ'),
    None,
    Some('ž'),
    Some('Ÿ'),
];

fn cp1252(texte: &str) -> Vec<u8> {
    texte
        .chars()
        .map(|c| match c {
            '\u{202f}' | '\u{a0}' => b' ',
            // 0x80-0x9F sont des codes de contrôle en Unicode, pas des lettres.
            c if (c as u32) < 0x80 || (0xA0..0x100).contains(&(c as u32)) => c as u32 as u8,
            c => CP1252_80_9F
                .iter()
                .position(|&x| x == Some(c))
                .map_or(b'?', |i| 0x80 + i as u8),
        })
        .collect()
}

fn chaine(texte: &str) -> Vec<u8> {
    let mut s = vec![b'('];
    for b in cp1252(texte) {
        if matches!(b, b'(' | b')' | b'\\') {
            s.push(b'\\');
        }
        s.push(b);
    }
    s.push(b')');
    s
}

fn texte(page: &mut Vec<u8>, x: f32, y: f32, taille: f32, gras: bool, contenu: &str) {
    page.extend(
        format!(
            "BT /{} {taille} Tf {x:.1} {y:.1} Td ",
            if gras { "F2" } else { "F1" }
        )
        .bytes(),
    );
    page.extend(chaine(contenu));
    page.extend(b" Tj ET\n");
}

/// Génère le PDF : titre, sous-titre, en-têtes de colonnes puis lignes (barres à la suite du
/// libellé), sur autant de pages que nécessaire.
pub fn rapport_pdf(
    titre: &str,
    sous_titre: &str,
    entetes: &[&str],
    lignes: &[LignePdf],
) -> Vec<u8> {
    let colonnes_x = |i: usize| MARGE + 190.0 + 90.0 * i as f32;
    let max_barre = lignes.iter().map(|l| l.barre).max().unwrap_or(0).max(1);
    let par_page = ((HAUTEUR - 2.0 * MARGE - 70.0) / PAS) as usize;
    let mut pages: Vec<Vec<u8>> = Vec::new();
    let paquets: Vec<&[LignePdf]> = if lignes.is_empty() {
        vec![&[]]
    } else {
        lignes.chunks(par_page).collect()
    };
    for (n, paquet) in paquets.iter().enumerate() {
        let mut p = Vec::new();
        let mut y = HAUTEUR - MARGE;
        texte(&mut p, MARGE, y, 16.0, true, titre);
        y -= 18.0;
        texte(&mut p, MARGE, y, 10.0, false, sous_titre);
        y -= 26.0;
        texte(&mut p, MARGE, y, 9.0, true, "Catégorie");
        for (i, e) in entetes.iter().enumerate() {
            texte(&mut p, colonnes_x(i), y, 9.0, true, e);
        }
        y -= PAS;
        for l in *paquet {
            texte(&mut p, MARGE, y, 9.0, false, &l.libelle);
            for (i, c) in l.colonnes.iter().enumerate() {
                texte(&mut p, colonnes_x(i), y, 9.0, false, c);
            }
            if l.barre > 0 {
                let longueur = 80.0 * l.barre as f32 / max_barre as f32;
                let x = colonnes_x(entetes.len());
                p.extend(
                    format!(
                        "0.2 0.45 0.8 rg {x:.1} {:.1} {longueur:.1} 8 re f 0 g\n",
                        y - 1.0
                    )
                    .bytes(),
                );
            }
            y -= PAS;
        }
        texte(
            &mut p,
            MARGE,
            MARGE / 2.0,
            8.0,
            false,
            &format!("Pointo – page {}/{}", n + 1, paquets.len()),
        );
        pages.push(p);
    }
    assembler(&pages)
}

fn assembler(pages: &[Vec<u8>]) -> Vec<u8> {
    // Objets : 1 catalogue, 2 pages, 3 et 4 polices, puis (page, contenu) par page.
    let mut objets: Vec<Vec<u8>> = Vec::new();
    objets.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", 5 + 2 * i))
        .collect();
    objets.push(
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            pages.len()
        )
        .into_bytes(),
    );
    for police in ["Helvetica", "Helvetica-Bold"] {
        objets.push(
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{police} /Encoding /WinAnsiEncoding >>"
            )
            .into_bytes(),
        );
    }
    for (i, contenu) in pages.iter().enumerate() {
        objets.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {LARGEUR} {HAUTEUR}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
            6 + 2 * i
        ).into_bytes());
        let mut flux = format!("<< /Length {} >>\nstream\n", contenu.len()).into_bytes();
        flux.extend(contenu);
        flux.extend(b"endstream");
        objets.push(flux);
    }
    let mut sortie = b"%PDF-1.4\n".to_vec();
    let mut positions = Vec::new();
    for (i, o) in objets.iter().enumerate() {
        positions.push(sortie.len());
        sortie.extend(format!("{} 0 obj\n", i + 1).bytes());
        sortie.extend(o);
        sortie.extend(b"\nendobj\n");
    }
    let xref = sortie.len();
    sortie.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objets.len() + 1).bytes());
    for p in positions {
        sortie.extend(format!("{p:010} 00000 n \n").bytes());
    }
    sortie.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objets.len() + 1
        )
        .bytes(),
    );
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caracteres_typographiques_en_winansi() {
        assert_eq!(
            cp1252("– ’ œ € é"),
            vec![0x96, b' ', 0x92, b' ', 0x9C, b' ', 0x80, b' ', 0xE9]
        );
        assert_eq!(cp1252("\u{0085}漢"), vec![b'?', b'?']);
    }

    fn ligne(i: usize) -> LignePdf {
        LignePdf {
            libelle: format!("Catégorie (n° {i})"),
            colonnes: vec!["-12,50 €".into(), "-8,00 €".into()],
            barre: 1250,
        }
    }

    #[test]
    fn pdf_bien_forme_avec_accents_et_parentheses() {
        let pdf = rapport_pdf(
            "Récapitulatif – novembre 2026",
            "Tous les comptes",
            &["Total", "M-1"],
            &[ligne(1)],
        );
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let texte = String::from_utf8_lossy(&pdf);
        assert!(
            texte.contains("(Cat\u{fffd}gorie \\(n\u{fffd} 1\\))"),
            "accents en WinAnsi, parenthèses échappées"
        );
        // L'offset de la table xref pointe bien sur « xref ».
        let debut = texte.rfind("startxref\n").unwrap() + 10;
        let offset: usize = texte[debut..].lines().next().unwrap().parse().unwrap();
        assert!(pdf[offset..].starts_with(b"xref"));
    }

    #[test]
    fn beaucoup_de_lignes_donnent_plusieurs_pages() {
        let lignes: Vec<_> = (0..120).map(ligne).collect();
        let pdf = rapport_pdf("T", "S", &["Total", "M-1"], &lignes);
        let texte = String::from_utf8_lossy(&pdf);
        assert!(texte.contains("/Count 3"));
        assert!(texte.contains("page 3/3"));
    }
}

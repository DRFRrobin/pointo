//! Lecture d'une zone de texte (réseau PaddleOCR « SVTR », alphabet latin, accents compris) :
//! la zone est découpée, ramenée à 48 pixels de haut, puis la sortie est décodée (CTC).

// Les réseaux travaillent en nombres à virgule ; aucun montant ne passe par ici.
#![allow(clippy::float_arithmetic)]

use image::imageops::FilterType;
use image::GrayImage;

use crate::detection::Zone;

/// Hauteur des lignes données au réseau de lecture.
pub const HAUTEUR: u32 = 48;
/// Largeur maximale d'une ligne (au-delà, la ligne est tassée).
pub const LARGEUR_MAX: u32 = 1_600;
const LARGEUR_MIN: u32 = 16;

/// Ligne prête pour le réseau : tenseur `[1, 3, 48, largeur]` à plat.
#[derive(Debug, Clone)]
pub struct EntreeLigne {
    pub donnees: Vec<f32>,
    pub largeur: u32,
}

/// Largeur de la ligne une fois ramenée à 48 pixels de haut, sans la déformer.
pub fn largeur_cible(largeur: u32, hauteur: u32) -> u32 {
    let l = (u64::from(largeur) * u64::from(HAUTEUR)).div_ceil(u64::from(hauteur.max(1)));
    (l as u32).clamp(LARGEUR_MIN, LARGEUR_MAX)
}

/// En dessous de cette pente, la ligne est lue telle quelle.
const PENTE_NEGLIGEABLE: f32 = 0.01;

/// Valeur interpolée du pixel (x, y) ; blanc hors de l'image.
fn pixel(image: &GrayImage, x: f32, y: f32) -> f32 {
    let (l, h) = (image.width() as f32, image.height() as f32);
    if x < 0.0 || y < 0.0 || x > l - 1.0 || y > h - 1.0 {
        return 255.0;
    }
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (xa, ya) = (x0 as u32, y0 as u32);
    let (xb, yb) = (
        (xa + 1).min(image.width() - 1),
        (ya + 1).min(image.height() - 1),
    );
    let v = |x: u32, y: u32| f32::from(image.get_pixel(x, y).0[0]);
    let haut = v(xa, ya) * (1.0 - fx) + v(xb, ya) * fx;
    let bas = v(xa, yb) * (1.0 - fx) + v(xb, yb) * fx;
    haut * (1.0 - fy) + bas * fy
}

/// Découpe la zone. Une ligne penchée est suivie le long de sa pente et remise à plat, pour
/// ne pas lire en même temps le haut ou le bas des lignes voisines.
pub fn decouper(image: &GrayImage, zone: &Zone) -> GrayImage {
    let (largeur, hauteur) = (zone.largeur().max(1), zone.hauteur().max(1));
    if zone.pente.abs() < PENTE_NEGLIGEABLE {
        return image::imageops::crop_imm(image, zone.x0, zone.y0, largeur, hauteur).to_image();
    }
    // La boîte droite contient la ligne et sa pente : l'épaisseur propre de la ligne est ce qui
    // reste une fois la pente retirée.
    let epaisseur = (hauteur as f32 - zone.pente.abs() * largeur as f32)
        .max(hauteur as f32 * 0.35)
        .max(8.0);
    let (cx, cy) = (
        (zone.x0 + zone.x1) as f32 / 2.0,
        (zone.y0 + zone.y1) as f32 / 2.0,
    );
    let haut = epaisseur.round().max(1.0) as u32;
    GrayImage::from_fn(largeur, haut, |u, v| {
        let x = zone.x0 as f32 + u as f32;
        let y = cy + zone.pente * (x - cx) - epaisseur / 2.0 + v as f32;
        image::Luma([pixel(image, x, y).round().clamp(0.0, 255.0) as u8])
    })
}

/// Découpe la zone et la prépare (valeurs ramenées entre -1 et 1, trois canaux identiques).
pub fn preparer(image: &GrayImage, zone: &Zone) -> EntreeLigne {
    let decoupe = decouper(image, zone);
    let largeur = largeur_cible(decoupe.width(), decoupe.height());
    let ligne = image::imageops::resize(&decoupe, largeur, HAUTEUR, FilterType::Triangle);
    let n = (largeur * HAUTEUR) as usize;
    let mut donnees = vec![0f32; 3 * n];
    for (i, p) in ligne.pixels().enumerate() {
        let v = f32::from(p.0[0]) / 127.5 - 1.0;
        donnees[i] = v;
        donnees[n + i] = v;
        donnees[2 * n + i] = v;
    }
    EntreeLigne { donnees, largeur }
}

/// Alphabet du réseau : le caractère de la classe `i` est `alphabet[i - 1]` (la classe 0 est le
/// « blanc » du décodage CTC). PaddleOCR ajoute l'espace en dernier quand le réseau a une classe
/// de plus que le dictionnaire.
pub fn alphabet(dictionnaire: &str, classes: usize) -> Vec<String> {
    let mut a: Vec<String> = dictionnaire
        .lines()
        .map(|l| l.trim_end_matches('\r').to_owned())
        .collect();
    while a.last().is_some_and(String::is_empty) {
        a.pop();
    }
    if classes == a.len() + 2 {
        a.push(" ".into());
    }
    a
}

/// Décodage CTC glouton de la sortie `[pas, classes]` : la classe la plus probable à chaque pas,
/// sans répétitions ni blancs. Renvoie le texte et la confiance moyenne (0 à 1).
pub fn decoder(probabilites: &[f32], classes: usize, alphabet: &[String]) -> (String, f32) {
    let mut texte = String::new();
    let (mut somme, mut nombre) = (0f32, 0u32);
    let mut precedente = 0usize;
    for pas in probabilites.chunks_exact(classes.max(1)) {
        let (classe, p) = pas
            .iter()
            .copied()
            .enumerate()
            .fold((0, f32::MIN), |m, (i, p)| if p > m.1 { (i, p) } else { m });
        if classe != 0 && classe != precedente {
            if let Some(c) = alphabet.get(classe - 1) {
                texte.push_str(c);
                somme += p;
                nombre += 1;
            }
        }
        precedente = classe;
    }
    let confiance = if nombre == 0 {
        0.0
    } else {
        somme / nombre as f32
    };
    (texte.trim().to_owned(), confiance)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn abc() -> Vec<String> {
        alphabet("a\nb\nc\n", 5)
    }

    #[test]
    fn alphabet_avec_espace_ajoute() {
        assert_eq!(abc(), vec!["a", "b", "c", " "]);
        assert_eq!(alphabet("a\r\nb\r\n", 3), vec!["a", "b"]);
    }

    #[test]
    fn decodage_sans_repetition_ni_blanc() {
        // Classes : 0 blanc, 1 a, 2 b, 3 c, 4 espace. Suite lue : a a blanc a b espace c.
        let un = |c: usize| {
            let mut v = vec![0.0f32; 5];
            v[c] = 0.9;
            v
        };
        let sortie: Vec<f32> = [1, 1, 0, 1, 2, 4, 3].iter().flat_map(|&c| un(c)).collect();
        let (texte, confiance) = decoder(&sortie, 5, &abc());
        assert_eq!(texte, "aab c");
        assert!((confiance - 0.9).abs() < 1e-6);
    }

    #[test]
    fn ligne_a_48_pixels() {
        assert_eq!(largeur_cible(200, 24), 400);
        assert_eq!(largeur_cible(5, 100), LARGEUR_MIN);
        assert_eq!(largeur_cible(100_000, 10), LARGEUR_MAX);
        let image = GrayImage::from_pixel(100, 50, image::Luma([0]));
        let zone = Zone {
            x0: 10,
            y0: 10,
            x1: 70,
            y1: 22,
            score: 1.0,
            pente: 0.0,
        };
        let e = preparer(&image, &zone);
        assert_eq!(e.largeur, 240);
        assert_eq!(e.donnees.len(), 3 * 48 * 240);
        assert!((e.donnees[0] + 1.0).abs() < 1e-6);
    }

    #[test]
    fn ligne_penchee_remise_a_plat() {
        // Trait noir de 4 pixels d'épaisseur qui descend d'un pixel tous les 10 pixels.
        let mut image = GrayImage::from_pixel(120, 60, image::Luma([255]));
        for x in 0..100u32 {
            for e in 0..4 {
                image.put_pixel(10 + x, 20 + x / 10 + e, image::Luma([0]));
            }
        }
        let zone = Zone {
            x0: 10,
            y0: 18,
            x1: 110,
            y1: 36,
            score: 1.0,
            pente: 0.1,
        };
        let d = decouper(&image, &zone);
        assert_eq!(d.width(), 100);
        assert!(d.height() < zone.hauteur());
        // Chaque colonne garde le trait sur les mêmes rangées : la ligne est à plat.
        let rangees = |u: u32| {
            (0..d.height())
                .filter(|&v| d.get_pixel(u, v).0[0] < 128)
                .collect::<Vec<_>>()
        };
        assert!(!rangees(5).is_empty());
        assert_eq!(rangees(5), rangees(95));
    }
}

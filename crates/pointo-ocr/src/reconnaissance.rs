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

/// Découpe la zone et la prépare (valeurs ramenées entre -1 et 1, trois canaux identiques).
pub fn preparer(image: &GrayImage, zone: &Zone) -> EntreeLigne {
    let decoupe = image::imageops::crop_imm(
        image,
        zone.x0,
        zone.y0,
        zone.largeur().max(1),
        zone.hauteur().max(1),
    )
    .to_image();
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
        };
        let e = preparer(&image, &zone);
        assert_eq!(e.largeur, 240);
        assert_eq!(e.donnees.len(), 3 * 48 * 240);
        assert!((e.donnees[0] + 1.0).abs() < 1e-6);
    }
}

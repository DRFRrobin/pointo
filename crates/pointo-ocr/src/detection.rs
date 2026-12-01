//! Détection des zones de texte (réseau PaddleOCR « DB ») : préparation de l'image en entrée,
//! puis lecture de la carte de probabilité en sortie pour en tirer des rectangles.
//!
//! Les tickets sont photographiés à peu près droits (la photo est déjà remise à l'endroit), mais
//! une ligne peut pencher un peu (ticket courbé, photo de biais) : chaque zone garde sa pente,
//! pour que la lecture suive la ligne au lieu de mordre sur ses voisines.

// Les réseaux travaillent en nombres à virgule ; aucun montant ne passe par ici.
#![allow(clippy::float_arithmetic)]

use image::imageops::FilterType;
use image::GrayImage;

/// Côté long maximal de l'image donnée au réseau de détection. Au-delà, le calcul s'allonge sur
/// un petit processeur sans gain de lecture pour un ticket.
pub const COTE_MAX: u32 = 1_536;
/// Les dimensions doivent être des multiples de 32.
const MULTIPLE: u32 = 32;
/// Seuil de probabilité d'un pixel « texte ».
const SEUIL_PIXEL: f32 = 0.3;
/// Score moyen minimal d'une zone.
const SEUIL_ZONE: f32 = 0.6;
/// Agrandissement des zones (le réseau les rétrécit à l'apprentissage), comme PaddleOCR.
const AGRANDISSEMENT: f32 = 1.5;
/// Pente la plus forte suivie (environ 15 degrés).
const PENTE_MAX: f32 = 0.27;
/// Plus petit côté d'une zone gardée, en pixels de la carte.
const COTE_MIN: u32 = 3;

/// Moyenne et écart-type de normalisation (ImageNet), par canal.
const MOYENNE: [f32; 3] = [0.485, 0.456, 0.406];
const ECART_TYPE: [f32; 3] = [0.229, 0.224, 0.225];

/// Image prête pour le réseau : tenseur `[1, 3, hauteur, largeur]` à plat.
#[derive(Debug, Clone)]
pub struct EntreeDetection {
    pub donnees: Vec<f32>,
    pub largeur: u32,
    pub hauteur: u32,
    /// Rapport entre l'image d'origine et l'image donnée au réseau, par axe.
    pub echelle: (f32, f32),
}

/// Rectangle de texte, en pixels de l'image d'origine (bornes incluses au début, exclues à la fin).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
    pub score: f32,
    /// Pente de la ligne (décalage vertical par pixel horizontal, 0 pour une ligne droite).
    pub pente: f32,
}

impl Zone {
    pub fn largeur(&self) -> u32 {
        self.x1 - self.x0
    }
    pub fn hauteur(&self) -> u32 {
        self.y1 - self.y0
    }
}

fn arrondir_multiple(v: u32) -> u32 {
    (v.div_ceil(MULTIPLE / 2) / 2 * MULTIPLE).max(MULTIPLE)
}

/// Dimensions données au réseau : côté long ≤ `cote_max`, multiples de 32.
pub fn dimensions(largeur: u32, hauteur: u32, cote_max: u32) -> (u32, u32) {
    let long = largeur.max(hauteur).max(1);
    let (l, h) = if long > cote_max {
        (
            (u64::from(largeur) * u64::from(cote_max) / u64::from(long)) as u32,
            (u64::from(hauteur) * u64::from(cote_max) / u64::from(long)) as u32,
        )
    } else {
        (largeur, hauteur)
    };
    (arrondir_multiple(l), arrondir_multiple(h))
}

/// Prépare l'image en niveaux de gris (répétés sur les trois canaux).
pub fn preparer(image: &GrayImage, cote_max: u32) -> EntreeDetection {
    let (largeur, hauteur) = dimensions(image.width(), image.height(), cote_max);
    let reduite = image::imageops::resize(image, largeur, hauteur, FilterType::Triangle);
    let n = (largeur * hauteur) as usize;
    let mut donnees = vec![0f32; 3 * n];
    for (i, p) in reduite.pixels().enumerate() {
        let v = f32::from(p.0[0]) / 255.0;
        for c in 0..3 {
            donnees[c * n + i] = (v - MOYENNE[c]) / ECART_TYPE[c];
        }
    }
    EntreeDetection {
        donnees,
        largeur,
        hauteur,
        echelle: (
            image.width() as f32 / largeur as f32,
            image.height() as f32 / hauteur as f32,
        ),
    }
}

/// Tire les zones de texte de la carte de probabilité (`largeur × hauteur`, valeurs 0 à 1),
/// puis les ramène aux dimensions de l'image d'origine (`limites`).
pub fn zones(
    carte: &[f32],
    largeur: u32,
    hauteur: u32,
    echelle: (f32, f32),
    limites: (u32, u32),
) -> Vec<Zone> {
    let (l, h) = (largeur as usize, hauteur as usize);
    if carte.len() < l * h {
        return Vec::new();
    }
    let mut vu = vec![false; l * h];
    let mut pile = Vec::new();
    let mut trouvees = Vec::new();
    for depart in 0..l * h {
        if vu[depart] || carte[depart] <= SEUIL_PIXEL {
            continue;
        }
        // Composante connexe (4 voisins) : un mot ou une ligne.
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        let (mut somme, mut nombre) = (0f32, 0u32);
        // Sommes pour la droite des moindres carrés y = a·x + b (pente de la ligne).
        let (mut sx, mut sy, mut sxx, mut sxy) = (0f64, 0f64, 0f64, 0f64);
        vu[depart] = true;
        pile.push(depart);
        while let Some(i) = pile.pop() {
            let (x, y) = (i % l, i / l);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            somme += carte[i];
            nombre += 1;
            let (fx, fy) = (x as f64, y as f64);
            sx += fx;
            sy += fy;
            sxx += fx * fx;
            sxy += fx * fy;
            let mut voisin = |j: usize| {
                if !vu[j] && carte[j] > SEUIL_PIXEL {
                    vu[j] = true;
                    pile.push(j);
                }
            };
            if x > 0 {
                voisin(i - 1);
            }
            if x + 1 < l {
                voisin(i + 1);
            }
            if y > 0 {
                voisin(i - l);
            }
            if y + 1 < h {
                voisin(i + l);
            }
        }
        let (zl, zh) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
        if zl < COTE_MIN as f32 || zh < COTE_MIN as f32 {
            continue;
        }
        let score = somme / nombre as f32;
        if score < SEUIL_ZONE {
            continue;
        }
        let n = f64::from(nombre);
        let variance = n * sxx - sx * sx;
        // Une pente n'a de sens que sur une zone nettement plus large que haute.
        let pente = if zl > 3.0 * zh && variance > 0.0 {
            let a = ((n * sxy - sx * sy) / variance) as f32;
            (a * echelle.1 / echelle.0).clamp(-PENTE_MAX, PENTE_MAX)
        } else {
            0.0
        };
        // Agrandissement d'une distance d = aire × r / périmètre, sur chaque bord.
        let d = zl * zh * AGRANDISSEMENT / (2.0 * (zl + zh));
        let borne = |v: f32, max: u32| v.round().clamp(0.0, max as f32) as u32;
        let zone = Zone {
            x0: borne((x0 as f32 - d) * echelle.0, limites.0),
            y0: borne((y0 as f32 - d) * echelle.1, limites.1),
            x1: borne((x1 as f32 + 1.0 + d) * echelle.0, limites.0),
            y1: borne((y1 as f32 + 1.0 + d) * echelle.1, limites.1),
            score,
            pente,
        };
        if zone.largeur() > 0 && zone.hauteur() > 0 {
            trouvees.push(zone);
        }
    }
    trouvees
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_multiples_de_32() {
        assert_eq!(dimensions(600, 1_800, 1_536), (512, 1_536));
        assert_eq!(dimensions(100, 50, 1_536), (96, 64));
        assert_eq!(dimensions(10, 10, 1_536), (32, 32));
        let (l, h) = dimensions(1_999, 3_001, 1_536);
        assert!(l % 32 == 0 && h % 32 == 0 && h <= 1_536 + 16);
    }

    #[test]
    fn image_normalisee_sur_trois_canaux() {
        let image = GrayImage::from_pixel(64, 32, image::Luma([255]));
        let e = preparer(&image, 1_536);
        assert_eq!((e.largeur, e.hauteur), (64, 32));
        assert_eq!(e.donnees.len(), 3 * 64 * 32);
        let attendu = (1.0 - MOYENNE[0]) / ECART_TYPE[0];
        assert!((e.donnees[0] - attendu).abs() < 1e-4);
        assert_eq!(e.echelle, (1.0, 1.0));
    }

    #[test]
    fn deux_lignes_donnent_deux_zones() {
        let (l, h) = (40u32, 20u32);
        let mut carte = vec![0f32; (l * h) as usize];
        let mut remplir = |x0: u32, x1: u32, y0: u32, y1: u32| {
            for y in y0..y1 {
                for x in x0..x1 {
                    carte[(y * l + x) as usize] = 0.9;
                }
            }
        };
        remplir(2, 30, 2, 6);
        remplir(5, 20, 12, 16);
        // Une tache isolée trop petite.
        carte[(18 * l + 38) as usize] = 0.9;
        let mut z = zones(&carte, l, h, (2.0, 2.0), (80, 40));
        z.sort_by_key(|z| z.y0);
        assert_eq!(z.len(), 2);
        // Agrandie puis mise à l'échelle × 2 : la première ligne (28 × 4) passe de y 2..6 à
        // environ 0..14 dans l'image d'origine.
        assert!(z[0].x0 < 4 && z[0].x1 > 60 && z[0].y0 <= 2 && z[0].y1 >= 12);
        assert!(z[1].y0 >= 18 && z[1].y1 <= 40);
        assert!(z[0].score > 0.8);
    }

    #[test]
    fn zone_pale_ignoree() {
        let carte = vec![0.4f32; 100];
        assert!(zones(&carte, 10, 10, (1.0, 1.0), (10, 10)).is_empty());
    }
}

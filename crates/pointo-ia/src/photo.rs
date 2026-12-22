//! Préparation de la photo d'un ticket avant lecture (2.2, § 7.2) :
//! - **redressement** selon l'orientation enregistrée par le téléphone (EXIF), sinon un ticket
//!   photographié en portrait arrive couché ;
//! - **niveaux de gris et contraste étiré** : le papier thermique pâle devient lisible, et
//!   l'image pèse moins ;
//! - **réduction** à une taille que les modèles lisent bien (côté long de 2 000 px au plus,
//!   2,4 millions de pixels au plus), en JPEG.
//!
//! Tout se fait sur le PC, avant l'envoi éventuel.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, GrayImage, ImageDecoder, ImageReader};

use crate::ErreurIa;

/// Côté long maximal de l'image envoyée, en pixels.
pub const COTE_MAX: u32 = 2_000;
/// Nombre maximal de pixels de l'image envoyée.
pub const PIXELS_MAX: u64 = 2_400_000;
/// Plus grande image acceptée en lecture (un téléphone récent en produit jusqu'à 200 millions
/// en mode spécial, 50 millions d'ordinaire).
const PIXELS_LUS_MAX: u64 = 210_000_000;
const QUALITE_JPEG: u8 = 85;
/// Part des pixels les plus sombres et les plus clairs ignorée pour étirer le contraste (‰).
const ECRETAGE_POUR_MILLE: u64 = 10;

/// Photo prête à être lue par le modèle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoPreparee {
    pub jpeg: Vec<u8>,
    pub largeur: u32,
    pub hauteur: u32,
}

fn illisible(e: impl std::fmt::Display) -> ErreurIa {
    ErreurIa::Configuration(format!("photo illisible : {e}"))
}

/// Décode la photo (JPEG ou PNG) et la remet à l'endroit d'après son orientation EXIF.
pub fn decoder_a_l_endroit(octets: &[u8]) -> Result<DynamicImage, ErreurIa> {
    let mut decodeur = ImageReader::new(Cursor::new(octets))
        .with_guessed_format()
        .map_err(illisible)?
        .into_decoder()
        .map_err(illisible)?;
    // Une image de quelques Ko peut annoncer des milliards de pixels : refusée avant décodage.
    let (l, h) = decodeur.dimensions();
    if u64::from(l) * u64::from(h) > PIXELS_LUS_MAX {
        return Err(illisible(
            "image trop grande (210 millions de pixels au plus)",
        ));
    }
    let orientation = decodeur.orientation().map_err(illisible)?;
    let mut image = DynamicImage::from_decoder(decodeur).map_err(illisible)?;
    image.apply_orientation(orientation);
    Ok(image)
}

/// Dimensions après réduction : côté long ≤ [`COTE_MAX`] et surface ≤ [`PIXELS_MAX`].
fn dimensions_cibles(largeur: u32, hauteur: u32) -> (u32, u32) {
    let (l, h) = (u64::from(largeur.max(1)), u64::from(hauteur.max(1)));
    let long = l.max(h);
    // Facteur de réduction en fraction entière : num / den ≤ 1.
    let mut num = long.min(u64::from(COTE_MAX));
    let mut den = long;
    if l * h * num * num > PIXELS_MAX * den * den {
        // √(PIXELS_MAX / (l·h)) en entiers : on cherche le plus grand côté long qui convient.
        let mut bas = 1;
        let mut haut = num;
        while bas < haut {
            let milieu = (bas + haut).div_ceil(2);
            if l * h * milieu * milieu <= PIXELS_MAX * long * long {
                bas = milieu;
            } else {
                haut = milieu - 1;
            }
        }
        num = bas;
        den = long;
    }
    let ajuster = |c: u64| u32::try_from((c * num / den).max(1)).unwrap_or(1);
    (ajuster(l), ajuster(h))
}

/// Étire les niveaux pour que le plus sombre devienne noir et le plus clair blanc.
fn etirer_contraste(image: &mut GrayImage) {
    let mut histogramme = [0u64; 256];
    for p in image.pixels() {
        histogramme[usize::from(p.0[0])] += 1;
    }
    let total: u64 = histogramme.iter().sum();
    let seuil = total * ECRETAGE_POUR_MILLE / 1000;
    let mut cumul = 0;
    let bas = histogramme
        .iter()
        .position(|&n| {
            cumul += n;
            cumul > seuil
        })
        .unwrap_or(0);
    cumul = 0;
    let haut = 255
        - histogramme
            .iter()
            .rev()
            .position(|&n| {
                cumul += n;
                cumul > seuil
            })
            .unwrap_or(0);
    // Image presque uniforme : rien à étirer.
    if haut <= bas + 16 {
        return;
    }
    let (bas, ecart) = (bas as u32, (haut - bas) as u32);
    for p in image.pixels_mut() {
        let v = u32::from(p.0[0]).saturating_sub(bas) * 255 / ecart;
        p.0[0] = v.min(255) as u8;
    }
}

/// Photo redressée, en niveaux de gris contrastés et réduite, sans l'encoder : c'est ce que lit
/// le module OCR local (pointo-ocr).
pub fn preparer_gris(octets: &[u8]) -> Result<GrayImage, ErreurIa> {
    let image = decoder_a_l_endroit(octets)?;
    let (largeur, hauteur) = dimensions_cibles(image.width(), image.height());
    let image = if (largeur, hauteur) == (image.width(), image.height()) {
        image
    } else {
        image.resize_exact(largeur, hauteur, FilterType::CatmullRom)
    };
    let mut gris = image.to_luma8();
    etirer_contraste(&mut gris);
    Ok(gris)
}

/// Prépare une photo de ticket : redressée, en niveaux de gris contrastés, réduite, en JPEG.
pub fn preparer(octets: &[u8]) -> Result<PhotoPreparee, ErreurIa> {
    let gris = preparer_gris(octets)?;
    let (largeur, hauteur) = gris.dimensions();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, QUALITE_JPEG)
        .encode_image(&gris)
        .map_err(illisible)?;
    Ok(PhotoPreparee {
        jpeg,
        largeur,
        hauteur,
    })
}

/// Aperçu en couleurs, à l'endroit, pour l'écran de validation (côté long de 1 200 px).
pub fn apercu(octets: &[u8]) -> Result<Vec<u8>, ErreurIa> {
    apercu_cote(octets, 1_200, 80)
}

/// Image pour la visionneuse (plein écran, zoom) : côté long de 2 400 px au plus, pour lire les
/// petits caractères d'un ticket.
pub fn image_grande(octets: &[u8]) -> Result<Vec<u8>, ErreurIa> {
    apercu_cote(octets, 2_400, 85)
}

/// Image en couleurs, à l'endroit, réduite à `cote` pixels de côté long au plus.
pub fn apercu_cote(octets: &[u8], cote: u32, qualite: u8) -> Result<Vec<u8>, ErreurIa> {
    let image = decoder_a_l_endroit(octets)?;
    let image = if image.width().max(image.height()) > cote {
        image.resize(cote, cote, FilterType::Triangle)
    } else {
        image
    };
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, qualite)
        .encode_image(&image.to_rgb8())
        .map_err(illisible)?;
    Ok(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageEncoder, Luma, Rgb, RgbImage};

    /// « Ticket » synthétique : papier gris pâle, lignes de texte gris moyen, plus large que haut
    /// pour que la rotation se voie.
    fn ticket(largeur: u32, hauteur: u32) -> RgbImage {
        RgbImage::from_fn(largeur, hauteur, |x, y| {
            if y % 20 < 6 && x % 7 < 5 && x > largeur / 10 {
                Rgb([110, 110, 110])
            } else {
                Rgb([200, 200, 195])
            }
        })
    }

    /// Bloc EXIF minimal (TIFF petit-boutiste) qui ne contient que l'orientation.
    fn exif_orientation(valeur: u16) -> Vec<u8> {
        let mut e = b"II*\0".to_vec();
        e.extend_from_slice(&8u32.to_le_bytes());
        e.extend_from_slice(&1u16.to_le_bytes());
        e.extend_from_slice(&0x0112u16.to_le_bytes());
        e.extend_from_slice(&3u16.to_le_bytes());
        e.extend_from_slice(&1u32.to_le_bytes());
        e.extend_from_slice(&valeur.to_le_bytes());
        e.extend_from_slice(&[0, 0]);
        e.extend_from_slice(&0u32.to_le_bytes());
        e
    }

    fn jpeg(image: &RgbImage, exif: Option<Vec<u8>>) -> Vec<u8> {
        let mut sortie = Vec::new();
        let mut encodeur = JpegEncoder::new_with_quality(&mut sortie, 90);
        if let Some(e) = exif {
            encodeur.set_exif_metadata(e).unwrap();
        }
        encodeur
            .write_image(
                image.as_raw(),
                image.width(),
                image.height(),
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        sortie
    }

    fn relire(p: &PhotoPreparee) -> GrayImage {
        image::load_from_memory(&p.jpeg).unwrap().to_luma8()
    }

    #[test]
    fn photo_couchee_remise_a_l_endroit() {
        // Orientation 6 : l'appareil était tourné, l'image doit pivoter de 90°.
        let p = preparer(&jpeg(&ticket(300, 200), Some(exif_orientation(6)))).unwrap();
        assert_eq!((p.largeur, p.hauteur), (200, 300));
        let sans = preparer(&jpeg(&ticket(300, 200), None)).unwrap();
        assert_eq!((sans.largeur, sans.hauteur), (300, 200));
    }

    #[test]
    fn grande_photo_reduite_dans_les_limites() {
        assert_eq!(dimensions_cibles(4000, 3000), (1788, 1341));
        assert_eq!(dimensions_cibles(1000, 6000), (333, 2000));
        assert_eq!(dimensions_cibles(800, 600), (800, 600));
        for (l, h) in [(4000, 3000), (3024, 4032), (1000, 6000), (2000, 2000)] {
            let (a, b) = dimensions_cibles(l, h);
            assert!(a.max(b) <= COTE_MAX);
            assert!(
                u64::from(a) * u64::from(b) <= PIXELS_MAX,
                "{l}×{h} → {a}×{b}"
            );
        }
        let p = preparer(&jpeg(&ticket(3000, 2250), None)).unwrap();
        assert!(u64::from(p.largeur) * u64::from(p.hauteur) <= PIXELS_MAX);
        assert_eq!(
            (relire(&p).width(), relire(&p).height()),
            (p.largeur, p.hauteur)
        );
    }

    #[test]
    fn contraste_etire_papier_blanc_texte_noir() {
        let p = preparer(&jpeg(&ticket(200, 200), None)).unwrap();
        let g = relire(&p);
        let min = g.pixels().map(|p| p.0[0]).min().unwrap();
        let max = g.pixels().map(|p| p.0[0]).max().unwrap();
        assert!(min < 30, "texte trop pâle : {min}");
        assert!(max > 230, "papier trop sombre : {max}");
    }

    #[test]
    fn apercu_en_couleurs_a_l_endroit() {
        let a = apercu(&jpeg(&ticket(3000, 2000), Some(exif_orientation(6)))).unwrap();
        let i = image::load_from_memory(&a).unwrap();
        assert_eq!((i.width(), i.height()), (800, 1200));
        let g = image_grande(&jpeg(&ticket(3000, 2000), Some(exif_orientation(6)))).unwrap();
        let g = image::load_from_memory(&g).unwrap();
        assert_eq!((g.width(), g.height()), (1600, 2400));
    }

    #[test]
    fn image_uniforme_inchangee() {
        let mut g = GrayImage::from_pixel(10, 10, Luma([128]));
        etirer_contraste(&mut g);
        assert!(g.pixels().all(|p| p.0[0] == 128));
    }

    #[test]
    fn png_accepte_et_fichier_invalide_refuse() {
        let mut png = Vec::new();
        ticket(120, 80)
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        assert!(preparer(&png).is_ok());
        assert!(matches!(
            preparer(b"pas une image"),
            Err(ErreurIa::Configuration(_))
        ));
    }
}

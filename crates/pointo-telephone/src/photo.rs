//! Vérification d'une photo reçue : seuls des JPEG et PNG lisibles, aux dimensions d'une photo
//! de ticket, entrent dans la file. Rien d'autre (programme, document, image piégée) n'arrive
//! jusqu'à l'écran de validation.

use std::io::Cursor;

use image::{ImageFormat, ImageReader};

use crate::Refus;

/// Côté minimal, en pixels : en dessous, ce n'est pas une photo de ticket.
pub const COTE_MIN: u32 = 64;
/// Côté maximal, en pixels, et nombre maximal de pixels (protège le décodage d'images aux
/// dimensions démesurées ; 100 millions de pixels couvrent les photos d'origine des téléphones).
pub const COTE_MAX: u32 = 16_384;
pub const PIXELS_MAX: u64 = 100_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
        }
    }
}

/// Format d'après les premiers octets (et non d'après le nom ou le type annoncé).
pub fn format(octets: &[u8]) -> Option<Format> {
    if octets.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Format::Jpeg)
    } else if octets.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Format::Png)
    } else {
        None
    }
}

pub fn verifier(octets: &[u8]) -> Result<Format, Refus> {
    let format = format(octets).ok_or(Refus::PasUneImage)?;
    let image_format = match format {
        Format::Jpeg => ImageFormat::Jpeg,
        Format::Png => ImageFormat::Png,
    };
    let (largeur, hauteur) = ImageReader::with_format(Cursor::new(octets), image_format)
        .into_dimensions()
        .map_err(|_| Refus::ImageIllisible)?;
    if largeur < COTE_MIN || hauteur < COTE_MIN {
        return Err(Refus::ImageTropPetite);
    }
    if largeur > COTE_MAX
        || hauteur > COTE_MAX
        || u64::from(largeur) * u64::from(hauteur) > PIXELS_MAX
    {
        return Err(Refus::ImageTropGrande);
    }
    // Décodage complet : une image tronquée ou piégée est refusée ici, pas à l'écran.
    ImageReader::with_format(Cursor::new(octets), image_format)
        .decode()
        .map_err(|_| Refus::ImageIllisible)?;
    Ok(format)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn encoder(l: u32, h: u32, f: ImageFormat) -> Vec<u8> {
        let mut octets = Vec::new();
        image::RgbImage::from_pixel(l, h, image::Rgb([240, 240, 230]))
            .write_to(&mut Cursor::new(&mut octets), f)
            .unwrap();
        octets
    }

    pub fn jpeg(l: u32, h: u32) -> Vec<u8> {
        encoder(l, h, ImageFormat::Jpeg)
    }

    #[test]
    fn jpeg_et_png_acceptes() {
        assert_eq!(verifier(&jpeg(300, 600)), Ok(Format::Jpeg));
        assert_eq!(
            verifier(&encoder(300, 600, ImageFormat::Png)),
            Ok(Format::Png)
        );
    }

    #[test]
    fn autres_fichiers_refuses() {
        assert_eq!(verifier(b"%PDF-1.7"), Err(Refus::PasUneImage));
        assert_eq!(verifier(b"GIF89a"), Err(Refus::PasUneImage));
        assert_eq!(verifier(b""), Err(Refus::PasUneImage));
        // En-tête JPEG, puis n'importe quoi.
        assert_eq!(
            verifier(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0, 1, 2]),
            Err(Refus::ImageIllisible)
        );
        let mut tronquee = jpeg(300, 600);
        tronquee.truncate(60);
        assert_eq!(verifier(&tronquee), Err(Refus::ImageIllisible));
    }

    #[test]
    fn dimensions_controlees() {
        assert_eq!(verifier(&jpeg(20, 600)), Err(Refus::ImageTropPetite));
    }
}

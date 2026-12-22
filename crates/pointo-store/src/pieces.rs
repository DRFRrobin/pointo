//! Pièces jointes : photo ou PDF par opération, stockée dans le fichier (F-17).
//!
//! Les photos sont réduites à l'ajout (≈ 300 Ko au plus) pour que le fichier `.pointo` reste
//! léger ; les PDF sont conservés tels quels.

use std::io::Cursor;

use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ImageDecoder, ImageReader};
use pointo_core::OperationId;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Taille visée pour une photo, en octets.
pub const TAILLE_CIBLE: usize = 300_000;

/// Plus grande photo acceptée, en pixels (les téléphones vont jusqu'à 200 millions).
const PIXELS_MAX: u64 = 210_000_000;

/// Une pièce jointe, sans son contenu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PieceJointe {
    pub id: i64,
    pub operation: OperationId,
    pub nom: String,
    pub type_mime: String,
    pub taille: i64,
}

/// Pièces jointes d'une opération, en bref (registre).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ResumePieces {
    pub nombre: i64,
    /// Identifiant du premier PDF joint, s'il y en a un.
    pub premier_pdf: Option<i64>,
}

/// Empreinte SHA-256 en hexadécimal.
pub fn empreinte(octets: &[u8]) -> String {
    Sha256::digest(octets)
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect()
}

fn encoder(image: &image::DynamicImage, qualite: u8) -> ResultatStockage<Vec<u8>> {
    let mut sortie = Vec::new();
    JpegEncoder::new_with_quality(&mut sortie, qualite)
        .encode_image(&image.to_rgb8())
        .map_err(|e| ErreurStockage::DonneeInvalide(format!("encodage de la photo : {e}")))?;
    Ok(sortie)
}

/// Décode une photo et la remet à l'endroit d'après son orientation EXIF (photo de téléphone
/// prise en portrait, enregistrée « couchée » avec une étiquette de rotation) : la photo réduite
/// et sa miniature n'ont plus cette étiquette, elles doivent donc déjà être dans le bon sens.
fn decoder(octets: &[u8]) -> ResultatStockage<image::DynamicImage> {
    let illisible =
        |e: image::ImageError| ErreurStockage::DonneeInvalide(format!("image illisible : {e}"));
    let mut decodeur = ImageReader::new(Cursor::new(octets))
        .with_guessed_format()
        .map_err(ErreurStockage::Io)?
        .into_decoder()
        .map_err(illisible)?;
    // Une image de quelques Ko peut annoncer des milliards de pixels : refusée avant décodage.
    let (l, h) = decodeur.dimensions();
    if u64::from(l) * u64::from(h) > PIXELS_MAX {
        return Err(ErreurStockage::DonneeInvalide(
            "image illisible : plus de 210 millions de pixels".into(),
        ));
    }
    let orientation = decodeur.orientation().map_err(illisible)?;
    let mut image = image::DynamicImage::from_decoder(decodeur).map_err(illisible)?;
    image.apply_orientation(orientation);
    Ok(image)
}

/// Réduit une photo (JPEG ou PNG) en JPEG d'environ [`TAILLE_CIBLE`] octets.
pub fn reduire_image(octets: &[u8]) -> ResultatStockage<Vec<u8>> {
    let source = decoder(octets)?;
    let mut dernier = Vec::new();
    for (cote, qualite) in [(1600, 75), (1400, 65), (1200, 55), (1000, 50), (800, 45)] {
        let image = if source.width().max(source.height()) > cote {
            source.resize(cote, cote, FilterType::Triangle)
        } else {
            source.clone()
        };
        dernier = encoder(&image, qualite)?;
        if dernier.len() <= TAILLE_CIBLE {
            break;
        }
    }
    Ok(dernier)
}

impl Fichier {
    /// Joint un fichier (photo ou PDF) à une opération.
    pub fn ajouter_piece_jointe(
        &mut self,
        operation: OperationId,
        nom: &str,
        octets: &[u8],
    ) -> ResultatStockage<i64> {
        self.ecrire()?;
        let (type_mime, contenu, nom) = if octets.starts_with(b"%PDF") {
            (
                "application/pdf".to_owned(),
                octets.to_vec(),
                nom.to_owned(),
            )
        } else {
            let reduit = reduire_image(octets)?;
            let base = nom.rsplit_once('.').map_or(nom, |(b, _)| b);
            ("image/jpeg".to_owned(), reduit, format!("{base}.jpg"))
        };
        self.connexion.execute(
            "INSERT INTO piece_jointe (operation_id, nom, type_mime, contenu, empreinte)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![operation.0, nom, type_mime, contenu, empreinte(&contenu)],
        )?;
        Ok(self.connexion.last_insert_rowid())
    }

    pub fn pieces_jointes(&self, operation: OperationId) -> ResultatStockage<Vec<PieceJointe>> {
        let mut req = self.connexion.prepare(
            "SELECT id, nom, type_mime, LENGTH(contenu) FROM piece_jointe
             WHERE operation_id = ?1 ORDER BY id",
        )?;
        let lignes = req.query_map([operation.0], |r| {
            Ok(PieceJointe {
                id: r.get(0)?,
                operation,
                nom: r.get(1)?,
                type_mime: r.get(2)?,
                taille: r.get(3)?,
            })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Type MIME et contenu d'une pièce jointe.
    pub fn contenu_piece(&self, id: i64) -> ResultatStockage<(String, Vec<u8>)> {
        self.connexion
            .query_row(
                "SELECT type_mime, contenu FROM piece_jointe WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("pièce jointe {id}")))
    }

    /// Miniature (240 px) d'une photo, en URL `data:` prête pour l'interface. `None` pour un PDF.
    pub fn miniature(&self, id: i64) -> ResultatStockage<Option<String>> {
        let (mime, contenu) = self.contenu_piece(id)?;
        if !mime.starts_with("image/") {
            return Ok(None);
        }
        let petite = decoder(&contenu)?.thumbnail(240, 240);
        let jpeg = encoder(&petite, 70)?;
        Ok(Some(format!(
            "data:image/jpeg;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(jpeg)
        )))
    }

    /// Pièces jointes de chaque opération qui en a : leur nombre et le premier PDF (pour l'ouvrir
    /// directement depuis le registre). Une seule requête, sans lire les contenus.
    pub fn resume_pieces(
        &self,
    ) -> ResultatStockage<std::collections::HashMap<OperationId, ResumePieces>> {
        let mut req = self.connexion.prepare(
            "SELECT operation_id, COUNT(*),
                    MIN(CASE WHEN type_mime = 'application/pdf' THEN id END)
             FROM piece_jointe GROUP BY operation_id",
        )?;
        let lignes = req.query_map([], |r| {
            Ok((
                OperationId(r.get(0)?),
                ResumePieces {
                    nombre: r.get(1)?,
                    premier_pdf: r.get(2)?,
                },
            ))
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Nom et contenu d'une pièce jointe (enregistrer sous, ouvrir avec le lecteur du système).
    pub fn fichier_piece(&self, id: i64) -> ResultatStockage<(String, Vec<u8>)> {
        self.connexion
            .query_row(
                "SELECT nom, contenu FROM piece_jointe WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("pièce jointe {id}")))
    }

    /// Tourne une photo jointe d'un quart de tour (`quarts` > 0 : vers la droite, < 0 : vers la
    /// gauche) et l'enregistre ainsi : miniature, visionneuse et lecture par l'IA la voient
    /// ensuite dans ce sens.
    pub fn tourner_piece_jointe(&mut self, id: i64, quarts: i32) -> ResultatStockage<()> {
        let (mime, contenu) = self.contenu_piece(id)?;
        if !mime.starts_with("image/") {
            return Err(ErreurStockage::DonneeInvalide(
                "seule une photo peut être tournée".into(),
            ));
        }
        let image = decoder(&contenu)?;
        let image = match quarts.rem_euclid(4) {
            0 => return Ok(()),
            1 => image.rotate90(),
            2 => image.rotate180(),
            _ => image.rotate270(),
        };
        let jpeg = encoder(&image, 90)?;
        self.ecrire()?;
        self.connexion.execute(
            "UPDATE piece_jointe SET contenu = ?2, type_mime = 'image/jpeg', empreinte = ?3
             WHERE id = ?1",
            params![id, jpeg, empreinte(&jpeg)],
        )?;
        Ok(())
    }

    pub fn supprimer_piece_jointe(&mut self, id: i64) -> ResultatStockage<()> {
        self.ecrire()?;
        self.connexion
            .execute("DELETE FROM piece_jointe WHERE id = ?1", [id])?;
        Ok(())
    }
}

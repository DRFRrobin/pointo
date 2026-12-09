//! Exécution des deux réseaux par ONNX Runtime, dont la bibliothèque est chargée depuis le
//! module téléchargé (jamais livrée avec Pointo).

// Les réseaux travaillent en nombres à virgule ; aucun montant ne passe par ici.
#![allow(clippy::float_arithmetic)]

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Mutex;

use image::GrayImage;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::Tensor;
use pointo_core::date::Date;
use pointo_ia::TicketExtrait;

use crate::detection::{self, Zone};
use crate::lignes::{self, Morceau};
use crate::module::{DETECTION, DICTIONNAIRE, RECONNAISSANCE};
use crate::{extraction, reconnaissance, ErreurOcr};

/// Confiance minimale (0 à 1) d'un morceau lu pour le garder.
const CONFIANCE_MIN: f32 = 0.5;
/// Fils de calcul : quatre suffisent, et laissent le PC utilisable pendant la lecture.
pub const FILS_MAX: usize = 4;

/// Les deux réseaux chargés, prêts à lire.
pub struct Moteur {
    detection: Mutex<Session>,
    reconnaissance: Mutex<Session>,
    dictionnaire: String,
}

/// Résultat d'une lecture.
#[derive(Debug, Clone)]
pub struct Lecture {
    pub ticket: TicketExtrait,
    /// Texte lu, ligne par ligne (affiché pour information).
    pub lignes: Vec<String>,
    /// Genre de commerce deviné (enseigne, métier ou produits).
    pub genre: Option<crate::commerce::Genre>,
}

fn panique(e: Box<dyn std::any::Any + Send>) -> String {
    e.downcast_ref::<String>()
        .cloned()
        .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_else(|| "erreur inconnue".into())
}

fn session(chemin: &Path, fils_max: usize) -> Result<Session, ErreurOcr> {
    let fils = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .min(FILS_MAX)
        .min(fils_max.max(1));
    Session::builder()
        .and_then(|b| b.with_optimization_level(GraphOptimizationLevel::Level3))
        .and_then(|b| b.with_intra_threads(fils))
        .and_then(|b| b.commit_from_file(chemin))
        .map_err(|e| ErreurOcr::Demarrage(e.to_string()))
}

impl Moteur {
    /// Charge ONNX Runtime (`bibliotheque`) puis les deux réseaux du `dossier` du module,
    /// avec `fils_max` fils de calcul au plus (moins sur un PC modeste, pour le garder réactif).
    /// À vérifier avant ([`crate::module::verifier`]) : ce fichier est exécuté.
    pub fn charger(
        dossier: &Path,
        bibliotheque: &Path,
        fils_max: usize,
    ) -> Result<Self, ErreurOcr> {
        let dictionnaire = std::fs::read_to_string(dossier.join(DICTIONNAIRE))?;
        let chemin = bibliotheque.to_string_lossy().into_owned();
        // ONNX Runtime signale une bibliothèque introuvable ou trop ancienne par une panique.
        catch_unwind(AssertUnwindSafe(|| {
            ort::init_from(chemin)
                .with_name("pointo-ocr")
                .commit()
                .map_err(|e| ErreurOcr::Demarrage(e.to_string()))?;
            Ok(Moteur {
                detection: Mutex::new(session(&dossier.join(DETECTION), fils_max)?),
                reconnaissance: Mutex::new(session(&dossier.join(RECONNAISSANCE), fils_max)?),
                dictionnaire,
            })
        }))
        .map_err(|e| ErreurOcr::Demarrage(panique(e)))?
    }

    fn zones(&self, image: &GrayImage) -> Result<Vec<Zone>, ErreurOcr> {
        let entree = detection::preparer(image, detection::COTE_MAX);
        let (l, h) = (entree.largeur as usize, entree.hauteur as usize);
        let tenseur = Tensor::from_array(([1usize, 3, h, l], entree.donnees))
            .map_err(|e| ErreurOcr::Lecture(e.to_string()))?;
        let mut session = self
            .detection
            .lock()
            .map_err(|_| ErreurOcr::Lecture("moteur bloqué".into()))?;
        let sorties = session
            .run(ort::inputs![tenseur])
            .map_err(|e| ErreurOcr::Lecture(e.to_string()))?;
        let (forme, carte) = sorties[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| ErreurOcr::Lecture(e.to_string()))?;
        // Sortie [1, 1, h, l].
        let (hs, ls) = match forme.len() {
            4 => (forme[2] as u32, forme[3] as u32),
            _ => (entree.hauteur, entree.largeur),
        };
        Ok(detection::zones(
            carte,
            ls,
            hs,
            entree.echelle,
            (image.width(), image.height()),
        ))
    }

    fn lire_zone(
        &self,
        image: &GrayImage,
        zone: &Zone,
        session: &mut Session,
    ) -> Result<(String, f32), ErreurOcr> {
        let entree = reconnaissance::preparer(image, zone);
        let tenseur = Tensor::from_array((
            [
                1usize,
                3,
                reconnaissance::HAUTEUR as usize,
                entree.largeur as usize,
            ],
            entree.donnees,
        ))
        .map_err(|e| ErreurOcr::Lecture(e.to_string()))?;
        let sorties = session
            .run(ort::inputs![tenseur])
            .map_err(|e| ErreurOcr::Lecture(e.to_string()))?;
        let (forme, probabilites) = sorties[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| ErreurOcr::Lecture(e.to_string()))?;
        // Sortie [1, pas, classes].
        let classes = forme.last().copied().unwrap_or(1).max(1) as usize;
        let alphabet = reconnaissance::alphabet(&self.dictionnaire, classes);
        Ok(reconnaissance::decoder(probabilites, classes, &alphabet))
    }

    /// Lit le texte d'une image en niveaux de gris, ligne par ligne, de haut en bas.
    pub fn lire_texte(&self, image: &GrayImage) -> Result<Vec<String>, ErreurOcr> {
        let zones = self.zones(image)?;
        let mut session = self
            .reconnaissance
            .lock()
            .map_err(|_| ErreurOcr::Lecture("moteur bloqué".into()))?;
        let mut morceaux = Vec::with_capacity(zones.len());
        for zone in zones {
            let (texte, confiance) = self.lire_zone(image, &zone, &mut session)?;
            if confiance >= CONFIANCE_MIN {
                morceaux.push(Morceau { zone, texte });
            }
        }
        Ok(lignes::regrouper(morceaux))
    }

    /// Lit une photo de ticket (JPEG ou PNG) et en tire montant, date, commerçant.
    pub fn lire_ticket(&self, photo: &[u8], aujourd_hui: Date) -> Result<Lecture, ErreurOcr> {
        let image =
            pointo_ia::photo::preparer_gris(photo).map_err(|e| ErreurOcr::Photo(e.to_string()))?;
        let lignes = self.lire_texte(&image)?;
        let analyse = extraction::analyser(&lignes, aujourd_hui);
        Ok(Lecture {
            ticket: analyse.ticket,
            genre: analyse.genre,
            lignes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Essai réel, lancé par le workflow « Module OCR » une fois les modèles construits :
    /// `POINTO_OCR_DOSSIER` (modèles), `POINTO_OCR_BIBLIOTHEQUE` (ONNX Runtime du système de
    /// test), `POINTO_OCR_PHOTO` (ticket) et `POINTO_OCR_ATTENDU` (« total;date;commerçant »).
    #[test]
    #[ignore = "demande les modèles et ONNX Runtime"]
    fn lecture_reelle_d_un_ticket() {
        let var = |n: &str| std::env::var(n).unwrap_or_else(|_| panic!("{n} manque"));
        let dossier = std::path::PathBuf::from(var("POINTO_OCR_DOSSIER"));
        let moteur = Moteur::charger(
            &dossier,
            Path::new(&var("POINTO_OCR_BIBLIOTHEQUE")),
            usize::MAX,
        )
        .expect("chargement");
        let photo = std::fs::read(var("POINTO_OCR_PHOTO")).unwrap();
        let attendu = var("POINTO_OCR_ATTENDU");
        let attendu: Vec<&str> = attendu.split(';').collect();
        let aujourd_hui: Date = attendu[1].parse().unwrap();
        let debut = std::time::Instant::now();
        let lecture = moteur.lire_ticket(&photo, aujourd_hui).unwrap();
        println!("Lu en {} ms :", debut.elapsed().as_millis());
        for l in &lecture.lignes {
            println!("  | {l}");
        }
        println!("{:#?}", lecture.ticket);
        assert_eq!(
            lecture.ticket.total_ttc.en_centimes().to_string(),
            attendu[0]
        );
        assert_eq!(lecture.ticket.date, Some(aujourd_hui));
        assert_eq!(lecture.ticket.commercant.as_deref(), Some(attendu[2]));
    }
}

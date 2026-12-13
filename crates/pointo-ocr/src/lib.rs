//! # pointo-ocr — lecture locale des tickets (module facultatif)
//!
//! Pour lire un ticket de caisse sans Claude ni LM Studio, sur un PC modeste et sans que rien
//! ne quitte l'ordinateur. Le module n'est **pas** dans l'installateur : on le télécharge depuis
//! les Paramètres (environ 30 Mo), puis on l'active.
//!
//! - [`module`] : liste des fichiers du module (adresse, taille, empreinte SHA-256), état de
//!   l'installation dans le dossier de données, vérification et suppression ;
//! - [`detection`] et [`reconnaissance`] : préparation des images et lecture des sorties des
//!   deux réseaux PaddleOCR (détection des zones de texte, puis lecture de chaque zone) ;
//! - [`lignes`] : remise des morceaux de texte en lignes, de haut en bas ;
//! - [`extraction`] : montant, date, commerçant et moyen de paiement trouvés par des règles ;
//! - [`cheque`] : chèque photographié (montant en chiffres et en lettres, bénéficiaire,
//!   date d'émission, numéro) ;
//! - [`commerce`] : enseignes connues et genre de commerce, pour proposer une catégorie ;
//! - [`moteur`] : exécution des réseaux par ONNX Runtime, chargé depuis le module.
//!
//! Comme l'IA, l'OCR ne fait que **proposer** : l'utilisateur valide toujours.

pub mod cheque;
pub mod commerce;
pub mod detection;
pub mod extraction;
pub mod lignes;
pub mod module;
pub mod moteur;
pub mod reconnaissance;

/// Erreurs du module OCR, avec des messages en français courant.
#[derive(Debug, thiserror::Error)]
pub enum ErreurOcr {
    #[error("le module de lecture locale n'est pas installé")]
    NonInstalle,
    #[error(
        "le module de lecture locale est abîmé : {0}. Supprimez-le puis téléchargez-le à nouveau."
    )]
    Abime(String),
    #[error("le moteur de lecture n'a pas pu démarrer : {0}")]
    Demarrage(String),
    #[error("la lecture a échoué : {0}")]
    Lecture(String),
    #[error("photo illisible : {0}")]
    Photo(String),
    #[error("fichier : {0}")]
    Fichier(#[from] std::io::Error),
}

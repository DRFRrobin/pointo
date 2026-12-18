//! Session de la version navigateur : un seul fichier ouvert, en mémoire. Même interface que
//! `app/src-tauri/src/session.rs` pour les modules repris (`fichier`, `fichier_mut`, `avec`).

use std::cell::RefCell;

use pointo_store::Fichier;
use serde::Serialize;

pub type Resultat<T> = Result<T, String>;

#[derive(Default)]
pub struct Etat {
    pub session: RefCell<Session>,
}

impl Etat {
    pub fn avec<T>(&self, f: impl FnOnce(&mut Session) -> Resultat<T>) -> Resultat<T> {
        let mut s = self
            .session
            .try_borrow_mut()
            .map_err(|_| "Pointo est occupé : réessayez.".to_owned())?;
        f(&mut s)
    }
}

/// Ce que l'interface doit savoir du fichier ouvert (mêmes champs que dans l'application).
#[derive(Debug, Clone, Serialize, Default)]
pub struct EtatFichier {
    pub ouvert: bool,
    pub nom: String,
    pub chemin: Option<String>,
    pub lecture_seule: bool,
    pub occupant: Option<String>,
    pub demo: bool,
    pub chiffre: bool,
    pub endommage: bool,
    pub copies_conflit: Vec<String>,
}

#[derive(Default)]
pub struct Session {
    pub fichier: Option<Fichier>,
    /// Nom affiché (celui du fichier choisi, sans « .pointo »).
    pub nom: String,
    /// Nom de la base dans le système de fichiers en mémoire de SQLite.
    pub base: Option<String>,
    pub demo: bool,
}

impl Session {
    pub fn fichier(&self) -> Resultat<&Fichier> {
        self.fichier
            .as_ref()
            .ok_or_else(|| "Aucun fichier de comptes ouvert.".to_owned())
    }

    pub fn fichier_mut(&mut self) -> Resultat<&mut Fichier> {
        self.fichier
            .as_mut()
            .ok_or_else(|| "Aucun fichier de comptes ouvert.".to_owned())
    }

    pub fn etat(&self) -> EtatFichier {
        match &self.fichier {
            None => EtatFichier::default(),
            Some(f) => EtatFichier {
                ouvert: true,
                nom: self.nom.clone(),
                chemin: self.base.clone(),
                lecture_seule: f.lecture_seule(),
                demo: self.demo,
                chiffre: f.est_chiffre(),
                ..EtatFichier::default()
            },
        }
    }
}

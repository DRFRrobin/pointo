//! Session de l'application : le fichier ouvert (un seul à la fois, F-01) et les fichiers
//! récents. Toute la logique est ici, sans Tauri, pour pouvoir être testée.

use std::path::{Path, PathBuf};

use pointo_store::recents::Recents;
use pointo_store::Fichier;
use serde::Serialize;

pub type Resultat<T> = Result<T, String>;

/// État partagé de l'application (géré par Tauri).
pub struct Etat {
    pub session: std::sync::Mutex<Session>,
    /// Échec d'ouverture du fichier passé au lancement (double-clic dans Windows), à montrer
    /// une fois à l'interface.
    pub erreur_lancement: std::sync::Mutex<Option<String>>,
    /// Nom du fichier en cours d'ouverture en arrière-plan (double-clic dans Windows) : la
    /// fenêtre affiche « Ouverture de … » au lieu d'attendre sans rien dire.
    pub ouverture: std::sync::Mutex<Option<String>>,
    /// Fichier passé au lancement (ou par Windows) qui attend son mot de passe.
    pub protege_en_attente: std::sync::Mutex<Option<String>>,
}

impl Etat {
    pub fn avec<T>(&self, f: impl FnOnce(&mut Session) -> Resultat<T>) -> Resultat<T> {
        let mut s = self.session.lock().map_err(|e| e.to_string())?;
        f(&mut s)
    }
}

/// Ce que l'interface doit savoir du fichier ouvert.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EtatFichier {
    pub ouvert: bool,
    pub nom: String,
    pub chemin: Option<String>,
    pub lecture_seule: bool,
    /// « NOM-DU-PC depuis … » quand le fichier est occupé ailleurs.
    pub occupant: Option<String>,
    pub demo: bool,
    /// Fichier protégé (chiffré).
    #[serde(default)]
    pub chiffre: bool,
}

/// Fichier fermé pour une mise à jour, à rouvrir si elle échoue.
pub struct Reouverture {
    chemin: PathBuf,
    phrase: Option<String>,
}

#[derive(Default)]
pub struct Session {
    fichier: Option<Fichier>,
    demo: bool,
    recents: Recents,
    recents_chemin: Option<PathBuf>,
}

impl Session {
    /// Session qui mémorise les fichiers récents dans `recents_chemin` (JSON).
    pub fn nouvelle(recents_chemin: Option<PathBuf>) -> Self {
        let recents = recents_chemin
            .as_ref()
            .and_then(|c| std::fs::read_to_string(c).ok())
            .map(|t| Recents::depuis_json(&t))
            .unwrap_or_default();
        Session {
            fichier: None,
            demo: false,
            recents,
            recents_chemin,
        }
    }

    pub fn fichier(&self) -> Resultat<&Fichier> {
        self.fichier
            .as_ref()
            .ok_or_else(|| "Aucun fichier de comptes n'est ouvert.".to_owned())
    }

    pub fn fichier_mut(&mut self) -> Resultat<&mut Fichier> {
        self.fichier
            .as_mut()
            .ok_or_else(|| "Aucun fichier de comptes n'est ouvert.".to_owned())
    }

    pub fn etat(&self) -> EtatFichier {
        match &self.fichier {
            None => EtatFichier {
                ouvert: false,
                nom: String::new(),
                chemin: None,
                lecture_seule: false,
                occupant: None,
                demo: false,
                chiffre: false,
            },
            Some(f) => EtatFichier {
                ouvert: true,
                nom: f
                    .chemin()
                    .and_then(|c| c.file_stem())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Démonstration".to_owned()),
                chemin: f.chemin().map(|c| c.display().to_string()),
                lecture_seule: f.lecture_seule(),
                occupant: f
                    .occupant()
                    .map(|o| format!("{} depuis {}", o.machine, o.depuis)),
                demo: self.demo,
                chiffre: f.est_chiffre(),
            },
        }
    }

    pub fn recents(&self) -> Vec<String> {
        self.recents.chemins.clone()
    }

    /// Retire un fichier de la liste des récents (le fichier lui-même reste sur le disque).
    pub fn oublier_recent(&mut self, chemin: &str) -> Vec<String> {
        self.recents.retirer(chemin);
        self.enregistrer_recents();
        self.recents()
    }

    /// Vide la liste des fichiers récents (aucun fichier n'est supprimé).
    pub fn vider_recents(&mut self) -> Vec<String> {
        self.recents.vider();
        self.enregistrer_recents();
        self.recents()
    }

    /// Crée un fichier (un seul fichier ouvert à la fois : l'ancien est fermé d'abord).
    pub fn creer(&mut self, chemin: &str) -> Resultat<()> {
        self.creer_protege(chemin, None)
    }

    /// Crée un fichier, chiffré par `phrase` s'il y en a une (voir `chiffrement`).
    pub fn creer_protege(&mut self, chemin: &str, phrase: Option<&str>) -> Resultat<()> {
        let chemin = Self::avec_extension(chemin);
        self.fermer();
        let f = Fichier::creer_avec_mot_de_passe(&chemin, phrase).map_err(|e| e.to_string())?;
        self.installer(f, &chemin);
        Ok(())
    }

    /// Ouvre un fichier ; `forcer` reprend un verrou resté après un plantage.
    #[cfg(test)]
    pub fn ouvrir(&mut self, chemin: &str, forcer: bool) -> Resultat<()> {
        self.ouvrir_protege(chemin, forcer, None)
    }

    /// Ouvre un fichier peut-être chiffré : avec `phrase`, sinon avec le secret mémorisé sur
    /// ce PC s'il y en a un.
    pub fn ouvrir_protege(
        &mut self,
        chemin: &str,
        forcer: bool,
        phrase: Option<&str>,
    ) -> Resultat<()> {
        let chemin = PathBuf::from(chemin);
        let memorisee = if phrase.is_none() {
            phrase_memorisee_utile(&chemin)
        } else {
            None
        };
        let phrase = phrase.or(memorisee.as_deref());
        self.fermer();
        let ouvert = if forcer {
            Fichier::ouvrir_en_forcant_avec_mot_de_passe(&chemin, phrase)
        } else {
            Fichier::ouvrir_avec_mot_de_passe(&chemin, phrase)
        };
        match ouvert {
            Ok(f) => {
                self.installer(f, &chemin);
                Ok(())
            }
            Err(e) => {
                if matches!(e, pointo_store::ErreurStockage::Introuvable(_)) {
                    self.recents.retirer(&chemin.display().to_string());
                    self.enregistrer_recents();
                }
                Err(crate::chiffrement::message_ouverture(&e).unwrap_or_else(|| e.to_string()))
            }
        }
    }

    /// Ouverture demandée par Windows (double-clic sur un fichier `.pointo`). Si c'est déjà le
    /// fichier ouvert, rien ne change (`Ok(false)`). Sinon le nouveau fichier est ouvert
    /// **avant** de fermer l'ancien : un fichier invalide ne fait rien perdre.
    #[cfg(test)]
    pub fn ouvrir_externe(&mut self, chemin: &Path) -> Resultat<bool> {
        if self.deja_ouvert(chemin) {
            return Ok(false);
        }
        let f = ouvrir_seul(chemin)?;
        self.remplacer(f, chemin);
        Ok(true)
    }

    /// Vrai si `chemin` est déjà le fichier ouvert.
    pub fn deja_ouvert(&self, chemin: &Path) -> bool {
        self.fichier
            .as_ref()
            .and_then(|f| f.chemin())
            .is_some_and(|c| meme_fichier(c, chemin))
    }

    /// Remplace le fichier ouvert par `f`, déjà ouvert à part (voir [`ouvrir_seul`]).
    pub fn remplacer(&mut self, f: Fichier, chemin: &Path) {
        self.fermer();
        self.installer(f, chemin);
    }

    /// Fichier de démonstration en mémoire.
    pub fn ouvrir_demo(&mut self, fichier: Fichier) {
        self.fermer();
        self.fichier = Some(fichier);
        self.demo = true;
    }

    /// Bouton « Enregistrer » (Ctrl+S) : tout ce qui a été saisi est recopié dans le fichier
    /// `.pointo` lui-même, qui peut alors être copié seul sans rien perdre.
    pub fn enregistrer(&mut self) -> Resultat<()> {
        self.fichier_mut()?.enregistrer().map_err(|e| {
            let texte = e.to_string();
            let mut lettres = texte.chars();
            lettres
                .next()
                .map(|p| p.to_uppercase().chain(lettres).collect::<String>() + ".")
                .unwrap_or(texte)
        })
    }

    /// Avant une mise à jour de Pointo : enregistre puis ferme le fichier (verrou libéré,
    /// sauvegarde de fermeture faite), pour que la nouvelle version le trouve complet et libre.
    /// Renvoie de quoi le rouvrir si l'installation échoue. Si l'enregistrement échoue, le
    /// fichier reste ouvert et la mise à jour ne doit pas commencer.
    pub fn fermer_pour_mise_a_jour(&mut self) -> Resultat<Option<Reouverture>> {
        let Some(f) = self.fichier.as_mut() else {
            return Ok(None);
        };
        f.enregistrer().map_err(|e| {
            format!("Pointo n'a pas pu enregistrer le fichier avant la mise à jour ({e}). La mise à jour n'a pas été lancée.")
        })?;
        let reouverture = (!self.demo)
            .then(|| f.chemin().map(Path::to_path_buf))
            .flatten()
            .map(|chemin| Reouverture {
                chemin,
                phrase: f.mot_de_passe().map(str::to_owned),
            });
        self.fermer();
        Ok(reouverture)
    }

    /// Rouvre le fichier fermé par [`Session::fermer_pour_mise_a_jour`] (installation échouée).
    pub fn rouvrir(&mut self, r: Reouverture) -> Resultat<()> {
        let f = Fichier::ouvrir_avec_mot_de_passe(&r.chemin, r.phrase.as_deref())
            .map_err(|e| e.to_string())?;
        self.installer(f, &r.chemin);
        Ok(())
    }

    pub fn fermer(&mut self) {
        if let Some(f) = self.fichier.take() {
            f.fermer();
        }
        self.demo = false;
    }

    fn installer(&mut self, mut f: Fichier, chemin: &Path) {
        // Clés d'API des versions précédentes (gestionnaire d'identifiants) : dans le fichier.
        crate::ia::reprendre_cles_du_pc(&mut f);
        self.fichier = Some(f);
        self.demo = false;
        self.recents.ajouter(&chemin.display().to_string());
        self.enregistrer_recents();
    }

    fn enregistrer_recents(&self) {
        if let Some(chemin) = &self.recents_chemin {
            if let Some(dossier) = chemin.parent() {
                let _ = std::fs::create_dir_all(dossier);
            }
            let _ = std::fs::write(chemin, self.recents.vers_json());
        }
    }

    fn avec_extension(chemin: &str) -> PathBuf {
        let mut p = PathBuf::from(chemin);
        if p.extension().is_none() {
            p.set_extension(pointo_store::EXTENSION);
        }
        p
    }
}

/// Nom affichable d'un fichier.
pub fn nom_de(chemin: &Path) -> String {
    chemin
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| chemin.display().to_string())
}

/// Ouvre un fichier **hors de la session** : l'ouverture (vérifications, migration et sa
/// sauvegarde) peut être longue et ne doit bloquer ni la session ni la fenêtre.
pub fn ouvrir_seul(chemin: &Path) -> Resultat<Fichier> {
    let memorisee = phrase_memorisee_utile(chemin);
    Fichier::ouvrir_avec_mot_de_passe(chemin, memorisee.as_deref()).map_err(|e| {
        let detail = crate::chiffrement::message_ouverture(&e).unwrap_or_else(|| e.to_string());
        format!("Impossible d'ouvrir « {} » : {detail}", nom_de(chemin))
    })
}

/// Secret mémorisé sur ce PC, seulement si le fichier est bien chiffré. Un fichier redevenu
/// en clair (protection retirée sur un autre PC, sauvegarde non chiffrée restaurée, copie
/// remise à sa place) refuserait sinon de s'ouvrir avec « mot de passe incorrect », sans
/// recours : le secret mémorisé repasserait à chaque essai.
fn phrase_memorisee_utile(chemin: &Path) -> Option<String> {
    crate::chiffrement::phrase_memorisee(chemin).filter(|_| pointo_store::fichier_chiffre(chemin))
}

fn meme_fichier(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Fichier de comptes passé en argument (Windows lance `pointo.exe "C:\…\Famille.pointo"`
/// au double-clic). Le premier élément est l'exécutable ; un chemin relatif part de `dossier`.
pub fn fichier_en_argument(arguments: &[String], dossier: &Path) -> Option<PathBuf> {
    arguments
        .iter()
        .skip(1)
        .map(Path::new)
        .find(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(pointo_store::EXTENSION))
        })
        .map(|p| dossier.join(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fichier_passe_par_windows() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let dossier = Path::new("/maison");
        assert_eq!(fichier_en_argument(&args(&["pointo.exe"]), dossier), None);
        assert_eq!(
            fichier_en_argument(&args(&["pointo.exe", "--flag", "Comptes.POINTO"]), dossier),
            Some(PathBuf::from("/maison/Comptes.POINTO"))
        );
        assert_eq!(
            fichier_en_argument(&args(&["pointo.exe", "/d/Famille.pointo"]), dossier),
            Some(PathBuf::from("/d/Famille.pointo"))
        );
        assert_eq!(
            fichier_en_argument(&args(&["a.exe", "notes.txt"]), dossier),
            None
        );
    }

    #[test]
    fn double_clic_garde_le_fichier_ouvert_si_le_nouveau_est_invalide() {
        let dossier = tempfile::tempdir().unwrap();
        let mut s = Session::nouvelle(None);
        let famille = dossier.path().join("Famille.pointo");
        s.creer(famille.to_str().unwrap()).unwrap();

        // Même fichier : rien ne change.
        assert!(!s.ouvrir_externe(&famille).unwrap());

        // Fichier invalide : message clair, l'ancien reste ouvert.
        let faux = dossier.path().join("Faux.pointo");
        std::fs::write(&faux, "pas une base SQLite").unwrap();
        let erreur = s.ouvrir_externe(&faux).unwrap_err();
        assert!(
            erreur.starts_with("Impossible d'ouvrir « Faux.pointo »"),
            "{erreur}"
        );
        assert_eq!(s.etat().nom, "Famille");

        // Un autre fichier valide remplace le premier.
        let autre = dossier.path().join("Autre.pointo");
        s.creer(autre.to_str().unwrap()).unwrap();
        s.ouvrir(famille.to_str().unwrap(), false).unwrap();
        assert!(s.ouvrir_externe(&autre).unwrap());
        assert_eq!(s.etat().nom, "Autre");
    }

    #[test]
    fn creer_fermer_rouvrir_et_recents() {
        let dossier = tempfile::tempdir().unwrap();
        let recents = dossier.path().join("donnees").join("recents.json");
        let chemin = dossier.path().join("Famille");
        let mut s = Session::nouvelle(Some(recents.clone()));
        assert!(!s.etat().ouvert);
        assert!(s.fichier().is_err());

        s.creer(chemin.to_str().unwrap()).unwrap();
        let etat = s.etat();
        assert!(etat.ouvert && !etat.lecture_seule && !etat.demo);
        assert_eq!(etat.nom, "Famille");
        assert!(etat.chemin.unwrap().ends_with("Famille.pointo"));

        s.fermer();
        assert!(!s.etat().ouvert);
        let fichier = dossier.path().join("Famille.pointo");
        s.ouvrir(fichier.to_str().unwrap(), false).unwrap();
        assert_eq!(s.recents().len(), 1);

        // Les récents survivent à un redémarrage.
        let s2 = Session::nouvelle(Some(recents.clone()));
        assert_eq!(s2.recents(), s.recents());

        // Retirer ou vider la liste ne touche pas au fichier, et survit aussi au redémarrage.
        let mut s3 = Session::nouvelle(Some(recents.clone()));
        let autre = dossier.path().join("Autre.pointo").display().to_string();
        assert_eq!(s3.oublier_recent(&autre).len(), 1);
        assert!(s3.oublier_recent(&s.recents()[0]).is_empty());
        assert!(fichier.exists());
        assert!(Session::nouvelle(Some(recents.clone()))
            .recents()
            .is_empty());
        s.fermer();
        s.ouvrir(fichier.to_str().unwrap(), false).unwrap();
        let mut s4 = Session::nouvelle(Some(recents.clone()));
        assert_eq!(s4.recents().len(), 1);
        assert!(s4.vider_recents().is_empty());
        assert!(Session::nouvelle(Some(recents)).recents().is_empty());
        assert!(fichier.exists());
    }

    #[test]
    fn mise_a_jour_enregistre_ferme_puis_rouvre_si_echec() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Famille.pointo");
        let mut s = Session::nouvelle(None);
        s.creer(chemin.to_str().unwrap()).unwrap();
        s.enregistrer().unwrap();
        let r = s
            .fermer_pour_mise_a_jour()
            .unwrap()
            .expect("fichier à rouvrir");
        assert!(!s.etat().ouvert);
        let wal = PathBuf::from(format!("{}-wal", chemin.display()));
        assert!(!wal.exists(), "fichier fermé : plus de journal à côté");
        // Libre : une nouvelle version de Pointo l'ouvre en écriture.
        let autre = Fichier::ouvrir(&chemin).unwrap();
        assert!(!autre.lecture_seule());
        autre.fermer();
        s.rouvrir(r).unwrap();
        assert!(s.etat().ouvert && !s.etat().lecture_seule);
        // Sans fichier ouvert : rien à fermer, et « Enregistrer » le dit.
        s.fermer();
        assert!(s.fermer_pour_mise_a_jour().unwrap().is_none());
        assert!(s.enregistrer().is_err());
    }

    #[test]
    fn un_seul_fichier_ouvert_a_la_fois_et_fichier_disparu() {
        let dossier = tempfile::tempdir().unwrap();
        let a = dossier.path().join("A.pointo");
        let b = dossier.path().join("B.pointo");
        let mut s = Session::nouvelle(None);
        s.creer(a.to_str().unwrap()).unwrap();
        s.creer(b.to_str().unwrap()).unwrap();
        assert!(s.etat().chemin.unwrap().ends_with("B.pointo"));
        // A a été fermé : son verrou est libéré, on peut le rouvrir en écriture.
        s.ouvrir(a.to_str().unwrap(), false).unwrap();
        assert!(!s.etat().lecture_seule);

        std::fs::remove_file(&b).unwrap();
        assert!(s.ouvrir(b.to_str().unwrap(), false).is_err());
        assert!(!s.recents().iter().any(|r| r.ends_with("B.pointo")));
    }
}

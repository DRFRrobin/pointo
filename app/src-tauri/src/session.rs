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
    /// Exécute `f` sur la session. Si une commande précédente a planté en la tenant, la
    /// session est reprise telle quelle au lieu de refuser toutes les commandes suivantes
    /// (fermeture comprise : plus de sauvegarde, verrou jamais libéré). Le fichier, lui, n'a
    /// rien perdu : chaque écriture se fait en transaction.
    pub fn avec<T>(&self, f: impl FnOnce(&mut Session) -> Resultat<T>) -> Resultat<T> {
        let mut s = self
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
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
    /// Le contrôle d'intégrité de l'ouverture a échoué : restaurer une sauvegarde.
    #[serde(default)]
    pub endommage: bool,
    /// Copies de conflit (OneDrive, Google Drive, Dropbox) trouvées à côté du fichier.
    #[serde(default)]
    pub copies_conflit: Vec<String>,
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
    /// Dossier des sauvegardes de secours, sur ce PC (une sous-dossier par fichier).
    secours: Option<PathBuf>,
    /// Réglages des sauvegardes sur ce PC (`sauvegardes.json`).
    reglages_sauvegardes: Option<PathBuf>,
    /// Place maximale des sauvegardes dans chaque dossier, en Mio (`None` : sans limite).
    limite_sauvegardes_mo: Option<u64>,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct ReglagesSauvegardes {
    #[serde(default)]
    limite_mo: Option<u64>,
}

/// Mio en octets.
const MIO: u64 = 1024 * 1024;
/// Plus petite limite acceptée, en Mio.
const LIMITE_MINIMALE_MO: u64 = 100;

impl Session {
    /// Session qui mémorise les fichiers récents dans `recents_chemin` (JSON).
    pub fn nouvelle(recents_chemin: Option<PathBuf>) -> Self {
        let recents = recents_chemin
            .as_ref()
            .and_then(|c| std::fs::read_to_string(c).ok())
            .map(|t| Recents::depuis_json(&t))
            .unwrap_or_default();
        // Les sauvegardes de secours vont dans le dossier de données de Pointo, sur ce PC.
        let secours = recents_chemin
            .as_ref()
            .and_then(|c| c.parent())
            .map(|d| d.join("Sauvegardes"));
        let reglages_sauvegardes = recents_chemin
            .as_ref()
            .and_then(|c| c.parent())
            .map(|d| d.join("sauvegardes.json"));
        // Réglage absent, illisible ou trop petit : sans limite, rien n'est supprimé en plus.
        let limite_sauvegardes_mo = reglages_sauvegardes
            .as_ref()
            .and_then(|c| std::fs::read_to_string(c).ok())
            .and_then(|t| serde_json::from_str::<ReglagesSauvegardes>(&t).ok())
            .and_then(|r| r.limite_mo)
            .filter(|mo| *mo >= LIMITE_MINIMALE_MO);
        Session {
            fichier: None,
            demo: false,
            recents,
            recents_chemin,
            secours,
            reglages_sauvegardes,
            limite_sauvegardes_mo,
        }
    }

    /// Place maximale des sauvegardes dans chaque dossier, en Mio.
    pub fn limite_sauvegardes_mo(&self) -> Option<u64> {
        self.limite_sauvegardes_mo
    }

    /// Change la limite de place des sauvegardes (ce PC). Rien n'est supprimé tout de suite :
    /// elle s'applique après la prochaine sauvegarde.
    pub fn definir_limite_sauvegardes(&mut self, mo: Option<u64>) -> Resultat<()> {
        if mo.is_some_and(|m| m < LIMITE_MINIMALE_MO) {
            return Err(format!(
                "La limite doit être d'au moins {LIMITE_MINIMALE_MO} Mo."
            ));
        }
        if let Some(chemin) = &self.reglages_sauvegardes {
            let texte = serde_json::to_string(&ReglagesSauvegardes { limite_mo: mo })
                .map_err(|e| e.to_string())?;
            ecrire_sans_risque(chemin, texte.as_bytes()).map_err(|e| e.to_string())?;
        }
        self.limite_sauvegardes_mo = mo;
        if let Some(f) = self.fichier.as_mut() {
            f.definir_limite_sauvegardes(mo.map(|m| m.saturating_mul(MIO)));
        }
        Ok(())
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
                endommage: false,
                copies_conflit: Vec::new(),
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
                occupant: f.occupant().map(decrire_occupant),
                demo: self.demo,
                chiffre: f.est_chiffre(),
                endommage: f.endommage(),
                copies_conflit: f
                    .chemin()
                    .map(pointo_store::copies_de_conflit)
                    .unwrap_or_default()
                    .iter()
                    .map(|p| nom_de(p))
                    .collect(),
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
    /// Le fichier ouvert n'est fermé qu'une fois le nouveau créé : un nom déjà pris ne ferme
    /// rien.
    pub fn creer_protege(&mut self, chemin: &str, phrase: Option<&str>) -> Resultat<()> {
        let chemin = Self::avec_extension(chemin);
        let f = Fichier::creer_avec_mot_de_passe(&chemin, phrase).map_err(|e| e.to_string())?;
        self.remplacer(f, &chemin);
        Ok(())
    }

    /// Ouvre un fichier ; `forcer` reprend un verrou resté après un plantage.
    #[cfg(test)]
    pub fn ouvrir(&mut self, chemin: &str, forcer: bool) -> Resultat<()> {
        self.ouvrir_protege(chemin, forcer, None)
    }

    /// Ouvre un fichier peut-être chiffré : avec `phrase`, sinon avec le secret du même
    /// fichier déjà ouvert (« Reprendre la main » sur un fichier ouvert en lecture seule
    /// parce qu'un autre PC l'occupe : le mot de passe vient d'être saisi, il ne doit pas
    /// être redemandé), sinon avec le secret mémorisé sur ce PC s'il y en a un.
    pub fn ouvrir_protege(
        &mut self,
        chemin: &str,
        forcer: bool,
        phrase: Option<&str>,
    ) -> Resultat<()> {
        let chemin = PathBuf::from(chemin);
        let connue = match phrase {
            Some(_) => None,
            None => self
                .fichier
                .as_ref()
                .filter(|_| self.deja_ouvert(&chemin))
                .and_then(|f| f.mot_de_passe().map(str::to_owned))
                .or_else(|| phrase_memorisee_utile(&chemin)),
        };
        let phrase = phrase.or(connue.as_deref());
        // Le même fichier se ferme d'abord (il faut libérer son verrou pour le reprendre).
        // Un autre fichier ne remplace l'actuel qu'une fois ouvert : un mauvais mot de passe
        // ou un fichier introuvable ne ferment plus rien.
        let meme = self.deja_ouvert(&chemin);
        // Secret avec lequel le même fichier était ouvert, pour le rouvrir si la reprise échoue.
        let precedente = self
            .fichier
            .as_ref()
            .filter(|_| meme)
            .and_then(|f| f.mot_de_passe().map(str::to_owned));
        if meme {
            self.fermer();
        }
        let ouvert = if forcer {
            Fichier::ouvrir_en_forcant_avec_mot_de_passe(&chemin, phrase).inspect_err(|_| {
                // Reprise impossible : le fichier revient tel qu'il était (lecture seule)
                // plutôt que de laisser l'écran vide, et l'erreur est quand même dite.
                if meme {
                    let p = precedente.as_deref().or(phrase);
                    if let Ok(f) = Fichier::ouvrir_avec_mot_de_passe(&chemin, p) {
                        self.installer(f, &chemin);
                    }
                }
            })
        } else {
            Fichier::ouvrir_avec_mot_de_passe(&chemin, phrase)
        };
        match ouvert {
            Ok(f) => {
                self.remplacer(f, &chemin);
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
        self.fichier_mut()?
            .enregistrer()
            .map_err(|e| phrase(e.to_string()))
    }

    /// « Enregistrer sous… » : copie complète du fichier ouvert vers `cible`, avec la même
    /// protection. Pointo reste sur le fichier ouvert.
    pub fn enregistrer_copie(&mut self, cible: &str) -> Resultat<()> {
        let cible = Self::avec_extension(cible);
        self.fichier()?
            .enregistrer_copie(&cible)
            .map_err(|e| phrase(e.to_string()))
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

    /// Donne signe de vie dans le verrou du fichier ouvert (appelé régulièrement). `Some(false)`
    /// si un autre PC a repris la main entre-temps : le fichier vient de passer en lecture
    /// seule, l'interface doit le dire.
    pub fn signe_de_vie(&mut self) -> Option<bool> {
        self.fichier.as_mut()?.donner_signe_de_vie().ok()
    }

    fn installer(&mut self, mut f: Fichier, chemin: &Path) {
        // Clés d'API des versions précédentes (gestionnaire d'identifiants) : dans le fichier.
        crate::ia::reprendre_cles_du_pc(&mut f);
        f.definir_dossier_secours(self.secours.as_deref().map(|r| dossier_secours(r, chemin)));
        f.definir_limite_sauvegardes(self.limite_sauvegardes_mo.map(|m| m.saturating_mul(MIO)));
        self.fichier = Some(f);
        self.demo = false;
        self.recents.ajouter(&chemin.display().to_string());
        self.enregistrer_recents();
    }

    fn enregistrer_recents(&self) {
        if let Some(chemin) = &self.recents_chemin {
            let _ = ecrire_sans_risque(chemin, self.recents.vers_json().as_bytes());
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

/// Message d'erreur du stockage en phrase : majuscule au début, point à la fin.
fn phrase(texte: String) -> String {
    let mut lettres = texte.chars();
    lettres
        .next()
        .map(|p| p.to_uppercase().chain(lettres).collect::<String>() + ".")
        .unwrap_or(texte)
}

/// « NOM-DU-PC depuis … », avec un mot d'aide quand le verrou ne donne plus signe de vie
/// (Pointo arrêté brutalement là-bas) ou qu'il est illisible.
fn decrire_occupant(o: &pointo_store::verrou::Occupant) -> String {
    if o.depuis.is_empty() {
        return format!(
            "{} (verrou illisible : si personne n'a le fichier ouvert, reprenez la main)",
            o.machine
        );
    }
    let mut texte = format!("{} depuis {}", o.machine, o.depuis);
    if o.perime() {
        let minutes = o.minutes_sans_signe_de_vie().unwrap_or_default();
        let duree = if minutes >= 120 {
            format!("{} h", minutes / 60)
        } else {
            format!("{minutes} min")
        };
        texte.push_str(&format!(
            " (aucun signe de vie depuis {duree} : Pointo s'est sans doute mal fermé là-bas, vous pouvez reprendre la main)"
        ));
    }
    texte
}

/// Dossier de secours d'un fichier : `racine/Nom-1a2b3c4d`, l'empreinte du chemin séparant
/// deux fichiers de même nom rangés à des endroits différents.
pub fn dossier_secours(racine: &Path, fichier: &Path) -> PathBuf {
    use sha2::{Digest, Sha256};
    let absolu = std::fs::canonicalize(fichier).unwrap_or_else(|_| fichier.to_path_buf());
    let empreinte = Sha256::digest(absolu.display().to_string().to_lowercase().as_bytes());
    let court: String = empreinte
        .iter()
        .take(4)
        .map(|o| format!("{o:02x}"))
        .collect();
    let nom = fichier
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "comptes".into());
    racine.join(format!("{nom}-{court}"))
}

/// Écrit un petit fichier de réglages d'un coup : dans un fichier provisoire, puis renommé.
/// Une coupure au mauvais moment laisse l'ancienne version, jamais un fichier vide.
pub fn ecrire_sans_risque(chemin: &Path, contenu: &[u8]) -> std::io::Result<()> {
    if let Some(dossier) = chemin.parent() {
        std::fs::create_dir_all(dossier)?;
    }
    let mut provisoire = chemin.as_os_str().to_owned();
    provisoire.push(".provisoire");
    std::fs::write(&provisoire, contenu)?;
    std::fs::rename(&provisoire, chemin)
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

    /// Fichier chiffré ouvert sur un second PC alors que le verrou du premier est encore là
    /// (fichier synchronisé par OneDrive, Pointo resté ouvert ou mal fermé là-bas) : avec le
    /// seul mot de passe, il s'ouvre en lecture seule, et « Reprendre la main » doit réussir
    /// sans redemander le mot de passe ni dépendre d'un secret mémorisé sur l'autre PC.
    #[test]
    fn fichier_chiffre_occupe_par_un_autre_pc_repris_avec_le_seul_mot_de_passe() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Famille.pointo");
        let texte = chemin.to_str().unwrap();
        let mut s = Session::nouvelle(None);
        s.creer_protege(texte, Some("pomme-poire")).unwrap();
        s.fermer();
        let verrou = pointo_store::verrou::chemin_verrou(&chemin);
        std::fs::write(
            &verrou,
            r#"{"machine":"PC-D-ORIGINE","processus":4242,"depuis":"2026-12-05T18:00:00Z"}"#,
        )
        .unwrap();

        // Sans mot de passe : il est demandé.
        let erreur = s.ouvrir(texte, false).unwrap_err();
        assert!(erreur.contains("protégé par un mot de passe"), "{erreur}");

        // Avec : lecture seule, l'autre PC est nommé.
        s.ouvrir_protege(texte, false, Some("pomme-poire")).unwrap();
        let etat = s.etat();
        assert!(etat.lecture_seule && etat.chiffre);
        assert!(etat.occupant.unwrap().starts_with("PC-D-ORIGINE"));

        // « Reprendre la main » (l'interface ne renvoie pas le mot de passe) : en écriture.
        s.ouvrir_protege(texte, true, None).unwrap();
        let etat = s.etat();
        assert!(etat.ouvert && !etat.lecture_seule && etat.chiffre);
        s.fichier_mut()
            .unwrap()
            .ecrire_cle_api("cle-api-claude", Some("sk-ant-test"))
            .unwrap();
        s.fermer();
        assert!(!verrou.exists());

        // Le mot de passe d'un autre fichier n'est jamais réutilisé.
        let autre = dossier.path().join("Autre.pointo");
        s.creer_protege(autre.to_str().unwrap(), Some("autre-secret"))
            .unwrap();
        let erreur = s.ouvrir_protege(texte, true, None).unwrap_err();
        assert!(erreur.contains("protégé par un mot de passe"), "{erreur}");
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
    fn un_echec_d_ouverture_ou_de_creation_garde_le_fichier_ouvert() {
        let d = tempfile::tempdir().unwrap();
        let famille = d.path().join("Famille.pointo");
        let protege = d.path().join("Protege.pointo");
        let mut s = Session::nouvelle(None);
        s.creer_protege(protege.to_str().unwrap(), Some("secret-long"))
            .unwrap();
        s.creer(famille.to_str().unwrap()).unwrap();
        // Mauvais mot de passe, fichier introuvable, nom déjà pris : Famille reste ouvert.
        assert!(s
            .ouvrir_protege(protege.to_str().unwrap(), false, Some("faux-secret"))
            .is_err());
        assert!(s.ouvrir("/nulle/part/Absent.pointo", false).is_err());
        assert!(s.creer(protege.to_str().unwrap()).is_err());
        let etat = s.etat();
        assert!(etat.ouvert && !etat.lecture_seule);
        assert_eq!(etat.nom, "Famille");
    }

    #[test]
    fn reprise_impossible_le_fichier_reste_ouvert_en_lecture_seule() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("Famille.pointo");
        let texte = chemin.to_str().unwrap();
        let mut s = Session::nouvelle(None);
        s.creer_protege(texte, Some("pomme-poire")).unwrap();
        s.fermer();
        std::fs::write(
            pointo_store::verrou::chemin_verrou(&chemin),
            r#"{"machine":"PC-D-ORIGINE","processus":4242,"depuis":"2026-12-05T18:00:00Z"}"#,
        )
        .unwrap();
        s.ouvrir_protege(texte, false, Some("pomme-poire")).unwrap();
        // Un secret faux fourni à la reprise : refusée, mais le fichier n'est pas fermé.
        assert!(s
            .ouvrir_protege(texte, true, Some("mauvais-secret"))
            .is_err());
        let etat = s.etat();
        assert!(etat.ouvert && etat.lecture_seule, "{etat:?}");
    }

    #[test]
    fn etat_signale_copies_de_conflit_et_verrou_perime() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("Comptes.pointo");
        let mut s = Session::nouvelle(None);
        s.creer(chemin.to_str().unwrap()).unwrap();
        s.fermer();
        std::fs::copy(&chemin, d.path().join("Comptes-PORTABLE.pointo")).unwrap();
        std::fs::write(
            pointo_store::verrou::chemin_verrou(&chemin),
            r#"{"machine":"PORTABLE","processus":12,"depuis":"2026-01-02T08:00:00Z","vu":"2026-01-02T09:00:00Z"}"#,
        )
        .unwrap();
        s.ouvrir(chemin.to_str().unwrap(), false).unwrap();
        let etat = s.etat();
        assert_eq!(etat.copies_conflit, ["Comptes-PORTABLE.pointo"]);
        let occupant = etat.occupant.unwrap();
        assert!(occupant.contains("aucun signe de vie"), "{occupant}");
        assert!(!etat.endommage);
    }

    #[test]
    fn session_reprise_apres_une_commande_qui_a_plante() {
        let etat = Etat {
            session: std::sync::Mutex::new(Session::nouvelle(None)),
            erreur_lancement: std::sync::Mutex::new(None),
            ouverture: std::sync::Mutex::new(None),
            protege_en_attente: std::sync::Mutex::new(None),
        };
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = etat.avec(|_| -> Resultat<()> { panic!("commande en échec") });
        }));
        assert!(etat.session.is_poisoned());
        assert!(etat.avec(|s| Ok(s.etat().ouvert)).is_ok());
    }

    #[test]
    fn sauvegardes_de_secours_sur_ce_pc() {
        let d = tempfile::tempdir().unwrap();
        let donnees = d.path().join("donnees");
        let chemin = d.path().join("usb").join("Famille.pointo");
        std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        let mut s = Session::nouvelle(Some(donnees.join("fichiers_recents.json")));
        s.creer(chemin.to_str().unwrap()).unwrap();
        s.fichier_mut()
            .unwrap()
            .ecrire_cle_api("essai", Some("x"))
            .unwrap();
        s.fermer();
        let secours = dossier_secours(&donnees.join("Sauvegardes"), &chemin);
        assert!(secours.starts_with(&donnees));
        assert_eq!(
            pointo_store::sauvegarde::lister_sauvegardes_dans(&chemin, &secours)
                .unwrap()
                .len(),
            1
        );
        // La liste des récents a été écrite sans fichier provisoire resté derrière.
        assert!(donnees.join("fichiers_recents.json").exists());
        assert!(!donnees.join("fichiers_recents.json.provisoire").exists());
    }

    #[test]
    fn limite_des_sauvegardes_memorisee_sur_ce_pc() {
        let d = tempfile::tempdir().unwrap();
        let recents = d.path().join("fichiers_recents.json");
        let mut s = Session::nouvelle(Some(recents.clone()));
        assert_eq!(s.limite_sauvegardes_mo(), None);
        assert!(s.definir_limite_sauvegardes(Some(0)).is_err());
        s.definir_limite_sauvegardes(Some(1024)).unwrap();
        let relue = Session::nouvelle(Some(recents.clone()));
        assert_eq!(relue.limite_sauvegardes_mo(), Some(1024));
        // Réglage abîmé ou absurde : sans limite.
        for texte in ["{", r#"{"limite_mo":0}"#] {
            std::fs::write(d.path().join("sauvegardes.json"), texte).unwrap();
            let s = Session::nouvelle(Some(recents.clone()));
            assert_eq!(s.limite_sauvegardes_mo(), None);
        }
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

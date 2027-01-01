//! # pointo-store
//!
//! Le fichier de comptes `.pointo` est une base SQLite (cahier des charges § 2 et § 10).
//! Ce crate ouvre le fichier, applique les migrations, et traduit les tables en types de
//! `pointo-core`. Toute écriture se fait en transaction (§ 9, intégrité).
//!
//! À venir (voir `docs/PLAN_DE_DEVELOPPEMENT.md`) : verrou multi-PC (F-03), chiffrement
//! SQLCipher, sauvegardes horodatées, annuler / rétablir (F-02), journal (F-39).

pub mod abonnements;
pub mod audit;
pub mod brouillons;
pub mod budgets;
pub mod cles_api;
mod conversion;
pub mod demo;
pub mod discussions;
pub mod echeances;
pub mod exemples_ia;
pub mod export;
pub mod importation;
pub mod journal;
pub mod migrations;
pub mod objectifs;
pub mod operations;
pub mod pieces;
pub mod placements;
pub mod prets;
pub mod rangement;
pub mod rapprochements;
pub mod recents;
pub mod referentiel;
pub mod regles_historique;
pub mod releves;
pub mod reprise_money;
pub mod sauvegarde;
pub mod taux;
pub mod verrou;
pub mod virements;

use std::path::{Path, PathBuf};

use pointo_core::date::Date;
use pointo_core::{Categorie, CategorieId, Compte, CompteId, Devise, Montant, NatureCategorie};
use rusqlite::{config::DbConfig, params, Connection, OpenFlags, OptionalExtension};

use crate::conversion::*;
use crate::verrou::{Occupant, Prise, Verrou};

/// Extension des fichiers de comptes.
pub const EXTENSION: &str = "pointo";

/// Erreurs d'accès au fichier.
#[derive(Debug, thiserror::Error)]
pub enum ErreurStockage {
    #[error("erreur SQLite : {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("donnée invalide dans le fichier : {0}")]
    DonneeInvalide(String),

    #[error("le fichier a été créé par une version plus récente de Pointo (format {trouve}, maximum géré {gere})")]
    FormatTropRecent { trouve: i64, gere: i64 },

    #[error("règle métier : {0}")]
    Metier(#[from] pointo_core::Erreur),

    #[error("erreur d'entrée / sortie : {0}")]
    Io(#[from] std::io::Error),

    #[error("ce compte contient {operations} opération{} : fermez-le au lieu de le supprimer", if *.operations > 1 { "s" } else { "" })]
    CompteNonVide { operations: i64 },

    #[error("le fichier « {0} » existe déjà")]
    DejaExistant(String),

    #[error("le fichier « {0} » est introuvable")]
    Introuvable(String),

    #[error("le fichier est ouvert en lecture seule (il est utilisé ailleurs) : modification impossible")]
    LectureSeule,

    #[error("le fichier est dans un ancien format (version {trouve}) et n'a pas pu être mis à jour : vérifiez qu'il n'est pas en lecture seule sur le disque")]
    MigrationRequise { trouve: i64 },

    #[error("ce fichier est ouvert sur « {machine} » avec une version plus ancienne de Pointo (format {trouve}). Fermez-le sur ce PC, ou mettez Pointo à jour là-bas, puis réessayez")]
    AncienFormatOccupe { machine: String, trouve: i64 },

    #[error("ce fichier est protégé par un mot de passe")]
    MotDePasseRequis,

    #[error("mot de passe incorrect")]
    MotDePasseIncorrect,

    #[error("enregistrement incomplet : un autre programme lit le fichier en ce moment (sauvegarde, synchronisation…). Vos modifications sont en sécurité ; réessayez dans un instant")]
    EnregistrementBloque,

    #[error("{0}")]
    CopieRefusee(String),
}

pub type ResultatStockage<T> = Result<T, ErreurStockage>;

/// Longueur minimale d'un mot de passe.
pub const MOT_DE_PASSE_MIN: usize = 6;

/// Un mot de passe vide vaut « pas de mot de passe » ; un mot de passe trop court est refusé.
fn valider_mot_de_passe(m: Option<&str>) -> ResultatStockage<Option<&str>> {
    match m.filter(|m| !m.is_empty()) {
        Some(m) if m.chars().count() < MOT_DE_PASSE_MIN => Err(ErreurStockage::DonneeInvalide(
            format!("le mot de passe doit faire au moins {MOT_DE_PASSE_MIN} caractères"),
        )),
        autre => Ok(autre),
    }
}

/// Copie de travail à supprimer quand le fichier est fermé (après sa connexion : les champs
/// d'une structure sont libérés dans l'ordre de leur déclaration).
struct CopieTemporaire(PathBuf);

impl Drop for CopieTemporaire {
    fn drop(&mut self) {
        for suffixe in ["", "-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(format!("{}{suffixe}", self.0.display()));
        }
    }
}

/// Un fichier de comptes ouvert.
pub struct Fichier {
    connexion: Connection,
    /// Copie mise au format courant d'un fichier ancien occupé ailleurs (lecture seule).
    _copie: Option<CopieTemporaire>,
    chemin: Option<PathBuf>,
    /// Verrou tenu tant que le fichier est ouvert en écriture (supprimé à la fermeture).
    verrou: Option<Verrou>,
    /// Le contrôle d'intégrité de l'ouverture a échoué : plus de sauvegarde automatique
    /// (elles remplaceraient peu à peu les bonnes copies par des copies abîmées).
    endommage: bool,
    /// Second dossier où copier chaque sauvegarde (sur le PC, hors du dossier du fichier).
    secours: Option<PathBuf>,
    /// Place maximale (octets) des sauvegardes dans chaque dossier ; `None` : sans limite.
    limite_sauvegardes: Option<u64>,
    lecture_seule: bool,
    /// Vrai pendant [`Fichier::en_un_lot`] : les commandes imbriquées partagent le même lot.
    lot_ouvert: bool,
    /// Vrai dès qu'une commande a modifié le fichier : déclenche la sauvegarde à la fermeture.
    modifie: bool,
    /// Si ouvert en lecture seule parce qu'un autre PC l'occupe : qui, et depuis quand.
    occupant: Option<Occupant>,
    /// Mot de passe du fichier chiffré (SQLCipher), `None` pour un fichier en clair.
    cle: Option<String>,
}

/// Ouvre la connexion SQLite d'un fichier, chiffré (SQLCipher) si `cle` est donnée, et
/// vérifie qu'elle se lit : sinon le fichier demande un mot de passe, ou ce n'est pas le bon.
pub(crate) fn connexion_sur(
    chemin: &Path,
    flags: Option<OpenFlags>,
    cle: Option<&str>,
) -> ResultatStockage<Connection> {
    let c = match flags {
        Some(f) => Connection::open_with_flags(chemin, f)?,
        None => Connection::open(chemin)?,
    };
    if let Some(k) = cle {
        c.pragma_update(None, "key", k)?;
    }
    // Le schéma vient du fichier, qui peut venir d'un inconnu : ses déclencheurs, vues et
    // expressions n'ont droit qu'aux fonctions sans effet de bord.
    c.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    // Navigateur : pas de mémoire partagée pour le journal WAL ; en accès exclusif, SQLite
    // sait quand même lire un fichier resté en mode WAL et le repasser en journal classique.
    #[cfg(target_family = "wasm")]
    c.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    match c.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
        r.get::<_, i64>(0)
    }) {
        Ok(_) => Ok(c),
        Err(rusqlite::Error::SqliteFailure(e, _))
            if e.code == rusqlite::ErrorCode::NotADatabase =>
        {
            Err(if cle.is_some() {
                ErreurStockage::MotDePasseIncorrect
            } else {
                ErreurStockage::MotDePasseRequis
            })
        }
        Err(e) => Err(e.into()),
    }
}

/// Cache de pages SQLite, en Kio (valeur négative de `cache_size`). Le cache par défaut
/// (2 Mio) oblige à relire, et pour un fichier chiffré à redéchiffrer, les pages d'un gros
/// registre à chaque affichage ; 64 Mio gardent en mémoire un fichier de plusieurs centaines
/// de milliers d'opérations. La mémoire n'est prise qu'au fur et à mesure des lectures.
const CACHE_KIO: i64 = 64 * 1024;

/// Réglages de toute connexion : cache de pages, tris temporaires en mémoire.
fn reglages_lecture(c: &Connection) -> ResultatStockage<()> {
    c.execute_batch(&format!(
        "PRAGMA cache_size = -{CACHE_KIO};
         PRAGMA temp_store = MEMORY;"
    ))?;
    Ok(())
}

/// Réglages d'une connexion en écriture : clés étrangères, journal WAL, écriture sûre
/// (`synchronous = FULL` : une modification confirmée survit à une coupure de courant).
///
/// `wal_autocheckpoint = 1` : chaque modification confirmée est aussitôt recopiée du journal
/// (`-wal`) dans le fichier `.pointo` lui-même. Le `.pointo` seul est donc toujours complet,
/// même si Pointo plante ou si Windows s'éteint sans le fermer, et une copie (clé USB,
/// OneDrive) n'emporte jamais un fichier à moitié à jour.
fn reglages_ecriture(c: &Connection) -> ResultatStockage<()> {
    // Navigateur : le fichier vit en mémoire et n'est écrit sur le disque qu'à l'enregistrement.
    #[cfg(target_family = "wasm")]
    c.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = MEMORY;")?;
    #[cfg(not(target_family = "wasm"))]
    c.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = FULL;
         PRAGMA wal_autocheckpoint = 1;",
    )?;
    reglages_lecture(c)
}

/// Fichier d'un ancien format qu'un autre Pointo tient ouvert (verrou présent) : il n'est
/// **jamais** modifié (l'autre PC écrit dedans ; via OneDrive, deux versions modifiées en même
/// temps finissent en copie de conflit). Une copie temporaire est mise au format courant et
/// c'est elle qui s'ouvre, en lecture seule. `None` si le fichier est déjà au format courant.
fn copie_au_format_courant(
    chemin: &Path,
    cle: Option<&str>,
) -> ResultatStockage<Option<CopieTemporaire>> {
    let source = connexion_sur(chemin, Some(OpenFlags::SQLITE_OPEN_READ_ONLY), cle)?;
    let version = migrations::version(&source)?;
    if version == 0 || version >= migrations::VERSION_COURANTE {
        return Ok(None);
    }
    static NUMERO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NUMERO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let copie = CopieTemporaire(
        std::env::temp_dir().join(format!("pointo-lecture-{}-{n}.pointo", std::process::id())),
    );
    drop(CopieTemporaire(copie.0.clone()));
    source.execute("VACUUM INTO ?1", [copie.0.to_string_lossy().as_ref()])?;
    drop(source);
    let mut c = connexion_sur(&copie.0, None, cle)?;
    c.execute_batch("PRAGMA foreign_keys = ON;")?;
    migrations::assainir(&mut c)?;
    migrations::appliquer(&mut c)?;
    drop(c);
    Ok(Some(copie))
}

/// Supprime une copie provisoire laissée par un changement de mot de passe interrompu
/// (plantage) : une copie complète du fichier, peut-être en clair.
fn nettoyer_restes(chemin: &Path) {
    let _ = std::fs::remove_file(chemin.with_extension("pointo-chiffrement"));
}

/// Copies de conflit laissées à côté de `chemin` par un outil de synchronisation, quand deux
/// PC ont modifié le fichier sans se voir (portable hors ligne, ouvertures trop rapprochées) :
/// elles peuvent contenir des saisies faites sur l'autre PC. Formes reconnues, pour
/// `Comptes.pointo` :
///
/// - OneDrive : `Comptes-NOMDUPC.pointo`, `Comptes-NOMDUPC-2.pointo` (nom de PC en majuscules) ;
/// - Google Drive : `Comptes (1).pointo` ;
/// - Dropbox : `Comptes (copie en conflit de …).pointo`, `Comptes (… conflicted copy …).pointo`.
///
/// `Comptes-2025.pointo` ou `Comptes-Pro.pointo` (des fichiers rangés exprès) ne comptent pas.
pub fn copies_de_conflit(chemin: &Path) -> Vec<PathBuf> {
    let (Some(dossier), Some(base)) =
        (chemin.parent(), chemin.file_stem().and_then(|s| s.to_str()))
    else {
        return Vec::new();
    };
    let Ok(entrees) = std::fs::read_dir(dossier) else {
        return Vec::new();
    };
    let mut copies: Vec<PathBuf> = entrees
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|nom| est_copie_de_conflit(base, nom))
        })
        .collect();
    copies.sort();
    copies
}

fn est_copie_de_conflit(base: &str, nom: &str) -> bool {
    if let Some(suite) = nom.strip_prefix(base).and_then(|s| s.strip_prefix('-')) {
        // Nom de PC Windows : majuscules, chiffres et tirets, au moins une lettre.
        return !suite.is_empty()
            && suite.bytes().any(|b| b.is_ascii_uppercase())
            && suite
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-');
    }
    if let Some(suite) = nom.strip_prefix(base).and_then(|s| s.strip_prefix(" (")) {
        let Some(interieur) = suite.strip_suffix(')') else {
            return false;
        };
        let minuscules = interieur.to_lowercase();
        return (!interieur.is_empty() && interieur.bytes().all(|b| b.is_ascii_digit()))
            || minuscules.contains("conflit")
            || minuscules.contains("conflicted");
    }
    false
}

/// Un fichier de 0 octet (copie synchronisée tronquée, fichier créé vide dans l'Explorateur)
/// serait sinon ouvert comme un fichier neuf : l'utilisateur croirait ses comptes effacés.
fn verifier_non_vide(chemin: &Path) -> ResultatStockage<()> {
    if std::fs::metadata(chemin)?.len() == 0 {
        return Err(ErreurStockage::DonneeInvalide(format!(
            "{} est vide (0 octet) : ce n'est pas, ou plus, un fichier Pointo. \
             Restaurez une sauvegarde.",
            chemin.display()
        )));
    }
    Ok(())
}

/// Contrôle rapide de la structure du fichier (`PRAGMA quick_check`), fait à chaque ouverture.
fn integre(c: &Connection) -> ResultatStockage<bool> {
    match c.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)) {
        Ok(resultat) => Ok(resultat == "ok"),
        Err(rusqlite::Error::SqliteFailure(e, _))
            if e.code == rusqlite::ErrorCode::DatabaseCorrupt =>
        {
            Ok(false)
        }
        Err(e) => Err(e.into()),
    }
}

/// Vrai si le fichier `chemin` (fermé ou non) demande un mot de passe.
pub fn fichier_chiffre(chemin: &Path) -> bool {
    matches!(
        connexion_sur(chemin, Some(OpenFlags::SQLITE_OPEN_READ_ONLY), None),
        Err(ErreurStockage::MotDePasseRequis)
    )
}

impl Fichier {
    /// Crée un nouveau fichier de comptes. Refuse d'écraser un fichier existant.
    pub fn creer(chemin: &Path) -> ResultatStockage<Self> {
        Self::creer_avec_mot_de_passe(chemin, None)
    }

    /// Crée un nouveau fichier, chiffré par `mot_de_passe` s'il y en a un (SQLCipher : rien
    /// n'est lisible sans lui, et il n'existe aucun moyen de le retrouver).
    pub fn creer_avec_mot_de_passe(
        chemin: &Path,
        mot_de_passe: Option<&str>,
    ) -> ResultatStockage<Self> {
        let cle = valider_mot_de_passe(mot_de_passe)?;
        if chemin.exists() {
            return Err(ErreurStockage::DejaExistant(chemin.display().to_string()));
        }
        let verrou = match Verrou::prendre(chemin)? {
            Prise::Obtenu(v) => v,
            Prise::Occupe(_) => {
                return Err(ErreurStockage::DejaExistant(chemin.display().to_string()))
            }
        };
        let c = connexion_sur(chemin, None, cle)?;
        Self::preparer(c, Some(chemin), Some(verrou), None, cle)
    }

    /// Ouvre un fichier existant. Si un autre PC l'occupe (verrou présent), il s'ouvre en
    /// **lecture seule** : voir [`Fichier::lecture_seule`] et [`Fichier::occupant`] (F-03).
    pub fn ouvrir(chemin: &Path) -> ResultatStockage<Self> {
        Self::ouvrir_avec_mot_de_passe(chemin, None)
    }

    /// Ouvre un fichier existant, chiffré ou non. Sans le bon mot de passe :
    /// [`ErreurStockage::MotDePasseRequis`] ou [`ErreurStockage::MotDePasseIncorrect`].
    pub fn ouvrir_avec_mot_de_passe(
        chemin: &Path,
        mot_de_passe: Option<&str>,
    ) -> ResultatStockage<Self> {
        let cle = mot_de_passe.filter(|m| !m.is_empty());
        if !chemin.exists() {
            return Err(ErreurStockage::Introuvable(chemin.display().to_string()));
        }
        verifier_non_vide(chemin)?;
        match Verrou::prendre(chemin)? {
            Prise::Obtenu(v) => {
                let c = connexion_sur(chemin, None, cle)?;
                Self::preparer(c, Some(chemin), Some(v), None, cle)
            }
            // Verrou laissé par un Pointo arrêté sur ce PC (plantage, mise à jour) : repris.
            Prise::Occupe(Some(occupant)) if verrou::abandonne(&occupant) => {
                Self::ouvrir_en_forcant_avec_mot_de_passe(chemin, cle)
            }
            Prise::Occupe(occupant) => {
                let occupant = occupant.unwrap_or(Occupant {
                    machine: "PC inconnu".into(),
                    ..Occupant::default()
                });
                // Ancien format : lu dans une copie mise à jour, l'original n'est pas touché.
                let copie = copie_au_format_courant(chemin, cle)?;
                let mut f = Self::ouvrir_lecture_seule(
                    copie.as_ref().map_or(chemin, |c| c.0.as_path()),
                    occupant,
                    cle,
                )?;
                f.chemin = Some(chemin.to_path_buf());
                f._copie = copie;
                Ok(f)
            }
        }
    }

    /// Ouvre en écriture en reprenant un verrou resté après un plantage.
    pub fn ouvrir_en_forcant(chemin: &Path) -> ResultatStockage<Self> {
        Self::ouvrir_en_forcant_avec_mot_de_passe(chemin, None)
    }

    /// [`Fichier::ouvrir_en_forcant`] pour un fichier qui peut être chiffré.
    pub fn ouvrir_en_forcant_avec_mot_de_passe(
        chemin: &Path,
        mot_de_passe: Option<&str>,
    ) -> ResultatStockage<Self> {
        let cle = mot_de_passe.filter(|m| !m.is_empty());
        if !chemin.exists() {
            return Err(ErreurStockage::Introuvable(chemin.display().to_string()));
        }
        verifier_non_vide(chemin)?;
        // Vérifie le mot de passe avant de reprendre le verrou d'un autre.
        drop(connexion_sur(
            chemin,
            Some(OpenFlags::SQLITE_OPEN_READ_ONLY),
            cle,
        )?);
        let verrou = Verrou::reprendre(chemin)?;
        let c = connexion_sur(chemin, None, cle)?;
        Self::preparer(c, Some(chemin), Some(verrou), None, cle)
    }

    fn ouvrir_lecture_seule(
        chemin: &Path,
        occupant: Occupant,
        cle: Option<&str>,
    ) -> ResultatStockage<Self> {
        let connexion = connexion_sur(
            chemin,
            Some(OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX),
            cle,
        )?;
        connexion.execute_batch("PRAGMA foreign_keys = ON;")?;
        reglages_lecture(&connexion)?;
        let version = migrations::version(&connexion)?;
        if version < migrations::VERSION_COURANTE {
            return Err(ErreurStockage::MigrationRequise { trouve: version });
        }
        if version > migrations::VERSION_COURANTE {
            return Err(ErreurStockage::FormatTropRecent {
                trouve: version,
                gere: migrations::VERSION_COURANTE,
            });
        }
        let endommage = !integre(&connexion)?;
        Ok(Fichier {
            connexion,
            _copie: None,
            chemin: Some(chemin.to_path_buf()),
            verrou: None,
            endommage,
            secours: None,
            limite_sauvegardes: None,
            lecture_seule: true,
            lot_ouvert: false,
            modifie: false,
            occupant: Some(occupant),
            cle: cle.map(str::to_owned),
        })
    }

    /// Ouvre (ou crée, s'il n'existe pas) la base `nom` du système de fichiers de SQLite, sans
    /// verrou ni sauvegarde automatique : version navigateur, où le fichier a été chargé en
    /// mémoire et où l'interface l'enregistre elle-même. Chiffré si `mot_de_passe` est donné.
    pub fn ouvrir_base(nom: &str, mot_de_passe: Option<&str>) -> ResultatStockage<Self> {
        let cle = mot_de_passe.filter(|m| !m.is_empty());
        let c = connexion_sur(Path::new(nom), None, cle)?;
        Self::preparer(c, None, None, None, cle)
    }

    /// Fichier en mémoire, pour les tests et le fichier de démonstration.
    pub fn en_memoire() -> ResultatStockage<Self> {
        Self::preparer(Connection::open_in_memory()?, None, None, None, None)
    }

    fn preparer(
        connexion: Connection,
        chemin: Option<&Path>,
        verrou: Option<Verrou>,
        occupant: Option<Occupant>,
        cle: Option<&str>,
    ) -> ResultatStockage<Self> {
        reglages_ecriture(&connexion)?;
        if let Some(c) = chemin {
            nettoyer_restes(c);
        }
        let mut fichier = Fichier {
            connexion,
            _copie: None,
            chemin: chemin.map(Path::to_path_buf),
            verrou,
            endommage: false,
            secours: None,
            limite_sauvegardes: None,
            lecture_seule: false,
            lot_ouvert: false,
            modifie: false,
            occupant,
            cle: cle.map(str::to_owned),
        };
        let version = migrations::version(&fichier.connexion)?;
        let nouveau = version == 0;
        if nouveau {
            // Une base SQLite d'un autre logiciel (user_version 0 mais déjà des tables) ne
            // doit pas recevoir les tables de Pointo.
            let tables: i64 =
                fichier
                    .connexion
                    .query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))?;
            if tables > 0 {
                // Rien n'a été écrit : le verrou part avec `fichier`, sans sauvegarde.
                fichier.lecture_seule = true;
                return Err(ErreurStockage::DonneeInvalide(
                    "ce fichier n'est pas un fichier Pointo (base d'un autre logiciel)".into(),
                ));
            }
        }
        if !nouveau && chemin.is_some() {
            fichier.endommage = !integre(&fichier.connexion)?;
        }
        if !nouveau && version < migrations::VERSION_COURANTE {
            // Sauvegarde avant migration d'un fichier existant (§ 9, F-82).
            if let Some(c) = fichier.chemin.clone() {
                if fichier.endommage {
                    // `VACUUM INTO` échoue sur un fichier abîmé : copie brute à côté, pour
                    // que le fichier reste ouvrable (et restaurable) quand même.
                    std::fs::copy(&c, c.with_extension("avant-migration.pointo"))?;
                } else {
                    fichier.sauvegarder_partout()?;
                }
            }
        }
        migrations::assainir(&mut fichier.connexion)?;
        migrations::appliquer(&mut fichier.connexion)?;
        if nouveau {
            fichier.inserer_categories_par_defaut()?;
        }
        journal::vider(&fichier.connexion)?;
        Ok(fichier)
    }

    /// Vrai si le fichier est protégé par un mot de passe (chiffré).
    pub fn est_chiffre(&self) -> bool {
        self.cle.is_some()
    }

    /// Le secret du fichier chiffré (pour rouvrir après une restauration).
    pub fn mot_de_passe(&self) -> Option<&str> {
        self.cle.as_deref()
    }

    /// Vrai si `mot_de_passe` est celui du fichier (pour confirmer avant de le changer).
    pub fn verifier_mot_de_passe(&self, mot_de_passe: &str) -> bool {
        self.cle.as_deref() == Some(mot_de_passe)
    }

    /// Protège le fichier par un mot de passe, le change, ou le retire (`None`). Le fichier
    /// est réécrit chiffré (ou en clair) à sa place ; il reste ouvert. Ne s'annule pas par
    /// Ctrl+Z.
    ///
    /// Les sauvegardes du fichier (dossier `Sauvegardes` et second dossier) prennent la même
    /// protection : aucune copie en clair ne reste à côté d'un fichier protégé, et une
    /// sauvegarde se restaure toujours avec le secret actuel. Retourne le nombre de
    /// sauvegardes qui n'ont pas pu être converties (illisibles, ou d'un autre secret).
    pub fn definir_mot_de_passe(&mut self, nouveau: Option<&str>) -> ResultatStockage<usize> {
        let ancienne = self.cle.clone();
        self.changer_cle(nouveau)?;
        if ancienne == self.cle {
            return Ok(0);
        }
        let Some(chemin) = self.chemin.clone() else {
            return Ok(0);
        };
        let mut echecs = 0;
        for dossier in self.dossiers_sauvegardes(&chemin) {
            echecs += sauvegarde::convertir_sauvegardes(
                &chemin,
                &dossier,
                ancienne.as_deref(),
                self.cle.as_deref(),
            );
        }
        Ok(echecs)
    }

    fn changer_cle(&mut self, nouveau: Option<&str>) -> ResultatStockage<()> {
        if self.lecture_seule {
            return Err(ErreurStockage::LectureSeule);
        }
        let nouveau = valider_mot_de_passe(nouveau)?;
        let Some(chemin) = self.chemin.clone() else {
            return Err(ErreurStockage::DonneeInvalide(
                "un fichier en mémoire n'a pas de mot de passe".into(),
            ));
        };
        if nouveau == self.cle.as_deref() {
            return Ok(());
        }
        self.connexion
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        if let (Some(_), Some(n)) = (&self.cle, nouveau) {
            // Changement de mot de passe : SQLCipher rechiffre sur place.
            self.connexion.pragma_update(None, "rekey", n)?;
            self.cle = Some(n.to_owned());
            return Ok(());
        }
        // Passage du clair au chiffré (ou l'inverse) : copie complète dans un fichier voisin
        // (`sqlcipher_export`), qui remplace ensuite l'original.
        let provisoire = chemin.with_extension("pointo-chiffrement");
        let _ = std::fs::remove_file(&provisoire);
        self.connexion.execute(
            "ATTACH DATABASE ?1 AS cible KEY ?2",
            params![provisoire.to_string_lossy(), nouveau.unwrap_or("")],
        )?;
        let version = migrations::version(&self.connexion)?;
        let export = self
            .connexion
            .query_row("SELECT sqlcipher_export('cible')", [], |_| Ok(()))
            .and_then(|()| {
                self.connexion
                    .execute_batch(&format!("PRAGMA cible.user_version = {version};"))
            });
        self.connexion.execute_batch("DETACH DATABASE cible;")?;
        if let Err(e) = export {
            let _ = std::fs::remove_file(&provisoire);
            return Err(e.into());
        }
        // Ferme l'original, met la copie à sa place, rouvre.
        let ancienne = std::mem::replace(&mut self.connexion, Connection::open_in_memory()?);
        drop(ancienne);
        for suffixe in ["-wal", "-shm"] {
            let annexe = PathBuf::from(format!("{}{suffixe}", chemin.display()));
            let _ = std::fs::remove_file(annexe);
        }
        if let Err(e) = std::fs::rename(&provisoire, &chemin) {
            // Remplacement impossible (fichier tenu par un antivirus, un outil de
            // synchronisation…) : l'original n'a pas bougé, on le rouvre tel qu'il était.
            // Sans cela, la session continuerait sur une base vide en mémoire et tout ce qui
            // serait saisi ensuite serait perdu à la fermeture.
            let _ = std::fs::remove_file(&provisoire);
            let ancienne_cle = self.cle.clone();
            let c = connexion_sur(&chemin, None, ancienne_cle.as_deref())?;
            reglages_ecriture(&c)?;
            self.connexion = c;
            return Err(e.into());
        }
        let c = connexion_sur(&chemin, None, nouveau)?;
        reglages_ecriture(&c)?;
        self.connexion = c;
        self.cle = nouveau.map(str::to_owned);
        Ok(())
    }

    /// Chemin du fichier (`None` pour un fichier en mémoire).
    pub fn chemin(&self) -> Option<&Path> {
        self.chemin.as_deref()
    }

    /// Vrai si le contrôle d'intégrité de l'ouverture a échoué (fichier abîmé) : il faut
    /// restaurer une sauvegarde. Les sauvegardes automatiques sont alors suspendues.
    pub fn endommage(&self) -> bool {
        self.endommage
    }

    /// Second dossier où copier chaque sauvegarde (en plus de `Sauvegardes` à côté du
    /// fichier), par exemple sur le disque du PC quand le fichier est sur une clé USB.
    pub fn definir_dossier_secours(&mut self, dossier: Option<PathBuf>) {
        self.secours = dossier;
    }

    /// Le second dossier de sauvegarde, s'il y en a un.
    pub fn dossier_secours(&self) -> Option<&Path> {
        self.secours.as_deref()
    }

    /// Place maximale, en octets, que les sauvegardes peuvent prendre dans **chacun** des deux
    /// dossiers (`None` : sans limite). Appliquée après la prochaine sauvegarde réussie, voir
    /// [`sauvegarde::hors_limite`] pour les copies jamais supprimées.
    pub fn definir_limite_sauvegardes(&mut self, octets: Option<u64>) {
        self.limite_sauvegardes = octets;
    }

    /// Dossiers où vont les sauvegardes de ce fichier : `Sauvegardes` puis le second dossier.
    pub(crate) fn dossiers_sauvegardes(&self, chemin: &Path) -> Vec<PathBuf> {
        let mut d = vec![sauvegarde::dossier_sauvegardes(chemin)];
        d.extend(self.secours.clone());
        d
    }

    /// Donne signe de vie dans le verrou (à appeler régulièrement, voir
    /// [`verrou::INTERVALLE_SIGNE_DE_VIE_SECONDES`]). Si un autre PC a repris la main entre-
    /// temps, le fichier passe en **lecture seule** (plus aucune écriture ne part d'ici) et
    /// `Ok(false)` est rendu : l'interface doit le signaler.
    pub fn donner_signe_de_vie(&mut self) -> ResultatStockage<bool> {
        let Some(v) = self.verrou.as_mut() else {
            return Ok(true);
        };
        if v.rafraichir()? {
            return Ok(true);
        }
        let chemin = self.chemin.clone();
        // Ce qui a été écrit jusqu'ici est déjà dans le fichier (voir `reglages_ecriture`).
        self.verrou = None;
        self.lecture_seule = true;
        self.modifie = false;
        self.occupant = chemin.as_deref().and_then(verrou::lire);
        Ok(false)
    }

    /// Vrai si le fichier est occupé ailleurs : aucune écriture n'est permise.
    pub fn lecture_seule(&self) -> bool {
        self.lecture_seule
    }

    /// L'occupant qui a verrouillé le fichier, en cas de lecture seule.
    pub fn occupant(&self) -> Option<&Occupant> {
        self.occupant.as_ref()
    }

    /// Ferme le fichier et libère le verrou (`Drop` fait la même chose ; ceci le rend explicite).
    pub fn fermer(self) {}

    /// Enregistre **tout** dans le fichier `.pointo` lui-même. Chaque modification est déjà
    /// écrite sur le disque dès sa validation, mais d'abord dans le journal voisin
    /// (`.pointo-wal`), recopié dans le fichier principal par paquets ou à la fermeture.
    /// Ceci force la recopie complète et vide le journal : le fichier seul contient tout et
    /// peut être copié (clé USB, autre PC) sans rien perdre, même Pointo ouvert.
    ///
    /// Sans effet pour un fichier en mémoire ou en lecture seule (rien à recopier ici).
    pub fn enregistrer(&mut self) -> ResultatStockage<()> {
        if self.chemin.is_none() || self.lecture_seule {
            return Ok(());
        }
        // (bloqué, pages du journal, pages recopiées) : bloqué = 1 si un lecteur empêche
        // de vider le journal (un autre programme lit le fichier à cet instant).
        let (bloque, journal, recopiees): (i64, i64, i64) =
            self.connexion
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })?;
        if bloque != 0 || recopiees < journal {
            return Err(ErreurStockage::EnregistrementBloque);
        }
        Ok(())
    }

    /// À appeler au début de toute commande qui modifie le fichier : refuse en lecture seule
    /// et ouvre un nouveau lot d'annulation (une commande = un Ctrl+Z).
    pub(crate) fn ecrire(&mut self) -> ResultatStockage<()> {
        if self.lecture_seule {
            return Err(ErreurStockage::LectureSeule);
        }
        self.modifie = true;
        if self.lot_ouvert {
            return Ok(());
        }
        journal::nouveau_lot(&self.connexion)
    }

    /// Écriture hors « annuler / rétablir » (discussions de l'assistant) : refuse en lecture
    /// seule, sans ouvrir de lot ni vider la pile « rétablir ».
    pub(crate) fn ecrire_hors_annulation(&mut self) -> ResultatStockage<()> {
        if self.lecture_seule {
            return Err(ErreurStockage::LectureSeule);
        }
        self.modifie = true;
        Ok(())
    }

    /// Exécute plusieurs commandes comme **une seule** pour annuler / rétablir : une saisie qui
    /// crée un tiers puis une opération s'annule d'un seul Ctrl+Z.
    pub fn en_un_lot<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> ResultatStockage<T>,
    ) -> ResultatStockage<T> {
        // Un lot dans un lot ne fait qu'un : le lot extérieur reste ouvert jusqu'à sa fin.
        if self.lot_ouvert {
            return f(self);
        }
        // Le lot est aussi une transaction : une erreur au milieu (disque plein à la 4ᵉ
        // mensualité d'un prêt) n'en laisse aucun morceau, qui serait recréé en double ensuite.
        self.en_transaction(|f2| {
            f2.ecrire()?;
            f2.lot_ouvert = true;
            let resultat = f(f2);
            f2.lot_ouvert = false;
            resultat
        })
    }

    /// Exécute `f` dans une seule transaction (un point de sauvegarde SQLite, qui s'emboîte
    /// dans une transaction déjà ouverte) : tout est écrit d'un coup, ou rien si `f` échoue
    /// ou panique. Une écriture groupée ne fait qu'une synchronisation disque au lieu d'une
    /// par ligne.
    pub(crate) fn en_transaction<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> ResultatStockage<T>,
    ) -> ResultatStockage<T> {
        self.connexion.execute_batch("SAVEPOINT pointo_lot")?;
        let lot_avant = self.lot_ouvert;
        // Une panique laisserait sinon la transaction ouverte : toutes les saisies suivantes
        // s'y ajouteraient sans jamais être écrites, et seraient perdues à la fermeture.
        let resultat = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self)));
        let annuler = |c: &Connection| {
            // L'erreur d'origine compte plus qu'un échec de l'annulation (SQLite a pu déjà
            // tout annuler lui-même, après un disque plein par exemple).
            let _ = c.execute_batch("ROLLBACK TO pointo_lot; RELEASE pointo_lot");
        };
        match resultat {
            Ok(Ok(v)) => {
                self.connexion.execute_batch("RELEASE pointo_lot")?;
                Ok(v)
            }
            Ok(Err(e)) => {
                annuler(&self.connexion);
                Err(e)
            }
            Err(panique) => {
                annuler(&self.connexion);
                self.lot_ouvert = lot_avant;
                std::panic::resume_unwind(panique)
            }
        }
    }

    /// Rend au système la mémoire du cache de pages (jusqu'à [`CACHE_KIO`]) et des tris : à
    /// appeler quand la fenêtre est réduite. Rien n'est perdu, les pages seront relues (et
    /// redéchiffrées) à la prochaine lecture.
    pub fn liberer_memoire(&self) -> ResultatStockage<()> {
        self.connexion.execute_batch("PRAGMA shrink_memory;")?;
        Ok(())
    }

    /// Version du format du fichier.
    pub fn version_format(&self) -> ResultatStockage<i64> {
        migrations::version(&self.connexion)
    }

    /// Contrôle d'intégrité SQLite à l'ouverture (§ 9).
    pub fn verifier_integrite(&self) -> ResultatStockage<bool> {
        let resultat: String = self
            .connexion
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        Ok(resultat == "ok")
    }

    // --- Comptes -------------------------------------------------------------------------

    /// Ajoute un compte ; l'identifiant fourni est ignoré et remplacé par celui de la base.
    pub fn creer_compte(&mut self, compte: &Compte) -> ResultatStockage<CompteId> {
        self.ecrire()?;
        self.connexion.execute(
            "INSERT INTO compte (nom, type, banque, numero, devise, solde_ouverture, date_ouverture,
                                 taux_interet_pb, plafond, compte_lie, jour_prelevement, groupe,
                                 couleur, notes, ferme)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                compte.nom,
                vers_texte(&compte.type_compte)?,
                compte.banque,
                compte.numero,
                compte.devise.code(),
                compte.solde_ouverture.en_centimes(),
                compte.date_ouverture.to_string(),
                compte.taux_interet_pb,
                compte.plafond.map(Montant::en_centimes),
                compte.compte_lie.map(|c| c.0),
                compte.jour_prelevement,
                vers_texte(&compte.groupe)?,
                compte.couleur,
                compte.notes,
                compte.ferme,
            ],
        )?;
        let id = CompteId(self.connexion.last_insert_rowid());
        // Rangé à la fin de la catégorie de son groupe, dans la même commande (un Ctrl+Z).
        self.ranger_nouveau_compte(id, compte.groupe, None)?;
        Ok(id)
    }

    pub fn lister_comptes(&self) -> ResultatStockage<Vec<Compte>> {
        let mut req = self.connexion.prepare(
            "SELECT id, nom, type, banque, numero, devise, solde_ouverture, date_ouverture,
                    taux_interet_pb, plafond, compte_lie, jour_prelevement, groupe, couleur,
                    notes, ferme
             FROM compte ORDER BY groupe, nom",
        )?;
        let lignes = req.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, Option<u32>>(8)?,
                r.get::<_, Option<i64>>(9)?,
                r.get::<_, Option<i64>>(10)?,
                r.get::<_, Option<u8>>(11)?,
                r.get::<_, String>(12)?,
                (
                    r.get::<_, Option<String>>(13)?,
                    r.get::<_, String>(14)?,
                    r.get::<_, bool>(15)?,
                ),
            ))
        })?;
        let mut comptes = Vec::new();
        for ligne in lignes {
            let (
                id,
                nom,
                type_c,
                banque,
                numero,
                devise,
                solde,
                date,
                taux,
                plafond,
                lie,
                jour,
                groupe,
                (couleur, notes, ferme),
            ) = ligne?;
            comptes.push(Compte {
                id: CompteId(id),
                nom,
                type_compte: depuis_texte(&type_c)?,
                banque,
                numero,
                devise: Devise::nouvelle(&devise)?,
                solde_ouverture: Montant::centimes(solde),
                date_ouverture: date_depuis(&date)?,
                taux_interet_pb: taux,
                plafond: plafond.map(Montant::centimes),
                compte_lie: lie.map(CompteId),
                jour_prelevement: jour,
                groupe: depuis_texte(&groupe)?,
                couleur,
                notes,
                ferme,
            });
        }
        Ok(comptes)
    }

    /// Un compte par son identifiant.
    pub fn obtenir_compte(&self, id: CompteId) -> ResultatStockage<Compte> {
        self.lister_comptes()?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| ErreurStockage::DonneeInvalide(format!("compte {id} inconnu")))
    }

    /// Met à jour tous les champs d'un compte (sauf son identifiant).
    pub fn modifier_compte(&mut self, compte: &Compte) -> ResultatStockage<()> {
        self.ecrire()?;
        // Les montants sont stockés dans la plus petite unité de la devise : changer la devise
        // d'un compte qui a des opérations les réinterpréterait (12,34 € → 1 234 ¥).
        let (devise, operations): (String, bool) = self
            .connexion
            .query_row(
                "SELECT devise, EXISTS (SELECT 1 FROM operation WHERE compte_id = ?1)
                   FROM compte WHERE id = ?1",
                [compte.id.0],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("compte {}", compte.id)))?;
        if operations && devise != compte.devise.code() {
            return Err(ErreurStockage::DonneeInvalide(
                "la devise d'un compte qui a des opérations ne peut pas changer : ouvrez un \
                 nouveau compte dans l'autre devise"
                    .into(),
            ));
        }
        if compte.compte_lie == Some(compte.id) {
            return Err(ErreurStockage::DonneeInvalide(
                "un compte ne peut pas être lié à lui-même".into(),
            ));
        }
        let modifies = self.connexion.execute(
            "UPDATE compte SET nom = ?2, type = ?3, banque = ?4, numero = ?5, devise = ?6,
                    solde_ouverture = ?7, date_ouverture = ?8, taux_interet_pb = ?9, plafond = ?10,
                    compte_lie = ?11, jour_prelevement = ?12, groupe = ?13, couleur = ?14,
                    notes = ?15, ferme = ?16
             WHERE id = ?1",
            params![
                compte.id.0,
                compte.nom,
                vers_texte(&compte.type_compte)?,
                compte.banque,
                compte.numero,
                compte.devise.code(),
                compte.solde_ouverture.en_centimes(),
                compte.date_ouverture.to_string(),
                compte.taux_interet_pb,
                compte.plafond.map(Montant::en_centimes),
                compte.compte_lie.map(|c| c.0),
                compte.jour_prelevement,
                vers_texte(&compte.groupe)?,
                compte.couleur,
                compte.notes,
                compte.ferme,
            ],
        )?;
        if modifies == 0 {
            return Err(ErreurStockage::DonneeInvalide(format!(
                "compte {} inconnu",
                compte.id
            )));
        }
        Ok(())
    }

    /// Ferme un compte (il disparaît de l'Accueil mais son historique est conservé) ou le rouvre.
    pub fn fermer_compte(&mut self, id: CompteId, ferme: bool) -> ResultatStockage<()> {
        self.ecrire()?;
        self.connexion.execute(
            "UPDATE compte SET ferme = ?2 WHERE id = ?1",
            params![id.0, ferme],
        )?;
        Ok(())
    }

    /// Supprime un compte **sans opération**. Un compte qui a un historique doit être fermé,
    /// jamais supprimé : cela ferait disparaître des opérations.
    pub fn supprimer_compte(&mut self, id: CompteId) -> ResultatStockage<()> {
        self.ecrire()?;
        let nombre: i64 = self.connexion.query_row(
            "SELECT COUNT(*) FROM operation WHERE compte_id = ?1",
            [id.0],
            |r| r.get(0),
        )?;
        if nombre > 0 {
            return Err(ErreurStockage::CompteNonVide { operations: nombre });
        }
        self.connexion
            .execute("DELETE FROM compte WHERE id = ?1", [id.0])?;
        Ok(())
    }

    // --- Catégories ----------------------------------------------------------------------

    pub fn lister_categories(&self) -> ResultatStockage<Vec<Categorie>> {
        let mut req = self
            .connexion
            .prepare("SELECT id, parent_id, nom, nature FROM categorie ORDER BY nom")?;
        let lignes = req.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        let mut categories = Vec::new();
        for ligne in lignes {
            let (id, parent, nom, nature) = ligne?;
            categories.push(Categorie {
                id: CategorieId(id),
                parent_id: parent.map(CategorieId),
                nom,
                nature: depuis_texte::<NatureCategorie>(&nature)?,
            });
        }
        Ok(categories)
    }

    pub fn categorie_par_nom(&self, nom: &str) -> ResultatStockage<Option<CategorieId>> {
        Ok(self
            .connexion
            .query_row("SELECT id FROM categorie WHERE nom = ?1", [nom], |r| {
                r.get(0)
            })
            .optional()?
            .map(CategorieId))
    }

    fn inserer_categories_par_defaut(&mut self) -> ResultatStockage<()> {
        let tx = self.connexion.savepoint()?;
        for (parent, nature, enfants) in pointo_core::categorie::CATEGORIES_PAR_DEFAUT {
            let nature = vers_texte(nature)?;
            tx.execute(
                "INSERT INTO categorie (parent_id, nom, nature) VALUES (NULL, ?1, ?2)",
                params![parent, nature],
            )?;
            let parent_id = tx.last_insert_rowid();
            for enfant in *enfants {
                tx.execute(
                    "INSERT INTO categorie (parent_id, nom, nature) VALUES (?1, ?2, ?3)",
                    params![parent_id, enfant, nature],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

fn date_depuis(texte: &str) -> ResultatStockage<Date> {
    texte
        .parse()
        .map_err(|_| ErreurStockage::DonneeInvalide(format!("date « {texte} »")))
}

#[cfg(test)]
mod tests_1a;

#[cfg(test)]
mod tests_1b;

#[cfg(test)]
mod tests_1c;
#[cfg(test)]
mod tests_1c_pointage;
#[cfg(test)]
mod tests_1d;
#[cfg(test)]
mod tests_bancs;
#[cfg(test)]
mod tests_enregistrer_sous;
#[cfg(test)]
mod tests_migration_verrou;
#[cfg(test)]
mod tests_optimisations;
#[cfg(test)]
mod tests_perf;
#[cfg(test)]
mod tests_regles;
#[cfg(test)]
mod tests_risques;
#[cfg(test)]
mod tests_tiers_cheques;
#[cfg(test)]
mod tests_ventilation_virement;

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{EtatPointage, Operation, OperationId, TypeCompte};

    fn date(a: i32, m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(a, m, j).unwrap()
    }

    #[test]
    fn nouveau_fichier_au_format_courant_avec_categories() {
        let f = Fichier::en_memoire().unwrap();
        assert_eq!(f.version_format().unwrap(), migrations::VERSION_COURANTE);
        assert!(f.verifier_integrite().unwrap());
        let cats = f.lister_categories().unwrap();
        let alim = cats.iter().find(|c| c.nom == "Alimentation").unwrap();
        let supermarche = cats.iter().find(|c| c.nom == "Supermarché").unwrap();
        assert_eq!(supermarche.parent_id, Some(alim.id));
    }

    #[test]
    fn aller_retour_compte_et_operation() {
        let mut f = Fichier::en_memoire().unwrap();
        let compte = Compte::nouveau(
            CompteId(0),
            "Compte courant",
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::centimes(150_000),
            date(2026, 11, 1),
        );
        let id = f.creer_compte(&compte).unwrap();
        let relu = f.lister_comptes().unwrap();
        assert_eq!(relu.len(), 1);
        assert_eq!(relu[0].nom, "Compte courant");
        assert_eq!(relu[0].solde_ouverture, Montant::centimes(150_000));
        assert_eq!(relu[0].type_compte, TypeCompte::CompteCourant);

        let mut op = Operation::nouvelle(
            OperationId(0),
            id,
            date(2026, 11, 29),
            Montant::centimes(-1_999),
        );
        op.etat = EtatPointage::Pointe;
        op.id_bancaire = Some("FITID-123".into());
        f.ajouter_operation(&op).unwrap();

        let ops = f.operations_du_compte(id).unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].montant, Montant::centimes(-1_999));
        assert_eq!(ops[0].etat, EtatPointage::Pointe);
    }

    #[test]
    fn identifiant_bancaire_unique_par_compte() {
        let mut f = Fichier::en_memoire().unwrap();
        let compte = Compte::nouveau(
            CompteId(0),
            "C",
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::ZERO,
            date(2026, 1, 1),
        );
        let id = f.creer_compte(&compte).unwrap();
        let mut op = Operation::nouvelle(
            OperationId(0),
            id,
            date(2026, 1, 2),
            Montant::centimes(-100),
        );
        op.id_bancaire = Some("FITID-1".into());
        f.ajouter_operation(&op).unwrap();
        assert!(
            f.ajouter_operation(&op).is_err(),
            "un FITID déjà importé doit être refusé"
        );
    }

    #[test]
    fn ventilation_incomplete_refusee() {
        let mut f = Fichier::en_memoire().unwrap();
        let compte = Compte::nouveau(
            CompteId(0),
            "C",
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::ZERO,
            date(2026, 1, 1),
        );
        let id = f.creer_compte(&compte).unwrap();
        let cat = f.categorie_par_nom("Hygiène").unwrap().unwrap();
        let mut op = Operation::nouvelle(
            OperationId(0),
            id,
            date(2026, 1, 2),
            Montant::centimes(-1_000),
        );
        op.ventilation.push(pointo_core::LigneVentilation {
            categorie_id: Some(cat),
            montant: Montant::centimes(-600),
            memo: String::new(),
            article: None,
            compte_virement: None,
        });
        assert!(matches!(
            f.ajouter_operation(&op),
            Err(ErreurStockage::Metier(_))
        ));
    }

    fn compte_test(nom: &str) -> Compte {
        Compte::nouveau(
            CompteId(0),
            nom,
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::ZERO,
            date(2026, 1, 1),
        )
    }

    #[test]
    fn creer_fermer_rouvrir_retrouve_les_donnees() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Famille.pointo");
        let mut f = Fichier::creer(&chemin).unwrap();
        f.creer_compte(&compte_test("Courant")).unwrap();
        assert_eq!(f.chemin(), Some(chemin.as_path()));
        f.fermer();
        assert!(
            !verrou::chemin_verrou(&chemin).exists(),
            "le verrou doit être libéré"
        );

        let f = Fichier::ouvrir(&chemin).unwrap();
        assert!(!f.lecture_seule());
        assert_eq!(f.lister_comptes().unwrap()[0].nom, "Courant");
        assert!(!f.lister_categories().unwrap().is_empty());
    }

    /// Copie le fichier `.pointo` **seul** (sans son journal `-wal` ni `-shm`), comme on le
    /// ferait vers une clé USB ou un autre PC pendant que Pointo est ouvert.
    fn copier_seul(chemin: &Path, dossier: &Path) -> PathBuf {
        let copie = dossier.join("Copie.pointo");
        std::fs::copy(chemin, &copie).unwrap();
        copie
    }

    #[test]
    fn copies_de_conflit_reconnues() {
        let d = tempfile::tempdir().unwrap();
        for nom in [
            "Comptes.pointo",
            "Comptes-HPROBOOK1.pointo",
            "Comptes-DESKTOP-AB12CD-2.pointo",
            "Comptes (1).pointo",
            "Comptes (copie en conflit de Damien 2026-12-05).pointo",
            "Comptes-2025.pointo",
            "Comptes-Pro.pointo",
            "Comptes_Pro.pointo",
            "Comptes (archive).pointo",
            "Autre-HPROBOOK1.pointo",
            "Comptes-HPROBOOK1.txt",
        ] {
            std::fs::write(d.path().join(nom), b"").unwrap();
        }
        let noms: Vec<String> = copies_de_conflit(&d.path().join("Comptes.pointo"))
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            noms,
            [
                "Comptes (1).pointo",
                "Comptes (copie en conflit de Damien 2026-12-05).pointo",
                "Comptes-DESKTOP-AB12CD-2.pointo",
                "Comptes-HPROBOOK1.pointo",
            ]
        );
    }

    #[test]
    fn enregistrer_met_tout_dans_le_fichier_seul() {
        let dossier = tempfile::tempdir().unwrap();
        let ailleurs = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Famille.pointo");
        let mut f = Fichier::creer(&chemin).unwrap();
        f.enregistrer().unwrap();
        f.creer_compte(&compte_test("Courant")).unwrap();
        f.enregistrer().unwrap();
        let wal = PathBuf::from(format!("{}-wal", chemin.display()));
        assert_eq!(
            std::fs::metadata(&wal).map(|m| m.len()).unwrap_or(0),
            0,
            "le journal doit être vidé"
        );
        let copie = copier_seul(&chemin, ailleurs.path());
        let g = Fichier::ouvrir(&copie).unwrap();
        assert_eq!(g.lister_comptes().unwrap()[0].nom, "Courant");
        // Le fichier d'origine continue de fonctionner après l'enregistrement.
        f.creer_compte(&compte_test("Livret")).unwrap();
        assert_eq!(f.lister_comptes().unwrap().len(), 2);
    }

    #[test]
    fn enregistrer_un_fichier_chiffre_puis_l_ouvrir_ailleurs() {
        let dossier = tempfile::tempdir().unwrap();
        let ailleurs = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Secret.pointo");
        let mut f = Fichier::creer_avec_mot_de_passe(&chemin, Some("motdepasse")).unwrap();
        f.creer_compte(&compte_test("Courant")).unwrap();
        f.enregistrer().unwrap();
        let copie = copier_seul(&chemin, ailleurs.path());
        assert!(fichier_chiffre(&copie));
        let g = Fichier::ouvrir_avec_mot_de_passe(&copie, Some("motdepasse")).unwrap();
        assert_eq!(g.lister_comptes().unwrap()[0].nom, "Courant");
    }

    #[test]
    fn enregistrer_sans_effet_en_memoire_et_en_lecture_seule() {
        let mut m = Fichier::en_memoire().unwrap();
        m.enregistrer().unwrap();
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Famille.pointo");
        let _premier = Fichier::creer(&chemin).unwrap();
        let mut second = Fichier::ouvrir(&chemin).unwrap();
        assert!(second.lecture_seule());
        second.enregistrer().unwrap();
    }

    #[test]
    fn creer_refuse_d_ecraser_et_ouvrir_refuse_l_inexistant() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("A.pointo");
        Fichier::creer(&chemin).unwrap().fermer();
        assert!(matches!(
            Fichier::creer(&chemin),
            Err(ErreurStockage::DejaExistant(_))
        ));
        let absent = dossier.path().join("absent.pointo");
        assert!(matches!(
            Fichier::ouvrir(&absent),
            Err(ErreurStockage::Introuvable(_))
        ));
    }

    #[test]
    fn deuxieme_ouverture_en_lecture_seule() {
        // Critère de la tâche 1a.3 : deux ouvertures, la seconde est en lecture seule.
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Famille.pointo");
        let mut premier = Fichier::creer(&chemin).unwrap();
        premier.creer_compte(&compte_test("Courant")).unwrap();

        let mut second = Fichier::ouvrir(&chemin).unwrap();
        assert!(second.lecture_seule());
        assert!(second.occupant().is_some());
        assert_eq!(
            second.lister_comptes().unwrap().len(),
            1,
            "la lecture reste possible"
        );
        assert!(matches!(
            second.creer_compte(&compte_test("Interdit")),
            Err(ErreurStockage::LectureSeule)
        ));
        second.fermer();
        assert!(
            verrou::chemin_verrou(&chemin).exists(),
            "fermer la copie en lecture seule ne doit pas libérer le verrou de l'autre"
        );

        premier.fermer();
        assert!(!Fichier::ouvrir(&chemin).unwrap().lecture_seule());
    }

    #[test]
    fn reprise_d_un_verrou_reste_apres_un_plantage() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Famille.pointo");
        Fichier::creer(&chemin).unwrap().fermer();
        // Verrou orphelin laissé par un plantage.
        std::fs::write(
            verrou::chemin_verrou(&chemin),
            "{\"machine\":\"AUTRE-PC\",\"processus\":1,\"depuis\":\"2026-11-29T10:00:00Z\"}",
        )
        .unwrap();
        let f = Fichier::ouvrir(&chemin).unwrap();
        assert!(f.lecture_seule());
        assert_eq!(f.occupant().map(|o| o.machine.as_str()), Some("AUTRE-PC"));
        f.fermer();
        let mut f = Fichier::ouvrir_en_forcant(&chemin).unwrap();
        assert!(!f.lecture_seule());
        f.creer_compte(&compte_test("Repris")).unwrap();
    }

    #[test]
    fn aller_retour_de_chaque_type_de_compte() {
        let mut f = Fichier::en_memoire().unwrap();
        for type_compte in TypeCompte::TOUS {
            let mut c = Compte::nouveau(
                CompteId(0),
                type_compte.libelle(),
                type_compte,
                Devise::CHF,
                Montant::centimes(-12_345),
                date(2026, 3, 4),
            );
            c.banque = Some("Crédit Mutuel".into());
            c.numero = Some("FR76 1027 8000 0000".into());
            c.taux_interet_pb = Some(300);
            c.couleur = Some("#1d3bd1".into());
            c.notes = "Note de test".into();
            let id = f.creer_compte(&c).unwrap();
            c.id = id;
            assert_eq!(f.obtenir_compte(id).unwrap(), c, "type {type_compte:?}");
        }
        assert_eq!(f.lister_comptes().unwrap().len(), TypeCompte::TOUS.len());
    }

    #[test]
    fn modifier_fermer_et_supprimer() {
        let mut f = Fichier::en_memoire().unwrap();
        let id = f.creer_compte(&compte_test("Courant")).unwrap();
        let mut c = f.obtenir_compte(id).unwrap();
        c.nom = "Courant renommé".into();
        c.jour_prelevement = Some(5);
        f.modifier_compte(&c).unwrap();
        assert_eq!(f.obtenir_compte(id).unwrap().nom, "Courant renommé");

        f.fermer_compte(id, true).unwrap();
        assert!(f.obtenir_compte(id).unwrap().ferme);

        // Un compte avec historique ne se supprime pas.
        f.ajouter_operation(&Operation::nouvelle(
            OperationId(0),
            id,
            date(2026, 2, 1),
            Montant::centimes(-100),
        ))
        .unwrap();
        assert!(matches!(
            f.supprimer_compte(id),
            Err(ErreurStockage::CompteNonVide { operations: 1 })
        ));

        let vide = f.creer_compte(&compte_test("Vide")).unwrap();
        f.supprimer_compte(vide).unwrap();
        assert!(f.obtenir_compte(vide).is_err());
        assert!(f
            .modifier_compte(&Compte {
                id: CompteId(999),
                ..c
            })
            .is_err());
    }
}

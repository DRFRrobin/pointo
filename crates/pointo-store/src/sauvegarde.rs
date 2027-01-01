//! Sauvegardes horodatées (§ 2 et § 9) : avant chaque import, avant une migration du format,
//! et à la fermeture d'un fichier modifié, dans le dossier `Sauvegardes` à côté du fichier
//! (et dans un second dossier si l'application en donne un, voir
//! [`Fichier::definir_dossier_secours`]). Restauration : [`restaurer`] (fichier fermé).
//!
//! Conservation par paliers ([`elaguer`]) : les [`NOMBRE_CONSERVEES`] plus récentes, plus la
//! dernière de chaque jour sur [`JOURS_CONSERVES`] jours et la dernière de chaque mois sur
//! [`MOIS_CONSERVES`] mois. Une erreur remarquée la semaine suivante a toujours une copie
//! d'avant, même après beaucoup d'ouvertures et d'imports.
//!
//! En plus, si l'utilisateur a fixé une limite de place, [`hors_limite`] désigne les plus
//! anciennes à retirer. Sans limite (le réglage de départ), seuls les paliers comptent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use jiff::civil::DateTime;

use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Nombre de sauvegardes récentes toujours conservées.
pub const NOMBRE_CONSERVEES: usize = 10;
/// Jours pendant lesquels la dernière sauvegarde de chaque jour est gardée.
pub const JOURS_CONSERVES: i64 = 14;
/// Mois pendant lesquels la dernière sauvegarde de chaque mois est gardée.
pub const MOIS_CONSERVES: i64 = 6;

/// Sauvegardes les plus récentes qu'une limite de place ne supprime jamais.
pub const MINIMUM_SOUS_LIMITE: usize = 5;

/// Extension d'une sauvegarde en cours d'écriture (renommée une fois complète).
const EXTENSION_PARTIELLE: &str = "pointo-partiel";
/// Extension du fichier provisoire qui remplace le fichier lors d'une restauration.
const EXTENSION_RESTAURATION: &str = "pointo-restauration";
/// Extension de la copie mise de côté de la sauvegarde à restaurer (jamais élaguée).
const EXTENSION_MISE_DE_COTE: &str = "pointo-a-restaurer";

const FORMAT_HORODATAGE: &str = "%Y-%m-%d_%H-%M-%S";

/// Nom de fichier d'une sauvegarde : `Comptes_2026-11-29_21-42-52.pointo`.
pub fn nom_sauvegarde(fichier: &Path, horodatage: DateTime) -> PathBuf {
    PathBuf::from(format!(
        "{}_{}.{}",
        base_de(fichier),
        horodatage.strftime(FORMAT_HORODATAGE),
        crate::EXTENSION
    ))
}

/// Dossier des sauvegardes d'un fichier : `Sauvegardes` à côté de lui.
pub fn dossier_sauvegardes(fichier: &Path) -> PathBuf {
    fichier
        .parent()
        .map_or_else(|| PathBuf::from("Sauvegardes"), |p| p.join("Sauvegardes"))
}

fn base_de(fichier: &Path) -> String {
    fichier
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("comptes")
        .to_owned()
}

/// Date d'une sauvegarde de `fichier` d'après son nom, ou `None` si `nom` n'est pas une
/// sauvegarde **de ce fichier**. Le nom doit être exactement `Base_AAAA-MM-JJ_HH-MM-SS`
/// (suivi éventuellement de `_2`, `_3`… si deux sauvegardes tombent dans la même seconde) :
/// les sauvegardes de « Comptes_Pro » ne sont jamais prises pour celles de « Comptes ».
fn date_de_sauvegarde(fichier: &Path, chemin: &Path) -> Option<DateTime> {
    if chemin.extension()? != crate::EXTENSION {
        return None;
    }
    let nom = chemin.file_stem()?.to_str()?;
    let reste = nom.strip_prefix(&format!("{}_", base_de(fichier)))?;
    let (horodatage, numero) = match reste.get(19..) {
        Some("") => (reste, None),
        Some(suite) => (reste.get(..19)?, Some(suite.strip_prefix('_')?)),
        None => return None,
    };
    if numero.is_some_and(|n| n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    DateTime::strptime(FORMAT_HORODATAGE, horodatage).ok()
}

/// Une sauvegarde disponible.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Sauvegarde {
    pub chemin: PathBuf,
    /// « 2026-11-29 21:42:52 », lu dans le nom du fichier.
    pub date: String,
    pub taille: u64,
}

/// Sauvegardes du fichier dans son dossier `Sauvegardes`, la plus récente d'abord.
pub fn lister_sauvegardes(fichier: &Path) -> ResultatStockage<Vec<Sauvegarde>> {
    lister_sauvegardes_dans(fichier, &dossier_sauvegardes(fichier))
}

/// Sauvegardes du fichier rangées dans `dossier`, la plus récente d'abord.
pub fn lister_sauvegardes_dans(
    fichier: &Path,
    dossier: &Path,
) -> ResultatStockage<Vec<Sauvegarde>> {
    if !dossier.exists() {
        return Ok(Vec::new());
    }
    let mut liste: Vec<(DateTime, Sauvegarde)> = std::fs::read_dir(dossier)?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let chemin = e.path();
            let date = date_de_sauvegarde(fichier, &chemin)?;
            Some((
                date,
                Sauvegarde {
                    date: date.strftime("%Y-%m-%d %H:%M:%S").to_string(),
                    taille: e.metadata().map(|m| m.len()).unwrap_or(0),
                    chemin,
                },
            ))
        })
        .collect();
    liste.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.chemin.cmp(&a.1.chemin)));
    Ok(liste.into_iter().map(|(_, s)| s).collect())
}

/// Ne garde, parmi les sauvegardes de `fichier` dans `dossier`, que celles des paliers de
/// conservation (voir l'en-tête du module). Les fichiers qui ne sont pas des sauvegardes de
/// ce fichier ne sont jamais touchés.
pub fn elaguer(fichier: &Path, dossier: &Path, maintenant: DateTime) -> ResultatStockage<()> {
    let liste = lister_sauvegardes_dans(fichier, dossier)?;
    let jour_limite = maintenant
        .date()
        .saturating_sub(jiff::Span::new().days(JOURS_CONSERVES));
    let mois_limite = maintenant
        .date()
        .first_of_month()
        .saturating_sub(jiff::Span::new().months(MOIS_CONSERVES));
    let mut jours = HashSet::new();
    let mut mois = HashSet::new();
    for (rang, s) in liste.iter().enumerate() {
        let Some(date) = date_de_sauvegarde(fichier, &s.chemin) else {
            continue;
        };
        let jour = date.date();
        // `insert` d'abord : la plus récente de chaque jour ou mois « prend » sa place.
        let premiere_du_jour = jours.insert(jour);
        let premiere_du_mois = mois.insert((jour.year(), jour.month()));
        let garder = rang < NOMBRE_CONSERVEES
            || (premiere_du_jour && jour > jour_limite)
            || (premiere_du_mois && jour >= mois_limite);
        // Une vieille sauvegarde tenue par OneDrive ou un antivirus sera retirée la prochaine
        // fois : son échec ne doit pas bloquer l'import, la migration ni l'ouverture.
        if !garder {
            let _ = std::fs::remove_file(&s.chemin);
        }
    }
    Ok(())
}

/// Sauvegardes à retirer pour que `liste` (la plus récente d'abord) tienne dans `limite`
/// octets, les plus anciennes d'abord. Jamais désignées, même si la limite reste dépassée :
/// les [`MINIMUM_SOUS_LIMITE`] plus récentes, et la plus récente d'un jour précédent (après
/// une journée chargée, il reste toujours une copie d'avant).
pub fn hors_limite(liste: &[Sauvegarde], limite: u64) -> Vec<&Sauvegarde> {
    let jour = |s: &Sauvegarde| s.date.get(..10).map(str::to_owned);
    let dernier_jour = liste.first().and_then(jour);
    let veille = liste.iter().position(|s| jour(s) != dernier_jour);
    let mut total: u64 = liste.iter().map(|s| s.taille).sum();
    let mut retirees = Vec::new();
    for (rang, s) in liste.iter().enumerate().skip(MINIMUM_SOUS_LIMITE).rev() {
        if total <= limite {
            break;
        }
        if Some(rang) != veille {
            total -= s.taille;
            retirees.push(s);
        }
    }
    retirees
}

/// Applique la limite de place dans `dossier`. Comme pour l'élagage, un fichier tenu par un
/// autre programme sera retiré la prochaine fois.
fn appliquer_limite(fichier: &Path, dossier: &Path, limite: u64) -> ResultatStockage<()> {
    for s in hors_limite(&lister_sauvegardes_dans(fichier, dossier)?, limite) {
        let _ = std::fs::remove_file(&s.chemin);
    }
    Ok(())
}

/// Remplace `fichier` (fermé) par la `sauvegarde`. La sauvegarde est d'abord vérifiée
/// (contrôle d'intégrité, avec `mot_de_passe`, son secret à elle) ; l'état actuel du fichier
/// est lui-même sauvegardé avant d'être remplacé, **journal `-wal` compris** (lu avec
/// `cle_actuelle`, après un plantage il peut contenir les dernières saisies), pour pouvoir
/// revenir en arrière. Le remplacement passe par un fichier provisoire renommé : une coupure
/// au milieu ne laisse jamais un fichier à moitié copié.
pub fn restaurer(
    fichier: &Path,
    sauvegarde: &Path,
    mot_de_passe: Option<&str>,
    cle_actuelle: Option<&str>,
) -> ResultatStockage<()> {
    {
        let c = crate::connexion_sur(
            sauvegarde,
            Some(rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY),
            mot_de_passe.filter(|m| !m.is_empty()),
        )?;
        let resultat: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if resultat != "ok" {
            return Err(ErreurStockage::DonneeInvalide(format!(
                "la sauvegarde « {} » est endommagée",
                sauvegarde.display()
            )));
        }
    }
    let dossier = dossier_sauvegardes(fichier);
    std::fs::create_dir_all(&dossier)?;
    if fichier.exists() {
        garder_etat_actuel(fichier, &dossier, cle_actuelle)?;
    }
    let provisoire = fichier.with_extension(EXTENSION_RESTAURATION);
    std::fs::copy(sauvegarde, &provisoire)?;
    for suffixe in ["-wal", "-shm"] {
        let annexe = PathBuf::from(format!("{}{suffixe}", fichier.display()));
        if annexe.exists() {
            std::fs::remove_file(annexe)?;
        }
    }
    if let Err(e) = std::fs::rename(&provisoire, fichier) {
        let _ = std::fs::remove_file(&provisoire);
        return Err(e.into());
    }
    Ok(())
}

/// Copie de l'état actuel avant une restauration. Lue par SQLite (le journal `-wal` est
/// alors inclus) ; si le fichier ne se lit pas (abîmé, autre secret), copie brute du fichier
/// **et** de son journal, pour ne rien perdre.
fn garder_etat_actuel(fichier: &Path, dossier: &Path, cle: Option<&str>) -> ResultatStockage<()> {
    let cible = nom_libre(dossier, fichier, jiff::ZonedDateTime::now().datetime());
    let par_sqlite =
        crate::connexion_sur(fichier, None, cle.filter(|m| !m.is_empty())).and_then(|c| {
            c.execute("VACUUM INTO ?1", [cible.to_string_lossy().as_ref()])?;
            Ok(())
        });
    if par_sqlite.is_err() {
        let _ = std::fs::remove_file(&cible);
        std::fs::copy(fichier, &cible)?;
        let wal = PathBuf::from(format!("{}-wal", fichier.display()));
        if wal.exists() {
            std::fs::copy(&wal, format!("{}-wal", cible.display()))?;
        }
    }
    Ok(())
}

/// Met de côté une copie de `sauvegarde`, à l'abri de l'élagage, le temps de la restaurer :
/// la sauvegarde de fermeture faite juste avant pourrait sinon supprimer celle qu'on restaure
/// (la plus ancienne). À supprimer après usage.
pub fn mettre_de_cote(sauvegarde: &Path) -> ResultatStockage<PathBuf> {
    let copie = sauvegarde.with_extension(EXTENSION_MISE_DE_COTE);
    std::fs::copy(sauvegarde, &copie)?;
    Ok(copie)
}

/// Chemin libre pour une nouvelle sauvegarde : `Base_horodatage.pointo`, ou `…_2.pointo`,
/// `…_3.pointo` si une sauvegarde existe déjà pour cette seconde.
fn nom_libre(dossier: &Path, fichier: &Path, horodatage: DateTime) -> PathBuf {
    let premier = dossier.join(nom_sauvegarde(fichier, horodatage));
    if !premier.exists() {
        return premier;
    }
    let base = format!(
        "{}_{}",
        base_de(fichier),
        horodatage.strftime(FORMAT_HORODATAGE)
    );
    (2..)
        .map(|n| dossier.join(format!("{base}_{n}.{}", crate::EXTENSION)))
        .find(|p| !p.exists())
        .expect("un numéro libre existe toujours")
}

impl Drop for Fichier {
    /// Sauvegarde à la fermeture d'un fichier modifié (erreurs ignorées : la fermeture ne doit
    /// jamais échouer ; la sauvegarde précédente reste disponible). Rien pour un fichier
    /// endommagé : ses copies remplaceraient peu à peu les bonnes.
    fn drop(&mut self) {
        if self.modifie && !self.lecture_seule && !self.endommage {
            // Le journal d'annulation est vidé à chaque ouverture : à la fermeture, il ne sert
            // plus qu'à alourdir le fichier et ses sauvegardes (il recopie le contenu des
            // justificatifs supprimés).
            let _ = crate::journal::vider(&self.connexion);
            let _ = self.sauvegarder_partout();
        }
    }
}

impl Fichier {
    /// Copie cohérente du fichier (`VACUUM INTO`) dans `dossier`, puis élagage (voir
    /// [`elaguer`]). Retourne le chemin de la copie.
    pub fn sauvegarder(&self, dossier: &Path) -> ResultatStockage<PathBuf> {
        let Some(chemin) = self.chemin() else {
            return Err(ErreurStockage::DonneeInvalide(
                "un fichier en mémoire ne se sauvegarde pas".into(),
            ));
        };
        copier(&self.connexion, chemin, dossier, self.limite_sauvegardes)
    }

    /// Sauvegarde dans `Sauvegardes` et, au mieux, dans le second dossier s'il y en a un.
    /// Retourne le chemin de la copie principale.
    pub fn sauvegarder_partout(&self) -> ResultatStockage<PathBuf> {
        let Some(chemin) = self.chemin().map(Path::to_path_buf) else {
            return Err(ErreurStockage::DonneeInvalide(
                "un fichier en mémoire ne se sauvegarde pas".into(),
            ));
        };
        let principale = self.sauvegarder(&dossier_sauvegardes(&chemin))?;
        if let Some(secours) = self.dossier_secours() {
            // Le second dossier est un filet en plus : son échec ne bloque rien.
            let _ = copier(&self.connexion, &chemin, secours, self.limite_sauvegardes);
        }
        Ok(principale)
    }
}

impl Fichier {
    /// « Enregistrer sous… » : copie complète et cohérente du fichier ouvert (`VACUUM INTO`)
    /// vers `cible`, avec la même protection (mot de passe ou fichier-clé). Le fichier ouvert ne
    /// change pas : Pointo continue de travailler dessus. La copie est écrite sous un nom
    /// provisoire puis renommée une fois complète, et remplace `cible` si elle existe (la boîte
    /// « Enregistrer sous » a déjà demandé confirmation).
    ///
    /// Refusé si `cible` est le fichier ouvert lui-même, ou un fichier de comptes ouvert en ce
    /// moment (verrou ou journal `-wal` à côté) : le remplacer l'abîmerait.
    pub fn enregistrer_copie(&self, cible: &Path) -> ResultatStockage<()> {
        if let Some(chemin) = self.chemin() {
            if meme_fichier(chemin, cible) {
                return Err(ErreurStockage::CopieRefusee(
                    "c'est le fichier ouvert lui-même : choisissez un autre nom ou un autre dossier".into(),
                ));
            }
        }
        let voisin = |suffixe: &str| {
            let mut nom = cible.as_os_str().to_owned();
            nom.push(suffixe);
            PathBuf::from(nom)
        };
        if crate::verrou::chemin_verrou(cible).exists() || voisin("-wal").exists() {
            return Err(ErreurStockage::CopieRefusee(
                "ce fichier de comptes est ouvert en ce moment (ici ou sur un autre PC) : fermez-le, ou choisissez un autre nom".into(),
            ));
        }
        let provisoire = cible.with_extension(EXTENSION_PARTIELLE);
        let _ = std::fs::remove_file(&provisoire);
        if let Err(e) = self
            .connexion
            .execute("VACUUM INTO ?1", [provisoire.to_string_lossy().as_ref()])
        {
            let _ = std::fs::remove_file(&provisoire);
            return Err(e.into());
        }
        // Un ancien `-shm` resté à côté de la cible ne doit pas être pris pour celui de la copie.
        let _ = std::fs::remove_file(voisin("-shm"));
        if let Err(e) = std::fs::rename(&provisoire, cible) {
            let _ = std::fs::remove_file(&provisoire);
            return Err(e.into());
        }
        Ok(())
    }
}

/// Vrai si `a` et `b` désignent le même fichier (casse ignorée sous Windows, liens résolus).
fn meme_fichier(a: &Path, b: &Path) -> bool {
    let normaliser = |p: &Path| {
        let p = match (
            p.parent().and_then(|d| d.canonicalize().ok()),
            p.file_name(),
        ) {
            (Some(d), Some(n)) => d.join(n),
            _ => p.to_path_buf(),
        };
        if cfg!(windows) {
            p.to_string_lossy().to_lowercase()
        } else {
            p.to_string_lossy().into_owned()
        }
    };
    normaliser(a) == normaliser(b)
}

/// Copie cohérente (`VACUUM INTO`) de la base ouverte sur `connexion` (le fichier `chemin`)
/// dans `dossier`, puis élagage et limite de place (jamais avant que la nouvelle copie soit
/// complète). La copie est écrite sous un nom provisoire et renommée une
/// fois complète : une sauvegarde interrompue (Windows qui s'éteint) n'est jamais prise
/// pour une bonne.
pub(crate) fn copier(
    connexion: &rusqlite::Connection,
    chemin: &Path,
    dossier: &Path,
    limite: Option<u64>,
) -> ResultatStockage<PathBuf> {
    std::fs::create_dir_all(dossier)?;
    nettoyer_partielles(dossier);
    let maintenant = jiff::ZonedDateTime::now().datetime();
    let cible = nom_libre(dossier, chemin, maintenant);
    let provisoire = cible.with_extension(EXTENSION_PARTIELLE);
    let _ = std::fs::remove_file(&provisoire);
    if let Err(e) = connexion.execute("VACUUM INTO ?1", [provisoire.to_string_lossy().as_ref()]) {
        let _ = std::fs::remove_file(&provisoire);
        return Err(e.into());
    }
    std::fs::rename(&provisoire, &cible)?;
    elaguer(chemin, dossier, maintenant)?;
    if let Some(limite) = limite {
        appliquer_limite(chemin, dossier, limite)?;
    }
    Ok(cible)
}

/// Supprime les sauvegardes restées inachevées.
fn nettoyer_partielles(dossier: &Path) {
    let Ok(entrees) = std::fs::read_dir(dossier) else {
        return;
    };
    for e in entrees.filter_map(Result::ok) {
        let p = e.path();
        if p.extension().is_some_and(|x| x == EXTENSION_PARTIELLE) {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Donne aux sauvegardes de `fichier` rangées dans `dossier` la protection `nouvelle` (mot
/// de passe, autre mot de passe, ou aucun), en les lisant avec `ancienne`. Celles qui ont
/// déjà la nouvelle protection sont laissées telles quelles. Retourne le nombre de
/// sauvegardes qui n'ont pas pu être converties (illisibles avec `ancienne`).
pub fn convertir_sauvegardes(
    fichier: &Path,
    dossier: &Path,
    ancienne: Option<&str>,
    nouvelle: Option<&str>,
) -> usize {
    let Ok(liste) = lister_sauvegardes_dans(fichier, dossier) else {
        return 0;
    };
    liste
        .iter()
        .filter(|s| convertir(&s.chemin, ancienne, nouvelle).is_err())
        .count()
}

fn convertir(
    chemin: &Path,
    ancienne: Option<&str>,
    nouvelle: Option<&str>,
) -> ResultatStockage<()> {
    let c = match crate::connexion_sur(chemin, None, ancienne) {
        Ok(c) => c,
        // Déjà dans la nouvelle protection ?
        Err(e) => {
            return match crate::connexion_sur(
                chemin,
                Some(rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY),
                nouvelle,
            ) {
                Ok(_) => Ok(()),
                Err(_) => Err(e),
            }
        }
    };
    if let (Some(_), Some(n)) = (ancienne, nouvelle) {
        c.pragma_update(None, "rekey", n)?;
        return Ok(());
    }
    let provisoire = chemin.with_extension(EXTENSION_PARTIELLE);
    let _ = std::fs::remove_file(&provisoire);
    c.execute(
        "ATTACH DATABASE ?1 AS cible KEY ?2",
        rusqlite::params![provisoire.to_string_lossy(), nouvelle.unwrap_or("")],
    )?;
    let version = crate::migrations::version(&c)?;
    let export = c
        .query_row("SELECT sqlcipher_export('cible')", [], |_| Ok(()))
        .and_then(|()| c.execute_batch(&format!("PRAGMA cible.user_version = {version};")));
    c.execute_batch("DETACH DATABASE cible;")?;
    drop(c);
    if let Err(e) = export {
        let _ = std::fs::remove_file(&provisoire);
        return Err(e.into());
    }
    for suffixe in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffixe}", chemin.display()));
    }
    if let Err(e) = std::fs::rename(&provisoire, chemin) {
        let _ = std::fs::remove_file(&provisoire);
        return Err(e.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(t: &str) -> DateTime {
        DateTime::strptime("%Y-%m-%d %H:%M:%S", t).unwrap()
    }

    #[test]
    fn nom_horodate() {
        assert_eq!(
            nom_sauvegarde(
                Path::new("C:/Comptes/Famille.pointo"),
                h("2026-11-29 21:42:52")
            ),
            PathBuf::from("Famille_2026-11-29_21-42-52.pointo")
        );
    }

    #[test]
    fn seules_les_sauvegardes_de_ce_fichier_sont_reconnues() {
        let f = Path::new("/d/Comptes.pointo");
        let d = |n: &str| date_de_sauvegarde(f, Path::new(n));
        assert!(d("/d/Sauvegardes/Comptes_2026-11-29_21-42-52.pointo").is_some());
        assert!(d("/d/Sauvegardes/Comptes_2026-11-29_21-42-52_2.pointo").is_some());
        assert!(d("/d/Sauvegardes/Comptes_Pro_2026-11-29_21-42-52.pointo").is_none());
        assert!(d("/d/Sauvegardes/Comptes_2026-11-29_21-42-52_x.pointo").is_none());
        assert!(d("/d/Sauvegardes/Comptes_2026-11-29_21-42-52.pointo-partiel").is_none());
        let pro = Path::new("/d/Comptes_Pro.pointo");
        assert!(
            date_de_sauvegarde(pro, Path::new("/s/Comptes_Pro_2026-11-29_21-42-52.pointo"))
                .is_some()
        );
    }

    fn liste(dates: &[&str]) -> Vec<Sauvegarde> {
        dates
            .iter()
            .map(|d| Sauvegarde {
                chemin: PathBuf::from(d),
                date: format!("{d}:00:00"),
                taille: 100,
            })
            .collect()
    }

    #[test]
    fn limite_de_place_les_plus_anciennes_d_abord() {
        let l = liste(&[
            "2026-11-29 20",
            "2026-11-28 20",
            "2026-11-27 20",
            "2026-11-26 20",
            "2026-11-25 20",
            "2026-11-24 20",
            "2026-10-31 20",
            "2026-09-30 20",
        ]);
        let dates = |limite| -> Vec<String> {
            hors_limite(&l, limite)
                .iter()
                .map(|s| s.date[..10].to_owned())
                .collect()
        };
        assert!(dates(800).is_empty());
        assert_eq!(dates(700), ["2026-09-30"]);
        assert_eq!(dates(650), ["2026-09-30", "2026-10-31"]);
        // Limite impossible à tenir : les 5 plus récentes restent.
        assert_eq!(dates(1), ["2026-09-30", "2026-10-31", "2026-11-24"]);
        assert!(hors_limite(&[], 0).is_empty());
    }

    #[test]
    fn limite_de_place_garde_une_copie_d_un_jour_precedent() {
        let l = liste(&[
            "2026-11-29 20",
            "2026-11-29 19",
            "2026-11-29 18",
            "2026-11-29 17",
            "2026-11-29 16",
            "2026-11-29 15",
            "2026-11-28 20",
            "2026-11-27 20",
        ]);
        let r: Vec<&str> = hors_limite(&l, 0).iter().map(|s| s.date.as_str()).collect();
        assert_eq!(r, ["2026-11-27 20:00:00", "2026-11-29 15:00:00"]);
    }

    #[test]
    fn limite_de_place_appliquee_a_la_sauvegarde_suivante() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("F.pointo");
        let mut f = Fichier::creer(&p).unwrap();
        let dossier = dossier_sauvegardes(&p);
        for _ in 0..8 {
            f.sauvegarder(&dossier).unwrap();
        }
        let voisin = dossier.join("F_Pro_2020-01-01_10-00-00.pointo");
        std::fs::write(&voisin, b"x").unwrap();
        f.definir_limite_sauvegardes(Some(1));
        assert_eq!(lister_sauvegardes(&p).unwrap().len(), 8);
        let derniere = f.sauvegarder(&dossier).unwrap();
        // Les 5 plus récentes, plus une éventuelle copie de la veille (test lancé à minuit).
        let n = lister_sauvegardes(&p).unwrap().len();
        assert!((5..=6).contains(&n), "{n}");
        assert!(derniere.exists() && voisin.exists());
    }

    #[test]
    fn elagage_par_paliers_et_fichiers_voisins_intacts() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("Comptes.pointo");
        let creer = |nom: String| std::fs::write(d.path().join(nom), b"x").unwrap();
        // Trois par jour du 1er octobre au 29 novembre 2026, plus une par mois en 2025.
        let mut jour = jiff::civil::date(2026, 10, 1);
        while jour <= jiff::civil::date(2026, 11, 29) {
            for heure in [8, 12, 20] {
                creer(format!(
                    "Comptes_{}_{heure:02}-00-00.pointo",
                    jour.strftime("%Y-%m-%d")
                ));
            }
            jour = jour.tomorrow().unwrap();
        }
        for m in 1..=12 {
            creer(format!("Comptes_2025-{m:02}-15_10-00-00.pointo"));
        }
        // Un autre fichier au nom proche : jamais touché.
        for i in 0..20 {
            creer(format!("Comptes_Pro_2026-11-{:02}_10-00-00.pointo", i + 1));
        }
        elaguer(&f, d.path(), h("2026-11-29 21:00:00")).unwrap();
        let restantes = lister_sauvegardes_dans(&f, d.path()).unwrap();
        let dates: Vec<&str> = restantes.iter().map(|s| s.date.as_str()).collect();
        // Les 10 plus récentes.
        assert_eq!(dates[0], "2026-11-29 20:00:00");
        assert_eq!(dates[9], "2026-11-26 20:00:00");
        // La dernière de chaque jour sur 14 jours (après le 15 novembre), une seule par jour.
        assert!(dates.contains(&"2026-11-16 20:00:00"));
        assert!(!dates.contains(&"2026-11-16 12:00:00"));
        assert!(!dates.contains(&"2026-11-14 20:00:00"));
        // La dernière d'octobre (mois) et de chaque mois depuis mai 2026.
        assert!(dates.contains(&"2026-10-31 20:00:00"));
        assert!(!dates.contains(&"2026-10-30 20:00:00"));
        // 2025 : plus de 6 mois, rien n'est gardé.
        assert!(!dates.contains(&"2025-12-15 10:00:00"));
        assert_eq!(
            restantes.len(),
            10 + 10 + 1,
            "10 récentes, 16 au 25 novembre, octobre"
        );
        let pro = lister_sauvegardes_dans(&d.path().join("Comptes_Pro.pointo"), d.path()).unwrap();
        assert_eq!(pro.len(), 20);
    }
}

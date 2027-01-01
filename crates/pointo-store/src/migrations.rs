//! Migrations du format de fichier, suivies par `PRAGMA user_version`.
//!
//! Ajouter une migration : créer `migrations/000N_description.sql`, l'ajouter à `MIGRATIONS`.
//! Ne **jamais** modifier une migration publiée. Une sauvegarde est faite avant toute
//! migration d'un fichier existant (F-82) — à brancher à l'étape 1d.

use rusqlite::Connection;

use crate::{ErreurStockage, ResultatStockage};

/// Migrations dans l'ordre ; l'indice + 1 est le numéro de version atteint.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_initial.sql"),
    include_str!("../migrations/0002_profils_import.sql"),
    include_str!("../migrations/0003_annuler.sql"),
    include_str!("../migrations/0004_exemples_ia.sql"),
    include_str!("../migrations/0005_brouillons.sql"),
    include_str!("../migrations/0006_budgets.sql"),
    include_str!("../migrations/0007_budgets_annuels.sql"),
    include_str!("../migrations/0008_prets.sql"),
    include_str!("../migrations/0009_ventilation_virement.sql"),
    include_str!("../migrations/0010_prets_payeur.sql"),
    include_str!("../migrations/0011_placements.sql"),
    include_str!("../migrations/0012_index.sql"),
    include_str!("../migrations/0013_discussions.sql"),
    include_str!("../migrations/0014_rangement_comptes.sql"),
    include_str!("../migrations/0015_cles_api.sql"),
    include_str!("../migrations/0016_brouillon_moyen_paiement.sql"),
    include_str!("../migrations/0017_beneficiaires.sql"),
    include_str!("../migrations/0018_regles_montant_compte.sql"),
    include_str!("../migrations/0019_objectifs_epargne.sql"),
];

/// Version de format produite par cette version de Pointo.
pub const VERSION_COURANTE: i64 = MIGRATIONS.len() as i64;

pub fn version(connexion: &Connection) -> ResultatStockage<i64> {
    Ok(connexion.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// Applique les migrations manquantes, chacune dans sa transaction.
pub fn appliquer(connexion: &mut Connection) -> ResultatStockage<()> {
    let actuelle = version(connexion)?;
    if actuelle > VERSION_COURANTE {
        return Err(ErreurStockage::FormatTropRecent {
            trouve: actuelle,
            gere: VERSION_COURANTE,
        });
    }
    // Négative : fichier fabriqué, aucune version de Pointo n'écrit ça.
    let debut = usize::try_from(actuelle)
        .map_err(|_| ErreurStockage::DonneeInvalide("version de format invalide".into()))?;
    migrer(connexion, debut, MIGRATIONS.len())
}

/// Passe de la version `debut` à la version `fin`.
fn migrer(connexion: &mut Connection, debut: usize, fin: usize) -> ResultatStockage<()> {
    for (indice, sql) in MIGRATIONS.iter().enumerate().take(fin).skip(debut) {
        let tx = connexion.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", indice as i64 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

/// Déclencheurs et vues d'une base : nom, type et texte SQL.
type Programmes = std::collections::BTreeMap<String, (String, String)>;

fn programmes(c: &Connection) -> ResultatStockage<Programmes> {
    let mut req = c.prepare(
        "SELECT name, type, coalesce(sql, '') FROM sqlite_master WHERE type IN ('trigger', 'view')",
    )?;
    let lignes = req.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

/// Remet les déclencheurs du fichier tels que Pointo les a écrits, avant tout autre usage.
///
/// Un déclencheur est du SQL rangé **dans** le fichier et exécuté à chaque modification : un
/// `.pointo` reçu d'un inconnu pourrait en porter un qui change des montants ou des RIB en
/// silence, ou qui piège le journal d'annulation. Tout déclencheur ou vue que Pointo n'a pas
/// créé (ou qui a été retouché) est retiré, et ceux qui manquent sont remis. Ne fait rien, pas
/// même une écriture, sur un fichier normal.
pub fn assainir(connexion: &mut Connection) -> ResultatStockage<()> {
    let version = version(connexion)?;
    let Ok(fin) = usize::try_from(version) else {
        return Ok(()); // refusé par `appliquer`
    };
    if fin == 0 || fin > MIGRATIONS.len() {
        return Ok(()); // fichier neuf, ou d'une version plus récente (refusé par `appliquer`)
    }
    let mut modele = Connection::open_in_memory()?;
    migrer(&mut modele, 0, fin)?;
    let attendus = programmes(&modele)?;
    let presents = programmes(connexion)?;
    if attendus == presents {
        return Ok(());
    }
    let tx = connexion.transaction()?;
    for (nom, programme) in &presents {
        if attendus.get(nom) != Some(programme) {
            let quoi = if programme.0 == "view" {
                "VIEW"
            } else {
                "TRIGGER"
            };
            // Une vue retirée emporte ses déclencheurs, d'où `IF EXISTS`.
            tx.execute_batch(&format!(
                "DROP {quoi} IF EXISTS \"{}\"",
                nom.replace('"', "\"\"")
            ))?;
        }
    }
    let restants = programmes(&tx)?;
    for (nom, (_, sql)) in &attendus {
        if !restants.contains_key(nom) {
            tx.execute_batch(sql)?;
        }
    }
    tx.commit()?;
    Ok(())
}

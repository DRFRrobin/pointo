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
    for (indice, sql) in MIGRATIONS.iter().enumerate().skip(actuelle as usize) {
        let tx = connexion.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", indice as i64 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

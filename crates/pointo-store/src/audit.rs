//! Journal d'audit (F-39) : trace des modifications confirmées d'opérations rapprochées.
//!
//! Table `journal` : date, action, objet, état avant et après (JSON). Ce journal n'est jamais
//! effacé et ne participe pas à « annuler / rétablir ».

use pointo_core::Operation;
use rusqlite::Connection;
use serde::Serialize;

use crate::{Fichier, ResultatStockage};

/// Une ligne du journal d'audit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntreeAudit {
    pub id: i64,
    pub date: String,
    pub action: String,
    pub objet: String,
    pub avant: Option<String>,
    pub apres: Option<String>,
}

fn json(op: Option<&Operation>) -> ResultatStockage<Option<String>> {
    op.map(|o| {
        serde_json::to_string(o).map_err(|e| crate::ErreurStockage::DonneeInvalide(e.to_string()))
    })
    .transpose()
}

/// Trace une modification ou une suppression confirmée d'une opération rapprochée.
pub(crate) fn tracer(
    c: &Connection,
    action: &str,
    avant: &Operation,
    apres: Option<&Operation>,
) -> ResultatStockage<()> {
    c.execute(
        "INSERT INTO journal (date, action, objet, avant, apres)
         VALUES (datetime('now', 'localtime'), ?1, ?2, ?3, ?4)",
        rusqlite::params![
            action,
            format!("operation {}", avant.id),
            json(Some(avant))?,
            json(apres)?
        ],
    )?;
    Ok(())
}

impl Fichier {
    /// Trace une modification faite par l'assistant (« IA : changer la catégorie »…), avec
    /// l'état avant et après en JSON. Ne forme pas de lot d'annulation à elle seule.
    pub fn tracer_action(
        &mut self,
        action: &str,
        objet: &str,
        avant: Option<&str>,
        apres: Option<&str>,
    ) -> ResultatStockage<()> {
        if self.lecture_seule() {
            return Err(crate::ErreurStockage::LectureSeule);
        }
        self.connexion.execute(
            "INSERT INTO journal (date, action, objet, avant, apres)
             VALUES (datetime('now', 'localtime'), ?1, ?2, ?3, ?4)",
            rusqlite::params![action, objet, avant, apres],
        )?;
        Ok(())
    }

    /// Les dernières entrées du journal d'audit, la plus récente d'abord.
    pub fn journal_audit(&self, limite: u32) -> ResultatStockage<Vec<EntreeAudit>> {
        let mut req = self.connexion.prepare(
            "SELECT id, date, action, objet, avant, apres FROM journal ORDER BY id DESC LIMIT ?1",
        )?;
        let lignes = req.query_map([limite], |r| {
            Ok(EntreeAudit {
                id: r.get(0)?,
                date: r.get(1)?,
                action: r.get(2)?,
                objet: r.get(3)?,
                avant: r.get(4)?,
                apres: r.get(5)?,
            })
        })?;
        Ok(lignes.collect::<Result<Vec<_>, _>>()?)
    }
}

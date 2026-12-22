//! Annuler / rétablir (F-02).
//!
//! Chaque modification d'une table de données écrit, via des déclencheurs SQL (migration
//! `0003_annuler.sql`), l'instruction qui la défait dans `annuler_journal`. Une **commande**
//! de l'utilisateur forme un **lot** : un Ctrl+Z défait tout le lot, dans l'ordre inverse.
//! Le journal ne survit pas à la fermeture du fichier (« annuler sur la session »).
//! Les modifications sont déjà enregistrées dans le fichier : l'annulation en est une de plus.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::{params, Connection, OptionalExtension};

use crate::{Fichier, ResultatStockage};

pub(crate) fn nouveau_lot(c: &Connection) -> ResultatStockage<()> {
    // Une seule transaction (une synchronisation disque) au lieu de trois. Toute nouvelle
    // commande invalide la pile « rétablir ».
    c.execute_batch("SAVEPOINT nouveau_lot")?;
    let resultat = c.execute_batch(
        "UPDATE parametre SET valeur = CAST(CAST(valeur AS INTEGER) + 1 AS TEXT) WHERE cle = '_lot';
         UPDATE parametre SET valeur = 'annuler' WHERE cle = '_pile';
         DELETE FROM annuler_journal WHERE pile = 'refaire';",
    );
    if resultat.is_err() {
        let _ = c.execute_batch("ROLLBACK TO nouveau_lot");
    }
    c.execute_batch("RELEASE nouveau_lot")?;
    Ok(resultat?)
}

pub(crate) fn vider(c: &Connection) -> ResultatStockage<()> {
    c.execute("DELETE FROM annuler_journal", [])?;
    Ok(())
}

fn lot_courant(c: &Connection) -> ResultatStockage<i64> {
    Ok(c.query_row(
        "SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle = '_lot'",
        [],
        |r| r.get(0),
    )?)
}

/// Ce qu'une instruction rejouée a le droit de faire : lire, ajouter, modifier ou retirer des
/// lignes. Tout le reste est refusé (`ATTACH`, `PRAGMA`, fin de transaction, création ou
/// suppression de tables) : le texte rejoué vient du fichier, et un fichier reçu d'un inconnu
/// pourrait y glisser de quoi écrire ailleurs sur le disque.
fn permis_au_rejeu(action: &AuthAction<'_>) -> bool {
    matches!(
        action,
        AuthAction::Read { .. }
            | AuthAction::Select
            | AuthAction::Insert { .. }
            | AuthAction::Update { .. }
            | AuthAction::Delete { .. }
            | AuthAction::Function { .. }
            | AuthAction::Recursive
    )
}

impl Fichier {
    /// Oublie tout ce qui pourrait s'annuler (fichier tout juste préparé par l'assistant).
    pub fn vider_annulation(&mut self) -> ResultatStockage<()> {
        vider(&self.connexion)
    }

    /// Y a-t-il une commande à annuler ?
    pub fn peut_annuler(&self) -> ResultatStockage<bool> {
        self.pile_non_vide("annuler")
    }

    /// Y a-t-il une commande à rétablir ?
    pub fn peut_refaire(&self) -> ResultatStockage<bool> {
        self.pile_non_vide("refaire")
    }

    fn pile_non_vide(&self, pile: &str) -> ResultatStockage<bool> {
        Ok(self.connexion.query_row(
            "SELECT EXISTS (SELECT 1 FROM annuler_journal WHERE pile = ?1)",
            [pile],
            |r| r.get(0),
        )?)
    }

    /// Annule la dernière commande. `false` s'il n'y a rien à annuler.
    pub fn annuler(&mut self) -> ResultatStockage<bool> {
        self.rejouer("annuler", "refaire")
    }

    /// Rétablit la dernière commande annulée. `false` s'il n'y a rien à rétablir.
    pub fn refaire(&mut self) -> ResultatStockage<bool> {
        self.rejouer("refaire", "annuler")
    }

    /// Exécute le dernier lot de la pile `source` ; les déclencheurs écrivent l'inverse
    /// dans la pile `cible`.
    fn rejouer(&mut self, source: &str, cible: &str) -> ResultatStockage<bool> {
        if self.lecture_seule {
            return Err(crate::ErreurStockage::LectureSeule);
        }
        self.modifie = true;
        // Contrôle posé pour toute la durée du rejeu, mais strict seulement pendant l'exécution
        // des instructions lues dans le journal.
        let strict = Arc::new(AtomicBool::new(false));
        let etat = Arc::clone(&strict);
        self.connexion
            .authorizer(Some(move |ctx: AuthContext<'_>| {
                if !etat.load(Ordering::Relaxed) || permis_au_rejeu(&ctx.action) {
                    Authorization::Allow
                } else {
                    Authorization::Deny
                }
            }))?;
        let resultat = self.rejouer_sous_controle(source, cible, &strict);
        strict.store(false, Ordering::Relaxed);
        self.connexion
            .authorizer(None::<fn(AuthContext<'_>) -> Authorization>)?;
        resultat
    }

    fn rejouer_sous_controle(
        &mut self,
        source: &str,
        cible: &str,
        strict: &AtomicBool,
    ) -> ResultatStockage<bool> {
        let tx = self.connexion.savepoint()?;
        let lot: Option<i64> = tx
            .query_row(
                "SELECT lot FROM annuler_journal WHERE pile = ?1 ORDER BY seq DESC LIMIT 1",
                [source],
                |r| r.get(0),
            )
            .optional()?;
        let Some(lot) = lot else {
            return Ok(false);
        };
        let precedent = lot_courant(&tx)?;
        let instructions: Vec<(i64, String)> = {
            let mut req = tx.prepare(
                "SELECT seq, sql FROM annuler_journal WHERE pile = ?1 AND lot = ?2 ORDER BY seq DESC",
            )?;
            let lignes = req.query_map(params![source, lot], |r| Ok((r.get(0)?, r.get(1)?)))?;
            lignes.collect::<Result<_, _>>()?
        };
        tx.execute_batch("PRAGMA defer_foreign_keys = ON;")?;
        tx.execute(
            "UPDATE parametre SET valeur = ?1 WHERE cle = '_pile'",
            [cible],
        )?;
        tx.execute(
            "UPDATE parametre SET valeur = ?1 WHERE cle = '_lot'",
            [lot.to_string()],
        )?;
        strict.store(true, Ordering::Relaxed);
        let rejeu = instructions
            .iter()
            .try_for_each(|(_, sql)| tx.execute_batch(sql));
        strict.store(false, Ordering::Relaxed);
        rejeu?;
        for (seq, _) in &instructions {
            tx.execute("DELETE FROM annuler_journal WHERE seq = ?1", [seq])?;
        }
        tx.execute(
            "UPDATE parametre SET valeur = 'annuler' WHERE cle = '_pile'",
            [],
        )?;
        tx.execute(
            "UPDATE parametre SET valeur = ?1 WHERE cle = '_lot'",
            [precedent.to_string()],
        )?;
        tx.commit()?;
        Ok(true)
    }
}

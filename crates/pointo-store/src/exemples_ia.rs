//! Corrections de lecture de tickets gardées comme exemples pour l'IA (2.4, F-61).
//!
//! Le contenu est un JSON opaque pour ce crate (un `TicketExtrait` de `pointo-ia`). Seuls les
//! [`EXEMPLES_GARDES`] plus récents sont conservés.

use rusqlite::params;

use crate::{Fichier, ResultatStockage};

/// Nombre d'exemples conservés dans le fichier.
pub const EXEMPLES_GARDES: i64 = 50;

impl Fichier {
    /// Mémorise un exemple et oublie les plus anciens au-delà de [`EXEMPLES_GARDES`].
    pub fn ajouter_exemple_ia(&mut self, ticket_json: &str) -> ResultatStockage<()> {
        self.ecrire()?;
        self.connexion.execute(
            "INSERT INTO exemple_ia (ticket) VALUES (?1)",
            params![ticket_json],
        )?;
        self.connexion.execute(
            "DELETE FROM exemple_ia WHERE id NOT IN
               (SELECT id FROM exemple_ia ORDER BY id DESC LIMIT ?1)",
            params![EXEMPLES_GARDES],
        )?;
        Ok(())
    }

    /// Les `nombre` exemples les plus récents, du plus récent au plus ancien.
    pub fn exemples_ia(&self, nombre: usize) -> ResultatStockage<Vec<String>> {
        let mut requete = self
            .connexion
            .prepare("SELECT ticket FROM exemple_ia ORDER BY id DESC LIMIT ?1")?;
        let lignes = requete.query_map(params![nombre as i64], |r| r.get(0))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use crate::Fichier;

    #[test]
    fn exemples_recents_d_abord_et_limites() {
        let mut f = Fichier::en_memoire().unwrap();
        assert!(f.exemples_ia(5).unwrap().is_empty());
        for i in 0..60 {
            f.ajouter_exemple_ia(&format!("{{\"n\":{i}}}")).unwrap();
        }
        let n: i64 = f
            .connexion
            .query_row("SELECT COUNT(*) FROM exemple_ia", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, super::EXEMPLES_GARDES);
        assert_eq!(f.exemples_ia(2).unwrap(), vec!["{\"n\":59}", "{\"n\":58}"]);
    }
}

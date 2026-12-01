//! Abonnements écartés par l'utilisateur (étape 3, tâche 3.5). La détection est dans
//! `pointo_core::abonnement` ; ici seulement la liste des propositions écartées, gardée dans
//! la table `parametre` (clé `abonnements_ecartes`, une clé « compte:tiers » par ligne).

use std::collections::HashSet;

use rusqlite::OptionalExtension;

use crate::{Fichier, ResultatStockage};

const CLE: &str = "abonnements_ecartes";

impl Fichier {
    /// Clés « compte:tiers » des abonnements que l'utilisateur ne veut plus voir proposés.
    pub fn abonnements_ecartes(&self) -> ResultatStockage<HashSet<String>> {
        let valeur: Option<String> = self
            .connexion
            .query_row("SELECT valeur FROM parametre WHERE cle = ?1", [CLE], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(valeur
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_owned)
            .collect())
    }

    fn ecrire_ecartes(&mut self, cles: &HashSet<String>) -> ResultatStockage<()> {
        self.ecrire()?;
        let mut triees: Vec<&String> = cles.iter().collect();
        triees.sort();
        let valeur = triees
            .into_iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n");
        self.connexion.execute(
            "INSERT INTO parametre (cle, valeur) VALUES (?1, ?2)
             ON CONFLICT(cle) DO UPDATE SET valeur = excluded.valeur",
            [CLE, valeur.as_str()],
        )?;
        Ok(())
    }

    /// N'affiche plus la proposition d'abonnement `cle`.
    pub fn ecarter_abonnement(&mut self, cle: &str) -> ResultatStockage<()> {
        let mut cles = self.abonnements_ecartes()?;
        cles.insert(cle.trim().to_owned());
        self.ecrire_ecartes(&cles)
    }

    /// Propose de nouveau tous les abonnements écartés.
    pub fn retablir_abonnements_ecartes(&mut self) -> ResultatStockage<()> {
        self.ecrire_ecartes(&HashSet::new())
    }
}

#[cfg(test)]
mod tests {
    use crate::Fichier;

    #[test]
    fn ecarter_puis_retablir() {
        let mut f = Fichier::en_memoire().unwrap();
        assert!(f.abonnements_ecartes().unwrap().is_empty());
        f.ecarter_abonnement("1:4").unwrap();
        f.ecarter_abonnement("2:9").unwrap();
        f.ecarter_abonnement("1:4").unwrap();
        let e = f.abonnements_ecartes().unwrap();
        assert_eq!(e.len(), 2);
        assert!(e.contains("2:9"));
        f.retablir_abonnements_ecartes().unwrap();
        assert!(f.abonnements_ecartes().unwrap().is_empty());
    }
}

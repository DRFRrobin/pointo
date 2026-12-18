//! Propositions écartées par l'utilisateur : abonnements détectés (tâche 3.5) et alertes
//! d'anomalies (tâche 3.6). Les calculs sont dans `pointo_core` ; ici seulement les listes de
//! clés écartées, gardées dans la table `parametre` (une clé par ligne).

use std::collections::HashSet;

use rusqlite::OptionalExtension;

use crate::{Fichier, ResultatStockage};

const ABONNEMENTS: &str = "abonnements_ecartes";
const ANOMALIES: &str = "anomalies_ecartees";

impl Fichier {
    fn ensemble(&self, parametre: &str) -> ResultatStockage<HashSet<String>> {
        let valeur: Option<String> = self
            .connexion
            .query_row(
                "SELECT valeur FROM parametre WHERE cle = ?1",
                [parametre],
                |r| r.get(0),
            )
            .optional()?;
        Ok(valeur
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_owned)
            .collect())
    }

    fn ecrire_ensemble(&mut self, parametre: &str, cles: &HashSet<String>) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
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
            [parametre, valeur.as_str()],
        )?;
        Ok(())
    }

    fn ajouter_a(&mut self, parametre: &str, cle: &str) -> ResultatStockage<()> {
        let mut cles = self.ensemble(parametre)?;
        cles.insert(cle.trim().to_owned());
        self.ecrire_ensemble(parametre, &cles)
    }

    /// Clés « compte:tiers » des abonnements que l'utilisateur ne veut plus voir proposés.
    pub fn abonnements_ecartes(&self) -> ResultatStockage<HashSet<String>> {
        self.ensemble(ABONNEMENTS)
    }

    /// N'affiche plus la proposition d'abonnement `cle`.
    pub fn ecarter_abonnement(&mut self, cle: &str) -> ResultatStockage<()> {
        self.ajouter_a(ABONNEMENTS, cle)
    }

    /// Propose de nouveau tous les abonnements écartés.
    pub fn retablir_abonnements_ecartes(&mut self) -> ResultatStockage<()> {
        self.ecrire_ensemble(ABONNEMENTS, &HashSet::new())
    }

    /// Clés des alertes d'anomalies que l'utilisateur a écartées.
    pub fn anomalies_ecartees(&self) -> ResultatStockage<HashSet<String>> {
        self.ensemble(ANOMALIES)
    }

    /// N'affiche plus l'alerte d'anomalie `cle`.
    pub fn ecarter_anomalie(&mut self, cle: &str) -> ResultatStockage<()> {
        self.ajouter_a(ANOMALIES, cle)
    }

    /// Affiche de nouveau toutes les alertes écartées.
    pub fn retablir_anomalies_ecartees(&mut self) -> ResultatStockage<()> {
        self.ecrire_ensemble(ANOMALIES, &HashSet::new())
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

    #[test]
    fn anomalies_ecartees_separees_des_abonnements() {
        let mut f = Fichier::en_memoire().unwrap();
        f.ecarter_anomalie("montant:5").unwrap();
        f.ecarter_abonnement("1:4").unwrap();
        assert_eq!(
            f.anomalies_ecartees()
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["montant:5"]
        );
        f.retablir_anomalies_ecartees().unwrap();
        assert!(f.anomalies_ecartees().unwrap().is_empty());
        assert_eq!(f.abonnements_ecartes().unwrap().len(), 1);
    }
}

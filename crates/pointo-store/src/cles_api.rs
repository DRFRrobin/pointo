//! Clés d'API des fournisseurs d'IA, rangées dans le fichier de comptes (table `cle_api`,
//! migration 0015) : elles suivent le fichier et sont chiffrées avec lui s'il est protégé.
//!
//! Ces écritures restent hors de « annuler / rétablir » (la clé ne doit jamais être recopiée
//! dans le journal d'annulation) et la table est exclue de l'export complet.

use rusqlite::OptionalExtension;

use crate::{Fichier, ResultatStockage};

impl Fichier {
    /// Clé d'API enregistrée sous `nom` (`cle-api-claude`, `cle-api-gemini`…).
    pub fn cle_api(&self, nom: &str) -> ResultatStockage<Option<String>> {
        Ok(self
            .connexion
            .query_row("SELECT valeur FROM cle_api WHERE nom = ?1", [nom], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Noms des clés d'API enregistrées (jamais leur valeur).
    pub fn noms_cles_api(&self) -> ResultatStockage<Vec<String>> {
        let mut req = self
            .connexion
            .prepare("SELECT nom FROM cle_api ORDER BY nom")?;
        let noms = req.query_map([], |r| r.get(0))?;
        Ok(noms.collect::<Result<_, _>>()?)
    }

    /// Enregistre la clé `nom`, ou l'efface avec `None` (ou une clé vide).
    pub fn ecrire_cle_api(&mut self, nom: &str, valeur: Option<&str>) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
        match valeur.map(str::trim).filter(|v| !v.is_empty()) {
            Some(v) => self.connexion.execute(
                "INSERT INTO cle_api (nom, valeur) VALUES (?1, ?2)
                 ON CONFLICT (nom) DO UPDATE SET valeur = excluded.valeur",
                [nom, v],
            )?,
            None => self
                .connexion
                .execute("DELETE FROM cle_api WHERE nom = ?1", [nom])?,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::Fichier;

    #[test]
    fn enregistrer_lire_remplacer_effacer() {
        let mut f = Fichier::en_memoire().unwrap();
        assert_eq!(f.cle_api("cle-api-gemini").unwrap(), None);
        f.ecrire_cle_api("cle-api-gemini", Some("  AIza-1  "))
            .unwrap();
        f.ecrire_cle_api("cle-api-claude", Some("sk-ant-2"))
            .unwrap();
        assert_eq!(
            f.cle_api("cle-api-gemini").unwrap().as_deref(),
            Some("AIza-1")
        );
        f.ecrire_cle_api("cle-api-gemini", Some("AIza-3")).unwrap();
        assert_eq!(
            f.cle_api("cle-api-gemini").unwrap().as_deref(),
            Some("AIza-3")
        );
        assert_eq!(
            f.noms_cles_api().unwrap(),
            ["cle-api-claude", "cle-api-gemini"]
        );
        f.ecrire_cle_api("cle-api-gemini", Some("   ")).unwrap();
        f.ecrire_cle_api("cle-api-claude", None).unwrap();
        assert!(f.noms_cles_api().unwrap().is_empty());
    }

    #[test]
    fn jamais_dans_annuler_ni_dans_l_export() {
        let mut f = Fichier::en_memoire().unwrap();
        f.ecrire_cle_api("cle-api-groq", Some("gsk_secret_123"))
            .unwrap();
        let journal: i64 = f
            .connexion
            .query_row(
                "SELECT count(*) FROM annuler_journal WHERE sql LIKE '%gsk_secret%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(journal, 0);
        assert!(!f.peut_annuler().unwrap_or(false));
        let tables = f.tables_pour_export().unwrap();
        assert!(tables.iter().all(|t| t.nom != "cle_api"));
        let archive = f.exporter_archive().unwrap();
        assert!(!archive
            .windows(b"gsk_secret".len())
            .any(|w| w == b"gsk_secret"));
    }

    #[test]
    fn chiffree_avec_le_fichier_protege() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Comptes.pointo");
        {
            let mut f = Fichier::creer_avec_mot_de_passe(&chemin, Some("phrase")).unwrap();
            f.ecrire_cle_api("cle-api-claude", Some("sk-ant-secret-456"))
                .unwrap();
        }
        let octets = std::fs::read(&chemin).unwrap();
        assert!(!octets
            .windows(b"sk-ant-secret".len())
            .any(|w| w == b"sk-ant-secret"));
        let f = Fichier::ouvrir_avec_mot_de_passe(&chemin, Some("phrase")).unwrap();
        assert_eq!(
            f.cle_api("cle-api-claude").unwrap().as_deref(),
            Some("sk-ant-secret-456")
        );
    }
}

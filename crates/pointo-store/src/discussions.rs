//! Discussions avec l'assistant (onglet « Questions ») : chacune est enregistrée dans le fichier
//! de comptes ouvert (table `discussion`, migration 0013), pour être rouverte, renommée ou
//! supprimée. Le contenu (conversation du modèle, messages affichés) est du JSON que l'application
//! lit et écrit ; ce module ne fait que le ranger.
//!
//! Ces écritures restent hors de « annuler / rétablir » : enregistrer une réponse ne doit ni
//! former un Ctrl+Z ni effacer ce qui pouvait être rétabli.

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Longueur maximale d'un titre de discussion, en caractères.
pub const TITRE_MAX: usize = 80;

/// Une discussion dans la liste (sans son contenu).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResumeDiscussion {
    pub id: i64,
    pub titre: String,
    pub cree_le: String,
    pub modifie_le: String,
}

/// Une discussion complète : `historique` et `messages` sont du JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Discussion {
    pub id: i64,
    pub titre: String,
    pub cree_le: String,
    pub modifie_le: String,
    pub historique: String,
    pub messages: String,
}

/// Titre nettoyé : une ligne, sans espaces superflus, coupé à [`TITRE_MAX`] caractères.
pub fn nettoyer_titre(titre: &str) -> String {
    let une_ligne = titre.split_whitespace().collect::<Vec<_>>().join(" ");
    if une_ligne.chars().count() <= TITRE_MAX {
        return une_ligne;
    }
    let coupe: String = une_ligne.chars().take(TITRE_MAX - 1).collect();
    format!("{}…", coupe.trim_end())
}

impl Fichier {
    /// Les discussions, la plus récemment modifiée d'abord.
    pub fn lister_discussions(&self) -> ResultatStockage<Vec<ResumeDiscussion>> {
        let mut req = self.connexion.prepare(
            "SELECT id, titre, cree_le, modifie_le FROM discussion
             ORDER BY modifie_le DESC, id DESC",
        )?;
        let lignes = req.query_map([], |r| {
            Ok(ResumeDiscussion {
                id: r.get(0)?,
                titre: r.get(1)?,
                cree_le: r.get(2)?,
                modifie_le: r.get(3)?,
            })
        })?;
        Ok(lignes.collect::<Result<Vec<_>, _>>()?)
    }

    /// Crée une discussion vide ; renvoie son numéro.
    pub fn creer_discussion(&mut self, titre: &str) -> ResultatStockage<i64> {
        self.ecrire_hors_annulation()?;
        let titre = nettoyer_titre(titre);
        let titre = if titre.is_empty() {
            "Nouvelle discussion".to_owned()
        } else {
            titre
        };
        self.connexion
            .execute("INSERT INTO discussion (titre) VALUES (?1)", [titre])?;
        Ok(self.connexion.last_insert_rowid())
    }

    pub fn obtenir_discussion(&self, id: i64) -> ResultatStockage<Discussion> {
        self.connexion
            .query_row(
                "SELECT id, titre, cree_le, modifie_le, historique, messages
                 FROM discussion WHERE id = ?1",
                [id],
                |r| {
                    Ok(Discussion {
                        id: r.get(0)?,
                        titre: r.get(1)?,
                        cree_le: r.get(2)?,
                        modifie_le: r.get(3)?,
                        historique: r.get(4)?,
                        messages: r.get(5)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("discussion {id}")))
    }

    /// Enregistre le contenu d'une discussion (JSON) et la date de modification.
    pub fn enregistrer_discussion(
        &mut self,
        id: i64,
        historique: &str,
        messages: &str,
    ) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
        for (nom, json) in [("historique", historique), ("messages", messages)] {
            serde_json::from_str::<serde_json::Value>(json).map_err(|e| {
                ErreurStockage::DonneeInvalide(format!("discussion, {nom} illisible : {e}"))
            })?;
        }
        let n = self.connexion.execute(
            "UPDATE discussion SET historique = ?2, messages = ?3,
                    modifie_le = datetime('now', 'localtime')
             WHERE id = ?1",
            params![id, historique, messages],
        )?;
        if n == 0 {
            return Err(ErreurStockage::Introuvable(format!("discussion {id}")));
        }
        Ok(())
    }

    pub fn renommer_discussion(&mut self, id: i64, titre: &str) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
        let titre = nettoyer_titre(titre);
        if titre.is_empty() {
            return Err(ErreurStockage::DonneeInvalide(
                "le titre de la discussion est vide".into(),
            ));
        }
        let n = self.connexion.execute(
            "UPDATE discussion SET titre = ?2 WHERE id = ?1",
            params![id, titre],
        )?;
        if n == 0 {
            return Err(ErreurStockage::Introuvable(format!("discussion {id}")));
        }
        Ok(())
    }

    /// Supprime une discussion (les modifications faites par l'assistant restent).
    pub fn supprimer_discussion(&mut self, id: i64) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
        self.connexion
            .execute("DELETE FROM discussion WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creer_lister_enregistrer_renommer_supprimer() {
        let mut f = Fichier::en_memoire().unwrap();
        assert!(f.lister_discussions().unwrap().is_empty());
        let a = f.creer_discussion("  Restaurants\n cette année ").unwrap();
        let b = f.creer_discussion("").unwrap();
        let liste = f.lister_discussions().unwrap();
        assert_eq!(liste.len(), 2);
        assert_eq!(
            f.obtenir_discussion(a).unwrap().titre,
            "Restaurants cette année"
        );
        assert_eq!(
            f.obtenir_discussion(b).unwrap().titre,
            "Nouvelle discussion"
        );
        assert_eq!(f.obtenir_discussion(b).unwrap().messages, "[]");

        f.enregistrer_discussion(a, r#"[{"type":"question","texte":"x"}]"#, r#"[{"x":1}]"#)
            .unwrap();
        let d = f.obtenir_discussion(a).unwrap();
        assert!(d.historique.contains("question"));
        assert_eq!(d.messages, r#"[{"x":1}]"#);
        assert!(f.enregistrer_discussion(a, "pas du json", "[]").is_err());
        assert!(f.enregistrer_discussion(999, "[]", "[]").is_err());

        f.renommer_discussion(b, "Tickets de novembre").unwrap();
        assert_eq!(
            f.obtenir_discussion(b).unwrap().titre,
            "Tickets de novembre"
        );
        assert!(f.renommer_discussion(b, "   ").is_err());

        f.supprimer_discussion(a).unwrap();
        assert!(f.obtenir_discussion(a).is_err());
        assert_eq!(f.lister_discussions().unwrap().len(), 1);
    }

    #[test]
    fn hors_annuler_retablir() {
        let mut f = Fichier::en_memoire().unwrap();
        // Une commande annulée, donc rétablissable…
        f.creer_categorie(None, "Essai", pointo_core::NatureCategorie::Depense)
            .unwrap();
        assert!(f.annuler().unwrap());
        assert!(f.peut_refaire().unwrap());
        // … le reste après l'enregistrement d'une discussion, qui ne s'annule pas.
        let id = f.creer_discussion("Question").unwrap();
        f.enregistrer_discussion(id, "[]", "[]").unwrap();
        assert!(f.peut_refaire().unwrap());
        assert!(f.refaire().unwrap());
        assert!(f.annuler().unwrap());
        assert!(f.obtenir_discussion(id).is_ok());
    }

    #[test]
    fn titre_long_coupe() {
        let t = nettoyer_titre(&"a".repeat(200));
        assert_eq!(t.chars().count(), TITRE_MAX);
        assert!(t.ends_with('…'));
    }
}

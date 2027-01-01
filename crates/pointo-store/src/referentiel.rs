//! Catégories (F-18), tiers (F-14) et règles d'affectation (F-20).

use std::collections::{HashMap, HashSet};

use pointo_core::regle::{premiere_regle, Regle, Sujet};
use pointo_core::tiers::{regrouper_tiers, EmploiTiers, TiersPropose};
use pointo_core::{
    CategorieId, CompteId, Montant, MoyenPaiement, NatureCategorie, RegleId, Tiers, TiersId,
};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::conversion::{depuis_texte, vers_texte};
use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Proposition de saisie semi-automatique (F-14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SuggestionTiers {
    pub tiers: Tiers,
    /// Catégorie de la dernière opération avec ce tiers (à défaut, sa catégorie par défaut).
    pub derniere_categorie: Option<CategorieId>,
    pub dernier_montant: Option<Montant>,
    pub dernier_moyen: Option<MoyenPaiement>,
}

/// Emploi d'un tiers dans le fichier : combien d'opérations, et la dernière.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsageTiers {
    pub operations: u32,
    /// Date de la dernière opération (AAAA-MM-JJ).
    pub derniere_date: String,
    /// Catégorie de la dernière opération catégorisée avec ce tiers.
    pub derniere_categorie: Option<CategorieId>,
}

/// Dernière opération connue d'un tiers, pour préremplir la saisie.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DerniereSaisie {
    pub categorie: Option<CategorieId>,
    pub montant: Option<Montant>,
    pub moyen: Option<MoyenPaiement>,
}

/// Résultat de l'application des règles à un libellé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Affectation {
    pub categorie: Option<CategorieId>,
    pub tiers: Option<TiersId>,
}

impl Fichier {
    // --- Catégories ----------------------------------------------------------------------

    /// Crée une catégorie (ou, avec `parent`, une sous-catégorie : deux niveaux au plus).
    pub fn creer_categorie(
        &mut self,
        parent: Option<CategorieId>,
        nom: &str,
        nature: NatureCategorie,
    ) -> ResultatStockage<CategorieId> {
        self.ecrire()?;
        let nom = nom.trim();
        if nom.is_empty() {
            return Err(ErreurStockage::DonneeInvalide(
                "le nom de la catégorie est vide".into(),
            ));
        }
        let nature = match parent {
            Some(p) => {
                let (grand_parent, nature_parent): (Option<i64>, String) = self
                    .connexion
                    .query_row(
                        "SELECT parent_id, nature FROM categorie WHERE id = ?1",
                        [p.0],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?
                    .ok_or_else(|| ErreurStockage::Introuvable(format!("catégorie {p}")))?;
                if grand_parent.is_some() {
                    return Err(ErreurStockage::DonneeInvalide(
                        "les catégories n'ont que deux niveaux".into(),
                    ));
                }
                depuis_texte(&nature_parent)?
            }
            None => nature,
        };
        self.connexion.execute(
            "INSERT INTO categorie (parent_id, nom, nature) VALUES (?1, ?2, ?3)",
            params![parent.map(|p| p.0), nom, vers_texte(&nature)?],
        )?;
        Ok(CategorieId(self.connexion.last_insert_rowid()))
    }

    pub fn renommer_categorie(&mut self, id: CategorieId, nom: &str) -> ResultatStockage<()> {
        self.ecrire()?;
        let n = self.connexion.execute(
            "UPDATE categorie SET nom = ?2 WHERE id = ?1",
            params![id.0, nom.trim()],
        )?;
        if n == 0 {
            return Err(ErreurStockage::Introuvable(format!("catégorie {id}")));
        }
        Ok(())
    }

    /// Fusionne `source` dans `cible` : opérations, lignes de ventilation, règles, tiers et
    /// sous-catégories basculent, ainsi que le budget, puis `source` disparaît (F-18).
    pub fn fusionner_categories(
        &mut self,
        source: CategorieId,
        cible: CategorieId,
    ) -> ResultatStockage<()> {
        if source == cible {
            return Err(ErreurStockage::DonneeInvalide(
                "choisissez deux catégories différentes".into(),
            ));
        }
        // Un seul Ctrl+Z, et tout ou rien, sous-catégories homonymes comprises.
        self.en_un_lot(|f| f.fusionner_categories_dans_lot(source, cible))
    }

    fn fusionner_categories_dans_lot(
        &mut self,
        source: CategorieId,
        cible: CategorieId,
    ) -> ResultatStockage<()> {
        self.ecrire()?;
        // Sous-catégories de même nom des deux côtés (« Supermarché » sous « Alimentation » et
        // sous « Courses ») : fusionnées d'abord, sinon l'unicité (parent, nom) bloquerait.
        let homonymes: Vec<(i64, i64)> = {
            let mut req = self.connexion.prepare(
                "SELECT s.id, c.id FROM categorie s JOIN categorie c
                   ON c.parent_id = ?2 AND c.nom = s.nom
                 WHERE s.parent_id = ?1",
            )?;
            let lignes = req.query_map([source.0, cible.0], |r| Ok((r.get(0)?, r.get(1)?)))?;
            lignes.collect::<Result<_, _>>()?
        };
        for (s, c) in homonymes {
            self.fusionner_categories_dans_lot(CategorieId(s), CategorieId(c))?;
        }
        let tx = self.connexion.savepoint()?;
        let parent_cible: Option<i64> = tx
            .query_row(
                "SELECT parent_id FROM categorie WHERE id = ?1",
                [cible.0],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("catégorie {cible}")))?;
        let enfants: i64 = tx.query_row(
            "SELECT COUNT(*) FROM categorie WHERE parent_id = ?1",
            [source.0],
            |r| r.get(0),
        )?;
        if enfants > 0 && parent_cible.is_some() {
            return Err(ErreurStockage::DonneeInvalide(
                "la catégorie à fusionner a des sous-catégories : fusionnez-la dans une catégorie de premier niveau".into(),
            ));
        }
        if parent_cible == Some(source.0) {
            return Err(ErreurStockage::DonneeInvalide(
                "on ne peut pas fusionner une catégorie dans sa propre sous-catégorie".into(),
            ));
        }
        for (table, colonne) in [
            ("operation", "categorie_id"),
            ("ligne_ventilation", "categorie_id"),
            ("regle", "categorie"),
            ("tiers", "categorie_par_defaut"),
            ("echeance", "categorie_id"),
            ("brouillon", "categorie_id"),
            ("categorie", "parent_id"),
        ] {
            tx.execute(
                &format!("UPDATE {table} SET {colonne} = ?2 WHERE {colonne} = ?1"),
                [source.0, cible.0],
            )?;
        }
        // Parts de ventilation des brouillons « À valider » (JSON) : sinon elles désignent une
        // catégorie disparue et le brouillon ne se valide plus.
        tx.execute(
            "UPDATE brouillon SET ventilation = (
                 SELECT json_group_array(
                     CASE WHEN json_extract(value, '$.categorie_id') = ?1
                          THEN json_set(value, '$.categorie_id', ?2) ELSE json(value) END)
                 FROM json_each(brouillon.ventilation))
             WHERE EXISTS (SELECT 1 FROM json_each(brouillon.ventilation)
                           WHERE json_extract(value, '$.categorie_id') = ?1)",
            [source.0, cible.0],
        )?;
        // Budgets (étape 3) : la cible garde le sien, sinon reprend celui de la source.
        tx.execute(
            "UPDATE OR IGNORE budget SET categorie_id = ?2 WHERE categorie_id = ?1",
            [source.0, cible.0],
        )?;
        tx.execute("DELETE FROM budget WHERE categorie_id = ?1", [source.0])?;
        tx.execute("DELETE FROM categorie WHERE id = ?1", [source.0])?;
        tx.commit()?;
        Ok(())
    }

    /// Supprime une catégorie inutilisée.
    pub fn supprimer_categorie(&mut self, id: CategorieId) -> ResultatStockage<()> {
        self.ecrire()?;
        let utilisations: i64 = self.connexion.query_row(
            // Toutes les références, pour un message clair au lieu d'une erreur SQLite brute.
            "SELECT (SELECT COUNT(*) FROM operation WHERE categorie_id = ?1)
                  + (SELECT COUNT(*) FROM ligne_ventilation WHERE categorie_id = ?1)
                  + (SELECT COUNT(*) FROM categorie WHERE parent_id = ?1)
                  + (SELECT COUNT(*) FROM regle WHERE categorie = ?1)
                  + (SELECT COUNT(*) FROM tiers WHERE categorie_par_defaut = ?1)
                  + (SELECT COUNT(*) FROM echeance WHERE categorie_id = ?1)
                  + (SELECT COUNT(*) FROM brouillon WHERE categorie_id = ?1)",
            [id.0],
            |r| r.get(0),
        )?;
        if utilisations > 0 {
            return Err(ErreurStockage::DonneeInvalide(
                "cette catégorie est utilisée (opérations, règles, tiers, échéances ou \
                 brouillons) : fusionnez-la dans une autre"
                    .into(),
            ));
        }
        self.connexion
            .execute("DELETE FROM categorie WHERE id = ?1", [id.0])?;
        Ok(())
    }

    /// « Parent : Enfant » pour chaque catégorie.
    pub fn libelles_categories(&self) -> ResultatStockage<HashMap<i64, String>> {
        let cats = self.lister_categories()?;
        let noms: HashMap<i64, &str> = cats.iter().map(|c| (c.id.0, c.nom.as_str())).collect();
        Ok(cats
            .iter()
            .map(|c| {
                let libelle = match c.parent_id.and_then(|p| noms.get(&p.0)) {
                    Some(p) => format!("{p} : {}", c.nom),
                    None => c.nom.clone(),
                };
                (c.id.0, libelle)
            })
            .collect())
    }

    /// Nombre d'opérations (ou lignes de ventilation) par catégorie, pour l'écran Catégories.
    pub fn usages_categories(&self) -> ResultatStockage<HashMap<i64, i64>> {
        let mut req = self.connexion.prepare(
            "SELECT categorie_id, COUNT(*) FROM (
                 SELECT categorie_id FROM operation WHERE categorie_id IS NOT NULL
                 UNION ALL SELECT categorie_id FROM ligne_ventilation
                           WHERE categorie_id IS NOT NULL)
             GROUP BY categorie_id",
        )?;
        let lignes = req.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    // --- Tiers ---------------------------------------------------------------------------

    pub fn lister_tiers(&self) -> ResultatStockage<Vec<Tiers>> {
        let mut libelles: HashMap<i64, Vec<String>> = HashMap::new();
        let mut req = self
            .connexion
            .prepare("SELECT tiers_id, libelle FROM tiers_libelle ORDER BY libelle")?;
        for l in req.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (t, l) = l?;
            libelles.entry(t).or_default().push(l);
        }
        let mut req = self.connexion.prepare(
            "SELECT id, nom, categorie_par_defaut, beneficiaire FROM tiers ORDER BY nom COLLATE NOCASE",
        )?;
        let lignes = req.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?;
        let mut tiers = Vec::new();
        for l in lignes {
            let (id, nom, cat, beneficiaire) = l?;
            tiers.push(Tiers {
                id: TiersId(id),
                nom,
                categorie_par_defaut: cat.map(CategorieId),
                libelles_bancaires: libelles.remove(&id).unwrap_or_default(),
                beneficiaire,
            });
        }
        Ok(tiers)
    }

    /// Retrouve un tiers par son nom (sans tenir compte de la casse) ou le crée « à la volée ».
    pub fn tiers_ou_creer(&mut self, nom: &str) -> ResultatStockage<TiersId> {
        self.ecrire()?;
        let nom = nom.trim();
        if nom.is_empty() {
            return Err(ErreurStockage::DonneeInvalide(
                "le nom du tiers est vide".into(),
            ));
        }
        if let Some(id) = self
            .connexion
            .query_row(
                "SELECT id FROM tiers WHERE nom = ?1 COLLATE NOCASE",
                [nom],
                |r| r.get(0),
            )
            .optional()?
        {
            return Ok(TiersId(id));
        }
        self.connexion
            .execute("INSERT INTO tiers (nom) VALUES (?1)", [nom])?;
        Ok(TiersId(self.connexion.last_insert_rowid()))
    }

    pub fn renommer_tiers(&mut self, id: TiersId, nom: &str) -> ResultatStockage<()> {
        self.ecrire()?;
        if nom.trim().is_empty() {
            return Err(ErreurStockage::DonneeInvalide(
                "le nom du tiers est vide".into(),
            ));
        }
        let homonyme: Option<i64> = self
            .connexion
            .query_row(
                "SELECT id FROM tiers WHERE nom = ?1 COLLATE NOCASE AND id <> ?2",
                params![nom.trim(), id.0],
                |r| r.get(0),
            )
            .optional()?;
        if homonyme.is_some() {
            return Err(ErreurStockage::DonneeInvalide(format!(
                "un tiers s'appelle déjà « {} » : fusionnez plutôt les deux tiers",
                nom.trim()
            )));
        }
        self.connexion.execute(
            "UPDATE tiers SET nom = ?2 WHERE id = ?1",
            params![id.0, nom.trim()],
        )?;
        Ok(())
    }

    pub fn definir_categorie_du_tiers(
        &mut self,
        id: TiersId,
        categorie: Option<CategorieId>,
    ) -> ResultatStockage<()> {
        self.ecrire()?;
        self.connexion.execute(
            "UPDATE tiers SET categorie_par_defaut = ?2 WHERE id = ?1",
            params![id.0, categorie.map(|c| c.0)],
        )?;
        Ok(())
    }

    /// Range (ou retire) un tiers parmi les bénéficiaires de virements externes.
    pub fn definir_beneficiaire(&mut self, id: TiersId, oui: bool) -> ResultatStockage<()> {
        self.ecrire()?;
        let existe: bool = self.connexion.query_row(
            "SELECT EXISTS (SELECT 1 FROM tiers WHERE id = ?1)",
            [id.0],
            |r| r.get(0),
        )?;
        if !existe {
            return Err(ErreurStockage::Introuvable(format!("tiers {}", id.0)));
        }
        // Déjà dans cet état : aucune écriture, donc rien de plus à annuler.
        self.connexion.execute(
            "UPDATE tiers SET beneficiaire = ?2 WHERE id = ?1 AND beneficiaire <> ?2",
            params![id.0, oui],
        )?;
        Ok(())
    }

    /// Crée un bénéficiaire ; un tiers qui porte déjà ce nom le devient.
    pub fn creer_beneficiaire(&mut self, nom: &str) -> ResultatStockage<TiersId> {
        self.en_un_lot(|f| {
            let id = f.tiers_ou_creer(nom)?;
            f.definir_beneficiaire(id, true)?;
            Ok(id)
        })
    }

    /// Tiers rangés parmi les bénéficiaires.
    pub fn beneficiaires(&self) -> ResultatStockage<HashSet<TiersId>> {
        let mut req = self
            .connexion
            .prepare("SELECT id FROM tiers WHERE beneficiaire = 1")?;
        let lignes = req.query_map([], |r| r.get(0).map(TiersId))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Fusionne le tiers `source` dans `cible` (« CARREFOUR MKT 123 » dans « Carrefour ») :
    /// opérations, échéances, règles et libellés bancaires basculent, puis `source` disparaît.
    /// La catégorie par défaut de la cible est gardée, ou reprise de la source si elle n'en a pas.
    /// La cible devient bénéficiaire si l'un des deux l'était.
    pub fn fusionner_tiers(&mut self, source: TiersId, cible: TiersId) -> ResultatStockage<()> {
        self.ecrire()?;
        if source == cible {
            return Err(ErreurStockage::DonneeInvalide(
                "choisissez deux tiers différents".into(),
            ));
        }
        let tx = self.connexion.savepoint()?;
        let categorie_source: Option<i64> = tx
            .query_row(
                "SELECT categorie_par_defaut FROM tiers WHERE id = ?1",
                [source.0],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("tiers {}", source.0)))?;
        tx.query_row("SELECT id FROM tiers WHERE id = ?1", [cible.0], |r| {
            r.get::<_, i64>(0)
        })
        .optional()?
        .ok_or_else(|| ErreurStockage::Introuvable(format!("tiers {}", cible.0)))?;
        for (table, colonne) in [
            ("operation", "tiers_id"),
            ("echeance", "tiers_id"),
            ("regle", "tiers"),
        ] {
            tx.execute(
                &format!("UPDATE {table} SET {colonne} = ?2 WHERE {colonne} = ?1"),
                [source.0, cible.0],
            )?;
        }
        tx.execute(
            "INSERT OR IGNORE INTO tiers_libelle (tiers_id, libelle)
             SELECT ?2, libelle FROM tiers_libelle WHERE tiers_id = ?1",
            [source.0, cible.0],
        )?;
        tx.execute("DELETE FROM tiers_libelle WHERE tiers_id = ?1", [source.0])?;
        tx.execute(
            "UPDATE tiers SET beneficiaire = 1 WHERE id = ?2 AND beneficiaire = 0
               AND EXISTS (SELECT 1 FROM tiers WHERE id = ?1 AND beneficiaire = 1)",
            [source.0, cible.0],
        )?;
        if let Some(c) = categorie_source {
            tx.execute(
                "UPDATE tiers SET categorie_par_defaut = ?2
                 WHERE id = ?1 AND categorie_par_defaut IS NULL",
                [cible.0, c],
            )?;
        }
        tx.execute("DELETE FROM tiers WHERE id = ?1", [source.0])?;
        tx.commit()?;
        Ok(())
    }

    /// Supprime un tiers qui n'est plus utilisé par aucune opération ni échéance.
    pub fn supprimer_tiers(&mut self, id: TiersId) -> ResultatStockage<()> {
        self.ecrire()?;
        let utilisations: i64 = self.connexion.query_row(
            "SELECT (SELECT COUNT(*) FROM operation WHERE tiers_id = ?1)
                  + (SELECT COUNT(*) FROM echeance WHERE tiers_id = ?1)",
            [id.0],
            |r| r.get(0),
        )?;
        if utilisations > 0 {
            return Err(ErreurStockage::DonneeInvalide(
                "ce tiers est utilisé : fusionnez-le plutôt dans un autre".into(),
            ));
        }
        let tx = self.connexion.savepoint()?;
        tx.execute("UPDATE regle SET tiers = NULL WHERE tiers = ?1", [id.0])?;
        tx.execute("DELETE FROM tiers_libelle WHERE tiers_id = ?1", [id.0])?;
        tx.execute("DELETE FROM tiers WHERE id = ?1", [id.0])?;
        tx.commit()?;
        Ok(())
    }

    /// Nombre d'opérations par tiers, pour l'écran Catégories et tiers.
    pub fn usages_tiers(&self) -> ResultatStockage<HashMap<i64, i64>> {
        let mut req = self.connexion.prepare(
            "SELECT tiers_id, COUNT(*) FROM operation WHERE tiers_id IS NOT NULL GROUP BY tiers_id",
        )?;
        let lignes = req.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Mémorise qu'un libellé bancaire désigne ce tiers (reconnu ensuite à l'import).
    pub fn associer_libelle(&mut self, id: TiersId, libelle: &str) -> ResultatStockage<()> {
        self.ecrire()?;
        self.connexion.execute(
            "INSERT OR IGNORE INTO tiers_libelle (tiers_id, libelle) VALUES (?1, ?2)",
            params![id.0, libelle.trim()],
        )?;
        Ok(())
    }

    pub fn tiers_du_libelle(&self, libelle: &str) -> ResultatStockage<Option<TiersId>> {
        Ok(self
            .connexion
            .query_row(
                "SELECT tiers_id FROM tiers_libelle WHERE libelle = ?1 COLLATE NOCASE",
                [libelle.trim()],
                |r| r.get(0),
            )
            .optional()?
            .map(TiersId))
    }

    /// Saisie semi-automatique : « Carr » propose « Carrefour » avec sa dernière catégorie et
    /// son dernier montant (F-14).
    pub fn suggerer_tiers(&self, saisie: &str) -> ResultatStockage<Vec<SuggestionTiers>> {
        let tous = self.lister_tiers()?;
        let trouves: Vec<Tiers> = pointo_core::tiers::suggerer(&tous, saisie)
            .into_iter()
            .take(8)
            .cloned()
            .collect();
        let mut suggestions = Vec::new();
        for t in trouves {
            let derniere: Option<(Option<i64>, i64, Option<String>)> = self
                .connexion
                .query_row(
                    "SELECT categorie_id, montant, moyen_paiement FROM operation
                     WHERE tiers_id = ?1 ORDER BY date DESC, id DESC LIMIT 1",
                    [t.id.0],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            let (cat, montant, moyen) = match derniere {
                Some((c, m, mp)) => (
                    c.map(CategorieId).or(t.categorie_par_defaut),
                    Some(Montant::centimes(m)),
                    mp.as_deref().map(depuis_texte).transpose()?,
                ),
                None => (t.categorie_par_defaut, None, None),
            };
            suggestions.push(SuggestionTiers {
                tiers: t,
                derniere_categorie: cat,
                dernier_montant: montant,
                dernier_moyen: moyen,
            });
        }
        Ok(suggestions)
    }

    /// Emploi de chaque tiers (ceux sans opération n'y sont pas) : nombre d'opérations, date
    /// de la dernière et catégorie de la dernière opération catégorisée.
    pub fn emplois_tiers(&self) -> ResultatStockage<HashMap<TiersId, UsageTiers>> {
        let mut req = self.connexion.prepare(
            "SELECT o.tiers_id, COUNT(*), MAX(o.date),
                    (SELECT c.categorie_id FROM operation c
                     WHERE c.tiers_id = o.tiers_id AND c.categorie_id IS NOT NULL
                     ORDER BY c.date DESC, c.id DESC LIMIT 1)
             FROM operation o WHERE o.tiers_id IS NOT NULL GROUP BY o.tiers_id",
        )?;
        let lignes = req.query_map([], |r| {
            Ok((
                TiersId(r.get(0)?),
                UsageTiers {
                    operations: r.get(1)?,
                    derniere_date: r.get(2)?,
                    derniere_categorie: r.get::<_, Option<i64>>(3)?.map(CategorieId),
                },
            ))
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Tiers à proposer dans le champ Tiers d'un compte : ceux de ses opérations pointées
    /// d'abord, puis ceux de ses autres opérations, puis les tiers des autres comptes. Les
    /// écritures voisines (« Société Générale », « SOCIETE GENERALE ») ne font qu'une entrée.
    pub fn tiers_du_compte(
        &self,
        compte: CompteId,
    ) -> ResultatStockage<Vec<TiersPropose<DerniereSaisie>>> {
        let mut req = self.connexion.prepare(
            "WITH emplois AS (
                 SELECT tiers_id, COUNT(*) AS n, SUM(etat <> 'non_pointe') AS p
                 FROM operation WHERE compte_id = ?1 AND tiers_id IS NOT NULL GROUP BY tiers_id
             ),
             dernieres AS (
                 SELECT tiers_id, categorie_id, montant, moyen_paiement, date,
                        compte_id = ?1 AS ici,
                        ROW_NUMBER() OVER (
                            PARTITION BY tiers_id ORDER BY compte_id = ?1 DESC, date DESC, id DESC
                        ) AS rang
                 FROM operation WHERE tiers_id IS NOT NULL
             )
             SELECT t.id, t.nom, t.categorie_par_defaut, COALESCE(e.n, 0), COALESCE(e.p, 0),
                    d.rang IS NOT NULL, COALESCE(d.ici, 0), COALESCE(d.date, ''),
                    d.categorie_id, d.montant, d.moyen_paiement
             FROM tiers t
             LEFT JOIN emplois e ON e.tiers_id = t.id
             LEFT JOIN dernieres d ON d.tiers_id = t.id AND d.rang = 1",
        )?;
        type Ligne = (
            i64,
            String,
            Option<i64>,
            u32,
            u32,
            bool,
            bool,
            String,
            Option<i64>,
            Option<i64>,
            Option<String>,
        );
        let lignes = req.query_map([compte.0], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
            ))
        })?;
        let mut emplois = Vec::new();
        for l in lignes {
            let (id, nom, defaut, usages, pointees, connue, ici, date, cat, montant, moyen): Ligne =
                l?;
            let defaut = defaut.map(CategorieId);
            let derniere = if connue {
                DerniereSaisie {
                    categorie: cat.map(CategorieId).or(defaut),
                    montant: montant.map(Montant::centimes),
                    moyen: moyen.as_deref().map(depuis_texte).transpose()?,
                }
            } else {
                DerniereSaisie {
                    categorie: defaut,
                    montant: None,
                    moyen: None,
                }
            };
            emplois.push(EmploiTiers {
                tiers: Tiers {
                    id: TiersId(id),
                    nom,
                    categorie_par_defaut: defaut,
                    libelles_bancaires: Vec::new(),
                    beneficiaire: false,
                },
                usages,
                pointees,
                derniere: Some(derniere),
                recence: (ici, date),
            });
        }
        Ok(regrouper_tiers(emplois))
    }

    // --- Règles --------------------------------------------------------------------------

    pub fn lister_regles(&self) -> ResultatStockage<Vec<Regle>> {
        let mut req = self.connexion.prepare(
            "SELECT id, champ, operateur, valeur, categorie, tiers, priorite,
                    montant_min, montant_max, compte
             FROM regle ORDER BY priorite, id",
        )?;
        let lignes = req.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, i32>(6)?,
                (
                    r.get::<_, Option<i64>>(7)?,
                    r.get::<_, Option<i64>>(8)?,
                    r.get::<_, Option<i64>>(9)?,
                ),
            ))
        })?;
        let mut regles = Vec::new();
        for l in lignes {
            let (id, champ, operateur, valeur, cat, tiers, priorite, (min, max, compte)) = l?;
            regles.push(Regle {
                id: RegleId(id),
                champ: depuis_texte(&champ)?,
                operateur: depuis_texte(&operateur)?,
                valeur,
                categorie: cat.map(CategorieId),
                tiers: tiers.map(TiersId),
                priorite,
                montant_min: min.map(Montant::centimes),
                montant_max: max.map(Montant::centimes),
                compte: compte.map(CompteId),
            });
        }
        Ok(regles)
    }

    /// Crée une règle (l'identifiant fourni est ignoré).
    pub fn creer_regle(&mut self, regle: &Regle) -> ResultatStockage<RegleId> {
        self.ecrire()?;
        Self::verifier_regle(regle)?;
        self.connexion.execute(
            "INSERT INTO regle (champ, operateur, valeur, categorie, tiers, priorite,
                                montant_min, montant_max, compte)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                vers_texte(&regle.champ)?,
                vers_texte(&regle.operateur)?,
                regle.valeur.trim(),
                regle.categorie.map(|c| c.0),
                regle.tiers.map(|t| t.0),
                regle.priorite,
                regle.montant_min.map(Montant::en_centimes),
                regle.montant_max.map(Montant::en_centimes),
                regle.compte.map(|c| c.0)
            ],
        )?;
        Ok(RegleId(self.connexion.last_insert_rowid()))
    }

    pub fn modifier_regle(&mut self, regle: &Regle) -> ResultatStockage<()> {
        self.ecrire()?;
        Self::verifier_regle(regle)?;
        self.connexion.execute(
            "UPDATE regle SET champ=?2, operateur=?3, valeur=?4, categorie=?5, tiers=?6, priorite=?7,
                              montant_min=?8, montant_max=?9, compte=?10
             WHERE id = ?1",
            params![
                regle.id.0,
                vers_texte(&regle.champ)?,
                vers_texte(&regle.operateur)?,
                regle.valeur.trim(),
                regle.categorie.map(|c| c.0),
                regle.tiers.map(|t| t.0),
                regle.priorite,
                regle.montant_min.map(Montant::en_centimes),
                regle.montant_max.map(Montant::en_centimes),
                regle.compte.map(|c| c.0)
            ],
        )?;
        Ok(())
    }

    pub fn supprimer_regle(&mut self, id: RegleId) -> ResultatStockage<()> {
        self.ecrire()?;
        self.connexion
            .execute("DELETE FROM regle WHERE id = ?1", [id.0])?;
        Ok(())
    }

    fn verifier_regle(regle: &Regle) -> ResultatStockage<()> {
        if !regle.a_une_condition() {
            return Err(ErreurStockage::DonneeInvalide(
                "la règle n'a pas de condition : indiquez un texte, un montant ou un compte".into(),
            ));
        }
        if matches!((regle.montant_min, regle.montant_max), (Some(a), Some(b)) if a > b) {
            return Err(ErreurStockage::DonneeInvalide(
                "le montant minimum de la règle dépasse son maximum".into(),
            ));
        }
        if regle.categorie.is_none() && regle.tiers.is_none() {
            return Err(ErreurStockage::DonneeInvalide(
                "la règle doit choisir une catégorie ou un tiers".into(),
            ));
        }
        Ok(())
    }

    /// Première règle qui s'applique à cette opération (F-20).
    pub fn appliquer_regles(&self, sujet: &Sujet<'_>) -> ResultatStockage<Option<Affectation>> {
        let regles = self.lister_regles()?;
        Ok(premiere_regle(&regles, sujet).map(|r| Affectation {
            categorie: r.categorie,
            tiers: r.tiers,
        }))
    }
}

//! # pointo-store
//!
//! Le fichier de comptes `.pointo` est une base SQLite (cahier des charges § 2 et § 10).
//! Ce crate ouvre le fichier, applique les migrations, et traduit les tables en types de
//! `pointo-core`. Toute écriture se fait en transaction (§ 9, intégrité).
//!
//! À venir (voir `docs/PLAN_DE_DEVELOPPEMENT.md`) : verrou multi-PC (F-03), chiffrement
//! SQLCipher, sauvegardes horodatées, annuler / rétablir (F-02), journal (F-39).

mod conversion;
pub mod migrations;
pub mod sauvegarde;

use std::path::Path;

use pointo_core::date::Date;
use pointo_core::{
    Categorie, CategorieId, Compte, CompteId, Devise, Montant, NatureCategorie, Operation,
    OperationId,
};
use rusqlite::{params, Connection, OptionalExtension};

use crate::conversion::*;

/// Extension des fichiers de comptes.
pub const EXTENSION: &str = "pointo";

/// Erreurs d'accès au fichier.
#[derive(Debug, thiserror::Error)]
pub enum ErreurStockage {
    #[error("erreur SQLite : {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("donnée invalide dans le fichier : {0}")]
    DonneeInvalide(String),

    #[error("le fichier a été créé par une version plus récente de Pointo (format {trouve}, maximum géré {gere})")]
    FormatTropRecent { trouve: i64, gere: i64 },

    #[error("règle métier : {0}")]
    Metier(#[from] pointo_core::Erreur),

    #[error("erreur d'entrée / sortie : {0}")]
    Io(#[from] std::io::Error),
}

pub type ResultatStockage<T> = Result<T, ErreurStockage>;

/// Un fichier de comptes ouvert.
pub struct Fichier {
    connexion: Connection,
}

impl Fichier {
    /// Crée un nouveau fichier (ou ouvre un fichier existant) et le met au format courant.
    pub fn ouvrir(chemin: &Path) -> ResultatStockage<Self> {
        Self::preparer(Connection::open(chemin)?)
    }

    /// Fichier en mémoire, pour les tests et le fichier de démonstration.
    pub fn en_memoire() -> ResultatStockage<Self> {
        Self::preparer(Connection::open_in_memory()?)
    }

    fn preparer(connexion: Connection) -> ResultatStockage<Self> {
        connexion.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;",
        )?;
        let mut fichier = Fichier { connexion };
        let nouveau = migrations::version(&fichier.connexion)? == 0;
        migrations::appliquer(&mut fichier.connexion)?;
        if nouveau {
            fichier.inserer_categories_par_defaut()?;
        }
        Ok(fichier)
    }

    /// Version du format du fichier.
    pub fn version_format(&self) -> ResultatStockage<i64> {
        migrations::version(&self.connexion)
    }

    /// Contrôle d'intégrité SQLite à l'ouverture (§ 9).
    pub fn verifier_integrite(&self) -> ResultatStockage<bool> {
        let resultat: String = self
            .connexion
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        Ok(resultat == "ok")
    }

    // --- Comptes -------------------------------------------------------------------------

    /// Ajoute un compte ; l'identifiant fourni est ignoré et remplacé par celui de la base.
    pub fn creer_compte(&mut self, compte: &Compte) -> ResultatStockage<CompteId> {
        self.connexion.execute(
            "INSERT INTO compte (nom, type, banque, numero, devise, solde_ouverture, date_ouverture,
                                 taux_interet_pb, plafond, compte_lie, jour_prelevement, groupe,
                                 couleur, notes, ferme)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                compte.nom,
                vers_texte(&compte.type_compte)?,
                compte.banque,
                compte.numero,
                compte.devise.code(),
                compte.solde_ouverture.en_centimes(),
                compte.date_ouverture.to_string(),
                compte.taux_interet_pb,
                compte.plafond.map(Montant::en_centimes),
                compte.compte_lie.map(|c| c.0),
                compte.jour_prelevement,
                vers_texte(&compte.groupe)?,
                compte.couleur,
                compte.notes,
                compte.ferme,
            ],
        )?;
        Ok(CompteId(self.connexion.last_insert_rowid()))
    }

    pub fn lister_comptes(&self) -> ResultatStockage<Vec<Compte>> {
        let mut req = self.connexion.prepare(
            "SELECT id, nom, type, banque, numero, devise, solde_ouverture, date_ouverture,
                    taux_interet_pb, plafond, compte_lie, jour_prelevement, groupe, couleur,
                    notes, ferme
             FROM compte ORDER BY groupe, nom",
        )?;
        let lignes = req.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, Option<u32>>(8)?,
                r.get::<_, Option<i64>>(9)?,
                r.get::<_, Option<i64>>(10)?,
                r.get::<_, Option<u8>>(11)?,
                r.get::<_, String>(12)?,
                (
                    r.get::<_, Option<String>>(13)?,
                    r.get::<_, String>(14)?,
                    r.get::<_, bool>(15)?,
                ),
            ))
        })?;
        let mut comptes = Vec::new();
        for ligne in lignes {
            let (
                id,
                nom,
                type_c,
                banque,
                numero,
                devise,
                solde,
                date,
                taux,
                plafond,
                lie,
                jour,
                groupe,
                (couleur, notes, ferme),
            ) = ligne?;
            comptes.push(Compte {
                id: CompteId(id),
                nom,
                type_compte: depuis_texte(&type_c)?,
                banque,
                numero,
                devise: Devise::nouvelle(&devise)?,
                solde_ouverture: Montant::centimes(solde),
                date_ouverture: date_depuis(&date)?,
                taux_interet_pb: taux,
                plafond: plafond.map(Montant::centimes),
                compte_lie: lie.map(CompteId),
                jour_prelevement: jour,
                groupe: depuis_texte(&groupe)?,
                couleur,
                notes,
                ferme,
            });
        }
        Ok(comptes)
    }

    // --- Opérations ----------------------------------------------------------------------

    /// Ajoute une opération (et sa ventilation) dans une transaction.
    pub fn ajouter_operation(&mut self, op: &Operation) -> ResultatStockage<OperationId> {
        pointo_core::ventilation::verifier(op.montant, &op.ventilation)?;
        let tx = self.connexion.transaction()?;
        tx.execute(
            "INSERT INTO operation (compte_id, date, date_valeur, tiers_id, montant, moyen_paiement,
                                    numero, memo, categorie_id, etat, id_bancaire, libelle_bancaire,
                                    import_id, echeance_id, virement_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                op.compte_id.0,
                op.date.to_string(),
                op.date_valeur.map(|d| d.to_string()),
                op.tiers_id.map(|t| t.0),
                op.montant.en_centimes(),
                op.moyen_paiement.as_ref().map(vers_texte).transpose()?,
                op.numero,
                op.memo,
                op.categorie_id.map(|c| c.0),
                vers_texte(&op.etat)?,
                op.id_bancaire,
                op.libelle_bancaire,
                op.import_id.map(|i| i.0),
                op.echeance_id.map(|e| e.0),
                op.virement_id.map(|v| v.0),
            ],
        )?;
        let id = tx.last_insert_rowid();
        for ligne in &op.ventilation {
            tx.execute(
                "INSERT INTO ligne_ventilation (operation_id, categorie_id, montant, memo, article)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    id,
                    ligne.categorie_id.0,
                    ligne.montant.en_centimes(),
                    ligne.memo,
                    ligne.article
                ],
            )?;
        }
        tx.commit()?;
        Ok(OperationId(id))
    }

    /// Opérations d'un compte, triées par date. La ventilation n'est pas encore chargée (étape 1a).
    pub fn operations_du_compte(&self, compte: CompteId) -> ResultatStockage<Vec<Operation>> {
        let mut req = self.connexion.prepare(
            "SELECT id, date, montant, memo, categorie_id, etat, id_bancaire
             FROM operation WHERE compte_id = ?1 ORDER BY date, id",
        )?;
        let lignes = req.query_map([compte.0], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })?;
        let mut ops = Vec::new();
        for ligne in lignes {
            let (id, date, montant, memo, categorie, etat, id_bancaire) = ligne?;
            let mut op = Operation::nouvelle(
                OperationId(id),
                compte,
                date_depuis(&date)?,
                Montant::centimes(montant),
            );
            op.memo = memo;
            op.categorie_id = categorie.map(CategorieId);
            op.etat = depuis_texte(&etat)?;
            op.id_bancaire = id_bancaire;
            ops.push(op);
        }
        Ok(ops)
    }

    // --- Catégories ----------------------------------------------------------------------

    pub fn lister_categories(&self) -> ResultatStockage<Vec<Categorie>> {
        let mut req = self
            .connexion
            .prepare("SELECT id, parent_id, nom, nature FROM categorie ORDER BY nom")?;
        let lignes = req.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        let mut categories = Vec::new();
        for ligne in lignes {
            let (id, parent, nom, nature) = ligne?;
            categories.push(Categorie {
                id: CategorieId(id),
                parent_id: parent.map(CategorieId),
                nom,
                nature: depuis_texte::<NatureCategorie>(&nature)?,
            });
        }
        Ok(categories)
    }

    pub fn categorie_par_nom(&self, nom: &str) -> ResultatStockage<Option<CategorieId>> {
        Ok(self
            .connexion
            .query_row("SELECT id FROM categorie WHERE nom = ?1", [nom], |r| {
                r.get(0)
            })
            .optional()?
            .map(CategorieId))
    }

    fn inserer_categories_par_defaut(&mut self) -> ResultatStockage<()> {
        let tx = self.connexion.transaction()?;
        for (parent, nature, enfants) in pointo_core::categorie::CATEGORIES_PAR_DEFAUT {
            let nature = vers_texte(nature)?;
            tx.execute(
                "INSERT INTO categorie (parent_id, nom, nature) VALUES (NULL, ?1, ?2)",
                params![parent, nature],
            )?;
            let parent_id = tx.last_insert_rowid();
            for enfant in *enfants {
                tx.execute(
                    "INSERT INTO categorie (parent_id, nom, nature) VALUES (?1, ?2, ?3)",
                    params![parent_id, enfant, nature],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

fn date_depuis(texte: &str) -> ResultatStockage<Date> {
    texte
        .parse()
        .map_err(|_| ErreurStockage::DonneeInvalide(format!("date « {texte} »")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{EtatPointage, TypeCompte};

    fn date(a: i32, m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(a, m, j).unwrap()
    }

    #[test]
    fn nouveau_fichier_au_format_courant_avec_categories() {
        let f = Fichier::en_memoire().unwrap();
        assert_eq!(f.version_format().unwrap(), migrations::VERSION_COURANTE);
        assert!(f.verifier_integrite().unwrap());
        let cats = f.lister_categories().unwrap();
        let alim = cats.iter().find(|c| c.nom == "Alimentation").unwrap();
        let supermarche = cats.iter().find(|c| c.nom == "Supermarché").unwrap();
        assert_eq!(supermarche.parent_id, Some(alim.id));
    }

    #[test]
    fn aller_retour_compte_et_operation() {
        let mut f = Fichier::en_memoire().unwrap();
        let compte = Compte::nouveau(
            CompteId(0),
            "Compte courant",
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::centimes(150_000),
            date(2026, 11, 1),
        );
        let id = f.creer_compte(&compte).unwrap();
        let relu = f.lister_comptes().unwrap();
        assert_eq!(relu.len(), 1);
        assert_eq!(relu[0].nom, "Compte courant");
        assert_eq!(relu[0].solde_ouverture, Montant::centimes(150_000));
        assert_eq!(relu[0].type_compte, TypeCompte::CompteCourant);

        let mut op = Operation::nouvelle(
            OperationId(0),
            id,
            date(2026, 11, 29),
            Montant::centimes(-1_999),
        );
        op.etat = EtatPointage::Pointe;
        op.id_bancaire = Some("FITID-123".into());
        f.ajouter_operation(&op).unwrap();

        let ops = f.operations_du_compte(id).unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].montant, Montant::centimes(-1_999));
        assert_eq!(ops[0].etat, EtatPointage::Pointe);
    }

    #[test]
    fn identifiant_bancaire_unique_par_compte() {
        let mut f = Fichier::en_memoire().unwrap();
        let compte = Compte::nouveau(
            CompteId(0),
            "C",
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::ZERO,
            date(2026, 1, 1),
        );
        let id = f.creer_compte(&compte).unwrap();
        let mut op = Operation::nouvelle(
            OperationId(0),
            id,
            date(2026, 1, 2),
            Montant::centimes(-100),
        );
        op.id_bancaire = Some("FITID-1".into());
        f.ajouter_operation(&op).unwrap();
        assert!(
            f.ajouter_operation(&op).is_err(),
            "un FITID déjà importé doit être refusé"
        );
    }

    #[test]
    fn ventilation_incomplete_refusee() {
        let mut f = Fichier::en_memoire().unwrap();
        let compte = Compte::nouveau(
            CompteId(0),
            "C",
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::ZERO,
            date(2026, 1, 1),
        );
        let id = f.creer_compte(&compte).unwrap();
        let cat = f.categorie_par_nom("Hygiène").unwrap().unwrap();
        let mut op = Operation::nouvelle(
            OperationId(0),
            id,
            date(2026, 1, 2),
            Montant::centimes(-1_000),
        );
        op.ventilation.push(pointo_core::LigneVentilation {
            categorie_id: cat,
            montant: Montant::centimes(-600),
            memo: String::new(),
            article: None,
        });
        assert!(matches!(
            f.ajouter_operation(&op),
            Err(ErreurStockage::Metier(_))
        ));
    }
}

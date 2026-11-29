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
pub mod recents;
pub mod sauvegarde;
pub mod verrou;

use std::path::{Path, PathBuf};

use pointo_core::date::Date;
use pointo_core::{
    Categorie, CategorieId, Compte, CompteId, Devise, Montant, NatureCategorie, Operation,
    OperationId,
};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};

use crate::conversion::*;
use crate::verrou::{Occupant, Prise, Verrou};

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

    #[error("ce compte contient {operations} opération(s) : fermez-le au lieu de le supprimer")]
    CompteNonVide { operations: i64 },

    #[error("le fichier « {0} » existe déjà")]
    DejaExistant(String),

    #[error("le fichier « {0} » est introuvable")]
    Introuvable(String),

    #[error("le fichier est ouvert en lecture seule (il est utilisé ailleurs) : modification impossible")]
    LectureSeule,

    #[error("le fichier est dans un ancien format (version {trouve}) : ouvrez-le d'abord en écriture pour le mettre à jour")]
    MigrationRequise { trouve: i64 },
}

pub type ResultatStockage<T> = Result<T, ErreurStockage>;

/// Un fichier de comptes ouvert.
pub struct Fichier {
    connexion: Connection,
    chemin: Option<PathBuf>,
    /// Verrou tenu tant que le fichier est ouvert en écriture (supprimé à la fermeture).
    _verrou: Option<Verrou>,
    lecture_seule: bool,
    /// Si ouvert en lecture seule parce qu'un autre PC l'occupe : qui, et depuis quand.
    occupant: Option<Occupant>,
}

impl Fichier {
    /// Crée un nouveau fichier de comptes. Refuse d'écraser un fichier existant.
    pub fn creer(chemin: &Path) -> ResultatStockage<Self> {
        if chemin.exists() {
            return Err(ErreurStockage::DejaExistant(chemin.display().to_string()));
        }
        let verrou = match Verrou::prendre(chemin)? {
            Prise::Obtenu(v) => v,
            Prise::Occupe(_) => {
                return Err(ErreurStockage::DejaExistant(chemin.display().to_string()))
            }
        };
        Self::preparer(Connection::open(chemin)?, Some(chemin), Some(verrou), None)
    }

    /// Ouvre un fichier existant. Si un autre PC l'occupe (verrou présent), il s'ouvre en
    /// **lecture seule** : voir [`Fichier::lecture_seule`] et [`Fichier::occupant`] (F-03).
    pub fn ouvrir(chemin: &Path) -> ResultatStockage<Self> {
        if !chemin.exists() {
            return Err(ErreurStockage::Introuvable(chemin.display().to_string()));
        }
        match Verrou::prendre(chemin)? {
            Prise::Obtenu(v) => {
                Self::preparer(Connection::open(chemin)?, Some(chemin), Some(v), None)
            }
            Prise::Occupe(occupant) => {
                let occupant = occupant.unwrap_or(Occupant {
                    machine: "PC inconnu".into(),
                    processus: 0,
                    depuis: String::new(),
                });
                Self::ouvrir_lecture_seule(chemin, occupant)
            }
        }
    }

    /// Ouvre en écriture en reprenant un verrou resté après un plantage.
    pub fn ouvrir_en_forcant(chemin: &Path) -> ResultatStockage<Self> {
        if !chemin.exists() {
            return Err(ErreurStockage::Introuvable(chemin.display().to_string()));
        }
        let verrou = Verrou::reprendre(chemin)?;
        Self::preparer(Connection::open(chemin)?, Some(chemin), Some(verrou), None)
    }

    fn ouvrir_lecture_seule(chemin: &Path, occupant: Occupant) -> ResultatStockage<Self> {
        let connexion = Connection::open_with_flags(
            chemin,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        connexion.execute_batch("PRAGMA foreign_keys = ON;")?;
        let version = migrations::version(&connexion)?;
        if version < migrations::VERSION_COURANTE {
            return Err(ErreurStockage::MigrationRequise { trouve: version });
        }
        if version > migrations::VERSION_COURANTE {
            return Err(ErreurStockage::FormatTropRecent {
                trouve: version,
                gere: migrations::VERSION_COURANTE,
            });
        }
        Ok(Fichier {
            connexion,
            chemin: Some(chemin.to_path_buf()),
            _verrou: None,
            lecture_seule: true,
            occupant: Some(occupant),
        })
    }

    /// Fichier en mémoire, pour les tests et le fichier de démonstration.
    pub fn en_memoire() -> ResultatStockage<Self> {
        Self::preparer(Connection::open_in_memory()?, None, None, None)
    }

    fn preparer(
        connexion: Connection,
        chemin: Option<&Path>,
        verrou: Option<Verrou>,
        occupant: Option<Occupant>,
    ) -> ResultatStockage<Self> {
        connexion.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;",
        )?;
        let mut fichier = Fichier {
            connexion,
            chemin: chemin.map(Path::to_path_buf),
            _verrou: verrou,
            lecture_seule: false,
            occupant,
        };
        let nouveau = migrations::version(&fichier.connexion)? == 0;
        migrations::appliquer(&mut fichier.connexion)?;
        if nouveau {
            fichier.inserer_categories_par_defaut()?;
        }
        Ok(fichier)
    }

    /// Chemin du fichier (`None` pour un fichier en mémoire).
    pub fn chemin(&self) -> Option<&Path> {
        self.chemin.as_deref()
    }

    /// Vrai si le fichier est occupé ailleurs : aucune écriture n'est permise.
    pub fn lecture_seule(&self) -> bool {
        self.lecture_seule
    }

    /// L'occupant qui a verrouillé le fichier, en cas de lecture seule.
    pub fn occupant(&self) -> Option<&Occupant> {
        self.occupant.as_ref()
    }

    /// Ferme le fichier et libère le verrou (`Drop` fait la même chose ; ceci le rend explicite).
    pub fn fermer(self) {}

    fn verifier_ecriture(&self) -> ResultatStockage<()> {
        if self.lecture_seule {
            Err(ErreurStockage::LectureSeule)
        } else {
            Ok(())
        }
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
        self.verifier_ecriture()?;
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

    /// Un compte par son identifiant.
    pub fn obtenir_compte(&self, id: CompteId) -> ResultatStockage<Compte> {
        self.lister_comptes()?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| ErreurStockage::DonneeInvalide(format!("compte {id} inconnu")))
    }

    /// Met à jour tous les champs d'un compte (sauf son identifiant).
    pub fn modifier_compte(&mut self, compte: &Compte) -> ResultatStockage<()> {
        self.verifier_ecriture()?;
        let modifies = self.connexion.execute(
            "UPDATE compte SET nom = ?2, type = ?3, banque = ?4, numero = ?5, devise = ?6,
                    solde_ouverture = ?7, date_ouverture = ?8, taux_interet_pb = ?9, plafond = ?10,
                    compte_lie = ?11, jour_prelevement = ?12, groupe = ?13, couleur = ?14,
                    notes = ?15, ferme = ?16
             WHERE id = ?1",
            params![
                compte.id.0,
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
        if modifies == 0 {
            return Err(ErreurStockage::DonneeInvalide(format!(
                "compte {} inconnu",
                compte.id
            )));
        }
        Ok(())
    }

    /// Ferme un compte (il disparaît de l'Accueil mais son historique est conservé) ou le rouvre.
    pub fn fermer_compte(&mut self, id: CompteId, ferme: bool) -> ResultatStockage<()> {
        self.verifier_ecriture()?;
        self.connexion.execute(
            "UPDATE compte SET ferme = ?2 WHERE id = ?1",
            params![id.0, ferme],
        )?;
        Ok(())
    }

    /// Supprime un compte **sans opération**. Un compte qui a un historique doit être fermé,
    /// jamais supprimé : cela ferait disparaître des opérations.
    pub fn supprimer_compte(&mut self, id: CompteId) -> ResultatStockage<()> {
        self.verifier_ecriture()?;
        let nombre: i64 = self.connexion.query_row(
            "SELECT COUNT(*) FROM operation WHERE compte_id = ?1",
            [id.0],
            |r| r.get(0),
        )?;
        if nombre > 0 {
            return Err(ErreurStockage::CompteNonVide { operations: nombre });
        }
        self.connexion
            .execute("DELETE FROM compte WHERE id = ?1", [id.0])?;
        Ok(())
    }

    // --- Opérations ----------------------------------------------------------------------

    /// Ajoute une opération (et sa ventilation) dans une transaction.
    pub fn ajouter_operation(&mut self, op: &Operation) -> ResultatStockage<OperationId> {
        self.verifier_ecriture()?;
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

    fn compte_test(nom: &str) -> Compte {
        Compte::nouveau(
            CompteId(0),
            nom,
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::ZERO,
            date(2026, 1, 1),
        )
    }

    #[test]
    fn creer_fermer_rouvrir_retrouve_les_donnees() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Famille.pointo");
        let mut f = Fichier::creer(&chemin).unwrap();
        f.creer_compte(&compte_test("Courant")).unwrap();
        assert_eq!(f.chemin(), Some(chemin.as_path()));
        f.fermer();
        assert!(
            !verrou::chemin_verrou(&chemin).exists(),
            "le verrou doit être libéré"
        );

        let f = Fichier::ouvrir(&chemin).unwrap();
        assert!(!f.lecture_seule());
        assert_eq!(f.lister_comptes().unwrap()[0].nom, "Courant");
        assert!(!f.lister_categories().unwrap().is_empty());
    }

    #[test]
    fn creer_refuse_d_ecraser_et_ouvrir_refuse_l_inexistant() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("A.pointo");
        Fichier::creer(&chemin).unwrap().fermer();
        assert!(matches!(
            Fichier::creer(&chemin),
            Err(ErreurStockage::DejaExistant(_))
        ));
        let absent = dossier.path().join("absent.pointo");
        assert!(matches!(
            Fichier::ouvrir(&absent),
            Err(ErreurStockage::Introuvable(_))
        ));
    }

    #[test]
    fn deuxieme_ouverture_en_lecture_seule() {
        // Critère de la tâche 1a.3 : deux ouvertures, la seconde est en lecture seule.
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Famille.pointo");
        let mut premier = Fichier::creer(&chemin).unwrap();
        premier.creer_compte(&compte_test("Courant")).unwrap();

        let mut second = Fichier::ouvrir(&chemin).unwrap();
        assert!(second.lecture_seule());
        assert!(second.occupant().is_some());
        assert_eq!(
            second.lister_comptes().unwrap().len(),
            1,
            "la lecture reste possible"
        );
        assert!(matches!(
            second.creer_compte(&compte_test("Interdit")),
            Err(ErreurStockage::LectureSeule)
        ));
        second.fermer();
        assert!(
            verrou::chemin_verrou(&chemin).exists(),
            "fermer la copie en lecture seule ne doit pas libérer le verrou de l'autre"
        );

        premier.fermer();
        assert!(!Fichier::ouvrir(&chemin).unwrap().lecture_seule());
    }

    #[test]
    fn reprise_d_un_verrou_reste_apres_un_plantage() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Famille.pointo");
        Fichier::creer(&chemin).unwrap().fermer();
        // Verrou orphelin laissé par un plantage.
        std::fs::write(
            verrou::chemin_verrou(&chemin),
            "{\"machine\":\"AUTRE-PC\",\"processus\":1,\"depuis\":\"2026-11-29T10:00:00Z\"}",
        )
        .unwrap();
        let f = Fichier::ouvrir(&chemin).unwrap();
        assert!(f.lecture_seule());
        assert_eq!(f.occupant().map(|o| o.machine.as_str()), Some("AUTRE-PC"));
        f.fermer();
        let mut f = Fichier::ouvrir_en_forcant(&chemin).unwrap();
        assert!(!f.lecture_seule());
        f.creer_compte(&compte_test("Repris")).unwrap();
    }

    #[test]
    fn aller_retour_de_chaque_type_de_compte() {
        let mut f = Fichier::en_memoire().unwrap();
        for type_compte in TypeCompte::TOUS {
            let mut c = Compte::nouveau(
                CompteId(0),
                type_compte.libelle(),
                type_compte,
                Devise::CHF,
                Montant::centimes(-12_345),
                date(2026, 3, 4),
            );
            c.banque = Some("Crédit Mutuel".into());
            c.numero = Some("FR76 1027 8000 0000".into());
            c.taux_interet_pb = Some(300);
            c.couleur = Some("#1d3bd1".into());
            c.notes = "Note de test".into();
            let id = f.creer_compte(&c).unwrap();
            c.id = id;
            assert_eq!(f.obtenir_compte(id).unwrap(), c, "type {type_compte:?}");
        }
        assert_eq!(f.lister_comptes().unwrap().len(), TypeCompte::TOUS.len());
    }

    #[test]
    fn modifier_fermer_et_supprimer() {
        let mut f = Fichier::en_memoire().unwrap();
        let id = f.creer_compte(&compte_test("Courant")).unwrap();
        let mut c = f.obtenir_compte(id).unwrap();
        c.nom = "Courant renommé".into();
        c.jour_prelevement = Some(5);
        f.modifier_compte(&c).unwrap();
        assert_eq!(f.obtenir_compte(id).unwrap().nom, "Courant renommé");

        f.fermer_compte(id, true).unwrap();
        assert!(f.obtenir_compte(id).unwrap().ferme);

        // Un compte avec historique ne se supprime pas.
        f.ajouter_operation(&Operation::nouvelle(
            OperationId(0),
            id,
            date(2026, 2, 1),
            Montant::centimes(-100),
        ))
        .unwrap();
        assert!(matches!(
            f.supprimer_compte(id),
            Err(ErreurStockage::CompteNonVide { operations: 1 })
        ));

        let vide = f.creer_compte(&compte_test("Vide")).unwrap();
        f.supprimer_compte(vide).unwrap();
        assert!(f.obtenir_compte(vide).is_err());
        assert!(f
            .modifier_compte(&Compte {
                id: CompteId(999),
                ..c
            })
            .is_err());
    }
}

//! Rangement des comptes dans la barre latérale : catégories de comptes choisies par
//! l'utilisateur (nom, ordre), place de chaque compte, et mode de tri (migration 14).
//!
//! Les catégories et la place des comptes s'annulent comme le reste (Ctrl+Z) ; le mode de tri
//! est une préférence d'affichage, enregistrée dans le fichier mais hors annulation.

use std::collections::HashMap;

use pointo_core::{Compte, CompteId, GroupeCompte};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::conversion::*;
use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Une catégorie de comptes (« Comptes courants », « Épargne », « Cartes »…).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RubriqueCompte {
    pub id: i64,
    pub nom: String,
    pub position: i64,
    /// Groupe d'origine : un nouveau compte de ce groupe y est rangé.
    pub groupe: Option<GroupeCompte>,
}

/// Ordre des comptes dans chaque catégorie de la barre latérale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriComptes {
    /// L'ordre choisi dans Gérer › Comptes.
    #[default]
    Manuel,
    /// Par nom, de A à Z.
    Nom,
    /// Du plus gros solde au plus petit.
    Solde,
    /// Par type de compte, puis par nom.
    Type,
    /// Le compte qui a l'opération la plus récente d'abord.
    Activite,
}

/// Place d'un compte : sa catégorie et son rang dans la catégorie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub rubrique: i64,
    pub position: i64,
}

const CLE_TRI: &str = "tri_comptes";
const CLE_DEFAUT: &str = "compte_par_defaut";

fn nom_valide(nom: &str) -> ResultatStockage<&str> {
    let nom = nom.trim();
    if nom.is_empty() {
        return Err(ErreurStockage::DonneeInvalide(
            "le nom de la catégorie est vide".into(),
        ));
    }
    if nom.chars().count() > 60 {
        return Err(ErreurStockage::DonneeInvalide(
            "le nom de la catégorie est trop long (60 caractères au plus)".into(),
        ));
    }
    Ok(nom)
}

impl Fichier {
    /// Les catégories de comptes, dans l'ordre choisi.
    pub fn lister_rubriques(&self) -> ResultatStockage<Vec<RubriqueCompte>> {
        let mut req = self.connexion.prepare(
            "SELECT id, nom, position, groupe FROM rubrique_compte ORDER BY position, id",
        )?;
        let lignes = req.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?;
        let mut rubriques = Vec::new();
        for l in lignes {
            let (id, nom, position, groupe) = l?;
            rubriques.push(RubriqueCompte {
                id,
                nom,
                position,
                groupe: groupe.as_deref().map(depuis_texte).transpose()?,
            });
        }
        Ok(rubriques)
    }

    /// Catégorie où ranger un compte du groupe `groupe` qui n'a pas encore de place : celle de
    /// son groupe d'origine, sinon la première.
    fn rubrique_par_defaut(
        rubriques: &[RubriqueCompte],
        groupe: GroupeCompte,
    ) -> Option<&RubriqueCompte> {
        rubriques
            .iter()
            .find(|r| r.groupe == Some(groupe))
            .or_else(|| rubriques.first())
    }

    /// La place de chaque compte (ouvert ou fermé). Un compte sans place enregistrée, ou dont
    /// la catégorie a disparu, va à la fin de la catégorie de son groupe.
    pub fn places_des_comptes(
        &self,
        comptes: &[Compte],
        rubriques: &[RubriqueCompte],
    ) -> ResultatStockage<HashMap<CompteId, Place>> {
        let mut enregistrees: HashMap<i64, Place> = HashMap::new();
        let mut req = self
            .connexion
            .prepare("SELECT compte_id, rubrique_id, position FROM compte_rangement")?;
        for l in req.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                Place {
                    rubrique: r.get(1)?,
                    position: r.get(2)?,
                },
            ))
        })? {
            let (id, p) = l?;
            enregistrees.insert(id, p);
        }
        let mut places = HashMap::new();
        for c in comptes {
            let place = match enregistrees.get(&c.id.0) {
                Some(p) if rubriques.iter().any(|r| r.id == p.rubrique) => *p,
                _ => Place {
                    rubrique: Self::rubrique_par_defaut(rubriques, c.groupe)
                        .map(|r| r.id)
                        .unwrap_or(0),
                    position: i64::MAX,
                },
            };
            places.insert(c.id, place);
        }
        Ok(places)
    }

    /// Range un compte tout juste créé à la fin de la catégorie de son groupe (ou de
    /// `rubrique`, si elle existe).
    pub(crate) fn ranger_nouveau_compte(
        &mut self,
        compte: CompteId,
        groupe: GroupeCompte,
        rubrique: Option<i64>,
    ) -> ResultatStockage<()> {
        let rubriques = self.lister_rubriques()?;
        let cible = match rubrique.and_then(|id| rubriques.iter().find(|r| r.id == id)) {
            Some(r) => r.id,
            None => match Self::rubrique_par_defaut(&rubriques, groupe) {
                Some(r) => r.id,
                None => self.inserer_rubrique(groupe.libelle(), Some(groupe))?,
            },
        };
        self.placer_en_fin(compte, cible)
    }

    fn placer_en_fin(&mut self, compte: CompteId, rubrique: i64) -> ResultatStockage<()> {
        let fin: i64 = self.connexion.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM compte_rangement
             WHERE rubrique_id = ?1 AND compte_id <> ?2",
            params![rubrique, compte.0],
            |r| r.get(0),
        )?;
        self.connexion.execute(
            "INSERT INTO compte_rangement (compte_id, rubrique_id, position) VALUES (?1, ?2, ?3)
             ON CONFLICT(compte_id) DO UPDATE SET rubrique_id = excluded.rubrique_id,
                                                  position = excluded.position",
            params![compte.0, rubrique, fin],
        )?;
        Ok(())
    }

    /// Met un compte dans une autre catégorie (à la fin). Sans effet s'il y est déjà.
    pub fn changer_rubrique_du_compte(
        &mut self,
        compte: CompteId,
        rubrique: i64,
    ) -> ResultatStockage<()> {
        self.ecrire()?;
        self.verifier_rubrique(rubrique)?;
        let actuelle: Option<i64> = self
            .connexion
            .query_row(
                "SELECT rubrique_id FROM compte_rangement WHERE compte_id = ?1",
                [compte.0],
                |r| r.get(0),
            )
            .optional()?;
        if actuelle == Some(rubrique) {
            return Ok(());
        }
        self.placer_en_fin(compte, rubrique)
    }

    fn verifier_rubrique(&self, id: i64) -> ResultatStockage<()> {
        let existe: bool = self.connexion.query_row(
            "SELECT EXISTS (SELECT 1 FROM rubrique_compte WHERE id = ?1)",
            [id],
            |r| r.get(0),
        )?;
        if existe {
            Ok(())
        } else {
            Err(ErreurStockage::Introuvable(format!(
                "catégorie de comptes {id}"
            )))
        }
    }

    fn inserer_rubrique(
        &mut self,
        nom: &str,
        groupe: Option<GroupeCompte>,
    ) -> ResultatStockage<i64> {
        let fin: i64 = self.connexion.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM rubrique_compte",
            [],
            |r| r.get(0),
        )?;
        self.connexion.execute(
            "INSERT INTO rubrique_compte (nom, position, groupe) VALUES (?1, ?2, ?3)",
            params![nom, fin, groupe.as_ref().map(vers_texte).transpose()?],
        )?;
        Ok(self.connexion.last_insert_rowid())
    }

    /// Crée une catégorie de comptes, à la fin de la liste.
    pub fn creer_rubrique(&mut self, nom: &str) -> ResultatStockage<i64> {
        self.ecrire()?;
        let nom = nom_valide(nom)?;
        self.inserer_rubrique(nom, None)
    }

    /// Renomme une catégorie de comptes.
    pub fn renommer_rubrique(&mut self, id: i64, nom: &str) -> ResultatStockage<()> {
        self.ecrire()?;
        let nom = nom_valide(nom)?;
        let n = self.connexion.execute(
            "UPDATE rubrique_compte SET nom = ?2 WHERE id = ?1 AND nom <> ?2",
            params![id, nom],
        )?;
        if n == 0 {
            self.verifier_rubrique(id)?;
        }
        Ok(())
    }

    /// Supprime une catégorie de comptes. Ses comptes vont à la fin de `destination` ; une
    /// catégorie qui contient des comptes ne peut pas être supprimée sans destination, et la
    /// dernière catégorie ne peut pas l'être du tout.
    pub fn supprimer_rubrique(
        &mut self,
        id: i64,
        destination: Option<i64>,
    ) -> ResultatStockage<()> {
        self.ecrire()?;
        self.verifier_rubrique(id)?;
        let rubriques = self.lister_rubriques()?;
        if rubriques.len() <= 1 {
            return Err(ErreurStockage::DonneeInvalide(
                "il faut garder au moins une catégorie de comptes".into(),
            ));
        }
        let comptes = self.lister_comptes()?;
        let places = self.places_des_comptes(&comptes, &rubriques)?;
        let mut a_deplacer: Vec<(&Compte, Place)> = comptes
            .iter()
            .filter_map(|c| places.get(&c.id).map(|p| (c, *p)))
            .filter(|(_, p)| p.rubrique == id)
            .collect();
        a_deplacer.sort_by(|a, b| (a.1.position, &a.0.nom).cmp(&(b.1.position, &b.0.nom)));
        if !a_deplacer.is_empty() {
            let cible = destination.filter(|d| *d != id).ok_or_else(|| {
                ErreurStockage::DonneeInvalide(
                    "choisissez la catégorie qui recevra les comptes de celle-ci".into(),
                )
            })?;
            self.verifier_rubrique(cible)?;
            for (c, _) in a_deplacer {
                self.placer_en_fin(c.id, cible)?;
            }
        }
        // Lignes orphelines éventuelles (compte disparu) : rien ne doit plus y renvoyer.
        self.connexion
            .execute("DELETE FROM compte_rangement WHERE rubrique_id = ?1", [id])?;
        self.connexion
            .execute("DELETE FROM rubrique_compte WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Enregistre tout le rangement d'un coup (un seul Ctrl+Z) : l'ordre des catégories, puis,
    /// pour chacune, ses comptes dans l'ordre. Seules les lignes qui changent sont réécrites.
    /// Les catégories ou comptes absents du plan gardent leur place.
    pub fn ranger_comptes(&mut self, plan: &[(i64, Vec<CompteId>)]) -> ResultatStockage<()> {
        self.ecrire()?;
        let rubriques = self.lister_rubriques()?;
        for (rubrique, _) in plan {
            if !rubriques.iter().any(|r| r.id == *rubrique) {
                return Err(ErreurStockage::Introuvable(format!(
                    "catégorie de comptes {rubrique}"
                )));
            }
        }
        let comptes = self.lister_comptes()?;
        let places = self.places_des_comptes(&comptes, &rubriques)?;
        let mut vus = std::collections::HashSet::new();
        for (_, ids) in plan {
            for c in ids {
                if !places.contains_key(c) {
                    return Err(ErreurStockage::Introuvable(format!("compte {c}")));
                }
                if !vus.insert(*c) {
                    return Err(ErreurStockage::DonneeInvalide(format!(
                        "le compte {c} apparaît deux fois"
                    )));
                }
            }
        }
        self.en_transaction(|f| {
            for (position, (rubrique, _)) in plan.iter().enumerate() {
                f.connexion.execute(
                    "UPDATE rubrique_compte SET position = ?2 WHERE id = ?1 AND position <> ?2",
                    params![rubrique, position as i64],
                )?;
            }
            for (rubrique, ids) in plan {
                for (position, c) in ids.iter().enumerate() {
                    f.connexion.execute(
                        "INSERT INTO compte_rangement (compte_id, rubrique_id, position)
                         VALUES (?1, ?2, ?3)
                         ON CONFLICT(compte_id) DO UPDATE SET rubrique_id = excluded.rubrique_id,
                                                              position = excluded.position
                         WHERE rubrique_id <> excluded.rubrique_id
                            OR position <> excluded.position",
                        params![c.0, rubrique, position as i64],
                    )?;
                }
            }
            Ok(())
        })
    }

    /// Mode de tri des comptes dans la barre latérale.
    pub fn tri_comptes(&self) -> ResultatStockage<TriComptes> {
        Ok(self
            .parametre(CLE_TRI)?
            .and_then(|t| depuis_texte(&t).ok())
            .unwrap_or_default())
    }

    /// Change le mode de tri (préférence d'affichage, hors annulation).
    pub fn definir_tri_comptes(&mut self, tri: TriComptes) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
        self.ecrire_parametre(CLE_TRI, &vers_texte(&tri)?)
    }

    /// Compte par défaut choisi dans Gérer › Comptes (utilisé par l'assistant pour ajouter une
    /// opération quand aucun compte n'est nommé). `None` s'il n'y en a pas, ou si le compte
    /// choisi a été supprimé ou fermé depuis.
    pub fn compte_par_defaut(&self) -> ResultatStockage<Option<CompteId>> {
        let Some(id) = self
            .parametre(CLE_DEFAUT)?
            .and_then(|t| t.parse::<i64>().ok())
        else {
            return Ok(None);
        };
        Ok(match self.obtenir_compte(CompteId(id)) {
            Ok(c) if !c.ferme => Some(c.id),
            _ => None,
        })
    }

    /// Choisit le compte par défaut (`None` : plus de compte par défaut). Préférence du
    /// fichier, hors annulation, comme le mode de tri.
    pub fn definir_compte_par_defaut(&mut self, compte: Option<CompteId>) -> ResultatStockage<()> {
        if let Some(c) = compte {
            let c = self.obtenir_compte(c)?;
            if c.ferme {
                return Err(ErreurStockage::DonneeInvalide(format!(
                    "le compte « {} » est fermé : il ne peut pas être le compte par défaut",
                    c.nom
                )));
            }
        }
        self.ecrire_hors_annulation()?;
        match compte {
            Some(c) => self.ecrire_parametre(CLE_DEFAUT, &c.0.to_string()),
            None => {
                self.connexion
                    .execute("DELETE FROM parametre WHERE cle = ?1", [CLE_DEFAUT])?;
                Ok(())
            }
        }
    }

    /// Date de la dernière opération de chaque compte (tri « dernière activité »).
    pub fn dernieres_activites(&self) -> ResultatStockage<HashMap<CompteId, String>> {
        let mut req = self
            .connexion
            .prepare("SELECT compte_id, MAX(date) FROM operation GROUP BY compte_id")?;
        let lignes = req.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut dates = HashMap::new();
        for l in lignes {
            let (id, d) = l?;
            dates.insert(CompteId(id), d);
        }
        Ok(dates)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use pointo_core::date::{nouvelle, Date};
    use pointo_core::{Montant, Operation, OperationId, TypeCompte};

    use super::*;
    use crate::{migrations, sauvegarde};

    /// Ramène un fichier au format 13 (avant le rangement des comptes et les clés d'API de la
    /// migration 15).
    pub(crate) const DEFAIRE_MIGRATION_14: &str = "
        DROP TRIGGER annuler_regle_del;
        DROP TRIGGER annuler_regle_upd;
        ALTER TABLE regle DROP COLUMN montant_min;
        ALTER TABLE regle DROP COLUMN montant_max;
        ALTER TABLE regle DROP COLUMN compte;
        DROP TRIGGER annuler_brouillon_del;
        DROP TRIGGER annuler_brouillon_upd;
        ALTER TABLE brouillon DROP COLUMN moyen_paiement;
        DROP TRIGGER annuler_tiers_del;
        DROP TRIGGER annuler_tiers_upd;
        ALTER TABLE tiers DROP COLUMN beneficiaire;
        DROP TABLE cle_api;
        DROP TABLE objectif_epargne;
        DROP TABLE compte_rangement;
        DROP TABLE rubrique_compte;
        DELETE FROM parametre WHERE cle = 'tri_comptes';
        PRAGMA user_version = 13;";

    fn jour() -> Date {
        nouvelle(2026, 11, 2).unwrap()
    }

    fn compte(f: &mut Fichier, nom: &str, t: TypeCompte) -> CompteId {
        f.creer_compte(&Compte::nouveau(
            CompteId(0),
            nom,
            t,
            pointo_core::Devise::EUR,
            Montant::ZERO,
            jour(),
        ))
        .unwrap()
    }

    /// Catégories et comptes, dans l'ordre : `[(nom, [comptes])]`.
    fn plan(f: &Fichier) -> Vec<(String, Vec<String>)> {
        let rubriques = f.lister_rubriques().unwrap();
        let comptes = f.lister_comptes().unwrap();
        let places = f.places_des_comptes(&comptes, &rubriques).unwrap();
        rubriques
            .iter()
            .map(|r| {
                let mut dedans: Vec<&Compte> = comptes
                    .iter()
                    .filter(|c| places[&c.id].rubrique == r.id)
                    .collect();
                dedans.sort_by_key(|c| (places[&c.id].position, c.nom.clone()));
                (
                    r.nom.clone(),
                    dedans.iter().map(|c| c.nom.clone()).collect(),
                )
            })
            .collect()
    }

    fn noms(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn compte_par_defaut_choisi_puis_oublie_s_il_est_ferme() {
        let mut f = Fichier::en_memoire().unwrap();
        let a = compte(&mut f, "Courant", TypeCompte::CompteCourant);
        let b = compte(&mut f, "Joint", TypeCompte::CompteCourant);
        assert_eq!(f.compte_par_defaut().unwrap(), None);
        f.definir_compte_par_defaut(Some(b)).unwrap();
        assert_eq!(f.compte_par_defaut().unwrap(), Some(b));
        // Fermé : il n'est plus le compte par défaut, et ne peut pas le redevenir.
        f.fermer_compte(b, true).unwrap();
        assert_eq!(f.compte_par_defaut().unwrap(), None);
        assert!(f.definir_compte_par_defaut(Some(b)).is_err());
        f.definir_compte_par_defaut(Some(a)).unwrap();
        f.definir_compte_par_defaut(None).unwrap();
        assert_eq!(f.compte_par_defaut().unwrap(), None);
    }

    #[test]
    fn categories_par_defaut_et_nouveaux_comptes() {
        let mut f = Fichier::en_memoire().unwrap();
        compte(&mut f, "Joint", TypeCompte::CompteCourant);
        compte(&mut f, "Livret A", TypeCompte::LivretA);
        compte(&mut f, "Courant", TypeCompte::CompteCourant);
        let p = plan(&f);
        assert_eq!(
            p.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
            [
                "Comptes courants",
                "Épargne",
                "Placements",
                "Crédits",
                "Biens"
            ]
        );
        // Un nouveau compte va à la fin de sa catégorie (et non plus par ordre alphabétique).
        assert_eq!(p[0].1, noms(&["Joint", "Courant"]));
        assert_eq!(p[1].1, noms(&["Livret A"]));
        assert_eq!(f.tri_comptes().unwrap(), TriComptes::Manuel);
    }

    #[test]
    fn creer_renommer_ranger_et_annuler() {
        let mut f = Fichier::en_memoire().unwrap();
        let courant = compte(&mut f, "Courant", TypeCompte::CompteCourant);
        let carte = compte(&mut f, "Visa", TypeCompte::CarteDebitDiffere);
        let livret = compte(&mut f, "Livret A", TypeCompte::LivretA);
        let cartes = f.creer_rubrique("  Cartes ").unwrap();
        assert!(f.creer_rubrique("   ").is_err());
        f.renommer_rubrique(1, "Comptes du quotidien").unwrap();
        let epargne = 2;
        // Cartes en tête, la carte y passe, le livret avant le courant… dans l'épargne.
        f.ranger_comptes(&[
            (cartes, vec![carte]),
            (1, vec![]),
            (epargne, vec![livret, courant]),
        ])
        .unwrap();
        let p = plan(&f);
        assert_eq!(p[0], ("Cartes".into(), noms(&["Visa"])));
        assert_eq!(p[1], ("Comptes du quotidien".into(), vec![]));
        assert_eq!(p[2], ("Épargne".into(), noms(&["Livret A", "Courant"])));
        // Ctrl+Z défait le rangement d'un coup, puis le renommage.
        assert!(f.annuler().unwrap());
        let p = plan(&f);
        assert_eq!(
            p[0],
            ("Comptes du quotidien".into(), noms(&["Courant", "Visa"]))
        );
        assert_eq!(p.last().unwrap(), &("Cartes".into(), vec![]));
        assert!(f.annuler().unwrap());
        assert_eq!(plan(&f)[0].0, "Comptes courants");
        assert!(f.refaire().unwrap());
        assert!(f.refaire().unwrap());
        assert_eq!(plan(&f)[0].0, "Cartes");
    }

    #[test]
    fn ranger_refuse_un_plan_incoherent() {
        let mut f = Fichier::en_memoire().unwrap();
        let c = compte(&mut f, "Courant", TypeCompte::CompteCourant);
        assert!(f.ranger_comptes(&[(99, vec![c])]).is_err());
        assert!(f.ranger_comptes(&[(1, vec![c]), (2, vec![c])]).is_err());
        assert!(f.ranger_comptes(&[(1, vec![CompteId(404)])]).is_err());
    }

    #[test]
    fn supprimer_une_categorie() {
        let mut f = Fichier::en_memoire().unwrap();
        compte(&mut f, "Courant", TypeCompte::CompteCourant);
        compte(&mut f, "Livret A", TypeCompte::LivretA);
        // Vide : supprimée directement.
        f.supprimer_rubrique(5, None).unwrap();
        // Avec des comptes : il faut dire où ils vont.
        assert!(f.supprimer_rubrique(2, None).is_err());
        assert!(f.supprimer_rubrique(2, Some(2)).is_err());
        f.supprimer_rubrique(2, Some(1)).unwrap();
        let p = plan(&f);
        assert_eq!(p[0].1, noms(&["Courant", "Livret A"]));
        assert_eq!(p.len(), 3);
        // Un nouveau livret, sans catégorie « Épargne », va dans la première.
        compte(&mut f, "LDDS", TypeCompte::Ldds);
        assert_eq!(plan(&f)[0].1, noms(&["Courant", "Livret A", "LDDS"]));
        // Ctrl+Z : la catégorie et ses comptes reviennent.
        f.annuler().unwrap();
        f.annuler().unwrap();
        assert_eq!(plan(&f)[1], ("Épargne".into(), noms(&["Livret A"])));
        // La dernière catégorie reste.
        for id in [3, 4, 2] {
            f.supprimer_rubrique(id, Some(1)).unwrap();
        }
        assert!(f.supprimer_rubrique(1, None).is_err());
    }

    #[test]
    fn supprimer_un_compte_puis_annuler_garde_sa_place() {
        let mut f = Fichier::en_memoire().unwrap();
        let a = compte(&mut f, "A", TypeCompte::CompteCourant);
        let b = compte(&mut f, "B", TypeCompte::CompteCourant);
        f.ranger_comptes(&[(1, vec![b, a])]).unwrap();
        f.supprimer_compte(b).unwrap();
        assert_eq!(plan(&f)[0].1, noms(&["A"]));
        f.annuler().unwrap();
        assert_eq!(plan(&f)[0].1, noms(&["B", "A"]));
    }

    #[test]
    fn tri_enregistre_dans_le_fichier() {
        let mut f = Fichier::en_memoire().unwrap();
        let a = compte(&mut f, "A", TypeCompte::CompteCourant);
        f.definir_tri_comptes(TriComptes::Activite).unwrap();
        assert_eq!(f.tri_comptes().unwrap(), TriComptes::Activite);
        f.ajouter_operation(&Operation::nouvelle(
            OperationId(0),
            a,
            jour(),
            Montant::centimes(-100),
        ))
        .unwrap();
        assert_eq!(
            f.dernieres_activites().unwrap().get(&a).map(String::as_str),
            Some("2026-11-02")
        );
    }

    #[test]
    fn migration_d_un_fichier_existant() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Comptes.pointo");
        let mut f = Fichier::creer(&chemin).unwrap();
        compte(&mut f, "Zèbre", TypeCompte::CompteCourant);
        compte(&mut f, "Alpha", TypeCompte::CompteCourant);
        compte(&mut f, "PEA", TypeCompte::Pea);
        f.definir_tri_comptes(TriComptes::Nom).unwrap();
        f.fermer();
        let c = crate::connexion_sur(&chemin, None, None).unwrap();
        c.execute_batch(DEFAIRE_MIGRATION_14).unwrap();
        drop(c);
        let _ = std::fs::remove_dir_all(sauvegarde::dossier_sauvegardes(&chemin));

        let f = Fichier::ouvrir(&chemin).unwrap();
        assert_eq!(f.version_format().unwrap(), migrations::VERSION_COURANTE);
        assert_eq!(sauvegarde::lister_sauvegardes(&chemin).unwrap().len(), 1);
        let p = plan(&f);
        // Mêmes catégories et même ordre qu'avant (par nom dans chaque groupe).
        assert_eq!(p[0], ("Comptes courants".into(), noms(&["Alpha", "Zèbre"])));
        assert_eq!(p[2], ("Placements".into(), noms(&["PEA"])));
        assert_eq!(f.tri_comptes().unwrap(), TriComptes::Manuel);
        assert!(!f.peut_annuler().unwrap());
    }
}

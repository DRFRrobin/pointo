//! Placements titre par titre (étape 3, tâche 3.10) : titres, cours saisis à la main,
//! achats, ventes et dividendes d'un compte de placement. Le calcul des positions est dans
//! `pointo_core::placement`.
//!
//! Chaque mouvement passe par une opération du compte de placement (l'argent du compte) :
//! achat en débit, vente et dividende en crédit. Achats et ventes ne sont ni dépense ni
//! revenu ; un dividende va dans la catégorie de revenu « Dividendes », créée au besoin.

use std::collections::BTreeMap;

use pointo_core::categorie::NatureCategorie;
use pointo_core::placement::{
    formater_quantite, positions, valorisation_totale, Mouvement, NatureMouvement, Position, Titre,
};
use pointo_core::{
    CompteId, Date, GroupeCompte, Montant, MouvementId, Operation, OperationId, TitreId,
};
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Catégorie de revenu des dividendes, créée au besoin.
pub const CATEGORIE_DIVIDENDES: &str = "Dividendes";

const COLONNES: &str = "id, compte_id, titre_id, date, nature, quantite, montant, operation_id";

fn mouvement_depuis(r: &Row<'_>) -> rusqlite::Result<(Mouvement, String, String)> {
    Ok((
        Mouvement {
            id: MouvementId(r.get(0)?),
            compte_id: CompteId(r.get(1)?),
            titre_id: TitreId(r.get(2)?),
            date: Date::default(),
            nature: NatureMouvement::Achat,
            quantite: r.get(5)?,
            montant: Montant::centimes(r.get(6)?),
            operation_id: r.get::<_, Option<i64>>(7)?.map(OperationId),
        },
        r.get(3)?,
        r.get(4)?,
    ))
}

fn completer((mut m, date, nature): (Mouvement, String, String)) -> ResultatStockage<Mouvement> {
    m.date = date
        .parse()
        .map_err(|_| ErreurStockage::DonneeInvalide(format!("date « {date} »")))?;
    m.nature = NatureMouvement::depuis_code(&nature)
        .ok_or_else(|| ErreurStockage::DonneeInvalide(format!("mouvement « {nature} »")))?;
    Ok(m)
}

/// Le mouvement de titres d'une opération, s'il y en a un.
pub(crate) fn mouvement_de(
    c: &Connection,
    operation: OperationId,
) -> ResultatStockage<Option<MouvementId>> {
    Ok(c.query_row(
        "SELECT id FROM mouvement_titre WHERE operation_id = ?1",
        [operation.0],
        |r| r.get(0),
    )
    .optional()?
    .map(MouvementId))
}

/// Position d'un titre accompagnée de son nom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionNommee {
    pub titre: Titre,
    pub position: Position,
    /// Date du cours retenu.
    pub date_cours: Option<Date>,
}

impl Fichier {
    /// Le mouvement de titres (achat, vente, dividende) d'une opération, s'il y en a un.
    pub fn mouvement_de_operation(
        &self,
        operation: OperationId,
    ) -> ResultatStockage<Option<MouvementId>> {
        mouvement_de(&self.connexion, operation)
    }

    /// Crée un titre ; un titre de même ISIN (ou, sans ISIN, de même nom) est réutilisé.
    pub fn titre_ou_creer(&mut self, nom: &str, isin: Option<&str>) -> ResultatStockage<TitreId> {
        let nom = nom.trim();
        let isin = isin
            .map(|i| i.trim().to_uppercase())
            .filter(|i| !i.is_empty());
        if nom.is_empty() {
            return Err(ErreurStockage::DonneeInvalide(
                "le nom du titre est vide".into(),
            ));
        }
        if let Some(i) = &isin {
            if i.len() != 12 || !i.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(ErreurStockage::DonneeInvalide(format!(
                    "code ISIN invalide : « {i} » (12 lettres et chiffres)"
                )));
            }
        }
        let existant: Option<i64> = match &isin {
            Some(i) => self
                .connexion
                .query_row("SELECT id FROM titre WHERE isin = ?1", [i], |r| r.get(0))
                .optional()?,
            None => self
                .connexion
                .query_row(
                    "SELECT id FROM titre WHERE nom = ?1 COLLATE NOCASE",
                    [nom],
                    |r| r.get(0),
                )
                .optional()?,
        };
        if let Some(id) = existant {
            return Ok(TitreId(id));
        }
        self.ecrire()?;
        self.connexion.execute(
            "INSERT INTO titre (nom, isin) VALUES (?1, ?2)",
            params![nom, isin],
        )?;
        Ok(TitreId(self.connexion.last_insert_rowid()))
    }

    pub fn lister_titres(&self) -> ResultatStockage<Vec<Titre>> {
        let mut req = self
            .connexion
            .prepare("SELECT id, nom, isin FROM titre ORDER BY nom COLLATE NOCASE")?;
        let lignes = req.query_map([], |r| {
            Ok(Titre {
                id: TitreId(r.get(0)?),
                nom: r.get(1)?,
                isin: r.get(2)?,
            })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    fn obtenir_titre(&self, id: TitreId) -> ResultatStockage<Titre> {
        self.connexion
            .query_row(
                "SELECT id, nom, isin FROM titre WHERE id = ?1",
                [id.0],
                |r| {
                    Ok(Titre {
                        id: TitreId(r.get(0)?),
                        nom: r.get(1)?,
                        isin: r.get(2)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("titre {id}")))
    }

    /// Enregistre le cours d'un titre à une date (remplace celui du même jour).
    pub fn definir_cours(
        &mut self,
        titre: TitreId,
        date: Date,
        prix: Montant,
    ) -> ResultatStockage<()> {
        if prix.est_debit() {
            return Err(ErreurStockage::DonneeInvalide(
                "un cours ne peut pas être négatif".into(),
            ));
        }
        self.obtenir_titre(titre)?;
        self.ecrire()?;
        self.connexion.execute(
            "INSERT INTO cours_titre (titre_id, date, prix) VALUES (?1, ?2, ?3)
             ON CONFLICT (titre_id, date) DO UPDATE SET prix = excluded.prix",
            params![titre.0, date.to_string(), prix.en_centimes()],
        )?;
        Ok(())
    }

    /// Dernier cours connu d'un titre au jour `jour` inclus, et sa date.
    pub fn cours_au(
        &self,
        titre: TitreId,
        jour: Date,
    ) -> ResultatStockage<Option<(Date, Montant)>> {
        let ligne: Option<(String, i64)> = self
            .connexion
            .query_row(
                "SELECT date, prix FROM cours_titre WHERE titre_id = ?1 AND date <= ?2
                 ORDER BY date DESC LIMIT 1",
                params![titre.0, jour.to_string()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        ligne
            .map(|(d, p)| {
                d.parse()
                    .map(|d| (d, Montant::centimes(p)))
                    .map_err(|_| ErreurStockage::DonneeInvalide(format!("date « {d} »")))
            })
            .transpose()
    }

    /// Mouvements d'un compte, par date.
    pub fn mouvements_du_compte(&self, compte: CompteId) -> ResultatStockage<Vec<Mouvement>> {
        let mut req = self.connexion.prepare(&format!(
            "SELECT {COLONNES} FROM mouvement_titre WHERE compte_id = ?1 ORDER BY date, id"
        ))?;
        let lignes = req.query_map([compte.0], mouvement_depuis)?;
        lignes
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(completer)
            .collect()
    }

    /// Ajoute un achat, une vente ou un dividende, avec son opération sur le compte. Une seule
    /// commande pour Ctrl+Z. Une vente de plus de parts que détenues est refusée.
    pub fn ajouter_mouvement(&mut self, m: &Mouvement) -> ResultatStockage<MouvementId> {
        let compte = self.obtenir_compte(m.compte_id)?;
        if compte.groupe != GroupeCompte::Placements {
            return Err(ErreurStockage::DonneeInvalide(
                "les titres se tiennent sur un compte de placement (compte-titres, PEA…)".into(),
            ));
        }
        m.valider()
            .map_err(|e| ErreurStockage::DonneeInvalide(e.to_string()))?;
        let titre = self.obtenir_titre(m.titre_id)?;
        // La vente doit rester possible avec les mouvements déjà là.
        let mut tous = self.mouvements_du_compte(m.compte_id)?;
        tous.push(Mouvement {
            id: MouvementId(i64::MAX),
            ..m.clone()
        });
        positions(&tous, &BTreeMap::new())
            .map_err(|e| ErreurStockage::DonneeInvalide(e.to_string()))?;
        self.en_un_lot(|f| {
            let mut op =
                Operation::nouvelle(OperationId(0), m.compte_id, m.date, m.montant_operation());
            op.memo = match m.nature {
                NatureMouvement::Dividende => format!("Dividende {}", titre.nom),
                n => format!(
                    "{} {} × {}",
                    n.libelle(),
                    formater_quantite(m.quantite),
                    titre.nom
                ),
            };
            if m.nature == NatureMouvement::Dividende {
                op.categorie_id = Some(match f.categorie_par_nom(CATEGORIE_DIVIDENDES)? {
                    Some(c) => c,
                    None => {
                        f.creer_categorie(None, CATEGORIE_DIVIDENDES, NatureCategorie::Revenu)?
                    }
                });
            }
            let op_id = f.ajouter_operation(&op)?;
            f.connexion.execute(
                "INSERT INTO mouvement_titre (compte_id, titre_id, date, nature, quantite,
                                              montant, operation_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    m.compte_id.0,
                    m.titre_id.0,
                    m.date.to_string(),
                    m.nature.code(),
                    m.quantite,
                    m.montant.en_centimes(),
                    op_id.0
                ],
            )?;
            Ok(MouvementId(f.connexion.last_insert_rowid()))
        })
    }

    /// Achat sans opération sur le compte : des parts reprises d'un autre logiciel, dont
    /// l'argent n'est pas passé par ici.
    pub(crate) fn ajouter_parts_sans_argent(&mut self, m: &Mouvement) -> ResultatStockage<()> {
        m.valider()
            .map_err(|e| ErreurStockage::DonneeInvalide(e.to_string()))?;
        self.ecrire()?;
        self.connexion.execute(
            "INSERT INTO mouvement_titre (compte_id, titre_id, date, nature, quantite, montant)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                m.compte_id.0,
                m.titre_id.0,
                m.date.to_string(),
                m.nature.code(),
                m.quantite,
                m.montant.en_centimes()
            ],
        )?;
        Ok(())
    }

    /// Supprime un mouvement et son opération (une seule commande pour Ctrl+Z). Retirer un
    /// achat qui rendrait une vente impossible est refusé.
    pub fn supprimer_mouvement(&mut self, id: MouvementId) -> ResultatStockage<()> {
        let m = self
            .connexion
            .query_row(
                &format!("SELECT {COLONNES} FROM mouvement_titre WHERE id = ?1"),
                [id.0],
                mouvement_depuis,
            )
            .optional()?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("mouvement {id}")))
            .and_then(completer)?;
        self.verifier_retrait_mouvement(m.compte_id, id)?;
        self.en_un_lot(|f| match m.operation_id {
            Some(op) => f.supprimer_operation(op, true),
            None => {
                f.connexion
                    .execute("DELETE FROM mouvement_titre WHERE id = ?1", [id.0])?;
                Ok(())
            }
        })
    }

    /// Refuse de retirer un mouvement si une vente devenait impossible (plus de parts vendues
    /// que détenues) : les positions, la valeur du compte, l'Accueil et les rapports ne
    /// pourraient plus se calculer.
    pub(crate) fn verifier_retrait_mouvement(
        &self,
        compte: CompteId,
        id: MouvementId,
    ) -> ResultatStockage<()> {
        let restants: Vec<_> = self
            .mouvements_du_compte(compte)?
            .into_iter()
            .filter(|x| x.id != id)
            .collect();
        positions(&restants, &BTreeMap::new())
            .map(|_| ())
            .map_err(|e| ErreurStockage::DonneeInvalide(e.to_string()))
    }

    /// Positions d'un compte au jour `jour` (mouvements et cours jusqu'à ce jour).
    pub fn positions_du_compte(
        &self,
        compte: CompteId,
        jour: Date,
    ) -> ResultatStockage<Vec<PositionNommee>> {
        let mouvements: Vec<_> = self
            .mouvements_du_compte(compte)?
            .into_iter()
            .filter(|m| m.date <= jour)
            .collect();
        let mut cours = BTreeMap::new();
        let mut dates = BTreeMap::new();
        for t in mouvements.iter().map(|m| m.titre_id) {
            if let Some((d, p)) = self.cours_au(t, jour)? {
                cours.insert(t, p);
                dates.insert(t, d);
            }
        }
        let ps = positions(&mouvements, &cours)
            .map_err(|e| ErreurStockage::DonneeInvalide(e.to_string()))?;
        let mut res = Vec::new();
        for p in ps {
            res.push(PositionNommee {
                titre: self.obtenir_titre(p.titre_id)?,
                date_cours: dates.get(&p.titre_id).copied(),
                position: p,
            });
        }
        Ok(res)
    }

    /// Valeur des titres d'un compte au jour `jour` (titres sans cours : au prix de revient).
    /// Zéro pour un compte sans titres. S'ajoute au solde du compte (l'argent) pour sa valeur.
    pub fn valeur_titres(&self, compte: CompteId, jour: Date) -> ResultatStockage<Montant> {
        let n: i64 = self.connexion.query_row(
            "SELECT COUNT(*) FROM mouvement_titre WHERE compte_id = ?1",
            [compte.0],
            |r| r.get(0),
        )?;
        if n == 0 {
            return Ok(Montant::ZERO);
        }
        let ps: Vec<Position> = self
            .positions_du_compte(compte, jour)?
            .into_iter()
            .map(|p| p.position)
            .collect();
        Ok(valorisation_totale(&ps))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::placement::UNE_PART;
    use pointo_core::solde::totaux_par_categorie;
    use pointo_core::{Compte, Devise, TypeCompte};

    fn d(m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(2026, m, j).unwrap()
    }

    fn mvt(
        compte: CompteId,
        titre: TitreId,
        j: Date,
        n: NatureMouvement,
        parts: i64,
        c: i64,
    ) -> Mouvement {
        Mouvement {
            id: MouvementId(0),
            compte_id: compte,
            titre_id: titre,
            date: j,
            nature: n,
            quantite: parts * UNE_PART,
            montant: Montant::centimes(c),
            operation_id: None,
        }
    }

    #[test]
    fn achats_vente_dividende_cours_et_valeur_du_compte() {
        let mut f = Fichier::en_memoire().unwrap();
        let courant = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                d(1, 1),
            ))
            .unwrap();
        let cto = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Compte-titres",
                TypeCompte::CompteTitres,
                Devise::EUR,
                Montant::centimes(500_000),
                d(1, 1),
            ))
            .unwrap();
        let al = f
            .titre_ou_creer("Air Liquide", Some("fr0000120073"))
            .unwrap();
        assert_eq!(
            f.titre_ou_creer("AIR LIQUIDE SA", Some("FR0000120073"))
                .unwrap(),
            al
        );
        assert!(f.titre_ou_creer("X", Some("123")).is_err());
        assert!(f
            .ajouter_mouvement(&mvt(courant, al, d(1, 10), NatureMouvement::Achat, 1, 100))
            .is_err());

        f.ajouter_mouvement(&mvt(cto, al, d(1, 10), NatureMouvement::Achat, 10, 101_000))
            .unwrap();
        f.ajouter_mouvement(&mvt(cto, al, d(2, 10), NatureMouvement::Achat, 10, 131_000))
            .unwrap();
        // Trop de parts : refusé.
        assert!(f
            .ajouter_mouvement(&mvt(cto, al, d(3, 1), NatureMouvement::Vente, 25, 1_000))
            .is_err());
        let vente = f
            .ajouter_mouvement(&mvt(cto, al, d(3, 1), NatureMouvement::Vente, 5, 70_000))
            .unwrap();
        f.ajouter_mouvement(&mvt(cto, al, d(4, 1), NatureMouvement::Dividende, 0, 4_500))
            .unwrap();
        f.definir_cours(al, d(4, 20), Montant::centimes(12_500))
            .unwrap();

        let p = f.positions_du_compte(cto, d(5, 1)).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].titre.nom, "Air Liquide");
        assert_eq!(p[0].position.pru, Montant::centimes(11_600));
        assert_eq!(
            p[0].position.plus_value_latente,
            Some(Montant::centimes(13_500))
        );
        assert_eq!(p[0].date_cours, Some(d(4, 20)));
        assert_eq!(
            f.valeur_titres(cto, d(5, 1)).unwrap(),
            Montant::centimes(187_500)
        );
        // Avant le cours : au prix de revient.
        assert_eq!(
            f.valeur_titres(cto, d(3, 15)).unwrap(),
            Montant::centimes(174_000)
        );

        // L'argent : 5 000 − 1 010 − 1 310 + 700 + 45 = 3 425 €. Achats et ventes ne sont
        // ni dépense ni revenu ; le dividende est un revenu.
        let ops = f.operations_du_compte(cto).unwrap();
        assert_eq!(ops.len(), 4);
        assert_eq!(ops[0].memo, "Achat 10 × Air Liquide");
        assert!(ops[0].placement && ops[0].est_virement());
        assert!(!ops[3].placement);
        let solde: Montant = ops.iter().map(|o| o.montant).sum();
        assert_eq!(solde, Montant::centimes(-157_500));
        let totaux = totaux_par_categorie(&ops);
        let div = f.categorie_par_nom(CATEGORIE_DIVIDENDES).unwrap();
        assert_eq!(totaux.len(), 1);
        assert_eq!(totaux[&div], Montant::centimes(4_500));

        // L'opération d'un mouvement ne se modifie pas dans le registre.
        let mut o = ops[0].clone();
        o.montant = Montant::centimes(-1);
        assert!(f.modifier_operation(&o, false).is_err());
        o.montant = ops[0].montant;
        o.memo = "Achat initial".into();
        f.modifier_operation(&o, false).unwrap();

        // Retirer les deux achats rendrait la vente impossible.
        let achats: Vec<_> = f.mouvements_du_compte(cto).unwrap()[..2]
            .iter()
            .map(|m| m.id)
            .collect();
        f.supprimer_mouvement(achats[0]).unwrap();
        assert!(f.supprimer_mouvement(achats[1]).is_err());
        f.annuler().unwrap();
        // Supprimer la vente retire aussi son opération ; Ctrl+Z la remet.
        f.supprimer_mouvement(vente).unwrap();
        assert_eq!(f.operations_du_compte(cto).unwrap().len(), 3);
        assert_eq!(f.mouvements_du_compte(cto).unwrap().len(), 3);
        f.annuler().unwrap();
        assert_eq!(f.operations_du_compte(cto).unwrap().len(), 4);
        assert_eq!(f.mouvements_du_compte(cto).unwrap().len(), 4);
        assert!(f.operations_du_compte(cto).unwrap()[2].placement);

        // Supprimer en lot les deux achats : chacun seul passerait, ensemble non. Refusé en
        // cours de route, le lot est défait en entier (une transaction) : rien n'a changé, pas
        // même la pile « rétablir » de la suppression annulée juste avant.
        let mouvements = f.mouvements_du_compte(cto).unwrap();
        let deux_achats = [
            mouvements[0].operation_id.unwrap(),
            mouvements[1].operation_id.unwrap(),
        ];
        assert!(f.peut_refaire().unwrap());
        assert!(f.supprimer_operations(&deux_achats, true).is_err());
        assert_eq!(f.operations_du_compte(cto).unwrap().len(), 4);
        assert!(f.peut_refaire().unwrap());

        // Supprimer dans le registre l'opération du seul achat restant rendrait la vente
        // impossible : refusé, sinon la valeur du compte ne se calculerait plus.
        f.supprimer_operation(mouvements[0].operation_id.unwrap(), false)
            .unwrap();
        let achat = &mouvements[1];
        assert_eq!(achat.nature, NatureMouvement::Achat);
        assert!(f
            .supprimer_operation(achat.operation_id.unwrap(), true)
            .is_err());
        assert!(f.valeur_titres(cto, d(5, 1)).is_ok());
        // L'opération d'un dividende, elle, se supprime avec son mouvement.
        let dividende = &mouvements[3];
        assert_eq!(dividende.nature, NatureMouvement::Dividende);
        f.supprimer_operation(dividende.operation_id.unwrap(), false)
            .unwrap();
        assert_eq!(f.mouvements_du_compte(cto).unwrap().len(), 2);
    }
}

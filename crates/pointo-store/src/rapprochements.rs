//! Pointage et rapprochement (F-38 à F-42, étape 1c).
//!
//! Un rapprochement *en cours* (`date_cloture` vide) survit à la fermeture du fichier : c'est
//! la « pause ». Terminer le rapprochement passe les opérations pointées à « rapproché » ;
//! s'il reste un écart, une opération « Écart de rapprochement » peut le résorber.

use pointo_core::date::Date;
use pointo_core::{
    CompteId, Erreur, EtatPointage, Montant, Operation, OperationId, Rapprochement, RapprochementId,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::conversion::vers_texte;
use crate::operations::{inserer_operation, lire_operation, operations_du_compte_tx};
use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Libellé de l'opération d'ajustement.
pub const LIBELLE_ECART: &str = "Écart de rapprochement";

fn date_de(texte: &str) -> ResultatStockage<Date> {
    texte
        .parse()
        .map_err(|_| ErreurStockage::DonneeInvalide(format!("date « {texte} »")))
}

fn lire(c: &Connection, id: RapprochementId) -> ResultatStockage<Rapprochement> {
    c.query_row(
        "SELECT id, compte_id, date_releve, solde_debut, solde_fin, date_cloture, ajustement_id
         FROM rapprochement WHERE id = ?1",
        [id.0],
        ligne,
    )
    .optional()?
    .ok_or_else(|| ErreurStockage::Introuvable(format!("rapprochement {id}")))?
}

fn ligne(r: &rusqlite::Row<'_>) -> rusqlite::Result<ResultatStockage<Rapprochement>> {
    let releve: String = r.get(2)?;
    let cloture: Option<String> = r.get(5)?;
    Ok((|| {
        Ok(Rapprochement {
            id: RapprochementId(r.get(0)?),
            compte_id: CompteId(r.get(1)?),
            date_releve: date_de(&releve)?,
            solde_debut: Montant::centimes(r.get(3)?),
            solde_fin: Montant::centimes(r.get(4)?),
            date_cloture: cloture.as_deref().map(date_de).transpose()?,
            ajustement_id: r.get::<_, Option<i64>>(6)?.map(OperationId),
        })
    })())
}

const COLONNES: &str =
    "id, compte_id, date_releve, solde_debut, solde_fin, date_cloture, ajustement_id";

/// Ce que montre l'écran de rapprochement.
#[derive(Debug, Clone, Serialize)]
pub struct EtatRapprochement {
    pub rapprochement: Rapprochement,
    /// Opérations à examiner (non rapprochées, jusqu'à la date du relevé).
    pub operations: Vec<Operation>,
    pub total_pointe: Montant,
    pub ecart: Montant,
    /// Opérations dont le montant égale l'écart, ou la moitié de l'écart (mauvais signe).
    pub suspects: Vec<OperationId>,
    /// Paires d'opérations qui ressemblent à un doublon.
    pub doublons: Vec<(OperationId, OperationId)>,
}

impl Fichier {
    /// Le rapprochement en cours (ou en pause) du compte, s'il y en a un.
    pub fn rapprochement_en_cours(
        &self,
        compte: CompteId,
    ) -> ResultatStockage<Option<Rapprochement>> {
        self.connexion
            .query_row(
                &format!(
                    "SELECT {COLONNES} FROM rapprochement
                     WHERE compte_id = ?1 AND date_cloture IS NULL ORDER BY id DESC LIMIT 1"
                ),
                [compte.0],
                ligne,
            )
            .optional()?
            .transpose()
    }

    /// Solde de début du prochain rapprochement : solde de fin du dernier rapprochement
    /// clôturé, à défaut le solde d'ouverture du compte.
    pub fn solde_debut_rapprochement(&self, compte: CompteId) -> ResultatStockage<Montant> {
        let dernier: Option<i64> = self
            .connexion
            .query_row(
                "SELECT solde_fin FROM rapprochement
                 WHERE compte_id = ?1 AND date_cloture IS NOT NULL ORDER BY id DESC LIMIT 1",
                [compte.0],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match dernier {
            Some(c) => Montant::centimes(c),
            None => self.obtenir_compte(compte)?.solde_ouverture,
        })
    }

    /// Démarre un rapprochement (on saisit la date et le solde du relevé).
    pub fn demarrer_rapprochement(
        &mut self,
        compte: CompteId,
        date_releve: Date,
        solde_fin: Montant,
    ) -> ResultatStockage<RapprochementId> {
        self.ecrire()?;
        if self.rapprochement_en_cours(compte)?.is_some() {
            return Err(ErreurStockage::DonneeInvalide(
                "un rapprochement est déjà en cours pour ce compte : reprenez-le ou abandonnez-le"
                    .into(),
            ));
        }
        let debut = self.solde_debut_rapprochement(compte)?;
        self.connexion.execute(
            "INSERT INTO rapprochement (compte_id, date_releve, solde_debut, solde_fin)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                compte.0,
                date_releve.to_string(),
                debut.en_centimes(),
                solde_fin.en_centimes()
            ],
        )?;
        Ok(RapprochementId(self.connexion.last_insert_rowid()))
    }

    /// Corrige la date ou le solde du relevé d'un rapprochement en cours.
    pub fn modifier_rapprochement(
        &mut self,
        id: RapprochementId,
        date_releve: Date,
        solde_fin: Montant,
    ) -> ResultatStockage<()> {
        self.ecrire()?;
        if lire(&self.connexion, id)?.date_cloture.is_some() {
            return Err(ErreurStockage::DonneeInvalide(
                "ce rapprochement est déjà clôturé".into(),
            ));
        }
        self.connexion.execute(
            "UPDATE rapprochement SET date_releve = ?2, solde_fin = ?3 WHERE id = ?1",
            params![id.0, date_releve.to_string(), solde_fin.en_centimes()],
        )?;
        Ok(())
    }

    /// Abandonne un rapprochement en cours. Les opérations pointées le restent.
    pub fn abandonner_rapprochement(&mut self, id: RapprochementId) -> ResultatStockage<()> {
        self.ecrire()?;
        if lire(&self.connexion, id)?.date_cloture.is_some() {
            return Err(ErreurStockage::DonneeInvalide(
                "ce rapprochement est déjà clôturé".into(),
            ));
        }
        self.connexion
            .execute("DELETE FROM rapprochement WHERE id = ?1", [id.0])?;
        Ok(())
    }

    /// Clic ou barre d'espace sur l'état d'une opération (F-38) : non pointé ↔ pointé.
    /// Une opération rapprochée ne bascule pas.
    pub fn basculer_pointage(&mut self, id: OperationId) -> ResultatStockage<EtatPointage> {
        self.ecrire()?;
        let op = lire_operation(&self.connexion, id)?;
        let nouveau = op.etat.basculer()?;
        self.connexion.execute(
            "UPDATE operation SET etat = ?2 WHERE id = ?1",
            params![id.0, vers_texte(&nouveau)?],
        )?;
        Ok(nouveau)
    }

    /// Pointe (ou dépointe) plusieurs opérations d'un coup, en **un seul** Ctrl+Z : sélection
    /// au clavier ou à la souris dans le registre. Les opérations rapprochées et celles déjà
    /// dans l'état voulu sont laissées telles quelles. Retourne le nombre d'opérations changées.
    pub fn pointer_operations(
        &mut self,
        ids: &[OperationId],
        pointe: bool,
    ) -> ResultatStockage<usize> {
        let voulu = if pointe {
            EtatPointage::Pointe
        } else {
            EtatPointage::NonPointe
        };
        let mut a_changer = Vec::new();
        for &id in ids {
            let op = lire_operation(&self.connexion, id)?;
            if op.etat != EtatPointage::Rapproche && op.etat != voulu {
                a_changer.push(id);
            }
        }
        if a_changer.is_empty() {
            return Ok(0);
        }
        self.en_un_lot(|f| {
            f.en_transaction(|f| {
                for id in &a_changer {
                    f.connexion.execute(
                        "UPDATE operation SET etat = ?2 WHERE id = ?1",
                        params![id.0, vers_texte(&voulu)?],
                    )?;
                }
                Ok(a_changer.len())
            })
        })
    }

    /// L'état complet d'un rapprochement pour l'écran (total pointé, écart, aides).
    pub fn etat_rapprochement(&self, id: RapprochementId) -> ResultatStockage<EtatRapprochement> {
        let rapprochement = lire(&self.connexion, id)?;
        let toutes = operations_du_compte_tx(&self.connexion, rapprochement.compte_id)?;
        let operations: Vec<Operation> = rapprochement
            .a_examiner(&toutes)
            .into_iter()
            .cloned()
            .collect();
        Ok(EtatRapprochement {
            total_pointe: rapprochement.total_pointe(&toutes),
            ecart: rapprochement.ecart(&toutes),
            suspects: rapprochement
                .suspects(&toutes)
                .iter()
                .map(|o| o.id)
                .collect(),
            doublons: rapprochement
                .doublons_probables(&toutes)
                .iter()
                .map(|(a, b)| (a.id, b.id))
                .collect(),
            operations,
            rapprochement,
        })
    }

    /// Termine un rapprochement. Avec un écart non nul, refuse, sauf si `ajuster` est vrai :
    /// une opération « Écart de rapprochement » est alors créée pour le résorber.
    /// Retourne le nombre d'opérations rapprochées (ajustement compris).
    pub fn terminer_rapprochement(
        &mut self,
        id: RapprochementId,
        ajuster: bool,
        aujourd_hui: Date,
    ) -> ResultatStockage<usize> {
        self.ecrire()?;
        let mut rappro = lire(&self.connexion, id)?;
        if rappro.date_cloture.is_some() {
            return Err(ErreurStockage::DonneeInvalide(
                "ce rapprochement est déjà clôturé".into(),
            ));
        }
        let tx = self.connexion.transaction()?;
        let mut ops = operations_du_compte_tx(&tx, rappro.compte_id)?;
        let ecart = rappro.ecart(&ops);
        if !ecart.est_nul() {
            if !ajuster {
                return Err(Erreur::EcartNonNul { ecart }.into());
            }
            let mut ajustement =
                Operation::nouvelle(OperationId(0), rappro.compte_id, rappro.date_releve, ecart);
            ajustement.memo = LIBELLE_ECART.to_owned();
            ajustement.etat = EtatPointage::Pointe;
            let aid = inserer_operation(&tx, &ajustement)?;
            rappro.ajustement_id = Some(aid);
            ajustement.id = aid;
            ops.push(ajustement);
        }
        let avant: Vec<(OperationId, EtatPointage)> = ops.iter().map(|o| (o.id, o.etat)).collect();
        let nombre = rappro.terminer(&mut ops, aujourd_hui)?;
        for (op, (_, etat_avant)) in ops.iter().zip(avant) {
            if op.etat != etat_avant {
                tx.execute(
                    "UPDATE operation SET etat = ?2, rapprochement_id = ?3 WHERE id = ?1",
                    params![op.id.0, vers_texte(&op.etat)?, id.0],
                )?;
            }
        }
        tx.execute(
            "UPDATE rapprochement SET date_cloture = ?2, ajustement_id = ?3 WHERE id = ?1",
            params![
                id.0,
                aujourd_hui.to_string(),
                rappro.ajustement_id.map(|a| a.0)
            ],
        )?;
        tx.commit()?;
        Ok(nombre)
    }

    /// Historique des rapprochements clôturés d'un compte, le plus récent d'abord (F-42).
    pub fn historique_rapprochements(
        &self,
        compte: CompteId,
    ) -> ResultatStockage<Vec<Rapprochement>> {
        let mut req = self.connexion.prepare(&format!(
            "SELECT {COLONNES} FROM rapprochement
             WHERE compte_id = ?1 AND date_cloture IS NOT NULL ORDER BY id DESC"
        ))?;
        let lignes = req.query_map([compte.0], ligne)?;
        lignes.map(|l| l?).collect()
    }

    /// Annule le **dernier** rapprochement clôturé du compte : ses opérations redeviennent
    /// « pointées » et l'éventuelle opération d'écart est supprimée (F-42).
    pub fn annuler_dernier_rapprochement(&mut self, compte: CompteId) -> ResultatStockage<()> {
        self.ecrire()?;
        let dernier = self
            .historique_rapprochements(compte)?
            .into_iter()
            .next()
            .ok_or_else(|| ErreurStockage::Introuvable("rapprochement clôturé".into()))?;
        let tx = self.connexion.transaction()?;
        if let Some(a) = dernier.ajustement_id {
            tx.execute("DELETE FROM operation WHERE id = ?1", [a.0])?;
        }
        tx.execute(
            "UPDATE operation SET etat = 'pointe', rapprochement_id = NULL
             WHERE rapprochement_id = ?1",
            [dernier.id.0],
        )?;
        tx.execute("DELETE FROM rapprochement WHERE id = ?1", [dernier.id.0])?;
        tx.commit()?;
        Ok(())
    }
}

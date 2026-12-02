//! Virements entre comptes : deux opérations liées, créées, modifiées et supprimées ensemble
//! dans une même transaction (F-26 à F-28), et prélèvement de carte à débit différé (F-06).

use pointo_core::date::Date;
use pointo_core::virement::NouveauVirement;
use pointo_core::Erreur;
use pointo_core::{
    CompteId, EtatPointage, Montant, Operation, OperationId, TypeCompte, VirementId,
};
use rusqlite::{params, Connection};

use crate::operations::{inserer_operation, lire_operation, mettre_a_jour_operation};
use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Données saisies pour un virement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemandeVirement {
    pub date: Date,
    pub compte_source: CompteId,
    pub compte_destination: CompteId,
    /// Montant débité (positif) dans la devise du compte source.
    pub montant_debite: Montant,
    /// Montant crédité (positif) dans la devise du compte destination. Pour deux comptes de
    /// même devise, il est égal au montant débité (F-27).
    pub montant_credite: Montant,
    pub memo: String,
}

fn jambes(c: &Connection, id: VirementId) -> ResultatStockage<(OperationId, OperationId)> {
    c.query_row(
        "SELECT operation_sortie_id, operation_entree_id FROM virement WHERE id = ?1",
        [id.0],
        |r| Ok((OperationId(r.get(0)?), OperationId(r.get(1)?))),
    )
    .map_err(|_| ErreurStockage::Introuvable(format!("virement {id}")))
}

pub(crate) fn supprimer_virement_tx(tx: &Connection, id: VirementId) -> ResultatStockage<()> {
    tx.execute("DELETE FROM operation WHERE virement_id = ?1", [id.0])?;
    tx.execute("DELETE FROM virement WHERE id = ?1", [id.0])?;
    Ok(())
}

impl Fichier {
    fn verifier_demande(&self, d: &DemandeVirement) -> ResultatStockage<()> {
        if d.compte_source == d.compte_destination {
            return Err(ErreurStockage::DonneeInvalide(
                "le compte source et le compte destination doivent être différents".into(),
            ));
        }
        let source = self.obtenir_compte(d.compte_source)?;
        let destination = self.obtenir_compte(d.compte_destination)?;
        if source.devise == destination.devise && d.montant_debite != d.montant_credite {
            return Err(Erreur::MontantInvalide(
                "entre deux comptes de même devise, le montant reçu est celui envoyé".into(),
            )
            .into());
        }
        Ok(())
    }

    /// Crée un virement : la sortie et l'entrée, ou rien (F-26).
    pub fn creer_virement(&mut self, d: &DemandeVirement) -> ResultatStockage<VirementId> {
        self.ecrire()?;
        self.verifier_demande(d)?;
        let tx = self.connexion.transaction()?;
        let id = creer_virement_tx(&tx, d)?;
        tx.commit()?;
        Ok(id)
    }

    /// Les deux opérations d'un virement : (sortie, entrée).
    pub fn obtenir_virement(&self, id: VirementId) -> ResultatStockage<(Operation, Operation)> {
        let (s, e) = jambes(&self.connexion, id)?;
        Ok((
            lire_operation(&self.connexion, s)?,
            lire_operation(&self.connexion, e)?,
        ))
    }

    /// Modifie les deux jambes ensemble.
    pub fn modifier_virement(
        &mut self,
        id: VirementId,
        d: &DemandeVirement,
        confirme: bool,
    ) -> ResultatStockage<()> {
        self.ecrire()?;
        self.verifier_demande(d)?;
        let (s, e) = jambes(&self.connexion, id)?;
        let mut sortie = lire_operation(&self.connexion, s)?;
        let mut entree = lire_operation(&self.connexion, e)?;
        let (avant_sortie, avant_entree) = (sortie.clone(), entree.clone());
        if !confirme
            && (sortie.etat == EtatPointage::Rapproche || entree.etat == EtatPointage::Rapproche)
        {
            return Err(Erreur::OperationRapprochee.into());
        }
        let (nouvelle_sortie, nouvelle_entree, _) = NouveauVirement {
            id,
            date: d.date,
            compte_source: d.compte_source,
            compte_destination: d.compte_destination,
            montant_debite: d.montant_debite,
            montant_credite: d.montant_credite,
        }
        .operations(s, e)?;
        // Une jambe qui change de compte perd son pointage : il valait pour le relevé de
        // l'ancien compte, pas pour celui du nouveau (sinon le solde pointé et le prochain
        // rapprochement du nouveau compte seraient faussés).
        for (jambe, compte) in [
            (&mut sortie, nouvelle_sortie.compte_id),
            (&mut entree, nouvelle_entree.compte_id),
        ] {
            if jambe.compte_id != compte {
                jambe.etat = EtatPointage::NonPointe;
                jambe.rapprochement_id = None;
            }
        }
        sortie.compte_id = nouvelle_sortie.compte_id;
        sortie.date = d.date;
        sortie.montant = nouvelle_sortie.montant;
        sortie.memo.clone_from(&d.memo);
        entree.compte_id = nouvelle_entree.compte_id;
        entree.date = d.date;
        entree.montant = nouvelle_entree.montant;
        entree.memo.clone_from(&d.memo);
        let tx = self.connexion.transaction()?;
        for (avant, apres) in [(&avant_sortie, &sortie), (&avant_entree, &entree)] {
            if avant.etat == EtatPointage::Rapproche {
                crate::audit::tracer(
                    &tx,
                    "modification d'un virement rapproché",
                    avant,
                    Some(apres),
                )?;
            }
        }
        mettre_a_jour_operation(&tx, &sortie)?;
        mettre_a_jour_operation(&tx, &entree)?;
        tx.commit()?;
        Ok(())
    }

    pub fn supprimer_virement(&mut self, id: VirementId, confirme: bool) -> ResultatStockage<()> {
        self.ecrire()?;
        let (s, e) = jambes(&self.connexion, id)?;
        let mut rapprochees = Vec::new();
        for op in [s, e] {
            let o = lire_operation(&self.connexion, op)?;
            if o.etat == EtatPointage::Rapproche {
                if !confirme {
                    return Err(Erreur::OperationRapprochee.into());
                }
                rapprochees.push(o);
            }
        }
        let tx = self.connexion.transaction()?;
        for o in &rapprochees {
            crate::audit::tracer(&tx, "suppression d'un virement rapproché", o, None)?;
        }
        supprimer_virement_tx(&tx, id)?;
        tx.commit()?;
        Ok(())
    }

    /// Génère, pour le mois donné, le virement de prélèvement de chaque carte à débit différé
    /// ouverte (F-06). Idempotent : un prélèvement déjà généré pour ce mois n'est pas recréé.
    /// Retourne les virements créés.
    pub fn generer_prelevements_carte(
        &mut self,
        annee: i32,
        mois: u32,
    ) -> ResultatStockage<Vec<VirementId>> {
        self.ecrire()?;
        let cartes: Vec<_> = self
            .lister_comptes()?
            .into_iter()
            .filter(|c| c.type_compte == TypeCompte::CarteDebitDiffere && !c.ferme)
            .collect();
        let mut crees = Vec::new();
        let tx = self.connexion.transaction()?;
        for carte in cartes {
            let memo = format!("Prélèvement carte {} {annee}-{mois:02}", carte.nom);
            let deja: i64 = tx.query_row(
                "SELECT COUNT(*) FROM operation WHERE compte_id = ?1 AND memo = ?2
                 AND virement_id IS NOT NULL",
                params![carte.id.0, memo],
                |r| r.get(0),
            )?;
            if deja > 0 {
                continue;
            }
            let ops = crate::operations::operations_du_compte_tx(&tx, carte.id)?;
            let Some(nv) =
                pointo_core::carte::prelevement_du_mois(&carte, &ops, annee, mois, VirementId(0))?
            else {
                continue;
            };
            let d = DemandeVirement {
                date: nv.date,
                compte_source: nv.compte_source,
                compte_destination: nv.compte_destination,
                montant_debite: nv.montant_debite,
                montant_credite: nv.montant_credite,
                memo,
            };
            crees.push(creer_virement_tx(&tx, &d)?);
        }
        tx.commit()?;
        Ok(crees)
    }
}

pub(crate) fn creer_virement_tx(
    tx: &Connection,
    d: &DemandeVirement,
) -> ResultatStockage<VirementId> {
    tx.execute(
        "INSERT INTO virement (operation_sortie_id, operation_entree_id) VALUES (0, 0)",
        [],
    )?;
    let id = VirementId(tx.last_insert_rowid());
    let (mut sortie, mut entree, _) = NouveauVirement {
        id,
        date: d.date,
        compte_source: d.compte_source,
        compte_destination: d.compte_destination,
        montant_debite: d.montant_debite,
        montant_credite: d.montant_credite,
    }
    .operations(OperationId(0), OperationId(0))?;
    sortie.memo.clone_from(&d.memo);
    entree.memo.clone_from(&d.memo);
    let s = inserer_operation(tx, &sortie)?;
    let e = inserer_operation(tx, &entree)?;
    tx.execute(
        "UPDATE virement SET operation_sortie_id = ?2, operation_entree_id = ?3 WHERE id = ?1",
        params![id.0, s.0, e.0],
    )?;
    Ok(id)
}

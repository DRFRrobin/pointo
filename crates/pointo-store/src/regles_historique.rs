//! « Appliquer à l'historique » (F-20) : ce que les règles changeraient aux opérations déjà
//! enregistrées, puis l'application des changements choisis en **un seul** Ctrl+Z.

use std::collections::{HashMap, HashSet};

use pointo_core::regle::{Classeur, Sujet};
use pointo_core::{CategorieId, EtatPointage, Operation, OperationId, RegleId, TiersId};

use crate::{Fichier, ResultatStockage};

/// Une opération que les règles modifieraient.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangementRegle {
    /// L'opération telle qu'elle est aujourd'hui.
    pub operation: Operation,
    /// Nouvelle catégorie ; `None` : inchangée.
    pub categorie: Option<CategorieId>,
    /// Nouveau tiers ; `None` : inchangé.
    pub tiers: Option<TiersId>,
}

impl ChangementRegle {
    /// Le changement écrase-t-il une catégorie ou un tiers déjà choisi ?
    pub fn remplace(&self) -> bool {
        (self.categorie.is_some() && self.operation.categorie_id.is_some())
            || (self.tiers.is_some() && self.operation.tiers_id.is_some())
    }

    pub fn rapprochee(&self) -> bool {
        self.operation.etat == EtatPointage::Rapproche
    }
}

impl Fichier {
    /// Opérations que les règles changeraient, de la plus récente à la plus ancienne. Avec
    /// `seulement`, celles que cette règle-là classe (une règle plus prioritaire passe devant).
    /// Virements, opérations ventilées et mouvements de titres ne sont jamais proposés : leur
    /// classement ne vient pas d'une catégorie unique.
    pub fn apercu_regles_historique(
        &self,
        seulement: Option<RegleId>,
    ) -> ResultatStockage<Vec<ChangementRegle>> {
        let regles = self.lister_regles()?;
        let classeur = Classeur::nouveau(&regles);
        let noms: HashMap<i64, String> = self
            .lister_tiers()?
            .into_iter()
            .map(|t| (t.id.0, t.nom))
            .collect();
        let titres: HashSet<i64> = {
            let mut req = self.connexion.prepare(
                "SELECT operation_id FROM mouvement_titre WHERE operation_id IS NOT NULL",
            )?;
            let ids = req.query_map([], |r| r.get(0))?;
            ids.collect::<Result<_, _>>()?
        };
        let mut changements = Vec::new();
        for compte in self.lister_comptes()? {
            for operation in self.operations_du_compte(compte.id)? {
                if operation.virement_id.is_some()
                    || operation.ventilation_source.is_some()
                    || !operation.ventilation.is_empty()
                    || titres.contains(&operation.id.0)
                {
                    continue;
                }
                let nom = operation.tiers_id.and_then(|t| noms.get(&t.0));
                let libelles: Vec<&str> = nom
                    .into_iter()
                    .chain(operation.libelle_bancaire.as_ref())
                    .map(String::as_str)
                    .collect();
                let Some(regle) = classeur.trouver(&Sujet {
                    libelles: &libelles,
                    memo: &operation.memo,
                    montant: Some(operation.montant),
                    compte: Some(operation.compte_id),
                }) else {
                    continue;
                };
                if seulement.is_some_and(|id| id != regle.id) {
                    continue;
                }
                let categorie = regle
                    .categorie
                    .filter(|c| operation.categorie_id != Some(*c));
                let tiers = regle.tiers.filter(|t| operation.tiers_id != Some(*t));
                if categorie.is_some() || tiers.is_some() {
                    changements.push(ChangementRegle {
                        operation,
                        categorie,
                        tiers,
                    });
                }
            }
        }
        changements.sort_by_key(|c| std::cmp::Reverse((c.operation.date, c.operation.id.0)));
        Ok(changements)
    }

    /// Applique les règles aux opérations `choisies` dans l'aperçu, en **un seul** Ctrl+Z, et
    /// rend le nombre d'opérations modifiées. Les changements sont recalculés : une opération
    /// modifiée ou supprimée depuis l'aperçu n'est pas écrasée par une valeur périmée. Montants,
    /// dates et pointage ne bougent pas ; une opération rapprochée laisse une trace au journal.
    pub fn appliquer_regles_historique(
        &mut self,
        seulement: Option<RegleId>,
        choisies: &[OperationId],
    ) -> ResultatStockage<usize> {
        let choisies: HashSet<i64> = choisies.iter().map(|o| o.0).collect();
        let changements: Vec<_> = self
            .apercu_regles_historique(seulement)?
            .into_iter()
            .filter(|c| choisies.contains(&c.operation.id.0))
            .collect();
        if changements.is_empty() {
            return Ok(0);
        }
        self.en_un_lot(|f| {
            for c in &changements {
                let mut op = c.operation.clone();
                op.categorie_id = c.categorie.or(op.categorie_id);
                op.tiers_id = c.tiers.or(op.tiers_id);
                f.modifier_operation(&op, true)?;
            }
            Ok(changements.len())
        })
    }
}

//! Dernier solde de relevé connu pour chaque compte, lu dans un fichier OFX importé
//! (`LEDGERBAL`). Il pré-remplit le rapprochement lancé depuis le registre. Gardé dans la table
//! `parametre` (clé `releve:<compte>`, valeur `AAAA-MM-JJ;centimes`) : ce n'est qu'une
//! proposition, il ne fait pas partie des données annulables.

use pointo_core::date::Date;
use pointo_core::{CompteId, Montant};

use crate::{Fichier, ResultatStockage};

fn cle(compte: CompteId) -> String {
    format!("releve:{}", compte.0)
}

/// Solde final d'un relevé bancaire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoldeReleve {
    pub date: Date,
    pub solde: Montant,
}

impl Fichier {
    /// Dernier solde de relevé mémorisé pour ce compte.
    pub fn dernier_solde_releve(&self, compte: CompteId) -> ResultatStockage<Option<SoldeReleve>> {
        Ok(self.parametre(&cle(compte))?.and_then(|v| {
            let (date, centimes) = v.split_once(';')?;
            Some(SoldeReleve {
                date: date.parse().ok()?,
                solde: Montant::centimes(centimes.parse().ok()?),
            })
        }))
    }

    /// Mémorise le solde d'un relevé importé, sauf s'il est plus ancien que celui déjà connu
    /// (réimport d'un vieux fichier).
    pub fn memoriser_solde_releve(
        &mut self,
        compte: CompteId,
        releve: SoldeReleve,
    ) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
        if let Some(connu) = self.dernier_solde_releve(compte)? {
            if connu.date > releve.date {
                return Ok(());
            }
        }
        self.ecrire_parametre(
            &cle(compte),
            &format!("{};{}", releve.date, releve.solde.en_centimes()),
        )
    }
}

impl Fichier {
    /// Date du dernier import de relevé qui a créé ou complété des opérations de ce compte.
    pub fn date_dernier_import(&self, compte: CompteId) -> ResultatStockage<Option<Date>> {
        let texte: Option<String> = self.connexion.query_row(
            // Les imports sont peu nombreux : pour chacun, l'index `operation_import` dit
            // s'il a touché ce compte, sans parcourir les opérations du compte.
            "SELECT MAX(i.date) FROM import i
             WHERE EXISTS (SELECT 1 FROM operation o
                           WHERE o.import_id = i.id AND o.compte_id = ?1)",
            [compte.0],
            |r| r.get(0),
        )?;
        Ok(texte.and_then(|t| t.get(..10).and_then(|d| d.parse().ok())))
    }

    /// Préférence d'affichage propre au fichier (rapports favoris…), sous la clé `pref:<nom>`.
    pub fn preference(&self, nom: &str) -> ResultatStockage<Option<String>> {
        self.parametre(&format!("pref:{nom}"))
    }

    /// Enregistre une préférence propre au fichier (hors annuler / rétablir).
    pub fn definir_preference(&mut self, nom: &str, valeur: &str) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
        self.ecrire_parametre(&format!("pref:{nom}"), valeur)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise, TypeCompte};

    fn d(m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(2026, m, j).unwrap()
    }

    #[test]
    fn le_plus_recent_gagne() {
        let mut f = Fichier::en_memoire().unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                d(1, 1),
            ))
            .unwrap();
        assert_eq!(f.dernier_solde_releve(c).unwrap(), None);
        let nov = SoldeReleve {
            date: d(11, 30),
            solde: Montant::centimes(184_217),
        };
        f.memoriser_solde_releve(c, nov).unwrap();
        f.memoriser_solde_releve(
            c,
            SoldeReleve {
                date: d(10, 31),
                solde: Montant::centimes(1),
            },
        )
        .unwrap();
        assert_eq!(f.dernier_solde_releve(c).unwrap(), Some(nov));
        assert_eq!(f.date_dernier_import(c).unwrap(), None);
        f.definir_preference("rapports_favoris", "[]").unwrap();
        assert_eq!(
            f.preference("rapports_favoris").unwrap().as_deref(),
            Some("[]")
        );
        assert_eq!(f.preference("inconnue").unwrap(), None);
    }
}

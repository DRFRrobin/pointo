//! Budgets mensuels par catégorie de dépense (étape 3, F-69). Le calcul du suivi est dans
//! `pointo_core::budget` ; ici seulement la lecture et l'écriture de la table `budget`.

use pointo_core::budget::Budget;
use pointo_core::{CategorieId, Devise, Montant};
use rusqlite::{params, OptionalExtension};

use crate::{ErreurStockage, Fichier, ResultatStockage};

impl Fichier {
    /// Fixe le budget mensuel d'une catégorie de dépense dans une devise ; `None` (ou zéro)
    /// le retire. Une seule commande pour Ctrl+Z.
    pub fn definir_budget(
        &mut self,
        categorie: CategorieId,
        devise: Devise,
        montant: Option<Montant>,
    ) -> ResultatStockage<()> {
        self.ecrire()?;
        let nature: String = self
            .connexion
            .query_row(
                "SELECT nature FROM categorie WHERE id = ?1",
                [categorie.0],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("catégorie {categorie}")))?;
        let montant = montant.filter(|m| !m.est_nul());
        match montant {
            None => {
                self.connexion.execute(
                    "DELETE FROM budget WHERE categorie_id = ?1 AND devise = ?2",
                    params![categorie.0, devise.code()],
                )?;
            }
            Some(m) => {
                if nature != "depense" {
                    return Err(ErreurStockage::DonneeInvalide(
                        "un budget se fixe sur une catégorie de dépense".into(),
                    ));
                }
                if m.en_centimes() < 0 {
                    return Err(ErreurStockage::DonneeInvalide(
                        "le budget doit être un montant positif".into(),
                    ));
                }
                self.connexion.execute(
                    "INSERT INTO budget (categorie_id, devise, montant) VALUES (?1, ?2, ?3)
                     ON CONFLICT (categorie_id, devise) DO UPDATE SET montant = excluded.montant",
                    params![categorie.0, devise.code(), m.en_centimes()],
                )?;
            }
        }
        Ok(())
    }

    /// Budgets définis dans une devise, par identifiant de catégorie.
    pub fn budgets(&self, devise: Devise) -> ResultatStockage<Vec<Budget>> {
        let mut requete = self.connexion.prepare(
            "SELECT categorie_id, montant FROM budget WHERE devise = ?1 ORDER BY categorie_id",
        )?;
        let lignes = requete.query_map([devise.code()], |r| {
            Ok(Budget {
                categorie: CategorieId(r.get(0)?),
                montant_mensuel: Montant::centimes(r.get(1)?),
            })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use pointo_core::{CategorieId, Devise, Montant, NatureCategorie};

    use crate::Fichier;

    fn cat(f: &Fichier, nom: &str) -> CategorieId {
        f.categorie_par_nom(nom).unwrap().unwrap()
    }

    #[test]
    fn definir_modifier_retirer_et_annuler() {
        let mut f = Fichier::en_memoire().unwrap();
        let alim = cat(&f, "Alimentation");
        f.definir_budget(alim, Devise::EUR, Some(Montant::centimes(40_000)))
            .unwrap();
        f.definir_budget(alim, Devise::EUR, Some(Montant::centimes(35_000)))
            .unwrap();
        let b = f.budgets(Devise::EUR).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].montant_mensuel, Montant::centimes(35_000));
        assert!(f
            .budgets(Devise::nouvelle("USD").unwrap())
            .unwrap()
            .is_empty());

        f.annuler().unwrap();
        assert_eq!(
            f.budgets(Devise::EUR).unwrap()[0].montant_mensuel,
            Montant::centimes(40_000)
        );

        f.definir_budget(alim, Devise::EUR, Some(Montant::ZERO))
            .unwrap();
        assert!(f.budgets(Devise::EUR).unwrap().is_empty());
        f.annuler().unwrap();
        assert_eq!(f.budgets(Devise::EUR).unwrap().len(), 1);
    }

    #[test]
    fn refuse_un_revenu_et_un_montant_negatif() {
        let mut f = Fichier::en_memoire().unwrap();
        let salaire = cat(&f, "Salaire");
        assert!(f
            .definir_budget(salaire, Devise::EUR, Some(Montant::centimes(1_000)))
            .is_err());
        let loisirs = cat(&f, "Loisirs");
        assert!(f
            .definir_budget(loisirs, Devise::EUR, Some(Montant::centimes(-1_000)))
            .is_err());
        assert!(f
            .definir_budget(CategorieId(9_999), Devise::EUR, Some(Montant::centimes(1)))
            .is_err());
    }

    #[test]
    fn fusion_de_categories_garde_le_budget() {
        let mut f = Fichier::en_memoire().unwrap();
        let loisirs = cat(&f, "Loisirs");
        let sport = f
            .creer_categorie(None, "Sport", NatureCategorie::Depense)
            .unwrap();
        let culture = f
            .creer_categorie(None, "Culture", NatureCategorie::Depense)
            .unwrap();
        f.definir_budget(sport, Devise::EUR, Some(Montant::centimes(3_000)))
            .unwrap();
        f.definir_budget(loisirs, Devise::EUR, Some(Montant::centimes(10_000)))
            .unwrap();
        f.definir_budget(culture, Devise::EUR, Some(Montant::centimes(2_000)))
            .unwrap();
        // La cible a déjà un budget : on garde le sien.
        f.fusionner_categories(sport, loisirs).unwrap();
        // La cible n'en a pas : elle reprend celui de la catégorie fusionnée.
        let hygiene = cat(&f, "Hygiène");
        f.fusionner_categories(culture, hygiene).unwrap();
        let b = f.budgets(Devise::EUR).unwrap();
        assert_eq!(b.len(), 2);
        assert!(b
            .iter()
            .any(|x| x.categorie == loisirs && x.montant_mensuel == Montant::centimes(10_000)));
        assert!(b
            .iter()
            .any(|x| x.categorie == hygiene && x.montant_mensuel == Montant::centimes(2_000)));
    }
}

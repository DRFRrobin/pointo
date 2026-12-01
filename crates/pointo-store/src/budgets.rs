//! Budgets par catégorie de dépense, mensuels ou annuels (étape 3, F-69, F-72). Le calcul du suivi est dans
//! `pointo_core::budget` ; ici seulement la lecture et l'écriture de la table `budget`.

use pointo_core::budget::{Budget, PeriodeBudget};
use pointo_core::{CategorieId, Devise, Montant};
use rusqlite::{params, OptionalExtension};

use crate::{ErreurStockage, Fichier, ResultatStockage};

impl Fichier {
    /// Fixe le budget mensuel (sans report) d'une catégorie de dépense dans une devise ;
    /// `None` (ou zéro) le retire. Une seule commande pour Ctrl+Z.
    pub fn definir_budget(
        &mut self,
        categorie: CategorieId,
        devise: Devise,
        montant: Option<Montant>,
    ) -> ResultatStockage<()> {
        self.definir_budget_complet(categorie, devise, montant, PeriodeBudget::Mensuel, false)
    }

    /// Fixe le budget d'une catégorie de dépense : montant (par mois ou par an), période et
    /// report. `None` (ou zéro) le retire. Le report n'a de sens que pour un budget mensuel :
    /// il est ignoré (enregistré à faux) pour un budget annuel.
    pub fn definir_budget_complet(
        &mut self,
        categorie: CategorieId,
        devise: Devise,
        montant: Option<Montant>,
        periode: PeriodeBudget,
        report: bool,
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
                let report = report && periode == PeriodeBudget::Mensuel;
                self.connexion.execute(
                    "INSERT INTO budget (categorie_id, devise, montant, periode, report)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT (categorie_id, devise) DO UPDATE SET montant = excluded.montant,
                       periode = excluded.periode, report = excluded.report",
                    params![
                        categorie.0,
                        devise.code(),
                        m.en_centimes(),
                        periode.code(),
                        report
                    ],
                )?;
            }
        }
        Ok(())
    }

    /// Budgets définis dans une devise, par identifiant de catégorie.
    pub fn budgets(&self, devise: Devise) -> ResultatStockage<Vec<Budget>> {
        let mut requete = self.connexion.prepare(
            "SELECT categorie_id, montant, periode, report FROM budget WHERE devise = ?1
             ORDER BY categorie_id",
        )?;
        let lignes = requete.query_map([devise.code()], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?;
        let mut budgets = Vec::new();
        for ligne in lignes {
            let (categorie, montant, periode, report) = ligne?;
            let periode = PeriodeBudget::depuis_code(&periode).ok_or_else(|| {
                ErreurStockage::DonneeInvalide(format!("période de budget inconnue : {periode}"))
            })?;
            budgets.push(Budget {
                categorie: CategorieId(categorie),
                montant: Montant::centimes(montant),
                periode,
                report,
            });
        }
        Ok(budgets)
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
        assert_eq!(b[0].montant, Montant::centimes(35_000));
        assert!(f
            .budgets(Devise::nouvelle("USD").unwrap())
            .unwrap()
            .is_empty());

        f.annuler().unwrap();
        assert_eq!(
            f.budgets(Devise::EUR).unwrap()[0].montant,
            Montant::centimes(40_000)
        );

        f.definir_budget(alim, Devise::EUR, Some(Montant::ZERO))
            .unwrap();
        assert!(f.budgets(Devise::EUR).unwrap().is_empty());
        f.annuler().unwrap();
        assert_eq!(f.budgets(Devise::EUR).unwrap().len(), 1);
    }

    #[test]
    fn budget_annuel_et_report_s_enregistrent_et_s_annulent() {
        use pointo_core::budget::PeriodeBudget;
        let mut f = Fichier::en_memoire().unwrap();
        let vacances = cat(&f, "Vacances");
        let loisirs = cat(&f, "Loisirs");
        f.definir_budget_complet(
            vacances,
            Devise::EUR,
            Some(Montant::centimes(150_000)),
            PeriodeBudget::Annuel,
            true, // ignoré pour un budget annuel
        )
        .unwrap();
        f.definir_budget_complet(
            loisirs,
            Devise::EUR,
            Some(Montant::centimes(10_000)),
            PeriodeBudget::Mensuel,
            true,
        )
        .unwrap();
        let b = f.budgets(Devise::EUR).unwrap();
        let v = b.iter().find(|x| x.categorie == vacances).unwrap();
        assert_eq!((v.periode, v.report), (PeriodeBudget::Annuel, false));
        let l = b.iter().find(|x| x.categorie == loisirs).unwrap();
        assert_eq!((l.periode, l.report), (PeriodeBudget::Mensuel, true));

        f.definir_budget_complet(
            loisirs,
            Devise::EUR,
            Some(Montant::centimes(10_000)),
            PeriodeBudget::Mensuel,
            false,
        )
        .unwrap();
        assert!(!f.budgets(Devise::EUR).unwrap().iter().any(|x| x.report));
        f.annuler().unwrap();
        assert!(f.budgets(Devise::EUR).unwrap().iter().any(|x| x.report));
        f.definir_budget(loisirs, Devise::EUR, None).unwrap();
        f.annuler().unwrap();
        let l = f
            .budgets(Devise::EUR)
            .unwrap()
            .into_iter()
            .find(|x| x.categorie == loisirs)
            .unwrap();
        assert!(l.report, "le report revient avec le budget");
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
            .any(|x| x.categorie == loisirs && x.montant == Montant::centimes(10_000)));
        assert!(b
            .iter()
            .any(|x| x.categorie == hygiene && x.montant == Montant::centimes(2_000)));
    }
}

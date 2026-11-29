//! Taux de change saisis à la main et devise de référence (F-09, F-11).

use pointo_core::date::Date;
use pointo_core::{Devise, Montant};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Un taux saisi : 1 unité de `devise` vaut `taux_micro` / 1 000 000 de la devise de référence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TauxChange {
    pub devise: Devise,
    pub date: Date,
    pub taux_micro: i64,
}

impl Fichier {
    /// Devise de référence du fichier (euro par défaut).
    pub fn devise_reference(&self) -> ResultatStockage<Devise> {
        let code: Option<String> = self
            .connexion
            .query_row(
                "SELECT valeur FROM parametre WHERE cle = 'devise_reference'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match code {
            Some(c) => Devise::nouvelle(&c)?,
            None => Devise::EUR,
        })
    }

    pub fn definir_devise_reference(&mut self, devise: Devise) -> ResultatStockage<()> {
        self.ecrire()?;
        self.connexion.execute(
            "INSERT INTO parametre (cle, valeur) VALUES ('devise_reference', ?1)
             ON CONFLICT(cle) DO UPDATE SET valeur = excluded.valeur",
            [devise.code()],
        )?;
        Ok(())
    }

    /// Saisit (ou remplace) le taux d'une devise à une date.
    pub fn definir_taux(
        &mut self,
        devise: Devise,
        date: Date,
        taux_micro: i64,
    ) -> ResultatStockage<()> {
        self.ecrire()?;
        if taux_micro <= 0 {
            return Err(ErreurStockage::DonneeInvalide(
                "le taux doit être positif".into(),
            ));
        }
        if devise == self.devise_reference()? {
            return Err(ErreurStockage::DonneeInvalide(
                "la devise de référence vaut toujours 1 : pas de taux à saisir".into(),
            ));
        }
        self.connexion.execute(
            "INSERT INTO taux_change (devise, date, taux_micro) VALUES (?1, ?2, ?3)
             ON CONFLICT(devise, date) DO UPDATE SET taux_micro = excluded.taux_micro",
            params![devise.code(), date.to_string(), taux_micro],
        )?;
        Ok(())
    }

    pub fn supprimer_taux(&mut self, devise: Devise, date: Date) -> ResultatStockage<()> {
        self.ecrire()?;
        self.connexion.execute(
            "DELETE FROM taux_change WHERE devise = ?1 AND date = ?2",
            params![devise.code(), date.to_string()],
        )?;
        Ok(())
    }

    pub fn lister_taux(&self) -> ResultatStockage<Vec<TauxChange>> {
        let mut req = self.connexion.prepare(
            "SELECT devise, date, taux_micro FROM taux_change ORDER BY devise, date DESC",
        )?;
        let lignes = req.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        let mut taux = Vec::new();
        for l in lignes {
            let (d, date, t) = l?;
            taux.push(TauxChange {
                devise: Devise::nouvelle(&d)?,
                date: date
                    .parse()
                    .map_err(|_| ErreurStockage::DonneeInvalide(format!("date « {date} »")))?,
                taux_micro: t,
            });
        }
        Ok(taux)
    }

    /// Taux en vigueur à `date` : le plus récent saisi à cette date ou avant ; à défaut le plus
    /// ancien connu. `1_000_000` pour la devise de référence ; `None` si aucun taux n'est saisi.
    pub fn taux_pour(&self, devise: Devise, date: Date) -> ResultatStockage<Option<i64>> {
        if devise == self.devise_reference()? {
            return Ok(Some(pointo_core::change::ECHELLE_TAUX));
        }
        let avant: Option<i64> = self
            .connexion
            .query_row(
                "SELECT taux_micro FROM taux_change WHERE devise = ?1 AND date <= ?2
                 ORDER BY date DESC LIMIT 1",
                params![devise.code(), date.to_string()],
                |r| r.get(0),
            )
            .optional()?;
        if avant.is_some() {
            return Ok(avant);
        }
        Ok(self
            .connexion
            .query_row(
                "SELECT taux_micro FROM taux_change WHERE devise = ?1 ORDER BY date LIMIT 1",
                [devise.code()],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Convertit un montant dans la devise de référence au taux en vigueur ; `None` si aucun
    /// taux n'est saisi pour cette devise.
    pub fn convertir_en_reference(
        &self,
        montant: Montant,
        devise: Devise,
        date: Date,
    ) -> ResultatStockage<Option<Montant>> {
        match self.taux_pour(devise, date)? {
            Some(t) => Ok(Some(pointo_core::change::convertir(montant, t)?)),
            None => Ok(None),
        }
    }
}

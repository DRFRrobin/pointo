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
        self.ecrire_hors_annulation()?;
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

/// Taux BCE automatiques (F-11) : réglage par fichier, actif par défaut.
impl Fichier {
    pub(crate) fn parametre(&self, cle: &str) -> ResultatStockage<Option<String>> {
        Ok(self
            .connexion
            .query_row("SELECT valeur FROM parametre WHERE cle = ?1", [cle], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub(crate) fn ecrire_parametre(&self, cle: &str, valeur: &str) -> ResultatStockage<()> {
        self.connexion.execute(
            "INSERT INTO parametre (cle, valeur) VALUES (?1, ?2)
             ON CONFLICT(cle) DO UPDATE SET valeur = excluded.valeur",
            [cle, valeur],
        )?;
        Ok(())
    }

    /// Les taux BCE sont-ils récupérés automatiquement ?
    pub fn taux_bce_actifs(&self) -> ResultatStockage<bool> {
        Ok(self.parametre("taux_bce")?.as_deref() != Some("non"))
    }

    pub fn activer_taux_bce(&mut self, actif: bool) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
        self.ecrire_parametre("taux_bce", if actif { "oui" } else { "non" })
    }

    /// Date de la dernière récupération réussie des taux BCE.
    pub fn derniers_taux_bce(&self) -> ResultatStockage<Option<String>> {
        self.parametre("taux_bce_dernier")
    }

    /// Devises utilisées par le fichier (comptes et opérations), hors devise de référence.
    pub fn devises_etrangeres(&self) -> ResultatStockage<Vec<Devise>> {
        let reference = self.devise_reference()?;
        let mut req = self.connexion.prepare(
            "SELECT devise FROM compte
             UNION SELECT devise_origine FROM operation WHERE devise_origine IS NOT NULL
             ORDER BY 1",
        )?;
        let codes = req.query_map([], |r| r.get::<_, String>(0))?;
        let mut devises = Vec::new();
        for code in codes {
            let d = Devise::nouvelle(&code?)?;
            if d != reference {
                devises.push(d);
            }
        }
        Ok(devises)
    }

    /// Faut-il interroger la BCE aujourd'hui ? (réglage actif, devises étrangères présentes,
    /// fichier modifiable, pas encore fait ce jour).
    pub fn taux_bce_a_recuperer(&self, aujourd_hui: Date) -> ResultatStockage<bool> {
        Ok(!self.lecture_seule()
            && self.taux_bce_actifs()?
            && !self.devises_etrangeres()?.is_empty()
            && self.derniers_taux_bce()?.as_deref() != Some(aujourd_hui.to_string().as_str()))
    }

    /// Enregistre les taux BCE des devises utilisées. Un taux saisi à la main pour la même
    /// date est conservé. Retourne le nombre de taux ajoutés.
    pub fn enregistrer_taux_bce(
        &mut self,
        date: Date,
        taux: &[(Devise, i64)],
        aujourd_hui: Date,
    ) -> ResultatStockage<usize> {
        // Fait en arrière-plan, sans que l'utilisateur l'ait demandé : ne doit ni devenir son
        // prochain Ctrl+Z, ni vider sa pile « rétablir ».
        self.ecrire_hors_annulation()?;
        let utiles = self.devises_etrangeres()?;
        let tx = self.connexion.savepoint()?;
        let dernier: i64 = tx.query_row(
            "SELECT COALESCE(MAX(seq), 0) FROM annuler_journal",
            [],
            |r| r.get(0),
        )?;
        let mut ajoutes = 0;
        for (devise, micro) in taux.iter().filter(|(d, m)| utiles.contains(d) && *m > 0) {
            ajoutes += tx.execute(
                "INSERT OR IGNORE INTO taux_change (devise, date, taux_micro) VALUES (?1, ?2, ?3)",
                params![devise.code(), date.to_string(), micro],
            )?;
        }
        tx.execute(
            "INSERT INTO parametre (cle, valeur) VALUES ('taux_bce_dernier', ?1)
             ON CONFLICT(cle) DO UPDATE SET valeur = excluded.valeur",
            [aujourd_hui.to_string()],
        )?;
        tx.execute("DELETE FROM annuler_journal WHERE seq > ?1", [dernier])?;
        tx.commit()?;
        Ok(ajoutes)
    }
}

#[cfg(test)]
mod tests_bce {
    use super::*;
    use pointo_core::{Compte, CompteId, TypeCompte};

    fn d(j: u32) -> Date {
        pointo_core::date::nouvelle(2026, 11, j).unwrap()
    }

    #[test]
    fn seules_les_devises_utilisees_et_sans_ecraser_la_saisie() {
        let mut f = Fichier::en_memoire().unwrap();
        let usd = Devise::nouvelle("USD").unwrap();
        let chf = Devise::nouvelle("CHF").unwrap();
        assert!(
            !f.taux_bce_a_recuperer(d(30)).unwrap(),
            "aucune devise étrangère"
        );
        f.creer_compte(&Compte::nouveau(
            CompteId(0),
            "US",
            TypeCompte::CompteCourant,
            usd,
            Montant::ZERO,
            d(1),
        ))
        .unwrap();
        assert!(f.taux_bce_a_recuperer(d(30)).unwrap());
        f.definir_taux(usd, d(27), 900_000).unwrap();
        let n = f
            .enregistrer_taux_bce(d(27), &[(usd, 952_381), (chf, 1_063_830)], d(30))
            .unwrap();
        assert_eq!(
            n, 0,
            "le taux saisi à la main reste, le CHF n'est pas utilisé"
        );
        assert_eq!(f.taux_pour(usd, d(27)).unwrap(), Some(900_000));
        assert!(
            !f.taux_bce_a_recuperer(d(30)).unwrap(),
            "déjà fait aujourd'hui"
        );
        f.enregistrer_taux_bce(d(28), &[(usd, 952_000)], d(30))
            .unwrap();
        assert_eq!(f.taux_pour(usd, d(28)).unwrap(), Some(952_000));
        f.activer_taux_bce(false).unwrap();
        assert!(!f.taux_bce_actifs().unwrap());
    }
}

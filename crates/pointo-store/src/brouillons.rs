//! Boîte « À valider » (2.5, F-64, F-65) : opérations proposées par un assistant à travers le
//! serveur MCP. Un brouillon n'est **pas** une opération : il n'entre dans aucun solde ni
//! récapitulatif tant que l'utilisateur ne l'a pas validé.

use pointo_core::date::Date;
use pointo_core::{CategorieId, CompteId, Montant, MoyenPaiement};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Une part de ventilation proposée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartBrouillon {
    pub categorie_id: i64,
    pub centimes: i64,
    #[serde(default)]
    pub memo: String,
}

/// Une opération proposée, en attente de validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Brouillon {
    pub id: i64,
    pub cree_le: String,
    /// Qui l'a proposée (« assistant (MCP) »…).
    pub source: String,
    pub compte_id: CompteId,
    pub date: Date,
    pub montant: Montant,
    pub tiers: Option<String>,
    pub categorie_id: Option<CategorieId>,
    pub memo: String,
    pub ventilation: Vec<PartBrouillon>,
    /// Mode de paiement proposé (carte, chèque…), s'il est connu.
    pub moyen_paiement: Option<MoyenPaiement>,
}

fn lire(r: &Row<'_>) -> rusqlite::Result<(Brouillon, String, String)> {
    Ok((
        Brouillon {
            id: r.get(0)?,
            cree_le: r.get(1)?,
            source: r.get(2)?,
            compte_id: CompteId(r.get(3)?),
            date: Date::MIN,
            montant: Montant::centimes(r.get(5)?),
            tiers: r.get(6)?,
            categorie_id: r.get::<_, Option<i64>>(7)?.map(CategorieId),
            memo: r.get(8)?,
            ventilation: Vec::new(),
            moyen_paiement: r
                .get::<_, Option<String>>(10)?
                .as_deref()
                .and_then(MoyenPaiement::depuis_code),
        },
        r.get(4)?,
        r.get(9)?,
    ))
}

fn completer(
    (mut b, date, ventilation): (Brouillon, String, String),
) -> ResultatStockage<Brouillon> {
    b.date = date
        .parse()
        .map_err(|_| ErreurStockage::DonneeInvalide(format!("date de brouillon : {date}")))?;
    b.ventilation = serde_json::from_str(&ventilation)
        .map_err(|e| ErreurStockage::DonneeInvalide(format!("ventilation de brouillon : {e}")))?;
    Ok(b)
}

const COLONNES: &str =
    "id, cree_le, source, compte_id, date, montant, tiers, categorie_id, memo, ventilation, \
     moyen_paiement";

impl Fichier {
    /// Dépose une proposition dans la boîte « À valider » ; renvoie son numéro.
    pub fn ajouter_brouillon(&mut self, b: &Brouillon) -> ResultatStockage<i64> {
        self.obtenir_compte(b.compte_id)?;
        let somme: i64 = b.ventilation.iter().map(|p| p.centimes).sum();
        if !b.ventilation.is_empty() && somme != b.montant.en_centimes() {
            return Err(ErreurStockage::DonneeInvalide(format!(
                "la ventilation ({somme} centimes) ne fait pas le montant ({} centimes)",
                b.montant.en_centimes()
            )));
        }
        let ventilation = serde_json::to_string(&b.ventilation)
            .map_err(|e| ErreurStockage::DonneeInvalide(e.to_string()))?;
        self.ecrire()?;
        self.connexion.execute(
            // Heure locale, comme les discussions et le journal : la valeur par défaut de la
            // table (`datetime('now')`) est en UTC, et « À valider » affichait la veille entre
            // minuit et 1 h (2 h en été).
            "INSERT INTO brouillon (cree_le, source, compte_id, date, montant, tiers, categorie_id,
                                    memo, ventilation, moyen_paiement)
             VALUES (datetime('now', 'localtime'), ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                b.source,
                b.compte_id.0,
                b.date.to_string(),
                b.montant.en_centimes(),
                b.tiers,
                b.categorie_id.map(|c| c.0),
                b.memo,
                ventilation,
                b.moyen_paiement.map(MoyenPaiement::code)
            ],
        )?;
        Ok(self.connexion.last_insert_rowid())
    }

    /// Les brouillons en attente, les plus anciens d'abord.
    pub fn lister_brouillons(&self) -> ResultatStockage<Vec<Brouillon>> {
        let mut req = self
            .connexion
            .prepare(&format!("SELECT {COLONNES} FROM brouillon ORDER BY id"))?;
        let lignes = req.query_map([], lire)?.collect::<Result<Vec<_>, _>>()?;
        lignes.into_iter().map(completer).collect()
    }

    pub fn obtenir_brouillon(&self, id: i64) -> ResultatStockage<Brouillon> {
        let ligne = self
            .connexion
            .query_row(
                &format!("SELECT {COLONNES} FROM brouillon WHERE id = ?1"),
                [id],
                lire,
            )
            .optional()?
            .ok_or_else(|| ErreurStockage::DonneeInvalide(format!("brouillon {id} inconnu")))?;
        completer(ligne)
    }

    /// Retire un brouillon (rejeté, ou devenu une opération).
    pub fn supprimer_brouillon(&mut self, id: i64) -> ResultatStockage<()> {
        self.ecrire()?;
        self.connexion
            .execute("DELETE FROM brouillon WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise, TypeCompte};

    fn fichier() -> (Fichier, CompteId) {
        let mut f = Fichier::en_memoire().unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                pointo_core::date::nouvelle(2026, 1, 1).unwrap(),
            ))
            .unwrap();
        (f, c)
    }

    fn brouillon(c: CompteId) -> Brouillon {
        Brouillon {
            id: 0,
            cree_le: String::new(),
            source: "assistant (MCP)".into(),
            compte_id: c,
            date: pointo_core::date::nouvelle(2026, 11, 28).unwrap(),
            montant: Montant::centimes(-4_250),
            tiers: Some("Marché".into()),
            categorie_id: None,
            memo: "courses".into(),
            ventilation: vec![],
            moyen_paiement: Some(MoyenPaiement::Especes),
        }
    }

    #[test]
    fn brouillon_date_a_l_heure_locale() {
        let (mut f, c) = fichier();
        let heure = |f: &Fichier| -> String {
            f.connexion
                .query_row("SELECT datetime('now', 'localtime')", [], |r| r.get(0))
                .unwrap()
        };
        let avant = heure(&f);
        let id = f.ajouter_brouillon(&brouillon(c)).unwrap();
        let apres = heure(&f);
        let cree_le = f.obtenir_brouillon(id).unwrap().cree_le;
        assert!(
            avant <= cree_le && cree_le <= apres,
            "{avant} ≤ {cree_le} ≤ {apres}"
        );
    }

    #[test]
    fn brouillon_depose_relu_puis_retire_et_annulable() {
        let (mut f, c) = fichier();
        let id = f.ajouter_brouillon(&brouillon(c)).unwrap();
        let b = f.obtenir_brouillon(id).unwrap();
        assert_eq!(b.montant, Montant::centimes(-4_250));
        assert_eq!(b.tiers.as_deref(), Some("Marché"));
        assert_eq!(b.moyen_paiement, Some(MoyenPaiement::Especes));
        assert_eq!(f.lister_brouillons().unwrap().len(), 1);
        // Un brouillon n'est pas une opération.
        assert!(f.operations_du_compte(c).unwrap().is_empty());
        f.supprimer_brouillon(id).unwrap();
        assert!(f.lister_brouillons().unwrap().is_empty());
        assert!(f.annuler().unwrap());
        // Le mode de paiement revient avec le brouillon.
        assert_eq!(
            f.lister_brouillons().unwrap()[0].moyen_paiement,
            Some(MoyenPaiement::Especes)
        );
    }

    #[test]
    fn ventilation_incoherente_ou_compte_inconnu_refuses() {
        let (mut f, c) = fichier();
        let mut b = brouillon(c);
        b.ventilation = vec![PartBrouillon {
            categorie_id: 1,
            centimes: -1_000,
            memo: String::new(),
        }];
        assert!(f.ajouter_brouillon(&b).is_err());
        let mut b = brouillon(CompteId(999));
        b.ventilation.clear();
        assert!(f.ajouter_brouillon(&b).is_err());
    }
}

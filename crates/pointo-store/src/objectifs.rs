//! Objectifs d'épargne (table `objectif_epargne`, migration 19). Le calcul de la progression est
//! dans `pointo_core::objectif`.

use pointo_core::objectif::Objectif;
use pointo_core::{CompteId, Date, Montant};
use rusqlite::{params, OptionalExtension};

use crate::{ErreurStockage, Fichier, ResultatStockage};

impl Fichier {
    /// Les objectifs, du plus proche au plus lointain.
    pub fn lister_objectifs(&self) -> ResultatStockage<Vec<Objectif>> {
        let mut req = self.connexion.prepare(
            "SELECT id, nom, compte_id, montant, date_cible FROM objectif_epargne
             ORDER BY date_cible, id",
        )?;
        let lignes = req.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        let mut objectifs = Vec::new();
        for l in lignes {
            let (id, nom, compte, montant, date) = l?;
            objectifs.push(Objectif {
                id,
                nom,
                compte: CompteId(compte),
                montant: Montant::centimes(montant),
                date_cible: date.parse::<Date>().map_err(|_| {
                    ErreurStockage::DonneeInvalide(format!("date d'objectif invalide : {date}"))
                })?,
            });
        }
        Ok(objectifs)
    }

    /// Crée (`id` = 0) ou modifie un objectif ; rend son numéro.
    pub fn enregistrer_objectif(&mut self, o: &Objectif) -> ResultatStockage<i64> {
        self.ecrire()?;
        let nom = o.nom.trim();
        if nom.is_empty() || nom.chars().count() > 60 {
            return Err(ErreurStockage::DonneeInvalide(
                "donnez à l'objectif un nom de 60 caractères au plus".into(),
            ));
        }
        if o.montant.en_centimes() <= 0 {
            return Err(ErreurStockage::DonneeInvalide(
                "le montant à atteindre doit être positif".into(),
            ));
        }
        let occupe: Option<i64> = self
            .connexion
            .query_row(
                "SELECT id FROM objectif_epargne WHERE compte_id = ?1 AND id <> ?2",
                params![o.compte.0, o.id],
                |r| r.get(0),
            )
            .optional()?;
        if occupe.is_some() {
            return Err(ErreurStockage::DonneeInvalide(
                "ce compte a déjà un objectif".into(),
            ));
        }
        let (montant, date) = (o.montant.en_centimes(), o.date_cible.to_string());
        if o.id == 0 {
            self.connexion.execute(
                "INSERT INTO objectif_epargne (nom, compte_id, montant, date_cible)
                 VALUES (?1, ?2, ?3, ?4)",
                params![nom, o.compte.0, montant, date],
            )?;
            return Ok(self.connexion.last_insert_rowid());
        }
        let n = self.connexion.execute(
            "UPDATE objectif_epargne SET nom = ?2, compte_id = ?3, montant = ?4, date_cible = ?5
             WHERE id = ?1",
            params![o.id, nom, o.compte.0, montant, date],
        )?;
        if n == 0 {
            return Err(ErreurStockage::Introuvable(format!("objectif {}", o.id)));
        }
        Ok(o.id)
    }

    pub fn supprimer_objectif(&mut self, id: i64) -> ResultatStockage<()> {
        self.ecrire()?;
        self.connexion
            .execute("DELETE FROM objectif_epargne WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use pointo_core::objectif::Objectif;
    use pointo_core::{date, Compte, CompteId, Devise, Montant, TypeCompte};

    use crate::Fichier;

    fn livret(f: &mut Fichier, nom: &str) -> CompteId {
        f.creer_compte(&Compte::nouveau(
            CompteId(0),
            nom,
            TypeCompte::LivretA,
            Devise::EUR,
            Montant::ZERO,
            date::nouvelle(2026, 1, 1).unwrap(),
        ))
        .unwrap()
    }

    fn objectif(compte: CompteId, centimes: i64) -> Objectif {
        Objectif {
            id: 0,
            nom: "L'été".into(),
            compte,
            montant: Montant::centimes(centimes),
            date_cible: date::nouvelle(2027, 7, 1).unwrap(),
        }
    }

    #[test]
    fn creer_modifier_supprimer_et_annuler() {
        let mut f = Fichier::en_memoire().unwrap();
        let c = livret(&mut f, "Livret A");
        let mut o = objectif(c, 100_000);
        o.id = f.enregistrer_objectif(&o).unwrap();
        assert_eq!(f.lister_objectifs().unwrap(), [o.clone()]);

        let mut plus = o.clone();
        plus.montant = Montant::centimes(200_000);
        f.enregistrer_objectif(&plus).unwrap();
        f.annuler().unwrap();
        assert_eq!(f.lister_objectifs().unwrap(), [o.clone()]);
        f.refaire().unwrap();
        assert_eq!(f.lister_objectifs().unwrap(), [plus.clone()]);

        f.supprimer_objectif(o.id).unwrap();
        assert!(f.lister_objectifs().unwrap().is_empty());
        f.annuler().unwrap();
        assert_eq!(f.lister_objectifs().unwrap(), [plus]);
    }

    #[test]
    fn refuse_les_saisies_impossibles() {
        let mut f = Fichier::en_memoire().unwrap();
        let (a, b) = (livret(&mut f, "A"), livret(&mut f, "B"));
        assert!(f.enregistrer_objectif(&objectif(a, 0)).is_err());
        let mut sans_nom = objectif(a, 100);
        sans_nom.nom = "  ".into();
        assert!(f.enregistrer_objectif(&sans_nom).is_err());
        f.enregistrer_objectif(&objectif(a, 100)).unwrap();
        // Un seul objectif par compte, à la création comme à la modification.
        assert!(f.enregistrer_objectif(&objectif(a, 100)).is_err());
        let id = f.enregistrer_objectif(&objectif(b, 100)).unwrap();
        let deplace = Objectif {
            id,
            ..objectif(a, 100)
        };
        assert!(f.enregistrer_objectif(&deplace).is_err());
    }

    #[test]
    fn suit_la_suppression_du_compte() {
        let mut f = Fichier::en_memoire().unwrap();
        let c = livret(&mut f, "Livret A");
        f.enregistrer_objectif(&objectif(c, 100)).unwrap();
        f.supprimer_compte(c).unwrap();
        assert!(f.lister_objectifs().unwrap().is_empty());
        f.annuler().unwrap();
        assert_eq!(f.lister_objectifs().unwrap().len(), 1);
        assert_eq!(f.lister_comptes().unwrap().len(), 1);
    }
}

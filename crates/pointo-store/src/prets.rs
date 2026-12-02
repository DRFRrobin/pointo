//! Prêts amortissables (étape 3, tâche 3.9) : paramètres du tableau d'amortissement d'un
//! compte de prêt, table `pret`. Le calcul est dans `pointo_core::pret`.

use pointo_core::pret::{Assurance, Pret};
use pointo_core::{CompteId, GroupeCompte, Montant};
use rusqlite::{params, OptionalExtension};

use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Un prêt enregistré et le nombre d'échéances déjà inscrites sur les comptes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PretEnregistre {
    pub compte_id: CompteId,
    pub pret: Pret,
    pub generees: u32,
}

fn assurance_en_colonnes(a: Assurance) -> (&'static str, i64) {
    match a {
        Assurance::Aucune => ("aucune", 0),
        Assurance::TauxCapitalInitial(pb) => ("taux", i64::from(pb)),
        Assurance::Mensuelle(m) => ("mensuelle", m.en_centimes()),
    }
}

fn assurance_depuis_colonnes(mode: &str, valeur: i64) -> Assurance {
    match mode {
        "taux" => Assurance::TauxCapitalInitial(u32::try_from(valeur).unwrap_or(0)),
        "mensuelle" => Assurance::Mensuelle(Montant::centimes(valeur)),
        _ => Assurance::Aucune,
    }
}

impl Fichier {
    /// Enregistre (ou remplace) les paramètres du prêt d'un compte de la famille Crédits ;
    /// `None` les retire. Une seule commande pour Ctrl+Z. Le compteur d'échéances inscrites
    /// est gardé.
    pub fn definir_pret(&mut self, compte: CompteId, pret: Option<&Pret>) -> ResultatStockage<()> {
        self.ecrire()?;
        let Some(pret) = pret else {
            self.connexion
                .execute("DELETE FROM pret WHERE compte_id = ?1", [compte.0])?;
            return Ok(());
        };
        if self.obtenir_compte(compte)?.groupe != GroupeCompte::Credits {
            return Err(ErreurStockage::DonneeInvalide(
                "un tableau d'amortissement se rattache à un compte de prêt".into(),
            ));
        }
        pret.valider()
            .map_err(|e| ErreurStockage::DonneeInvalide(e.to_string()))?;
        let (mode, valeur) = assurance_en_colonnes(pret.assurance);
        self.connexion.execute(
            "INSERT INTO pret (compte_id, capital, taux_pb, duree_mois, assurance_mode,
                               assurance_valeur, premiere_echeance)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (compte_id) DO UPDATE SET capital = excluded.capital,
               taux_pb = excluded.taux_pb, duree_mois = excluded.duree_mois,
               assurance_mode = excluded.assurance_mode,
               assurance_valeur = excluded.assurance_valeur,
               premiere_echeance = excluded.premiere_echeance",
            params![
                compte.0,
                pret.capital.en_centimes(),
                pret.taux_pb,
                pret.duree_mois,
                mode,
                valeur,
                pret.premiere_echeance.to_string(),
            ],
        )?;
        Ok(())
    }

    /// Prêt d'un compte, s'il en a un.
    pub fn pret(&self, compte: CompteId) -> ResultatStockage<Option<PretEnregistre>> {
        let ligne = self
            .connexion
            .query_row(
                "SELECT capital, taux_pb, duree_mois, assurance_mode, assurance_valeur,
                        premiere_echeance, generees
                 FROM pret WHERE compte_id = ?1",
                [compte.0],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, u32>(1)?,
                        r.get::<_, u32>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, u32>(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((capital, taux_pb, duree_mois, mode, valeur, premiere, generees)) = ligne else {
            return Ok(None);
        };
        let premiere_echeance = premiere.parse().map_err(|_| {
            ErreurStockage::DonneeInvalide(format!("date de prêt illisible : {premiere}"))
        })?;
        Ok(Some(PretEnregistre {
            compte_id: compte,
            pret: Pret {
                capital: Montant::centimes(capital),
                taux_pb,
                duree_mois,
                assurance: assurance_depuis_colonnes(&mode, valeur),
                premiere_echeance,
            },
            generees,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise, TypeCompte};

    fn d(m: u32, j: u32) -> pointo_core::Date {
        pointo_core::date::nouvelle(2026, m, j).unwrap()
    }

    #[test]
    fn enregistrer_relire_annuler() {
        let mut f = Fichier::en_memoire().unwrap();
        let courant = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                d(1, 1),
            ))
            .unwrap();
        let immo = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Prêt immo",
                TypeCompte::PretImmobilier,
                Devise::EUR,
                Montant::centimes(-10_000_000),
                d(1, 1),
            ))
            .unwrap();
        let mut p = Pret {
            capital: Montant::centimes(10_000_000),
            taux_pb: 300,
            duree_mois: 240,
            assurance: Assurance::TauxCapitalInitial(36),
            premiere_echeance: d(2, 5),
        };
        assert!(f.definir_pret(courant, Some(&p)).is_err());
        assert!(f.pret(immo).unwrap().is_none());
        f.definir_pret(immo, Some(&p)).unwrap();
        let lu = f.pret(immo).unwrap().unwrap();
        assert_eq!(lu.pret, p);
        assert_eq!(lu.generees, 0);

        p.assurance = Assurance::Mensuelle(Montant::centimes(2_500));
        p.duree_mois = 0;
        assert!(f.definir_pret(immo, Some(&p)).is_err());
        p.duree_mois = 180;
        f.definir_pret(immo, Some(&p)).unwrap();
        assert_eq!(f.pret(immo).unwrap().unwrap().pret, p);

        f.annuler().unwrap();
        assert_eq!(f.pret(immo).unwrap().unwrap().pret.duree_mois, 240);
        f.definir_pret(immo, None).unwrap();
        assert!(f.pret(immo).unwrap().is_none());
        f.annuler().unwrap();
        assert!(f.pret(immo).unwrap().is_some());
    }
}

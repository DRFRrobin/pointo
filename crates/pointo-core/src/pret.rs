//! Prêt amortissable (étape 3, tâche 3.9) : mensualité, tableau d'amortissement, capital
//! restant dû.
//!
//! Mensualité constante hors assurance : `M = C × r / (1 − (1 + r)^−n)`, avec `r` le taux
//! annuel divisé par 12 et `n` le nombre de mois. Pas de nombre à virgule flottante (§ 9) :
//! `(1 + r)^n` est calculé en virgule fixe sur des entiers (15 décimales), et la mensualité
//! est arrondie au centime le plus proche.
//!
//! Chaque mois, les intérêts sont le capital restant dû × `r`, arrondis au centime ; le
//! capital remboursé est la mensualité moins les intérêts. La dernière échéance solde le
//! capital restant (elle diffère de quelques centimes à cause des arrondis).

use serde::{Deserialize, Serialize};

use crate::date::{self, Date};
use crate::erreur::{Erreur, Resultat};
use crate::montant::Montant;

/// Taux annuel maximal accepté, en points de base (20 %).
pub const TAUX_MAX_PB: u32 = 2_000;
/// Durée maximale, en mois (40 ans).
pub const DUREE_MAX_MOIS: u32 = 480;

/// Échelle de la virgule fixe : 10^15.
const ECHELLE: i128 = 1_000_000_000_000_000;
/// Points de base par an ramenés au mois : un taux de `pb` points de base fait `pb / 120 000`
/// par mois.
const PB_MOIS: i128 = 120_000;

/// Assurance emprunteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case", tag = "mode", content = "valeur")]
pub enum Assurance {
    #[default]
    Aucune,
    /// Taux annuel sur le capital emprunté, en points de base (0,36 % = 36) : montant fixe
    /// chaque mois.
    TauxCapitalInitial(u32),
    /// Montant fixe par mois.
    Mensuelle(Montant),
}

/// Paramètres d'un prêt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pret {
    /// Capital emprunté (positif).
    pub capital: Montant,
    /// Taux nominal annuel, en points de base (3 % = 300).
    pub taux_pb: u32,
    pub duree_mois: u32,
    pub assurance: Assurance,
    /// Date de la première échéance ; les suivantes tombent le même jour des mois suivants.
    pub premiere_echeance: Date,
}

/// Une ligne du tableau d'amortissement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneAmortissement {
    /// 1 à `duree_mois`.
    pub numero: u32,
    pub date: Date,
    /// Mensualité hors assurance : `interets + capital`.
    pub mensualite: Montant,
    pub interets: Montant,
    /// Capital remboursé ce mois-ci.
    pub capital: Montant,
    pub assurance: Montant,
    /// Capital restant dû après cette échéance.
    pub restant_du: Montant,
}

/// Arrondi au plus proche d'une division d'entiers positifs.
fn diviser_arrondi(numerateur: i128, denominateur: i128) -> i128 {
    (numerateur + denominateur / 2) / denominateur
}

/// `(1 + pb / 120 000)^n` en virgule fixe (échelle [`ECHELLE`]).
fn puissance(taux_pb: u32, n: u32) -> Resultat<i128> {
    let base = ECHELLE + ECHELLE * i128::from(taux_pb) / PB_MOIS;
    let mut resultat = ECHELLE;
    let mut carre = base;
    let mut e = n;
    let produit = |a: i128, b: i128| -> Resultat<i128> {
        Ok(diviser_arrondi(
            a.checked_mul(b).ok_or(Erreur::Depassement)?,
            ECHELLE,
        ))
    };
    while e > 0 {
        if e & 1 == 1 {
            resultat = produit(resultat, carre)?;
        }
        e >>= 1;
        if e > 0 {
            carre = produit(carre, carre)?;
        }
    }
    Ok(resultat)
}

impl Pret {
    pub fn valider(&self) -> Resultat<()> {
        let invalide = |m: &str| Err(Erreur::PretInvalide(m.to_owned()));
        if !self.capital.est_credit() {
            return invalide("le capital emprunté doit être positif");
        }
        if self.duree_mois == 0 || self.duree_mois > DUREE_MAX_MOIS {
            return invalide("la durée doit être comprise entre 1 et 480 mois");
        }
        if self.taux_pb > TAUX_MAX_PB {
            return invalide("le taux ne peut pas dépasser 20 %");
        }
        match self.assurance {
            Assurance::TauxCapitalInitial(pb) if pb > TAUX_MAX_PB => {
                invalide("le taux d'assurance ne peut pas dépasser 20 %")
            }
            Assurance::Mensuelle(m) if m.est_debit() => {
                invalide("l'assurance ne peut pas être négative")
            }
            _ => Ok(()),
        }
    }

    /// Mensualité hors assurance, arrondie au centime.
    pub fn mensualite(&self) -> Resultat<Montant> {
        self.valider()?;
        let capital = i128::from(self.capital.en_centimes());
        let n = i128::from(self.duree_mois);
        if self.taux_pb == 0 {
            return Ok(Montant::centimes(
                diviser_arrondi(capital, n)
                    .try_into()
                    .map_err(|_| Erreur::Depassement)?,
            ));
        }
        let a = puissance(self.taux_pb, self.duree_mois)?;
        // M = C × (pb / 120 000) × A / (A − 1)
        let numerateur = capital
            .checked_mul(i128::from(self.taux_pb))
            .and_then(|x| x.checked_mul(a))
            .ok_or(Erreur::Depassement)?;
        let denominateur = PB_MOIS * (a - ECHELLE);
        Ok(Montant::centimes(
            diviser_arrondi(numerateur, denominateur)
                .try_into()
                .map_err(|_| Erreur::Depassement)?,
        ))
    }

    /// Assurance de chaque mois.
    pub fn assurance_mensuelle(&self) -> Montant {
        match self.assurance {
            Assurance::Aucune => Montant::ZERO,
            Assurance::Mensuelle(m) => m,
            Assurance::TauxCapitalInitial(pb) => Montant::centimes(diviser_arrondi(
                i128::from(self.capital.en_centimes()) * i128::from(pb),
                PB_MOIS,
            ) as i64),
        }
    }

    /// Date de la `numero`-ième échéance (1 = la première), calculée depuis la première pour
    /// ne pas glisser (31 janvier, 28 février, 31 mars…).
    pub fn date_echeance(&self, numero: u32) -> Option<Date> {
        let mois = numero.checked_sub(1)?;
        let premier = date::avec_jour(self.premiere_echeance, 1)?;
        let cible = date::ajouter_mois(premier, mois)?;
        let jour = date::jour(self.premiere_echeance).min(date::jour(date::dernier_du_mois(cible)));
        date::avec_jour(cible, jour)
    }

    /// Tableau d'amortissement complet.
    pub fn tableau(&self) -> Resultat<Vec<LigneAmortissement>> {
        let mensualite = self.mensualite()?;
        let assurance = self.assurance_mensuelle();
        let mut restant = self.capital;
        let mut lignes = Vec::with_capacity(self.duree_mois as usize);
        for numero in 1..=self.duree_mois {
            let interets = Montant::centimes(diviser_arrondi(
                i128::from(restant.en_centimes()) * i128::from(self.taux_pb),
                PB_MOIS,
            ) as i64);
            let capital = if numero == self.duree_mois {
                restant
            } else {
                (mensualite - interets).min(restant)
            };
            restant -= capital;
            lignes.push(LigneAmortissement {
                numero,
                date: self
                    .date_echeance(numero)
                    .ok_or_else(|| Erreur::PretInvalide("date hors calendrier".into()))?,
                mensualite: interets + capital,
                interets,
                capital,
                assurance,
                restant_du: restant,
            });
        }
        Ok(lignes)
    }
}

/// Capital restant dû au soir de `jour` : après la dernière échéance passée à cette date
/// (le capital emprunté avant la première).
pub fn restant_du_au(pret: &Pret, tableau: &[LigneAmortissement], jour: Date) -> Montant {
    tableau
        .iter()
        .take_while(|l| l.date <= jour)
        .last()
        .map_or(pret.capital, |l| l.restant_du)
}

/// Totaux d'un tableau : intérêts, assurance, coût total du crédit (intérêts + assurance).
pub fn totaux(tableau: &[LigneAmortissement]) -> (Montant, Montant, Montant) {
    let interets: Montant = tableau.iter().map(|l| l.interets).sum();
    let assurance: Montant = tableau.iter().map(|l| l.assurance).sum();
    (interets, assurance, interets + assurance)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(a: i32, m: u32, j: u32) -> Date {
        date::nouvelle(a, m, j).unwrap()
    }

    fn pret(capital_euros: i64, taux_pb: u32, duree_mois: u32) -> Pret {
        Pret {
            capital: Montant::centimes(capital_euros * 100),
            taux_pb,
            duree_mois,
            assurance: Assurance::Aucune,
            premiere_echeance: d(2026, 1, 5),
        }
    }

    #[test]
    fn cent_mille_euros_a_3_pourcent_sur_20_ans() {
        let p = pret(100_000, 300, 240);
        assert_eq!(p.mensualite().unwrap(), Montant::centimes(55_460));
        let t = p.tableau().unwrap();
        assert_eq!(t.len(), 240);
        // Premier mois : 250 € d'intérêts (100 000 × 3 % / 12), 304,60 € de capital.
        assert_eq!(t[0].interets, Montant::centimes(25_000));
        assert_eq!(t[0].capital, Montant::centimes(30_460));
        assert_eq!(t[0].restant_du, Montant::centimes(9_969_540));
        // Tout le capital est remboursé, et la dernière mensualité reste à quelques centimes.
        let rembourse: Montant = t.iter().map(|l| l.capital).sum();
        assert_eq!(rembourse, p.capital);
        assert_eq!(t[239].restant_du, Montant::ZERO);
        assert!((t[239].mensualite - Montant::centimes(55_460)).abs() < Montant::centimes(100));
        assert!(t[..239]
            .iter()
            .all(|l| l.mensualite == Montant::centimes(55_460)));
        let (interets, assurance, cout) = totaux(&t);
        assert_eq!(assurance, Montant::ZERO);
        assert_eq!(cout, interets);
        // 240 × 554,60 − 100 000 = 33 104 €, à l'arrondi de la dernière échéance près.
        assert!((interets - Montant::centimes(3_310_400)).abs() < Montant::centimes(100));
    }

    #[test]
    fn autres_mensualites_de_reference() {
        // Valeurs des simulateurs bancaires usuels.
        assert_eq!(
            pret(200_000, 400, 300).mensualite().unwrap(),
            Montant::centimes(105_567)
        );
        assert_eq!(
            pret(15_000, 590, 60).mensualite().unwrap(),
            Montant::centimes(28_930)
        );
        // Taux nul : capital divisé par la durée.
        let zero = pret(1_000, 0, 3);
        assert_eq!(zero.mensualite().unwrap(), Montant::centimes(33_333));
        let t = zero.tableau().unwrap();
        assert_eq!(t[2].capital, Montant::centimes(33_334));
        assert_eq!(t[2].restant_du, Montant::ZERO);
    }

    #[test]
    fn assurance_et_cout_total() {
        let mut p = pret(100_000, 300, 240);
        p.assurance = Assurance::TauxCapitalInitial(36);
        assert_eq!(p.assurance_mensuelle(), Montant::centimes(3_000));
        let t = p.tableau().unwrap();
        let (interets, assurance, cout) = totaux(&t);
        assert_eq!(assurance, Montant::centimes(240 * 3_000));
        assert_eq!(cout, interets + assurance);
        p.assurance = Assurance::Mensuelle(Montant::centimes(1_250));
        assert_eq!(p.tableau().unwrap()[10].assurance, Montant::centimes(1_250));
    }

    #[test]
    fn dates_et_restant_du() {
        let mut p = pret(12_000, 0, 12);
        p.premiere_echeance = d(2026, 1, 31);
        let t = p.tableau().unwrap();
        assert_eq!(t[1].date, d(2026, 2, 28));
        assert_eq!(t[2].date, d(2026, 3, 31));
        assert_eq!(restant_du_au(&p, &t, d(2025, 12, 31)), p.capital);
        assert_eq!(
            restant_du_au(&p, &t, d(2026, 3, 30)),
            Montant::centimes(1_000_000)
        );
        assert_eq!(restant_du_au(&p, &t, d(2027, 6, 1)), Montant::ZERO);
    }

    #[test]
    fn parametres_refuses() {
        assert!(pret(0, 300, 240).mensualite().is_err());
        assert!(pret(1_000, 300, 0).mensualite().is_err());
        assert!(pret(1_000, 300, 481).mensualite().is_err());
        assert!(pret(1_000, 2_001, 12).mensualite().is_err());
        // Les extrêmes acceptés se calculent sans dépassement.
        assert!(pret(10_000_000, 2_000, 480).tableau().is_ok());
    }
}

//! Règles d'affectation automatique sans IA (F-20) :
//! « si le tiers contient X (et le montant, le compte…), alors catégorie Y », appliquées à la saisie et à l'import.

use serde::{Deserialize, Serialize};

use crate::ids::{CategorieId, CompteId, RegleId, TiersId};
use crate::montant::Montant;

/// Champ testé par une règle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChampRegle {
    /// Nom du tiers ou libellé bancaire.
    Libelle,
    Memo,
}

/// Opérateur de comparaison (insensible à la casse).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperateurRegle {
    Contient,
    CommencePar,
    EgalA,
}

/// Une règle. Table `regle`. La plus petite `priorite` gagne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regle {
    pub id: RegleId,
    pub champ: ChampRegle,
    pub operateur: OperateurRegle,
    /// Texte cherché ; vide : la règle ne regarde que le montant ou le compte.
    pub valeur: String,
    pub categorie: Option<CategorieId>,
    pub tiers: Option<TiersId>,
    pub priorite: i32,
    /// Bornes comprises, comparées au montant **sans son signe**.
    pub montant_min: Option<Montant>,
    pub montant_max: Option<Montant>,
    /// Règle réservée aux opérations de ce compte.
    pub compte: Option<CompteId>,
}

/// Ce qu'on sait de l'opération à classer.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sujet<'a> {
    /// Nom du tiers et libellé bancaire : il suffit que l'un des deux corresponde.
    pub libelles: &'a [&'a str],
    pub memo: &'a str,
    /// `None` : inconnu, une règle qui pose une condition de montant ne s'applique pas.
    pub montant: Option<Montant>,
    /// `None` : inconnu, une règle propre à un compte ne s'applique pas.
    pub compte: Option<CompteId>,
}

/// Règles prêtes à classer beaucoup d'opérations : triées, textes déjà en minuscules.
pub struct Classeur<'a> {
    regles: Vec<(&'a Regle, String)>,
}

impl<'a> Classeur<'a> {
    pub fn nouveau(regles: &'a [Regle]) -> Self {
        let mut regles: Vec<_> = regles
            .iter()
            .map(|r| (r, r.valeur.trim().to_lowercase()))
            .collect();
        regles.sort_by_key(|(r, _)| r.priorite);
        Classeur { regles }
    }

    /// Première règle (par priorité) dont toutes les conditions sont remplies.
    pub fn trouver(&self, sujet: &Sujet<'_>) -> Option<&'a Regle> {
        let libelles: Vec<String> = sujet.libelles.iter().map(|l| l.to_lowercase()).collect();
        let memo = [sujet.memo.to_lowercase()];
        self.regles
            .iter()
            .find(|(r, valeur)| {
                let textes: &[String] = match r.champ {
                    ChampRegle::Libelle => &libelles,
                    ChampRegle::Memo => &memo,
                };
                r.accepte_montant(sujet.montant)
                    && (r.compte.is_none() || r.compte == sujet.compte)
                    && (valeur.is_empty() || textes.iter().any(|t| r.operateur.teste(t, valeur)))
            })
            .map(|(r, _)| *r)
    }
}

impl OperateurRegle {
    /// Les deux textes sont déjà en minuscules.
    fn teste(self, texte: &str, valeur: &str) -> bool {
        match self {
            OperateurRegle::Contient => texte.contains(valeur),
            OperateurRegle::CommencePar => texte.starts_with(valeur),
            OperateurRegle::EgalA => texte.trim() == valeur,
        }
    }
}

impl Regle {
    /// La règle a-t-elle au moins une condition ? Sinon elle s'appliquerait à tout.
    pub fn a_une_condition(&self) -> bool {
        !self.valeur.trim().is_empty()
            || self.montant_min.is_some()
            || self.montant_max.is_some()
            || self.compte.is_some()
    }

    fn accepte_montant(&self, montant: Option<Montant>) -> bool {
        if self.montant_min.is_none() && self.montant_max.is_none() {
            return true;
        }
        let Some(m) = montant.map(Montant::abs) else {
            return false;
        };
        self.montant_min.is_none_or(|min| m >= min) && self.montant_max.is_none_or(|max| m <= max)
    }
}

/// Première règle (par priorité) qui s'applique à cette opération.
pub fn premiere_regle<'a>(regles: &'a [Regle], sujet: &Sujet<'_>) -> Option<&'a Regle> {
    Classeur::nouveau(regles).trouver(sujet)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn libelle<'a>(libelles: &'a [&'a str]) -> Sujet<'a> {
        Sujet {
            libelles,
            ..Sujet::default()
        }
    }

    #[test]
    fn la_regle_prioritaire_gagne() {
        let regles = vec![
            Regle {
                id: RegleId(1),
                champ: ChampRegle::Libelle,
                operateur: OperateurRegle::Contient,
                valeur: "carref".into(),
                categorie: Some(CategorieId(10)),
                tiers: None,
                priorite: 20,
                montant_min: None,
                montant_max: None,
                compte: None,
            },
            Regle {
                id: RegleId(2),
                champ: ChampRegle::Libelle,
                operateur: OperateurRegle::Contient,
                valeur: "CARREF MKT".into(),
                categorie: Some(CategorieId(11)),
                tiers: None,
                priorite: 10,
                montant_min: None,
                montant_max: None,
                compte: None,
            },
        ];
        let r = premiere_regle(&regles, &libelle(&["CB CARREF MKT 2811 LYON"])).unwrap();
        assert_eq!(r.id, RegleId(2));
        assert!(premiere_regle(&regles, &libelle(&["SNCF"])).is_none());
    }

    #[test]
    fn conditions_de_montant_et_de_compte() {
        let base = Regle {
            id: RegleId(1),
            champ: ChampRegle::Libelle,
            operateur: OperateurRegle::Contient,
            valeur: "total".into(),
            categorie: Some(CategorieId(10)),
            tiers: None,
            priorite: 10,
            montant_min: Some(Montant::centimes(2_000)),
            montant_max: Some(Montant::centimes(9_000)),
            compte: Some(CompteId(1)),
        };
        let va = |r: &Regle, m: Option<i64>, c: Option<i64>| {
            let sujet = Sujet {
                libelles: &["Station", "CB TOTAL 12"],
                memo: "",
                montant: m.map(Montant::centimes),
                compte: c.map(CompteId),
            };
            premiere_regle(std::slice::from_ref(r), &sujet).is_some()
        };
        // Bornes comprises, signe ignoré.
        assert!(va(&base, Some(-2_000), Some(1)));
        assert!(va(&base, Some(9_000), Some(1)));
        assert!(!va(&base, Some(-1_999), Some(1)));
        assert!(!va(&base, Some(-9_001), Some(1)));
        // Autre compte, montant ou compte inconnus.
        assert!(!va(&base, Some(-5_000), Some(2)));
        assert!(!va(&base, None, Some(1)));
        assert!(!va(&base, Some(-5_000), None));
        // Sans texte : le montant seul suffit.
        let sans_texte = Regle {
            valeur: String::new(),
            operateur: OperateurRegle::EgalA,
            compte: None,
            ..base
        };
        assert!(va(&sans_texte, Some(-5_000), None));
        assert!(sans_texte.a_une_condition());
    }
}

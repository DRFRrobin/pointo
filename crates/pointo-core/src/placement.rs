//! Placements titre par titre (étape 3, tâche 3.10) : achats, ventes et dividendes d'un
//! compte de placement (compte-titres, PEA…), cours saisis à la main ; quantité détenue, prix
//! de revient moyen pondéré (PRU), valorisation et plus-values.
//!
//! Pas de nombre à virgule flottante (§ 9) : les quantités sont en dix-millièmes de part
//! (`10 000` = 1 part, pour les fractions de parts de fonds), les montants en centimes.
//!
//! Prix de revient moyen pondéré : un achat ajoute sa quantité et son coût (frais compris) ;
//! une vente retire sa quantité et la part correspondante du coût, au PRU ; la plus-value
//! réalisée est le produit net de la vente moins ce coût retiré.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::erreur::{Erreur, Resultat};
use crate::ids::{CompteId, MouvementId, OperationId, TitreId};
use crate::montant::Montant;

/// Une part entière, en dix-millièmes.
pub const UNE_PART: i64 = 10_000;

/// Un titre : action, fonds, obligation…
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Titre {
    pub id: TitreId,
    pub nom: String,
    /// Code ISIN (12 caractères), facultatif.
    pub isin: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NatureMouvement {
    Achat,
    Vente,
    Dividende,
}

impl NatureMouvement {
    pub fn code(self) -> &'static str {
        match self {
            NatureMouvement::Achat => "achat",
            NatureMouvement::Vente => "vente",
            NatureMouvement::Dividende => "dividende",
        }
    }

    pub fn depuis_code(code: &str) -> Option<Self> {
        match code {
            "achat" => Some(NatureMouvement::Achat),
            "vente" => Some(NatureMouvement::Vente),
            "dividende" => Some(NatureMouvement::Dividende),
            _ => None,
        }
    }

    pub fn libelle(self) -> &'static str {
        match self {
            NatureMouvement::Achat => "Achat",
            NatureMouvement::Vente => "Vente",
            NatureMouvement::Dividende => "Dividende",
        }
    }
}

/// Un achat, une vente ou un dividende. L'argent passe par une opération du compte de
/// placement (`operation_id`) : achat en débit, vente et dividende en crédit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mouvement {
    pub id: MouvementId,
    pub compte_id: CompteId,
    pub titre_id: TitreId,
    pub date: Date,
    pub nature: NatureMouvement,
    /// En dix-millièmes de part ; 0 pour un dividende.
    pub quantite: i64,
    /// Montant total, positif : payé frais compris (achat), reçu net de frais (vente,
    /// dividende).
    pub montant: Montant,
    pub operation_id: Option<OperationId>,
}

impl Mouvement {
    pub fn valider(&self) -> Resultat<()> {
        let invalide = |m: &str| Err(Erreur::PlacementInvalide(m.to_owned()));
        if self.montant.est_debit()
            || (self.montant.est_nul() && self.nature != NatureMouvement::Vente)
        {
            return invalide("le montant doit être positif");
        }
        match self.nature {
            NatureMouvement::Dividende if self.quantite != 0 => {
                invalide("un dividende n'a pas de quantité")
            }
            NatureMouvement::Achat | NatureMouvement::Vente if self.quantite <= 0 => {
                invalide("la quantité doit être positive")
            }
            _ => Ok(()),
        }
    }

    /// Montant de l'opération du compte : négatif pour un achat.
    pub fn montant_operation(&self) -> Montant {
        match self.nature {
            NatureMouvement::Achat => -self.montant,
            _ => self.montant,
        }
    }
}

/// Ce que l'on détient d'un titre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub titre_id: TitreId,
    /// En dix-millièmes de part.
    pub quantite: i64,
    /// Coût des parts détenues (frais d'achat compris).
    pub prix_revient: Montant,
    /// Prix de revient unitaire moyen, au centime.
    pub pru: Montant,
    /// Dernier cours connu, s'il y en a un.
    pub cours: Option<Montant>,
    pub valorisation: Option<Montant>,
    pub plus_value_latente: Option<Montant>,
    pub plus_value_realisee: Montant,
    pub dividendes: Montant,
}

/// Arrondi au plus proche d'une division (dénominateur positif).
fn diviser_arrondi(numerateur: i128, denominateur: i128) -> i128 {
    let demi = denominateur / 2;
    if numerateur >= 0 {
        (numerateur + demi) / denominateur
    } else {
        (numerateur - demi) / denominateur
    }
}

fn centimes(v: i128) -> Resultat<Montant> {
    i64::try_from(v)
        .map(Montant::centimes)
        .map_err(|_| Erreur::Depassement)
}

/// Valeur de `quantite` parts (dix-millièmes) au prix unitaire `prix`.
pub fn valeur(quantite: i64, prix: Montant) -> Resultat<Montant> {
    centimes(diviser_arrondi(
        i128::from(quantite) * i128::from(prix.en_centimes()),
        i128::from(UNE_PART),
    ))
}

/// Positions par titre, d'après les mouvements (dans n'importe quel ordre : ils sont triés
/// par date) et les derniers cours connus. Une vente de plus de parts que détenues est
/// refusée. Les titres entièrement vendus restent (quantité nulle) pour leur plus-value
/// réalisée et leurs dividendes.
pub fn positions(
    mouvements: &[Mouvement],
    cours: &BTreeMap<TitreId, Montant>,
) -> Resultat<Vec<Position>> {
    let mut tries: Vec<&Mouvement> = mouvements.iter().collect();
    tries.sort_by_key(|m| (m.date, m.id));
    let mut par_titre: BTreeMap<TitreId, Position> = BTreeMap::new();
    for m in tries {
        let p = par_titre.entry(m.titre_id).or_insert(Position {
            titre_id: m.titre_id,
            quantite: 0,
            prix_revient: Montant::ZERO,
            pru: Montant::ZERO,
            cours: None,
            valorisation: None,
            plus_value_latente: None,
            plus_value_realisee: Montant::ZERO,
            dividendes: Montant::ZERO,
        });
        match m.nature {
            NatureMouvement::Achat => {
                p.quantite += m.quantite;
                p.prix_revient += m.montant;
            }
            NatureMouvement::Vente => {
                if m.quantite > p.quantite {
                    return Err(Erreur::PlacementInvalide(format!(
                        "vente le {} de plus de parts que détenues",
                        m.date
                    )));
                }
                let cout = centimes(diviser_arrondi(
                    i128::from(p.prix_revient.en_centimes()) * i128::from(m.quantite),
                    i128::from(p.quantite),
                ))?;
                p.quantite -= m.quantite;
                p.prix_revient -= cout;
                if p.quantite == 0 {
                    p.prix_revient = Montant::ZERO;
                }
                p.plus_value_realisee += m.montant - cout;
            }
            NatureMouvement::Dividende => p.dividendes += m.montant,
        }
    }
    let mut res: Vec<Position> = par_titre.into_values().collect();
    for p in &mut res {
        if p.quantite > 0 {
            p.pru = centimes(diviser_arrondi(
                i128::from(p.prix_revient.en_centimes()) * i128::from(UNE_PART),
                i128::from(p.quantite),
            ))?;
        }
        p.cours = cours.get(&p.titre_id).copied();
        if let Some(c) = p.cours {
            let v = valeur(p.quantite, c)?;
            p.valorisation = Some(v);
            p.plus_value_latente = Some(v - p.prix_revient);
        }
    }
    Ok(res)
}

/// Valorisation totale des positions (titres sans cours : à leur prix de revient).
pub fn valorisation_totale(positions: &[Position]) -> Montant {
    positions
        .iter()
        .map(|p| p.valorisation.unwrap_or(p.prix_revient))
        .sum()
}

/// Quantité saisie (« 12 », « 3,5 », « 0,1234 ») en dix-millièmes de part.
pub fn analyser_quantite(texte: &str) -> Resultat<i64> {
    let t: String = texte
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{202f}' && *c != '\u{a0}')
        .collect::<String>()
        .replace(',', ".");
    let invalide = || Erreur::PlacementInvalide(format!("quantité illisible : « {texte} »"));
    let (entier, decimales) = t.split_once('.').unwrap_or((&t, ""));
    if entier.is_empty() && decimales.is_empty()
        || decimales.len() > 4
        || !entier.chars().all(|c| c.is_ascii_digit())
        || !decimales.chars().all(|c| c.is_ascii_digit())
    {
        return Err(invalide());
    }
    let e: i64 = if entier.is_empty() {
        0
    } else {
        entier.parse().map_err(|_| invalide())?
    };
    let d: i64 = format!("{decimales:0<4}").parse().map_err(|_| invalide())?;
    e.checked_mul(UNE_PART)
        .and_then(|v| v.checked_add(d))
        .ok_or_else(invalide)
}

/// Quantité en dix-millièmes écrite à la française : « 3,5 », « 12 ».
pub fn formater_quantite(q: i64) -> String {
    let entier = q / UNE_PART;
    let reste = (q % UNE_PART).abs();
    if reste == 0 {
        return entier.to_string();
    }
    let dec = format!("{reste:04}");
    format!("{entier},{}", dec.trim_end_matches('0'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date;

    fn d(m: u32, j: u32) -> Date {
        date::nouvelle(2026, m, j).unwrap()
    }

    fn mvt(id: i64, j: Date, nature: NatureMouvement, parts: i64, centimes: i64) -> Mouvement {
        Mouvement {
            id: MouvementId(id),
            compte_id: CompteId(1),
            titre_id: TitreId(1),
            date: j,
            nature,
            quantite: parts * UNE_PART,
            montant: Montant::centimes(centimes),
            operation_id: None,
        }
    }

    #[test]
    fn deux_achats_une_vente_pru_et_plus_values() {
        // 10 parts à 100 € + 10 € de frais, puis 10 parts à 130 € + 10 € de frais :
        // 2 320 € pour 20 parts, PRU 116 €. Vente de 5 parts pour 700 € net : coût retiré
        // 580 €, plus-value réalisée 120 €. Reste 15 parts pour 1 740 €, cours 125 € :
        // valorisation 1 875 €, plus-value latente 135 €.
        let mouvements = vec![
            mvt(3, d(3, 1), NatureMouvement::Vente, 5, 70_000),
            mvt(1, d(1, 10), NatureMouvement::Achat, 10, 101_000),
            mvt(2, d(2, 10), NatureMouvement::Achat, 10, 131_000),
            mvt(4, d(4, 1), NatureMouvement::Dividende, 0, 4_500),
        ];
        let cours = BTreeMap::from([(TitreId(1), Montant::centimes(12_500))]);
        let p = positions(&mouvements, &cours).unwrap();
        assert_eq!(p.len(), 1);
        let p = p[0];
        assert_eq!(p.quantite, 15 * UNE_PART);
        assert_eq!(p.pru, Montant::centimes(11_600));
        assert_eq!(p.prix_revient, Montant::centimes(174_000));
        assert_eq!(p.plus_value_realisee, Montant::centimes(12_000));
        assert_eq!(p.valorisation, Some(Montant::centimes(187_500)));
        assert_eq!(p.plus_value_latente, Some(Montant::centimes(13_500)));
        assert_eq!(p.dividendes, Montant::centimes(4_500));
        assert_eq!(valorisation_totale(&[p]), Montant::centimes(187_500));
    }

    #[test]
    fn vente_de_trop_et_titre_sans_cours() {
        let trop = vec![
            mvt(1, d(1, 10), NatureMouvement::Achat, 2, 20_000),
            mvt(2, d(1, 12), NatureMouvement::Vente, 3, 30_000),
        ];
        assert!(positions(&trop, &BTreeMap::new()).is_err());
        let p = positions(&trop[..1], &BTreeMap::new()).unwrap()[0];
        assert_eq!(p.valorisation, None);
        assert_eq!(valorisation_totale(&[p]), Montant::centimes(20_000));
        // Tout vendu : la quantité et le prix de revient retombent à zéro.
        let tout = vec![
            mvt(1, d(1, 10), NatureMouvement::Achat, 3, 10_000),
            mvt(2, d(1, 12), NatureMouvement::Vente, 3, 12_000),
        ];
        let p = positions(&tout, &BTreeMap::new()).unwrap()[0];
        assert_eq!((p.quantite, p.prix_revient), (0, Montant::ZERO));
        assert_eq!(p.plus_value_realisee, Montant::centimes(2_000));
    }

    #[test]
    fn quantites_fractionnaires() {
        assert_eq!(analyser_quantite("12").unwrap(), 120_000);
        assert_eq!(analyser_quantite("3,5").unwrap(), 35_000);
        assert_eq!(analyser_quantite("0.1234").unwrap(), 1_234);
        assert!(analyser_quantite("1,23456").is_err());
        assert!(analyser_quantite("-2").is_err());
        assert!(analyser_quantite("").is_err());
        assert_eq!(formater_quantite(35_000), "3,5");
        assert_eq!(formater_quantite(120_000), "12");
        assert_eq!(formater_quantite(1_234), "0,1234");
        // 3,5 parts à 101,37 € : 354,795 → 354,80 €.
        assert_eq!(
            valeur(35_000, Montant::centimes(10_137)).unwrap(),
            Montant::centimes(35_480)
        );
        let m = Mouvement {
            quantite: 1,
            ..mvt(1, d(1, 1), NatureMouvement::Dividende, 0, 100)
        };
        assert!(m.valider().is_err());
    }
}

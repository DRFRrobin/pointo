//! Les tables de Money utiles à Pointo, lues dans une forme neutre.
//!
//! | Table Money | Contenu | Colonnes lues |
//! |---|---|---|
//! | `ACCT` | comptes | `hacct`, `szFull`, `at`, `amtOpen`, `dtOpen`, `fClosed`, `hcrnc`, `mComment` |
//! | `CRNC` | devises | `hcrnc`, `szIsoCode` |
//! | `CAT` | catégories (niveau 0 : racines « revenus » et « dépenses ») | `hcat`, `hcatParent`, `nLevel`, `szFull` |
//! | `PAY` | tiers | `hpay`, `szFull` |
//! | `TRN` | opérations et modèles d'échéances (`frq` ≠ -1) | `htrn`, `hacct`, `hacctLink`, `dt`, `cs`, `amt`, `szId`, `hcat`, `frq`, `mMemo`, `grftt`, `lHpay` |
//! | `TRN_SPLIT` | parts d'une opération ventilée | `htrn`, `htrnParent`, `iSplit` |
//! | `TRN_XFER` | les deux opérations d'un virement | `htrnFrom`, `htrnLink` |
//! | `BILL` | échéances | `hbill`, `frq`, `cFrqInst`, `dt`, `lHtrn` |

use std::collections::{BTreeMap, HashMap, HashSet};

use pointo_core::date::{self, Date};
use pointo_core::Montant;
use serde::Serialize;

use crate::jet::{Base, Ligne, Table};
use crate::ErreurMoney;

/// Opération annulée dans Money (« Annuler l'opération ») : gardée pour mémoire, sans effet.
const OPERATION_ANNULEE: i64 = 0x02;
/// Valeur de `frq` d'une opération ordinaire (les autres sont des modèles d'échéance).
const SANS_FREQUENCE: i64 = -1;

/// Contenu d'un fichier Money utile à Pointo.
#[derive(Debug, Clone, Default, Serialize)]
pub struct FichierMoney {
    pub comptes: Vec<CompteMoney>,
    pub categories: Vec<CategorieMoney>,
    pub tiers: Vec<TiersMoney>,
    /// Opérations, triées par compte puis par date ; les parts de ventilation sont rangées
    /// dans leur opération.
    pub operations: Vec<OperationMoney>,
    pub echeances: Vec<EcheanceMoney>,
    /// Opérations annulées dans Money, non reprises.
    pub nb_annulees: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompteMoney {
    pub id: i64,
    pub nom: String,
    /// Type Money (`at`) : 0 bancaire, 1 carte de crédit, 2 espèces, 3 actif, 4 passif,
    /// 5 placement, 6 prêt.
    pub type_money: i64,
    /// Code ISO de la devise (« EUR »), si connu.
    pub devise: Option<String>,
    pub solde_initial: Montant,
    pub ouverture: Option<Date>,
    pub ferme: bool,
    pub commentaire: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CategorieMoney {
    pub id: i64,
    pub nom: String,
    /// Catégorie parente (hors racines de niveau 0).
    pub parent: Option<i64>,
    /// Chemin complet « Parent:Enfant », comme dans un export QIF.
    pub chemin: String,
    /// Vrai sous la racine des revenus.
    pub revenu: bool,
    /// Vrai si la catégorie est sous une racine reconnue (revenus ou dépenses) : `revenu` est
    /// alors sûr ; sinon, la nature se devine au sens des opérations.
    pub racine_connue: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TiersMoney {
    pub id: i64,
    pub nom: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatMoney {
    NonPointe,
    Pointe,
    Rapproche,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartMoney {
    pub categorie: Option<i64>,
    pub montant: Montant,
    pub memo: Option<String>,
    /// Part qui est elle-même un virement vers ce compte.
    pub compte_lie: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OperationMoney {
    pub id: i64,
    pub compte: i64,
    pub date: Date,
    /// Négatif : débit.
    pub montant: Montant,
    pub numero: Option<String>,
    pub memo: Option<String>,
    pub tiers: Option<i64>,
    pub categorie: Option<i64>,
    pub etat: EtatMoney,
    /// Virement : compte d'en face.
    pub compte_lie: Option<i64>,
    /// Virement : l'opération d'en face, quand Money l'indique.
    pub operation_liee: Option<i64>,
    pub ventilation: Vec<PartMoney>,
}

/// Fréquence Money d'une échéance (`frq`, et `cFrqInst` : tous les N).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "unite", content = "n")]
pub enum FrequenceMoney {
    UneFois,
    Jours(u32),
    Semaines(u32),
    Mois(u32),
    Annees(u32),
    /// Code Money non reconnu.
    Inconnue(i64),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EcheanceMoney {
    pub id: i64,
    pub compte: i64,
    pub prochaine: Date,
    pub frequence: FrequenceMoney,
    pub montant: Montant,
    pub tiers: Option<i64>,
    pub categorie: Option<i64>,
    pub memo: Option<String>,
    pub compte_lie: Option<i64>,
}

/// Dix-millièmes (type monétaire Jet) vers centimes, arrondi au plus proche.
fn centimes(dix_milliemes: i64) -> Montant {
    let arrondi = if dix_milliemes >= 0 { 50 } else { -50 };
    Montant::centimes((dix_milliemes + arrondi) / 100)
}

/// Date Jet (jours depuis le 30 décembre 1899) vers date calendaire.
fn date_jet(jours: f64) -> Option<Date> {
    if !jours.is_finite() {
        return None;
    }
    let entier = jours.floor() as i64;
    date::ajouter_jours(date::nouvelle(1899, 12, 30)?, entier)
}

fn texte_utile(l: &Ligne, colonne: &str) -> Option<String> {
    l.texte(colonne)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

/// Identifiant Money : absent, nul ou -1 signifie « aucun ».
fn reference(l: &Ligne, colonne: &str) -> Option<i64> {
    l.entier(colonne).filter(|&n| n > 0)
}

fn table(base: &Base, nom: &'static str) -> Result<Table, ErreurMoney> {
    base.table(nom)?.ok_or(ErreurMoney::TableAbsente(nom))
}

fn lignes_facultatives(base: &Base, nom: &str) -> Result<Vec<Ligne>, ErreurMoney> {
    match base.table(nom)? {
        Some(t) => base.lignes(&t),
        None => Ok(Vec::new()),
    }
}

/// Ouvre un fichier Money et en lit le contenu utile.
pub fn lire(octets: &[u8], mot_de_passe: Option<&str>) -> Result<FichierMoney, ErreurMoney> {
    let base = Base::ouvrir(octets, mot_de_passe)?;
    extraire(&base)
}

fn extraire(base: &Base) -> Result<FichierMoney, ErreurMoney> {
    let devises: HashMap<i64, String> = lignes_facultatives(base, "CRNC")?
        .iter()
        .filter_map(|l| Some((l.entier("hcrnc")?, texte_utile(l, "szIsoCode")?)))
        .collect();

    let mut comptes: Vec<CompteMoney> = base
        .lignes(&table(base, "ACCT")?)?
        .iter()
        .filter_map(|l| {
            Some(CompteMoney {
                id: l.entier("hacct")?,
                nom: texte_utile(l, "szFull").unwrap_or_else(|| "Compte Money".into()),
                type_money: l.entier("at").unwrap_or(0),
                devise: l.entier("hcrnc").and_then(|h| devises.get(&h).cloned()),
                solde_initial: centimes(l.monnaie("amtOpen").unwrap_or(0)),
                ouverture: l.date("dtOpen").and_then(date_jet),
                ferme: l.booleen("fClosed"),
                commentaire: texte_utile(l, "mComment"),
            })
        })
        .collect();
    comptes.sort_by_key(|c| c.id);

    let categories = categories(&base.lignes(&table(base, "CAT")?)?);

    let mut tiers: Vec<TiersMoney> = base
        .lignes(&table(base, "PAY")?)?
        .iter()
        .filter_map(|l| {
            Some(TiersMoney {
                id: l.entier("hpay")?,
                nom: texte_utile(l, "szFull")?,
            })
        })
        .collect();
    tiers.sort_by_key(|t| t.id);

    let trn: BTreeMap<i64, Ligne> = base
        .lignes(&table(base, "TRN")?)?
        .into_iter()
        .filter_map(|l| Some((l.entier("htrn")?, l)))
        .collect();

    // Parts de ventilation : enfant → (parent, rang).
    let mut parts: BTreeMap<i64, Vec<(i64, i64)>> = BTreeMap::new();
    let mut enfants = HashSet::new();
    for l in lignes_facultatives(base, "TRN_SPLIT")? {
        if let (Some(enfant), Some(parent)) = (l.entier("htrn"), l.entier("htrnParent")) {
            parts
                .entry(parent)
                .or_default()
                .push((l.entier("iSplit").unwrap_or(0), enfant));
            enfants.insert(enfant);
        }
    }

    let mut liens = HashMap::new();
    for l in lignes_facultatives(base, "TRN_XFER")? {
        if let (Some(de), Some(vers)) = (l.entier("htrnFrom"), l.entier("htrnLink")) {
            liens.insert(de, vers);
            liens.insert(vers, de);
        }
    }

    let bills = lignes_facultatives(base, "BILL")?;
    let modeles: HashSet<i64> = bills.iter().filter_map(|b| b.entier("lHtrn")).collect();

    let comptes_connus: HashSet<i64> = comptes.iter().map(|c| c.id).collect();
    let mut operations = Vec::new();
    let mut nb_annulees = 0;
    for (&id, l) in &trn {
        if enfants.contains(&id) || modeles.contains(&id) {
            continue;
        }
        if l.entier("frq").unwrap_or(SANS_FREQUENCE) != SANS_FREQUENCE {
            continue;
        }
        let Some(compte) = l.entier("hacct").filter(|c| comptes_connus.contains(c)) else {
            continue;
        };
        if l.entier("grftt").unwrap_or(0) & OPERATION_ANNULEE != 0 {
            nb_annulees += 1;
            continue;
        }
        let Some(date) = l.date("dt").and_then(date_jet) else {
            continue;
        };
        operations.push(OperationMoney {
            id,
            compte,
            date,
            montant: centimes(l.monnaie("amt").unwrap_or(0)),
            numero: texte_utile(l, "szId"),
            memo: texte_utile(l, "mMemo"),
            tiers: reference(l, "lHpay"),
            categorie: reference(l, "hcat"),
            etat: match l.entier("cs") {
                Some(1) => EtatMoney::Pointe,
                Some(2) => EtatMoney::Rapproche,
                _ => EtatMoney::NonPointe,
            },
            compte_lie: reference(l, "hacctLink").filter(|c| comptes_connus.contains(c)),
            operation_liee: liens.get(&id).copied(),
            ventilation: ventilation(&trn, parts.get(&id)),
        });
    }
    operations.sort_by_key(|o| (o.compte, o.date, o.id));

    let mut echeances = Vec::new();
    for b in &bills {
        let (Some(id), Some(modele)) = (b.entier("hbill"), b.entier("lHtrn")) else {
            continue;
        };
        let Some(t) = trn.get(&modele) else { continue };
        let Some(compte) = t.entier("hacct").filter(|c| comptes_connus.contains(c)) else {
            continue;
        };
        let Some(prochaine) = b.date("dt").or_else(|| t.date("dt")).and_then(date_jet) else {
            continue;
        };
        echeances.push(EcheanceMoney {
            id,
            compte,
            prochaine,
            frequence: frequence(
                b.entier("frq").or_else(|| t.entier("frq")).unwrap_or(0),
                b.reel("cFrqInst").or_else(|| t.reel("cFrqInst")),
            ),
            montant: centimes(t.monnaie("amt").unwrap_or(0)),
            tiers: reference(t, "lHpay"),
            categorie: reference(t, "hcat"),
            memo: texte_utile(t, "mMemo"),
            compte_lie: reference(t, "hacctLink").filter(|c| comptes_connus.contains(c)),
        });
    }
    echeances.sort_by_key(|e| e.id);

    Ok(FichierMoney {
        comptes,
        categories,
        tiers,
        operations,
        echeances,
        nb_annulees,
    })
}

fn ventilation(trn: &BTreeMap<i64, Ligne>, parts: Option<&Vec<(i64, i64)>>) -> Vec<PartMoney> {
    let Some(parts) = parts else {
        return Vec::new();
    };
    let mut parts = parts.clone();
    parts.sort_unstable();
    // Arrondi des sommes cumulées, pas de chaque part : 3,3333 + 3,3333 + 3,3334 donne
    // 3,33 + 3,33 + 3,34 = 10,00 (et non 9,99, que la ventilation refuserait : elle serait
    // perdue avec ses catégories).
    let (mut cumul, mut deja) = (0i64, Montant::centimes(0));
    parts
        .iter()
        .filter_map(|(_, enfant)| trn.get(enfant))
        .map(|l| {
            cumul = cumul.saturating_add(l.monnaie("amt").unwrap_or(0));
            let jusque_la = centimes(cumul);
            let montant = jusque_la - deja;
            deja = jusque_la;
            (l, montant)
        })
        .map(|(l, montant)| PartMoney {
            categorie: reference(l, "hcat"),
            montant,
            memo: texte_utile(l, "mMemo"),
            compte_lie: reference(l, "hacctLink"),
        })
        .collect()
}

/// Codes `frq` de Money : 0 une fois, 1 jours, 2 semaines, 3 mois, 6 années ; `cFrqInst`
/// donne le multiple (tous les 2 mois…).
fn frequence(code: i64, multiple: Option<f64>) -> FrequenceMoney {
    let n = multiple
        .filter(|m| m.is_finite() && *m >= 1.0 && *m <= 1000.0)
        .map_or(1, |m| m.round() as u32);
    match code {
        0 => FrequenceMoney::UneFois,
        1 => FrequenceMoney::Jours(n),
        2 => FrequenceMoney::Semaines(n),
        3 => FrequenceMoney::Mois(n),
        6 => FrequenceMoney::Annees(n),
        autre => FrequenceMoney::Inconnue(autre),
    }
}

/// Catégories avec leur chemin complet. Les racines de niveau 0 (revenus, dépenses) ne sont
/// pas des catégories : elles disent seulement de quel côté est la branche.
fn categories(lignes: &[Ligne]) -> Vec<CategorieMoney> {
    struct Brute {
        nom: String,
        parent: Option<i64>,
        niveau: i64,
    }
    let brutes: HashMap<i64, Brute> = lignes
        .iter()
        .filter_map(|l| {
            Some((
                l.entier("hcat")?,
                Brute {
                    nom: texte_utile(l, "szFull")?,
                    parent: reference(l, "hcatParent"),
                    niveau: l.entier("nLevel").unwrap_or(1),
                },
            ))
        })
        .collect();
    let mut sortie = Vec::new();
    for (&id, b) in &brutes {
        if b.niveau == 0 {
            continue;
        }
        let mut noms = vec![b.nom.clone()];
        let mut racine = None;
        let mut courant = b.parent;
        let mut garde = 0;
        while let Some(p) = courant {
            garde += 1;
            let Some(parent) = brutes.get(&p).filter(|_| garde < 32) else {
                break;
            };
            if parent.niveau == 0 {
                racine = Some(parent.nom.as_str());
                break;
            }
            noms.push(parent.nom.clone());
            courant = parent.parent;
        }
        noms.reverse();
        let parent = b
            .parent
            .filter(|p| brutes.get(p).is_some_and(|x| x.niveau != 0));
        sortie.push(CategorieMoney {
            id,
            nom: b.nom.clone(),
            parent,
            chemin: noms.join(":"),
            revenu: racine.is_some_and(est_racine_revenus),
            racine_connue: racine.is_some_and(|r| est_racine_revenus(r) || est_racine_depenses(r)),
        });
    }
    sortie.sort_by(|a, b| a.chemin.cmp(&b.chemin).then(a.id.cmp(&b.id)));
    sortie
}

fn est_racine_revenus(nom: &str) -> bool {
    let n = nom.to_lowercase();
    n.contains("income") || n.contains("revenu")
}

fn est_racine_depenses(nom: &str) -> bool {
    let n = nom.to_lowercase();
    n.contains("expense") || n.contains("dépense") || n.contains("depense")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn montants_arrondis_au_centime() {
        assert_eq!(centimes(123_456_700), Montant::centimes(1_234_567));
        assert_eq!(centimes(-12_345), Montant::centimes(-123));
        assert_eq!(centimes(12_350), Montant::centimes(124));
        assert_eq!(centimes(-12_350), Montant::centimes(-124));
    }

    #[test]
    fn dates_jet() {
        assert_eq!(date_jet(0.0), date::nouvelle(1899, 12, 30));
        assert_eq!(date_jet(45_658.75), date::nouvelle(2025, 1, 1));
        assert_eq!(date_jet(f64::NAN), None);
    }

    #[test]
    fn frequences() {
        assert_eq!(frequence(3, Some(1.0)), FrequenceMoney::Mois(1));
        assert_eq!(frequence(2, Some(2.0)), FrequenceMoney::Semaines(2));
        assert_eq!(frequence(6, None), FrequenceMoney::Annees(1));
        assert_eq!(frequence(0, None), FrequenceMoney::UneFois);
        assert_eq!(frequence(42, None), FrequenceMoney::Inconnue(42));
    }
}

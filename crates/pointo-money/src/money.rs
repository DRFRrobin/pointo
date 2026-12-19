//! Les tables de Money utiles à Pointo, lues dans une forme neutre.
//!
//! | Table Money | Contenu | Colonnes lues |
//! |---|---|---|
//! | `ACCT` | comptes | `hacct`, `szFull`, `at`, `amtOpen`, `dtOpen`, `fClosed`, `hcrnc`, `hfi`, `mNum`, `mComment` |
//! | `FI` | banques | `hfi`, `szFull` |
//! | `CRNC` | devises | `hcrnc`, `szIsoCode` |
//! | `CAT` | catégories (niveau 0 : racines « revenus » et « dépenses ») | `hcat`, `hcatParent`, `nLevel`, `szFull` |
//! | `PAY` | tiers | `hpay`, `szFull` |
//! | `TRN` | opérations et modèles d'échéances (`frq` ≠ -1) | `htrn`, `hacct`, `hacctLink`, `dt`, `cs`, `amt`, `szId`, `hcat`, `frq`, `mMemo`, `grftt`, `lHpay`, `hsec`, `act` |
//! | `TRN_INV` | quantité d'une opération de titres | `htrn`, `qty` |
//! | `SEC`, `SP` | titres et leurs cours | `hsec`, `szFull`, `dt`, `dPrice` |
//! | `TRN_SPLIT` | parts d'une opération ventilée | `htrn`, `htrnParent`, `iSplit` |
//! | `TRN_XFER` | les deux opérations d'un virement | `htrnFrom`, `htrnLink` |
//! | `BILL` | échéances : une ligne par série (`hbill` = `hbillHead`), plus une par modification | `hbill`, `hbillHead`, `iinst`, `iinstNextUnpaid`, `cInstMax`, `frq`, `cFrqInst`, `dt`, `lHtrn` |

use std::collections::{BTreeMap, HashMap, HashSet};

use pointo_core::date::{self, Date};
use pointo_core::Montant;
use serde::Serialize;

use crate::jet::{Base, Ligne, Table};
use crate::ErreurMoney;

/// Drapeau de `grftt` : opération annulée dans Money (« Annuler l'opération »), gardée pour
/// mémoire, sans effet. À ne pas confondre avec 0x02 (virement) et 0x04 (son arrivée).
const OPERATION_ANNULEE: i64 = 0x100;
/// `act` d'un achat de titres (ou d'un apport de parts).
const ACHAT_TITRES: i64 = 1;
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
    /// Titres (actions, fonds…) et leurs cours.
    pub titres: Vec<TitreMoney>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TitreMoney {
    pub id: i64,
    pub nom: String,
    pub cours: Vec<(Date, Montant)>,
}

/// Partie « titres » d'une opération d'un compte de placement.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MouvementMoney {
    pub titre: i64,
    /// En dix-millièmes de part.
    pub quantite: i64,
    /// Achat ou apport de parts ; faux pour toute autre activité (vente, dividende…).
    pub achat: bool,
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
    pub banque: Option<String>,
    pub numero: Option<String>,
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
    pub mouvement: Option<MouvementMoney>,
    /// Money n'a pas de date pour cette opération : `date` est celle de la saisie précédente.
    pub date_estimee: bool,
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
    /// Nombre d'échéances restantes, `None` sans fin.
    pub restantes: Option<u32>,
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

    let banques: HashMap<i64, String> = lignes_facultatives(base, "FI")?
        .iter()
        .filter_map(|l| Some((l.entier("hfi")?, nom_banque(&texte_utile(l, "szFull")?))))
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
                banque: l.entier("hfi").and_then(|h| banques.get(&h).cloned()),
                numero: texte_utile(l, "mNum"),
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

    let quantites: HashMap<i64, i64> = lignes_facultatives(base, "TRN_INV")?
        .iter()
        .filter_map(|l| Some((l.entier("htrn")?, dix_milliemes(l.reel("qty")?)?)))
        .collect();

    let comptes_connus: HashSet<i64> = comptes.iter().map(|c| c.id).collect();
    let mut operations = Vec::new();
    let mut nb_annulees = 0;
    let mut derniere_date = None;
    // `trn` est trié par identifiant, donc dans l'ordre de saisie.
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
        let connue = l.date("dt").and_then(date_jet);
        // Sans date dans Money, l'opération compte quand même dans le solde : elle prend la
        // date de la saisie précédente au lieu de disparaître.
        let Some(date) = connue.or(derniere_date) else {
            continue;
        };
        derniere_date = Some(date);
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
            mouvement: reference(l, "hsec").map(|titre| MouvementMoney {
                titre,
                quantite: quantites.get(&id).copied().unwrap_or(0),
                achat: l.entier("act") == Some(ACHAT_TITRES),
            }),
            date_estimee: connue.is_none(),
        });
    }
    operations.sort_by_key(|o| (o.compte, o.date, o.id));

    let mut echeances = Vec::new();
    for serie in series_actives(&bills) {
        let b = serie.modele;
        let (Some(id), Some(modele)) = (b.entier("hbill"), b.entier("lHtrn")) else {
            continue;
        };
        let Some(t) = trn.get(&modele) else { continue };
        let Some(compte) = t.entier("hacct").filter(|c| comptes_connus.contains(c)) else {
            continue;
        };
        let Some(depart) = b.date("dt").or_else(|| t.date("dt")).and_then(date_jet) else {
            continue;
        };
        let frequence = frequence(
            b.entier("frq").or_else(|| t.entier("frq")).unwrap_or(0),
            b.reel("cFrqInst").or_else(|| t.reel("cFrqInst")),
        );
        let Some(prochaine) = avancer(depart, frequence, serie.passees) else {
            continue;
        };
        echeances.push(EcheanceMoney {
            id,
            compte,
            prochaine,
            frequence,
            montant: centimes(t.monnaie("amt").unwrap_or(0)),
            tiers: reference(t, "lHpay"),
            categorie: reference(t, "hcat"),
            memo: texte_utile(t, "mMemo"),
            compte_lie: reference(t, "hacctLink").filter(|c| comptes_connus.contains(c)),
            restantes: serie.restantes,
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
        titres: titres(base)?,
    })
}

fn titres(base: &Base) -> Result<Vec<TitreMoney>, ErreurMoney> {
    let mut cours: HashMap<i64, Vec<(Date, Montant)>> = HashMap::new();
    for l in lignes_facultatives(base, "SP")? {
        let prix = l
            .reel("dPrice")
            .filter(|p| *p > 0.0)
            .and_then(dix_milliemes);
        if let (Some(titre), Some(date), Some(prix)) =
            (l.entier("hsec"), l.date("dt").and_then(date_jet), prix)
        {
            cours.entry(titre).or_default().push((date, centimes(prix)));
        }
    }
    let mut titres: Vec<TitreMoney> = lignes_facultatives(base, "SEC")?
        .iter()
        .filter_map(|l| {
            let id = l.entier("hsec")?;
            Some(TitreMoney {
                id,
                nom: texte_utile(l, "szFull")?,
                cours: cours.remove(&id).unwrap_or_default(),
            })
        })
        .collect();
    titres.sort_by_key(|t| t.id);
    Ok(titres)
}

/// Série d'échéances encore en cours.
struct Serie<'a> {
    /// Dernière version de la série : montant, jour et fréquence à jour.
    modele: &'a Ligne,
    /// Échéances déjà passées depuis la date de ce modèle.
    passees: u32,
    restantes: Option<u32>,
}

/// `BILL` garde une ligne par série, plus une à chaque modification (nouveau montant, nouveau
/// jour). Seule la ligne de tête sait où en est la série : rang de la prochaine échéance
/// (`iinstNextUnpaid`) et nombre total (`cInstMax`, -1 sans fin).
fn series_actives(bills: &[Ligne]) -> Vec<Serie<'_>> {
    let mut series: BTreeMap<i64, Vec<&Ligne>> = BTreeMap::new();
    for b in bills {
        if let Some(id) = b.entier("hbill") {
            series
                .entry(reference(b, "hbillHead").unwrap_or(id))
                .or_default()
                .push(b);
        }
    }
    let rang = |b: &Ligne| b.entier("iinst").unwrap_or(0);
    series
        .iter()
        .filter_map(|(&tete, versions)| {
            let modele = *versions
                .iter()
                .max_by_key(|b| (rang(b), b.entier("hbill")))?;
            let tete = versions
                .iter()
                .find(|b| b.entier("hbill") == Some(tete))
                .copied()
                .unwrap_or(modele);
            let prochain = tete
                .entier("iinstNextUnpaid")
                .unwrap_or_else(|| rang(modele));
            let restantes = match tete.entier("cInstMax") {
                Some(total) if total >= 0 => {
                    Some(u32::try_from(total - prochain).ok().filter(|&n| n > 0)?)
                }
                _ => None,
            };
            Some(Serie {
                modele,
                passees: u32::try_from(prochain - rang(modele)).unwrap_or(0),
                restantes,
            })
        })
        .collect()
}

/// Date de la `n`-ième échéance après `depart`.
fn avancer(depart: Date, f: FrequenceMoney, n: u32) -> Option<Date> {
    match f {
        FrequenceMoney::UneFois | FrequenceMoney::Inconnue(_) => Some(depart),
        FrequenceMoney::Jours(k) => date::ajouter_jours(depart, i64::from(n) * i64::from(k)),
        FrequenceMoney::Semaines(k) => date::ajouter_jours(depart, 7 * i64::from(n) * i64::from(k)),
        FrequenceMoney::Mois(k) => date::ajouter_mois(depart, n.checked_mul(k)?),
        FrequenceMoney::Annees(k) => date::ajouter_mois(depart, n.checked_mul(k)?.checked_mul(12)?),
    }
}

/// Nombre réel (quantité, cours) en dix-millièmes.
#[allow(clippy::float_arithmetic, clippy::cast_possible_truncation)] // quantité ou cours lu de Money, jamais un montant
fn dix_milliemes(x: f64) -> Option<i64> {
    let v = (x * 10_000.0).round();
    (v.is_finite() && v.abs() < 1e15).then_some(v as i64)
}

/// Money numérote les homonymes (« Ma Banque #2 ») : seul le nom compte ici.
fn nom_banque(nom: &str) -> String {
    match nom.rsplit_once(" #") {
        Some((debut, n)) if n.parse::<u32>().is_ok() => debut.trim_end().to_string(),
        _ => nom.to_string(),
    }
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

    fn version(hbill: i64, iinst: i64, prochain: i64, total: i64) -> Ligne {
        Ligne::de(&[
            ("hbill", hbill),
            ("hbillHead", 1),
            ("iinst", iinst),
            ("iinstNextUnpaid", prochain),
            ("cInstMax", total),
        ])
    }

    #[test]
    fn une_serie_modifiee_ne_donne_qu_une_echeance() {
        // Sans fin : 24 échéances passées, dont 4 depuis la dernière modification. Les autres
        // versions gardent un compteur périmé.
        let bills = [
            version(1, 0, 24, -1),
            version(8, 20, 9, -1),
            version(5, 9, 9, -1),
        ];
        let series = series_actives(&bills);
        assert_eq!(series.len(), 1);
        assert_eq!(series[0].modele.entier("hbill"), Some(8));
        assert_eq!((series[0].passees, series[0].restantes), (4, None));
        // 48 au total, 31 passées : il en reste 17. Toutes passées : série terminée.
        assert_eq!(
            series_actives(&[version(1, 0, 31, 48)])[0].restantes,
            Some(17)
        );
        assert!(series_actives(&[version(1, 0, 48, 48), version(2, 5, 5, -1)]).is_empty());
    }

    #[test]
    fn prochaine_date_d_une_serie() {
        let le = |a, m, j| date::nouvelle(a, m, j).unwrap();
        let depart = le(2025, 1, 31);
        assert_eq!(
            avancer(depart, FrequenceMoney::Mois(1), 1),
            Some(le(2025, 2, 28))
        );
        assert_eq!(
            avancer(depart, FrequenceMoney::Mois(2), 3),
            Some(le(2025, 7, 31))
        );
        assert_eq!(
            avancer(depart, FrequenceMoney::Semaines(2), 1),
            Some(le(2025, 2, 14))
        );
        assert_eq!(
            avancer(depart, FrequenceMoney::Annees(1), 2),
            Some(le(2027, 1, 31))
        );
    }

    #[test]
    fn noms_de_banque_et_quantites() {
        assert_eq!(nom_banque("Ma Banque #12"), "Ma Banque");
        assert_eq!(nom_banque("Banque #Un"), "Banque #Un");
        assert_eq!(dix_milliemes(20.2569), Some(202_569));
        assert_eq!(dix_milliemes(f64::INFINITY), None);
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

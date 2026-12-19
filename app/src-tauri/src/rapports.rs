//! Galerie de rapports (façon « Rapports et graphiques » de Money) : évolution mois par mois,
//! « Qui je paie », évolution du patrimoine, prévision de trésorerie, et rapports favoris.
//! « Où va mon argent » reste le récapitulatif par catégorie (`crate::recapitulatif`).
//! Les calculs sont dans `pointo_core::analyse` et `pointo_core::prevision`.

use std::collections::{BTreeMap, HashMap};

use pointo_core::analyse::{par_mois, par_tiers, soldes_fin_de_mois};
use pointo_core::budget::depenses_cumulees;
use pointo_core::date::{self, Date};
use pointo_core::prevision::{courbe, depenses_budgetees, point_bas, Mouvement};
use pointo_core::{CompteId, Devise, GroupeCompte, Montant, Operation, TiersId};
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};

use crate::prevision::{attendu, PointDto};
use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

const MOIS_COURTS: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];

pub fn libelle_mois(annee: i32, mois: u32) -> String {
    format!(
        "{} {}",
        MOIS_COURTS[(mois as usize).saturating_sub(1).min(11)],
        annee
    )
}

/// Réglages communs des rapports (tous facultatifs).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ParamRapport {
    /// `None` : tous les comptes ouverts de la devise.
    pub compte_id: Option<i64>,
    /// Vide : devise de référence.
    pub devise: String,
    /// Période (`AAAA-MM-JJ`), pour « Qui je paie ».
    pub debut: String,
    pub fin: String,
    /// Dernier mois des séries mensuelles (0 : mois en cours).
    pub annee: i32,
    pub mois: u32,
    /// Nombre de mois (séries) ou de jours (prévision).
    pub nombre: u32,
    /// Prévision : compter aussi ce qui reste à dépenser des budgets.
    pub budgets: bool,
}

struct Perimetre {
    devise: Devise,
    operations: Vec<Operation>,
    comptes: HashMap<i64, String>,
}

fn perimetre(f: &Fichier, p: &ParamRapport) -> Resultat<Perimetre> {
    let devise = if p.devise.trim().is_empty() {
        f.devise_reference().map_err(msg)?
    } else {
        Devise::nouvelle(p.devise.trim()).map_err(msg)?
    };
    let tous = f.lister_comptes().map_err(msg)?;
    let comptes: HashMap<i64, String> = tous.iter().map(|c| (c.id.0, c.nom.clone())).collect();
    let vises: Vec<CompteId> = match p.compte_id {
        Some(id) => vec![CompteId(id)],
        None => tous
            .iter()
            .filter(|c| !c.ferme && c.devise == devise)
            .map(|c| c.id)
            .collect(),
    };
    let mut operations = Vec::new();
    for c in vises {
        operations.extend(f.operations_du_compte(c).map_err(msg)?);
    }
    Ok(Perimetre {
        devise,
        operations,
        comptes,
    })
}

fn fin_de_serie(p: &ParamRapport, aujourd_hui: Date) -> (i32, u32) {
    if p.annee > 0 && (1..=12).contains(&p.mois) {
        (p.annee, p.mois)
    } else {
        (date::annee(aujourd_hui), date::mois(aujourd_hui))
    }
}

// --- Évolution mois par mois / revenus et dépenses ------------------------------------------

#[derive(Debug, Serialize)]
pub struct MoisDto {
    pub annee: i32,
    pub mois: u32,
    pub libelle: String,
    pub depenses: String,
    pub depenses_centimes: i64,
    pub revenus: String,
    pub revenus_centimes: i64,
    pub solde: String,
    pub solde_centimes: i64,
    /// Dépenses du mois par catégorie principale (centimes négatifs), la plus grosse d'abord.
    pub categories: Vec<PartDto>,
}

#[derive(Debug, Serialize)]
pub struct PartDto {
    pub libelle: String,
    pub centimes: i64,
}

#[derive(Debug, Serialize)]
pub struct RapportMensuelDto {
    pub devise: String,
    pub mois: Vec<MoisDto>,
    pub total_depenses: String,
    pub total_revenus: String,
    pub moyenne_depenses: String,
    pub moyenne_revenus: String,
}

pub fn mensuel(f: &Fichier, p: &ParamRapport, aujourd_hui: Date) -> Resultat<RapportMensuelDto> {
    let per = perimetre(f, p)?;
    let (annee, mois) = fin_de_serie(p, aujourd_hui);
    let nombre = if p.nombre == 0 { 12 } else { p.nombre.min(60) };
    let series = par_mois(&per.operations, annee, mois, nombre);
    let racines = noms_racines(f)?;
    let d = per.devise;
    let total_d: Montant = series.iter().map(|m| m.depenses).sum();
    let total_r: Montant = series.iter().map(|m| m.revenus).sum();
    let n = i64::from(nombre.max(1));
    Ok(RapportMensuelDto {
        devise: d.code().to_owned(),
        mois: series
            .iter()
            .map(|m| {
                let solde = m.revenus + m.depenses;
                MoisDto {
                    annee: m.annee,
                    mois: m.mois,
                    libelle: libelle_mois(m.annee, m.mois),
                    depenses: m.depenses.formater(d),
                    depenses_centimes: m.depenses.en_centimes(),
                    revenus: m.revenus.formater(d),
                    revenus_centimes: m.revenus.en_centimes(),
                    solde: solde.formater(d),
                    solde_centimes: solde.en_centimes(),
                    categories: depenses_par_racine(&per.operations, &racines, m.annee, m.mois),
                }
            })
            .collect(),
        total_depenses: total_d.formater(d),
        total_revenus: total_r.formater(d),
        moyenne_depenses: Montant::centimes(total_d.en_centimes() / n).formater(d),
        moyenne_revenus: Montant::centimes(total_r.en_centimes() / n).formater(d),
    })
}

/// Nom de la catégorie principale de chaque catégorie (elle-même si elle n'a pas de parent).
fn noms_racines(f: &Fichier) -> Resultat<HashMap<i64, String>> {
    let cats = f.lister_categories().map_err(msg)?;
    let noms: HashMap<i64, String> = cats.iter().map(|c| (c.id.0, c.nom.clone())).collect();
    Ok(cats
        .iter()
        .map(|c| {
            let racine = c.parent_id.map_or(c.id.0, |p| p.0);
            let nom = noms.get(&racine).cloned().unwrap_or_else(|| c.nom.clone());
            (c.id.0, nom)
        })
        .collect())
}

/// Dépenses d'un mois regroupées par catégorie principale, virements exclus.
fn depenses_par_racine(
    operations: &[Operation],
    racines: &HashMap<i64, String>,
    annee: i32,
    mois: u32,
) -> Vec<PartDto> {
    let Some((debut, fin)) = pointo_core::recapitulatif::bornes_du_mois(annee, mois) else {
        return Vec::new();
    };
    let mut totaux: HashMap<String, i64> = HashMap::new();
    for o in operations
        .iter()
        .filter(|o| !o.est_virement() && o.date >= debut && o.date <= fin)
    {
        for (cat, m) in o.parts_par_categorie() {
            if m.est_debit() {
                let nom = cat
                    .and_then(|c| racines.get(&c.0).cloned())
                    .unwrap_or_else(|| "(Sans catégorie)".to_owned());
                *totaux.entry(nom).or_default() += m.en_centimes();
            }
        }
    }
    let mut parts: Vec<PartDto> = totaux
        .into_iter()
        .map(|(libelle, centimes)| PartDto { libelle, centimes })
        .collect();
    parts.sort_by(|a, b| {
        a.centimes
            .cmp(&b.centimes)
            .then_with(|| a.libelle.cmp(&b.libelle))
    });
    parts
}

#[tauri::command(async)]
pub fn rapport_mensuel(
    etat: tauri::State<'_, Etat>,
    param: ParamRapport,
) -> Resultat<RapportMensuelDto> {
    etat.avec(|s| mensuel(s.fichier()?, &param, date::aujourd_hui()))
}

// --- Qui je paie ------------------------------------------------------------------------------

fn periode(p: &ParamRapport, aujourd_hui: Date) -> Resultat<(Date, Date)> {
    let lire = |t: &str, quoi: &str| -> Resultat<Option<Date>> {
        let t = t.trim();
        if t.is_empty() {
            return Ok(None);
        }
        t.parse()
            .map(Some)
            .map_err(|_| format!("{quoi} invalide : « {t} »."))
    };
    let fin = lire(&p.fin, "Date de fin")?.unwrap_or(aujourd_hui);
    let debut = match lire(&p.debut, "Date de début")? {
        Some(d) => d,
        None => date::ajouter_jours(fin, -364).unwrap_or(fin),
    };
    if fin < debut {
        return Err("La date de fin précède la date de début.".into());
    }
    Ok((debut, fin))
}

#[derive(Debug, Serialize)]
pub struct LigneTiersDto {
    /// `None` : opérations sans tiers.
    pub tiers_id: Option<i64>,
    pub nom: String,
    pub total: String,
    pub centimes: i64,
    pub nombre: u32,
}

#[derive(Debug, Serialize)]
pub struct RapportTiersDto {
    pub devise: String,
    pub debut: String,
    pub fin: String,
    pub lignes: Vec<LigneTiersDto>,
    pub total_depenses: String,
    pub total_revenus: String,
}

fn noms_tiers(f: &Fichier) -> Resultat<HashMap<i64, String>> {
    Ok(f.lister_tiers()
        .map_err(msg)?
        .into_iter()
        .map(|t| (t.id.0, t.nom))
        .collect())
}

pub fn tiers(f: &Fichier, p: &ParamRapport, aujourd_hui: Date) -> Resultat<RapportTiersDto> {
    let per = perimetre(f, p)?;
    let (debut, fin) = periode(p, aujourd_hui)?;
    let noms = noms_tiers(f)?;
    let d = per.devise;
    let lignes = par_tiers(&per.operations, debut, fin);
    let total_d: Montant = lignes
        .iter()
        .map(|l| l.total)
        .filter(|m| m.est_debit())
        .sum();
    let total_r: Montant = lignes
        .iter()
        .map(|l| l.total)
        .filter(|m| m.est_credit())
        .sum();
    Ok(RapportTiersDto {
        devise: d.code().to_owned(),
        debut: debut.to_string(),
        fin: fin.to_string(),
        lignes: lignes
            .into_iter()
            .map(|l| LigneTiersDto {
                tiers_id: l.tiers.map(|t| t.0),
                nom: l
                    .tiers
                    .and_then(|t| noms.get(&t.0).cloned())
                    .unwrap_or_else(|| "(Sans tiers)".to_owned()),
                total: l.total.formater(d),
                centimes: l.total.en_centimes(),
                nombre: l.nombre,
            })
            .collect(),
        total_depenses: total_d.formater(d),
        total_revenus: total_r.formater(d),
    })
}

#[tauri::command(async)]
pub fn rapport_tiers(
    etat: tauri::State<'_, Etat>,
    param: ParamRapport,
) -> Resultat<RapportTiersDto> {
    etat.avec(|s| tiers(s.fichier()?, &param, date::aujourd_hui()))
}

/// Une opération derrière un total de rapport (clic sur un tiers ou un mois).
#[derive(Debug, Serialize)]
pub struct OperationRapportDto {
    pub id: i64,
    pub compte_id: i64,
    pub compte: String,
    pub date: String,
    pub tiers: String,
    pub memo: String,
    pub montant: String,
    pub centimes: i64,
}

pub fn operations_de(
    f: &Fichier,
    p: &ParamRapport,
    tiers_id: Option<i64>,
    aujourd_hui: Date,
) -> Resultat<Vec<OperationRapportDto>> {
    let per = perimetre(f, p)?;
    let (debut, fin) = periode(p, aujourd_hui)?;
    let noms = noms_tiers(f)?;
    let cible = tiers_id.map(TiersId);
    let mut sortie: Vec<OperationRapportDto> = per
        .operations
        .iter()
        .filter(|o| !o.est_virement() && o.date >= debut && o.date <= fin && o.tiers_id == cible)
        .map(|o| dto_operation(o, &per, &noms))
        .collect();
    sortie.sort_by(|a, b| (&b.date, b.id).cmp(&(&a.date, a.id)));
    Ok(sortie)
}

fn dto_operation(
    o: &Operation,
    per: &Perimetre,
    noms: &HashMap<i64, String>,
) -> OperationRapportDto {
    OperationRapportDto {
        id: o.id.0,
        compte_id: o.compte_id.0,
        compte: per.comptes.get(&o.compte_id.0).cloned().unwrap_or_default(),
        date: o.date.to_string(),
        tiers: o
            .tiers_id
            .and_then(|t| noms.get(&t.0).cloned())
            .or_else(|| o.libelle_bancaire.clone())
            .unwrap_or_default(),
        memo: o.memo.clone(),
        montant: o.montant.formater(per.devise),
        centimes: o.montant.en_centimes(),
    }
}

/// Les `nombre` plus grosses dépenses de la période (virements exclus), la plus grosse d'abord.
pub fn grosses_depenses(
    f: &Fichier,
    p: &ParamRapport,
    nombre: usize,
    aujourd_hui: Date,
) -> Resultat<Vec<OperationRapportDto>> {
    let per = perimetre(f, p)?;
    let (debut, fin) = periode(p, aujourd_hui)?;
    let noms = noms_tiers(f)?;
    let mut ops: Vec<&Operation> = per
        .operations
        .iter()
        .filter(|o| !o.est_virement() && o.date >= debut && o.date <= fin && o.montant.est_debit())
        .collect();
    ops.sort_by(|a, b| a.montant.cmp(&b.montant).then(b.date.cmp(&a.date)));
    ops.truncate(nombre.clamp(1, 50));
    Ok(ops
        .into_iter()
        .map(|o| dto_operation(o, &per, &noms))
        .collect())
}

#[tauri::command(async)]
pub fn plus_grosses_depenses(
    etat: tauri::State<'_, Etat>,
    param: ParamRapport,
    nombre: usize,
) -> Resultat<Vec<OperationRapportDto>> {
    etat.avec(|s| grosses_depenses(s.fichier()?, &param, nombre, date::aujourd_hui()))
}

#[tauri::command(async)]
pub fn operations_rapport(
    etat: tauri::State<'_, Etat>,
    param: ParamRapport,
    tiers_id: Option<i64>,
) -> Resultat<Vec<OperationRapportDto>> {
    etat.avec(|s| operations_de(s.fichier()?, &param, tiers_id, date::aujourd_hui()))
}

// --- Évolution du patrimoine ------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct GroupeMontantDto {
    pub titre: &'static str,
    pub centimes: i64,
    pub montant: String,
}

#[derive(Debug, Serialize)]
pub struct MoisPatrimoineDto {
    pub annee: i32,
    pub mois: u32,
    pub libelle: String,
    pub total: String,
    pub centimes: i64,
    pub groupes: Vec<GroupeMontantDto>,
}

#[derive(Debug, Serialize)]
pub struct RapportPatrimoineDto {
    pub devise: String,
    pub mois: Vec<MoisPatrimoineDto>,
    /// Devises sans taux : leurs comptes sont laissés de côté.
    pub devises_sans_taux: Vec<String>,
    pub evolution: String,
    pub evolution_centimes: i64,
}

pub fn patrimoine(
    f: &Fichier,
    p: &ParamRapport,
    aujourd_hui: Date,
) -> Resultat<RapportPatrimoineDto> {
    let reference = f.devise_reference().map_err(msg)?;
    let (annee, mois) = fin_de_serie(p, aujourd_hui);
    let nombre = if p.nombre == 0 { 12 } else { p.nombre.min(60) };
    let mut totaux: Vec<BTreeMap<GroupeCompte, Montant>> = Vec::new();
    let mut entetes: Vec<(i32, u32)> = Vec::new();
    let mut sans_taux = std::collections::BTreeSet::new();
    for c in f.lister_comptes().map_err(msg)? {
        let ops = f.operations_du_compte(c.id).map_err(msg)?;
        let serie = soldes_fin_de_mois(&c, &ops, annee, mois, nombre, aujourd_hui);
        if entetes.is_empty() {
            entetes = serie.iter().map(|(a, m, _)| (*a, *m)).collect();
            totaux = vec![BTreeMap::new(); serie.len()];
        }
        for (i, (a, m, solde)) in serie.into_iter().enumerate() {
            let jour = date::nouvelle(a, m, 1)
                .map(date::dernier_du_mois)
                .unwrap_or(aujourd_hui)
                .min(aujourd_hui);
            // Un compte de placement vaut son argent plus ses titres.
            let solde = solde + f.valeur_titres(c.id, jour).map_err(msg)?;
            match f
                .convertir_en_reference(solde, c.devise, jour)
                .map_err(msg)?
            {
                Some(montant) => {
                    *totaux[i].entry(c.groupe).or_insert(Montant::ZERO) += montant;
                }
                None => {
                    sans_taux.insert(c.devise.code().to_owned());
                }
            }
        }
    }
    let mois_dto: Vec<MoisPatrimoineDto> = entetes
        .iter()
        .zip(&totaux)
        .map(|((a, m), groupes)| {
            let total: Montant = groupes.values().copied().sum();
            MoisPatrimoineDto {
                annee: *a,
                mois: *m,
                libelle: libelle_mois(*a, *m),
                total: total.formater(reference),
                centimes: total.en_centimes(),
                groupes: groupes
                    .iter()
                    .map(|(g, montant)| GroupeMontantDto {
                        titre: g.libelle(),
                        centimes: montant.en_centimes(),
                        montant: montant.formater(reference),
                    })
                    .collect(),
            }
        })
        .collect();
    let evolution = match (mois_dto.first(), mois_dto.last()) {
        (Some(a), Some(b)) => Montant::centimes(b.centimes - a.centimes),
        _ => Montant::ZERO,
    };
    Ok(RapportPatrimoineDto {
        devise: reference.code().to_owned(),
        mois: mois_dto,
        devises_sans_taux: sans_taux.into_iter().collect(),
        evolution: evolution.formater(reference),
        evolution_centimes: evolution.en_centimes(),
    })
}

#[tauri::command(async)]
pub fn rapport_patrimoine(
    etat: tauri::State<'_, Etat>,
    param: ParamRapport,
) -> Resultat<RapportPatrimoineDto> {
    etat.avec(|s| patrimoine(s.fichier()?, &param, date::aujourd_hui()))
}

// --- Prévision de trésorerie ------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct EvenementDto {
    pub date: String,
    pub compte: String,
    pub libelle: String,
    pub montant: String,
    pub centimes: i64,
    pub en_retard: bool,
    /// Dates passées réunies dans cette ligne (montant cumulé) ; 1 pour une échéance à venir.
    pub nombre: usize,
}

#[derive(Debug, Serialize)]
pub struct RapportPrevisionDto {
    pub devise: String,
    pub comptes: Vec<String>,
    pub depart: String,
    pub points: Vec<PointDto>,
    pub point_bas: Option<PointDto>,
    pub point_bas_texte: String,
    pub solde_fin: String,
    pub evenements: Vec<EvenementDto>,
    /// Les budgets sont comptés (demandé, et la devise est celle des budgets).
    pub avec_budgets: bool,
    /// Dépenses budgétées prévues sur l'horizon, par catégorie (la plus grosse d'abord).
    pub budgets: Vec<BudgetPrevuDto>,
    pub total_budgets: String,
}

#[derive(Debug, Serialize)]
pub struct BudgetPrevuDto {
    pub categorie: String,
    /// Dépense prévue, positive.
    pub montant: String,
    pub centimes: i64,
}

/// Ce qui reste à dépenser des budgets d'ici `fin`, imputé aux comptes de `comptes` : chaque
/// catégorie va au compte courant où elle a été le plus dépensée ces 12 derniers mois, à
/// défaut au premier. Les échéances à venir comptent comme déjà engagées.
fn depenses_budgetees_des_comptes(
    f: &Fichier,
    comptes: &[pointo_core::Compte],
    aujourd_hui: Date,
    jours: i64,
) -> Resultat<Vec<(Date, CompteId, pointo_core::CategorieId, Montant)>> {
    let reference = f.devise_reference().map_err(msg)?;
    let budgets = f.budgets(reference).map_err(msg)?;
    if budgets.is_empty() {
        return Ok(Vec::new());
    }
    let categories = f.lister_categories().map_err(msg)?;
    let fin = date::ajouter_jours(aujourd_hui, jours).ok_or("Date hors calendrier.")?;
    let il_y_a_un_an = date::ajouter_jours(aujourd_hui, -365).unwrap_or(aujourd_hui);
    // Toutes les opérations des comptes ouverts de la devise : ce qui est déjà engagé.
    let mut engagees: Vec<Operation> = Vec::new();
    let mut courants: Vec<CompteId> = Vec::new();
    let mut imputation: HashMap<pointo_core::CategorieId, (Montant, CompteId)> = HashMap::new();
    for c in f.lister_comptes().map_err(msg)? {
        if c.ferme || c.devise != reference {
            continue;
        }
        let ops = f.operations_du_compte(c.id).map_err(msg)?;
        if c.groupe == GroupeCompte::Courants {
            courants.push(c.id);
            for (cat, depense) in depenses_cumulees(&ops, &categories, il_y_a_un_an, aujourd_hui) {
                let e = imputation.entry(cat).or_insert((Montant::ZERO, c.id));
                if depense > e.0 {
                    *e = (depense, c.id);
                }
            }
        }
        engagees.extend(ops);
    }
    let Some(&par_defaut) = courants.first() else {
        return Ok(Vec::new());
    };
    for o in f.echeances_a_venir(aujourd_hui, jours).map_err(msg)? {
        if o.compte_destination.is_some() {
            continue;
        }
        let e = f.obtenir_echeance(o.echeance_id).map_err(msg)?.echeance;
        let mut op =
            Operation::nouvelle(pointo_core::OperationId(0), o.compte_id, o.date, o.montant);
        op.categorie_id = e.categorie_id;
        op.ventilation = e.ventilation;
        engagees.push(op);
    }
    let vises: std::collections::HashSet<CompteId> = comptes.iter().map(|c| c.id).collect();
    Ok(
        depenses_budgetees(&budgets, &categories, &engagees, aujourd_hui, fin)
            .into_iter()
            .filter_map(|(jour, cat, montant)| {
                let compte = imputation.get(&cat).map_or(par_defaut, |(_, c)| *c);
                vises
                    .contains(&compte)
                    .then_some((jour, compte, cat, montant))
            })
            .collect(),
    )
}

/// Trésorerie des comptes courants (devise de référence), ou d'un seul compte.
pub fn prevision(
    f: &Fichier,
    p: &ParamRapport,
    aujourd_hui: Date,
) -> Resultat<RapportPrevisionDto> {
    let reference = f.devise_reference().map_err(msg)?;
    let jours = if p.nombre == 0 {
        90
    } else {
        i64::from(p.nombre.min(366))
    };
    let comptes: Vec<_> = f
        .lister_comptes()
        .map_err(msg)?
        .into_iter()
        .filter(|c| match p.compte_id {
            Some(id) => c.id.0 == id,
            None => !c.ferme && c.groupe == GroupeCompte::Courants && c.devise == reference,
        })
        .collect();
    let devise = comptes.first().map_or(reference, |c| c.devise);
    let mut depart = Montant::ZERO;
    let mut mouvements: Vec<Mouvement> = Vec::new();
    let mut evenements = Vec::new();
    let mut vus = std::collections::HashSet::new();
    let mut retards = HashMap::new(); // rang de la ligne « en retard » de chaque échéance
    for c in &comptes {
        let a = attendu(f, c.id, aujourd_hui, jours)?;
        depart += a.solde_actuel;
        mouvements.extend(a.mouvements);
        for (o, effet, retard) in a.occurrences {
            // Un virement entre deux comptes suivis s'annule : on ne l'affiche qu'une fois.
            if !vus.insert((o.echeance_id.0, o.date)) {
                continue;
            }
            if retard {
                if let Some(&i) = retards.get(&o.echeance_id) {
                    let (ev, total): &mut (EvenementDto, Montant) = &mut evenements[i];
                    *total += effet;
                    ev.nombre += 1;
                    continue;
                }
                retards.insert(o.echeance_id, evenements.len());
            }
            let ev = EvenementDto {
                date: o.date.to_string(),
                compte: c.nom.clone(),
                libelle: o.libelle.clone(),
                montant: String::new(), // posé plus bas, une fois le cumul connu
                centimes: 0,
                en_retard: retard,
                nombre: 1,
            };
            evenements.push((ev, effet));
        }
    }
    let mut evenements: Vec<EvenementDto> = evenements
        .into_iter()
        .map(|(ev, total)| EvenementDto {
            montant: total.formater(devise),
            centimes: total.en_centimes(),
            ..ev
        })
        .collect();
    evenements.sort_by(|a, b| a.date.cmp(&b.date));
    let avec_budgets = p.budgets && devise == reference;
    let mut par_categorie: HashMap<pointo_core::CategorieId, Montant> = HashMap::new();
    if avec_budgets {
        for (jour, _, cat, montant) in
            depenses_budgetees_des_comptes(f, &comptes, aujourd_hui, jours)?
        {
            mouvements.push(Mouvement {
                date: jour,
                montant,
            });
            *par_categorie.entry(cat).or_insert(Montant::ZERO) -= montant;
        }
    }
    let libelles = f.libelles_categories().map_err(msg)?;
    let total_budgets: Montant = par_categorie.values().copied().sum();
    let mut budgets: Vec<BudgetPrevuDto> = par_categorie
        .into_iter()
        .map(|(cat, m)| BudgetPrevuDto {
            categorie: libelles.get(&cat.0).cloned().unwrap_or_default(),
            montant: m.formater(devise),
            centimes: m.en_centimes(),
        })
        .collect();
    budgets.sort_by(|a, b| {
        b.centimes
            .cmp(&a.centimes)
            .then(a.categorie.cmp(&b.categorie))
    });
    let points = courbe(depart, aujourd_hui, &mouvements, jours);
    let bas = point_bas(&points);
    let fin = points.last().map_or(depart, |x| x.solde);
    let point = |x: pointo_core::prevision::PointPrevision| PointDto {
        date: x.date.to_string(),
        centimes: x.solde.en_centimes(),
    };
    Ok(RapportPrevisionDto {
        devise: devise.code().to_owned(),
        comptes: comptes.iter().map(|c| c.nom.clone()).collect(),
        depart: depart.formater(devise),
        point_bas_texte: bas.map(|x| x.solde.formater(devise)).unwrap_or_default(),
        point_bas: bas.map(point),
        points: points.into_iter().map(point).collect(),
        solde_fin: fin.formater(devise),
        evenements,
        avec_budgets,
        budgets,
        total_budgets: total_budgets.formater(devise),
    })
}

#[tauri::command(async)]
pub fn rapport_prevision(
    etat: tauri::State<'_, Etat>,
    param: ParamRapport,
) -> Resultat<RapportPrevisionDto> {
    etat.avec(|s| prevision(s.fichier()?, &param, date::aujourd_hui()))
}

// --- Rapports favoris -------------------------------------------------------------------------

const CLE_FAVORIS: &str = "rapports_favoris";

/// Rapports enregistrés avec leurs réglages (gardés dans le fichier de comptes).
#[tauri::command(async)]
pub fn rapports_favoris(etat: tauri::State<'_, Etat>) -> Resultat<serde_json::Value> {
    etat.avec(|s| {
        let brut = s.fichier()?.preference(CLE_FAVORIS).map_err(msg)?;
        Ok(brut
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| serde_json::json!([])))
    })
}

#[tauri::command(async)]
pub fn enregistrer_rapports_favoris(
    etat: tauri::State<'_, Etat>,
    favoris: serde_json::Value,
) -> Resultat<()> {
    if !favoris.is_array() {
        return Err("Liste de favoris invalide.".into());
    }
    etat.avec(|s| {
        s.fichier_mut()?
            .definir_preference(CLE_FAVORIS, &favoris.to_string())
            .map_err(msg)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour() -> Date {
        date::nouvelle(2026, 11, 20).unwrap()
    }

    #[test]
    fn rapports_de_la_demonstration() {
        let f = Fichier::demonstration(jour()).unwrap();
        let p = ParamRapport::default();
        let m = mensuel(&f, &p, jour()).unwrap();
        assert_eq!(m.mois.len(), 12);
        assert_eq!(m.mois[11].libelle, "nov. 2026");
        assert!(m.mois.iter().any(|x| x.depenses_centimes < 0));

        let t = tiers(&f, &p, jour()).unwrap();
        assert!(!t.lignes.is_empty());
        assert!(t.lignes.windows(2).all(|w| w[0].centimes <= w[1].centimes));
        let premier = &t.lignes[0];
        let ops = operations_de(&f, &p, premier.tiers_id, jour()).unwrap();
        assert_eq!(ops.len() as u32, premier.nombre);
        assert_eq!(
            ops.iter().map(|o| o.centimes).sum::<i64>(),
            premier.centimes
        );

        // Les catégories d'un mois font le total de ses dépenses.
        for x in &m.mois {
            let somme: i64 = x.categories.iter().map(|c| c.centimes).sum();
            assert_eq!(somme, x.depenses_centimes);
            assert!(x
                .categories
                .windows(2)
                .all(|w| w[0].centimes <= w[1].centimes));
        }
        let grosses = grosses_depenses(&f, &p, 5, jour()).unwrap();
        assert!(!grosses.is_empty() && grosses.len() <= 5);
        assert!(grosses.windows(2).all(|w| w[0].centimes <= w[1].centimes));
        assert!(grosses.iter().all(|o| o.centimes < 0));

        let pat = patrimoine(&f, &p, jour()).unwrap();
        assert_eq!(pat.mois.len(), 12);
        let accueil_total: i64 = f
            .lister_comptes()
            .unwrap()
            .iter()
            .map(|c| {
                let ops = f.operations_du_compte(c.id).unwrap();
                pointo_core::solde::calculer(c, &ops, jour())
                    .actuel
                    .en_centimes()
            })
            .sum();
        assert_eq!(pat.mois[11].centimes, accueil_total);

        let prev = prevision(&f, &p, jour()).unwrap();
        assert_eq!(prev.points.len(), 91);
        assert!(!prev.comptes.is_empty());
    }

    #[test]
    fn periode_inversee_refusee() {
        let f = Fichier::demonstration(jour()).unwrap();
        let p = ParamRapport {
            debut: "2026-11-30".into(),
            fin: "2026-11-01".into(),
            ..ParamRapport::default()
        };
        assert!(tiers(&f, &p, jour()).is_err());
    }

    #[test]
    fn prevision_avec_loyer_salaire_et_budget() {
        use pointo_core::{
            Compte, Duree, Echeance, EcheanceId, Frequence, JourEcheance, ModeEcheance, TypeCompte,
        };
        let d = |m, j| date::nouvelle(2026, m, j).unwrap();
        let mut f = Fichier::en_memoire().unwrap();
        let courant = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::centimes(120_000),
                d(1, 1),
            ))
            .unwrap();
        let alim = f.categorie_par_nom("Alimentation").unwrap().unwrap();
        let echeance = |montant, debut, categorie_id| Echeance {
            id: EcheanceId(0),
            compte_id: courant,
            compte_destination: None,
            tiers_id: None,
            categorie_id,
            ventilation: vec![],
            montant: Montant::centimes(montant),
            memo: String::new(),
            frequence: Frequence::MENSUELLE,
            jour: JourEcheance::CommeLaDateDeDebut,
            date_debut: debut,
            duree: Duree::SansFin,
            mode: ModeEcheance::Automatique,
            report_jour_ouvre: false,
        };
        f.creer_echeance(&echeance(-75_000, d(10, 5), None))
            .unwrap();
        f.creer_echeance(&echeance(250_000, d(9, 28), None))
            .unwrap();
        // Un panier livré chaque mois : déjà engagé dans le budget « Alimentation ».
        f.creer_echeance(&echeance(-5_000, d(10, 20), Some(alim)))
            .unwrap();
        f.definir_budget(alim, Devise::EUR, Some(Montant::centimes(30_000)))
            .unwrap();

        let aujourd_hui = d(9, 15);
        let jours = date::jours_entre(aujourd_hui, d(12, 15));
        let mut p = ParamRapport {
            nombre: jours as u32,
            ..ParamRapport::default()
        };
        let sans = prevision(&f, &p, aujourd_hui).unwrap();
        assert_eq!(sans.points.len(), 92);
        assert!(!sans.avec_budgets);
        let echeances = 120_000 + 3 * 250_000 - 3 * 75_000 - 2 * 5_000;
        assert_eq!(sans.points.last().unwrap().centimes, echeances);

        p.budgets = true;
        let avec = prevision(&f, &p, aujourd_hui).unwrap();
        assert!(avec.avec_budgets);
        // Septembre : les 300 € restent à dépenser ; octobre et novembre : 300 − 50 € de
        // panier ; décembre : 15 jours sur 31 de 300 €, moins rien (le panier du 20 décembre
        // est hors horizon).
        let budgets = 30_000 + 2 * 25_000 + 15 * 968;
        assert_eq!(avec.points.last().unwrap().centimes, echeances - budgets);
        assert_eq!(avec.budgets.len(), 1);
        assert_eq!(avec.budgets[0].centimes, budgets);
        assert_eq!(avec.budgets[0].categorie, "Alimentation");
    }
}

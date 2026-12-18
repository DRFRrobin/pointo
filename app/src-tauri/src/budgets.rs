//! Commandes de l'écran Budgets (étape 3, F-69 à F-72) : suivi d'un mois, saisie d'un budget
//! (mensuel ou annuel, avec ou sans report), opérations derrière un réalisé, bilan de l'année.
//! Le calcul est dans `pointo_core::budget`.

use std::collections::HashMap;

use pointo_core::budget::{
    alertes, bilan_annuel, depenses_cumulees, suivre_budgets, EtatBudget, MotifAlerte,
    PeriodeBudget,
};
use pointo_core::categorie::CATEGORIE_ECART_RAPPROCHEMENT;
use pointo_core::date::Date;
use pointo_core::recapitulatif::bornes_du_mois;
use pointo_core::{CategorieId, Devise, Montant, NatureCategorie, Operation};
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};

use crate::recapitulatif::OperationRecapDto;
use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

const MOIS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

#[derive(Debug, Clone, Deserialize)]
pub struct ParamBudgets {
    pub devise: String,
    pub annee: i32,
    pub mois: u32,
}

#[derive(Debug, Serialize)]
pub struct LigneBudgetDto {
    pub categorie_id: i64,
    pub parent_id: Option<i64>,
    pub nom: String,
    pub libelle: String,
    /// Disponible formaté (montant + report) ; `None` : pas de budget pour cette catégorie.
    pub budget: Option<String>,
    /// Montant saisi (par mois ou par an), tel qu'à saisir (« 350,00 »), vide sans budget.
    pub budget_saisie: String,
    /// `None` sans budget.
    pub periode: Option<PeriodeBudget>,
    /// Option « reporter le reste » cochée.
    pub report_actif: bool,
    /// Reste reporté des mois précédents (signé), si non nul.
    pub report: Option<String>,
    pub report_centimes: i64,
    /// Dépensé du mois, ou de l'année jusqu'à ce mois pour un budget annuel.
    pub realise: String,
    pub realise_centimes: i64,
    pub reste: Option<String>,
    pub reste_centimes: Option<i64>,
    pub pourcent: Option<i64>,
    pub etat: Option<EtatBudget>,
    /// Dépense moyenne des 12 mois précédents, arrondie à l'euro supérieur (proposition).
    pub proposition: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BudgetsDto {
    pub titre: String,
    pub devise: String,
    /// Écoulé du mois en pour cent (100 pour un mois passé, 0 pour un mois futur).
    pub mois_ecoule: i64,
    pub lignes: Vec<LigneBudgetDto>,
    /// Totaux des budgets **mensuels** (les budgets annuels se suivent sur l'année).
    pub total_budget: String,
    /// Dépensé dans les catégories qui ont un budget mensuel (sans compter deux fois une
    /// sous-catégorie dont la catégorie parente a aussi un budget).
    pub total_realise: String,
    pub total_reste: String,
    pub total_reste_centimes: i64,
    /// Dépensé dans les catégories sans budget (ni elles ni leur parente).
    pub hors_budget: String,
    pub nombre_depasses: usize,
}

fn devise_de(p: &ParamBudgets) -> Resultat<Devise> {
    Devise::nouvelle(&p.devise).map_err(msg)
}

/// Opérations de tous les comptes ouverts de la devise.
fn operations(f: &Fichier, devise: Devise) -> Resultat<Vec<Operation>> {
    let mut ops = Vec::new();
    for c in f.lister_comptes().map_err(msg)? {
        if !c.ferme && c.devise == devise {
            ops.extend(f.operations_du_compte(c.id).map_err(msg)?);
        }
    }
    Ok(ops)
}

/// Les 12 mois qui précèdent (annee, mois) : premier jour du plus ancien, dernier du plus récent.
fn douze_mois_avant(annee: i32, mois: u32) -> Option<(Date, Date)> {
    let index = annee * 12 + mois as i32 - 1;
    let (a_fin, m_fin) = (
        (index - 1).div_euclid(12),
        (index - 1).rem_euclid(12) as u32 + 1,
    );
    let (a_deb, m_deb) = (
        (index - 12).div_euclid(12),
        (index - 12).rem_euclid(12) as u32 + 1,
    );
    Some((
        bornes_du_mois(a_deb, m_deb)?.0,
        bornes_du_mois(a_fin, m_fin)?.1,
    ))
}

pub fn construire(f: &Fichier, p: &ParamBudgets, aujourd_hui: Date) -> Resultat<BudgetsDto> {
    let devise = devise_de(p)?;
    let (debut, fin) = bornes_du_mois(p.annee, p.mois).ok_or("Mois invalide.")?;
    let ops = operations(f, devise)?;
    let categories = f.lister_categories().map_err(msg)?;
    let budgets = f.budgets(devise).map_err(msg)?;
    let suivis: HashMap<CategorieId, _> =
        suivre_budgets(&budgets, &categories, &ops, p.annee, p.mois)
            .into_iter()
            .map(|s| (s.categorie, s))
            .collect();
    let realises = depenses_cumulees(&ops, &categories, debut, fin);
    let moyennes = match douze_mois_avant(p.annee, p.mois) {
        Some((d, fi)) => depenses_cumulees(&ops, &categories, d, fi),
        None => Default::default(),
    };
    let libelles = f.libelles_categories().map_err(msg)?;
    let parents: HashMap<CategorieId, Option<CategorieId>> =
        categories.iter().map(|c| (c.id, c.parent_id)).collect();
    let fmt = |m: Montant| m.formater_nombre(devise);
    let saisie = |m: Montant| {
        let c = m.en_centimes();
        format!("{},{:02}", c / 100, c % 100)
    };

    // Catégories de dépense, chaque parente suivie de ses sous-catégories.
    let depenses: Vec<_> = categories
        .iter()
        .filter(|c| c.nature == NatureCategorie::Depense && c.nom != CATEGORIE_ECART_RAPPROCHEMENT)
        .collect();
    let mut ordonnees = Vec::new();
    for parent in depenses.iter().filter(|c| c.parent_id.is_none()) {
        ordonnees.push(*parent);
        ordonnees.extend(depenses.iter().filter(|c| c.parent_id == Some(parent.id)));
    }

    let lignes: Vec<LigneBudgetDto> = ordonnees
        .iter()
        .map(|c| {
            let suivi = suivis.get(&c.id);
            let realise = suivi
                .map(|s| s.realise)
                .unwrap_or_else(|| realises.get(&c.id).copied().unwrap_or(Montant::ZERO));
            let report_actif = budgets.iter().any(|b| b.categorie == c.id && b.report);
            let moyenne = moyennes.get(&c.id).map_or(0, |m| m.en_centimes()) / 12;
            let proposition = (moyenne > 0).then(|| {
                let arrondi = (moyenne + 99) / 100 * 100;
                saisie(Montant::centimes(arrondi))
            });
            LigneBudgetDto {
                categorie_id: c.id.0,
                parent_id: c.parent_id.map(|x| x.0),
                nom: c.nom.clone(),
                libelle: libelles
                    .get(&c.id.0)
                    .cloned()
                    .unwrap_or_else(|| c.nom.clone()),
                budget: suivi.map(|s| fmt(s.budget)),
                budget_saisie: suivi.map(|s| saisie(s.montant)).unwrap_or_default(),
                periode: suivi.map(|s| s.periode),
                report_actif,
                report: suivi.filter(|s| !s.report.est_nul()).map(|s| fmt(s.report)),
                report_centimes: suivi.map_or(0, |s| s.report.en_centimes()),
                realise: fmt(realise),
                realise_centimes: realise.en_centimes(),
                reste: suivi.map(|s| fmt(s.reste)),
                reste_centimes: suivi.map(|s| s.reste.en_centimes()),
                pourcent: suivi.map(|s| s.pourcent),
                etat: suivi.map(|s| s.etat),
                proposition,
            }
        })
        .collect();

    // Totaux : une sous-catégorie dont la parente a un budget n'est comptée qu'une fois (dans
    // la parente). Une sous-catégorie à budget sous une parente sans budget compte seule.
    // Le « hors budget » est celui du mois : une catégorie à budget annuel en est exclue.
    let a_budget = |id: CategorieId| suivis.contains_key(&id);
    let parent_a_budget =
        |id: CategorieId| matches!(parents.get(&id), Some(Some(p)) if a_budget(*p));
    // Un salaire n'est pas une dépense : sans ce tri, il rendait le « hors budget » négatif.
    let est_depense = |id: CategorieId| {
        categories
            .iter()
            .any(|c| c.id == id && c.nature == NatureCategorie::Depense)
    };
    let du_mois = |id: CategorieId| realises.get(&id).copied().unwrap_or(Montant::ZERO);
    let (mut total_budget, mut total_realise, mut hors_budget) =
        (Montant::ZERO, Montant::ZERO, Montant::ZERO);
    for s in suivis
        .values()
        .filter(|s| s.periode == PeriodeBudget::Mensuel && !parent_a_budget(s.categorie))
    {
        total_budget += s.budget;
        total_realise += s.realise;
    }
    for (id, realise) in &realises {
        // `realises` cumule déjà chaque sous-catégorie dans sa parente : on ne prend que les
        // catégories de premier niveau sans budget, moins leurs sous-catégories à budget.
        if parents.get(id).copied().flatten().is_some() || a_budget(*id) || !est_depense(*id) {
            continue;
        }
        let mut reste = *realise;
        for s in suivis.values() {
            if parents.get(&s.categorie).copied().flatten() == Some(*id) {
                reste -= du_mois(s.categorie);
            }
        }
        hors_budget += reste;
    }
    let total_reste = total_budget - total_realise;

    let mois_ecoule = if aujourd_hui > fin {
        100
    } else if aujourd_hui < debut {
        0
    } else {
        let jours_total = i64::from(fin.day());
        i64::from(aujourd_hui.day()) * 100 / jours_total
    };

    Ok(BudgetsDto {
        titre: format!(
            "Budgets – {} {}",
            MOIS[(p.mois as usize).saturating_sub(1).min(11)],
            p.annee
        ),
        devise: devise.code().to_owned(),
        mois_ecoule,
        nombre_depasses: lignes
            .iter()
            .filter(|l| l.etat == Some(EtatBudget::Depasse))
            .count(),
        lignes,
        total_budget: fmt(total_budget),
        total_realise: fmt(total_realise),
        total_reste: fmt(total_reste),
        total_reste_centimes: total_reste.en_centimes(),
        hors_budget: fmt(hors_budget),
    })
}

/// Opérations derrière le réalisé d'une catégorie (sous-catégories comprises) : celles du
/// mois, ou de janvier à la fin du mois pour un budget annuel.
pub fn detail(f: &Fichier, p: &ParamBudgets, categorie: i64) -> Resultat<Vec<OperationRecapDto>> {
    let devise = devise_de(p)?;
    let (mut debut, fin) = bornes_du_mois(p.annee, p.mois).ok_or("Mois invalide.")?;
    let cible = CategorieId(categorie);
    let annuel = f
        .budgets(devise)
        .map_err(msg)?
        .iter()
        .any(|b| b.categorie == cible && b.periode == PeriodeBudget::Annuel);
    if annuel {
        debut = bornes_du_mois(p.annee, 1).ok_or("Mois invalide.")?.0;
    }
    let categories = f.lister_categories().map_err(msg)?;
    let concernees: Vec<CategorieId> = categories
        .iter()
        .filter(|c| c.id == cible || c.parent_id == Some(cible))
        .map(|c| c.id)
        .collect();
    let tiers: HashMap<i64, String> = f
        .lister_tiers()
        .map_err(msg)?
        .into_iter()
        .map(|t| (t.id.0, t.nom))
        .collect();
    let comptes: HashMap<i64, String> = f
        .lister_comptes()
        .map_err(msg)?
        .into_iter()
        .map(|x| (x.id.0, x.nom))
        .collect();
    let mut sortie = Vec::new();
    for o in operations(f, devise)?
        .iter()
        .filter(|o| !o.est_virement() && o.date >= debut && o.date <= fin)
    {
        let parts: Vec<Montant> = o
            .parts_par_categorie()
            .into_iter()
            .filter(|(c, _)| c.is_some_and(|c| concernees.contains(&c)))
            .map(|(_, m)| m)
            .collect();
        if parts.is_empty() {
            continue;
        }
        let part: Montant = parts.into_iter().sum();
        sortie.push(OperationRecapDto {
            id: o.id.0,
            compte: comptes.get(&o.compte_id.0).cloned().unwrap_or_default(),
            date: o.date.to_string(),
            tiers: o
                .tiers_id
                .and_then(|t| tiers.get(&t.0).cloned())
                .or_else(|| o.libelle_bancaire.clone())
                .unwrap_or_default(),
            memo: o.memo.clone(),
            montant: part.formater_nombre(devise),
            centimes: part.en_centimes(),
        });
    }
    sortie.sort_by(|a, b| a.date.cmp(&b.date).then(a.id.cmp(&b.id)));
    Ok(sortie)
}

/// Fixe (ou retire, avec un texte vide) le budget d'une catégorie : `periode` vaut
/// « mensuel » ou « annuel », `report` ne compte que pour un budget mensuel.
pub fn definir(
    f: &mut Fichier,
    categorie: i64,
    devise: &str,
    montant: &str,
    periode: &str,
    report: bool,
) -> Resultat<()> {
    let periode = PeriodeBudget::depuis_code(periode)
        .ok_or_else(|| format!("Période de budget inconnue : « {periode} »."))?;
    let devise = Devise::nouvelle(devise).map_err(msg)?;
    let texte = montant.trim();
    let montant = if texte.is_empty() {
        None
    } else {
        let m = Montant::analyser(texte, devise)
            .map_err(|_| format!("Montant invalide : « {texte} »."))?;
        if m.en_centimes() < 0 {
            return Err("Le budget doit être un montant positif.".to_owned());
        }
        Some(m)
    };
    f.definir_budget_complet(CategorieId(categorie), devise, montant, periode, report)
        .map_err(msg)
}

/// Un mois du bilan de l'année d'un budget.
#[derive(Debug, Serialize)]
pub struct MoisBilanDto {
    pub mois: String,
    pub budget: String,
    pub report: String,
    pub report_centimes: i64,
    pub realise: String,
    pub reste: String,
    pub reste_centimes: i64,
    pub pourcent: i64,
    pub etat: EtatBudget,
}

#[derive(Debug, Serialize)]
pub struct BilanDto {
    pub libelle: String,
    pub periode: PeriodeBudget,
    pub annee: i32,
    pub mois: Vec<MoisBilanDto>,
}

/// Bilan de l'année (janvier à `p.mois`) du budget d'une catégorie.
pub fn bilan(f: &Fichier, p: &ParamBudgets, categorie: i64) -> Resultat<BilanDto> {
    let devise = devise_de(p)?;
    let cible = CategorieId(categorie);
    let budget = f
        .budgets(devise)
        .map_err(msg)?
        .into_iter()
        .find(|b| b.categorie == cible)
        .ok_or("Cette catégorie n'a pas de budget.")?;
    let categories = f.lister_categories().map_err(msg)?;
    let ops = operations(f, devise)?;
    let fmt = |m: Montant| m.formater_nombre(devise);
    let mois = bilan_annuel(&budget, &categories, &ops, p.annee, p.mois)
        .into_iter()
        .map(|m| MoisBilanDto {
            mois: MOIS[(m.mois as usize - 1).min(11)].to_owned(),
            budget: fmt(m.suivi.budget),
            report: fmt(m.suivi.report),
            report_centimes: m.suivi.report.en_centimes(),
            realise: fmt(m.suivi.realise),
            reste: fmt(m.suivi.reste),
            reste_centimes: m.suivi.reste.en_centimes(),
            pourcent: m.suivi.pourcent,
            etat: m.suivi.etat,
        })
        .collect();
    Ok(BilanDto {
        libelle: f
            .libelles_categories()
            .map_err(msg)?
            .remove(&categorie)
            .unwrap_or_default(),
        periode: budget.periode,
        annee: p.annee,
        mois,
    })
}

/// Un budget signalé sur l'Accueil (3.3).
#[derive(Debug, Serialize)]
pub struct AlerteBudgetDto {
    pub categorie_id: i64,
    pub libelle: String,
    pub motif: MotifAlerte,
    /// Budget annuel : le dépensé et l'attendu portent sur l'année.
    pub annuel: bool,
    pub budget: String,
    pub realise: String,
    pub reste: String,
    pub reste_centimes: i64,
    pub pourcent: i64,
    pub attendu_a_ce_jour: String,
    pub devise: String,
}

/// Budgets du mois en cours à signaler sur l'Accueil, dans la devise de référence.
pub fn alertes_accueil(f: &Fichier, aujourd_hui: Date) -> Resultat<Vec<AlerteBudgetDto>> {
    let devise = f.devise_reference().map_err(msg)?;
    let budgets = f.budgets(devise).map_err(msg)?;
    if budgets.is_empty() {
        return Ok(Vec::new());
    }
    let ops = operations(f, devise)?;
    let categories = f.lister_categories().map_err(msg)?;
    let suivis = suivre_budgets(
        &budgets,
        &categories,
        &ops,
        aujourd_hui.year().into(),
        aujourd_hui.month() as u32,
    );
    let libelles = f.libelles_categories().map_err(msg)?;
    let fmt = |m: Montant| m.formater(devise);
    Ok(alertes(&suivis, aujourd_hui)
        .into_iter()
        .map(|a| AlerteBudgetDto {
            categorie_id: a.suivi.categorie.0,
            libelle: libelles
                .get(&a.suivi.categorie.0)
                .cloned()
                .unwrap_or_else(|| format!("Catégorie {}", a.suivi.categorie)),
            motif: a.motif,
            annuel: a.suivi.periode == PeriodeBudget::Annuel,
            budget: fmt(a.suivi.budget),
            realise: fmt(a.suivi.realise),
            reste: fmt(a.suivi.reste),
            reste_centimes: a.suivi.reste.en_centimes(),
            pourcent: a.suivi.pourcent,
            attendu_a_ce_jour: fmt(a.attendu_a_ce_jour),
            devise: devise.code().to_owned(),
        })
        .collect())
}

#[tauri::command(async)]
pub fn budgets(etat: tauri::State<'_, Etat>, param: ParamBudgets) -> Resultat<BudgetsDto> {
    etat.avec(|s| construire(s.fichier()?, &param, pointo_core::date::aujourd_hui()))
}

#[tauri::command(async)]
pub fn operations_budget(
    etat: tauri::State<'_, Etat>,
    param: ParamBudgets,
    categorie_id: i64,
) -> Resultat<Vec<OperationRecapDto>> {
    etat.avec(|s| detail(s.fichier()?, &param, categorie_id))
}

#[tauri::command(async)]
pub fn definir_budget(
    etat: tauri::State<'_, Etat>,
    categorie_id: i64,
    devise: String,
    montant: String,
    periode: String,
    report: bool,
) -> Resultat<()> {
    etat.avec(|s| {
        definir(
            s.fichier_mut()?,
            categorie_id,
            &devise,
            &montant,
            &periode,
            report,
        )
    })
}

#[tauri::command(async)]
pub fn bilan_budget(
    etat: tauri::State<'_, Etat>,
    param: ParamBudgets,
    categorie_id: i64,
) -> Resultat<BilanDto> {
    etat.avec(|s| bilan(s.fichier()?, &param, categorie_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, CompteId, OperationId, TypeCompte};

    fn jour(m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(2026, m, j).unwrap()
    }

    fn fichier() -> (Fichier, CompteId) {
        let mut f = Fichier::en_memoire().unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                jour(1, 1),
            ))
            .unwrap();
        (f, c)
    }

    fn depense(f: &mut Fichier, c: CompteId, d: Date, centimes: i64, categorie: &str) {
        let mut o = Operation::nouvelle(OperationId(0), c, d, Montant::centimes(centimes));
        o.categorie_id = f.categorie_par_nom(categorie).unwrap();
        f.ajouter_operation(&o).unwrap();
    }

    fn param() -> ParamBudgets {
        ParamBudgets {
            devise: "EUR".into(),
            annee: 2026,
            mois: 11,
        }
    }

    #[test]
    fn suivi_totaux_et_proposition() {
        let (mut f, c) = fichier();
        depense(&mut f, c, jour(11, 3), -12_000, "Supermarché");
        depense(&mut f, c, jour(11, 5), -3_000, "Restaurant");
        depense(&mut f, c, jour(11, 8), -2_000, "Loisirs");
        depense(&mut f, c, jour(10, 8), -5_050, "Loisirs"); // mois précédent
        let alim = f.categorie_par_nom("Alimentation").unwrap().unwrap();
        definir(&mut f, alim.0, "EUR", "100", "mensuel", false).unwrap();
        let resto = f.categorie_par_nom("Restaurant").unwrap().unwrap();
        definir(&mut f, resto.0, "EUR", "50,00", "mensuel", false).unwrap();

        let b = construire(&f, &param(), jour(11, 15)).unwrap();
        assert_eq!(b.mois_ecoule, 50);
        let ligne = |nom: &str| b.lignes.iter().find(|l| l.nom == nom).unwrap();
        let a = ligne("Alimentation");
        assert_eq!(a.realise_centimes, 15_000);
        assert_eq!(a.etat, Some(EtatBudget::Depasse));
        assert_eq!(a.budget_saisie, "100,00");
        assert_eq!(a.reste_centimes, Some(-5_000));
        assert_eq!(ligne("Restaurant").pourcent, Some(60));
        assert_eq!(ligne("Supermarché").etat, None);
        // 50,50 € sur 12 mois → 4,21 € par mois → proposition arrondie à 5,00
        assert_eq!(ligne("Loisirs").proposition.as_deref(), Some("5,00"));
        // Restaurant est compté dans Alimentation, pas deux fois.
        assert_eq!(b.total_budget, "100,00");
        assert_eq!(b.total_realise, "150,00");
        assert_eq!(b.hors_budget, "20,00");
        assert_eq!(b.nombre_depasses, 1);
        // Les sous-catégories suivent leur parente.
        let pos = |nom: &str| b.lignes.iter().position(|l| l.nom == nom).unwrap();
        let mut enfants = [pos("Boulangerie"), pos("Restaurant"), pos("Supermarché")];
        enfants.sort_unstable();
        let a = pos("Alimentation");
        assert_eq!(enfants, [a + 1, a + 2, a + 3]);
        assert!(b.lignes.iter().all(|l| l.nom != "Salaire"));

        let ops = detail(&f, &param(), alim.0).unwrap();
        assert_eq!(ops.len(), 2);

        definir(&mut f, resto.0, "EUR", "", "mensuel", false).unwrap();
        let b = construire(&f, &param(), jour(12, 1)).unwrap();
        assert_eq!(b.mois_ecoule, 100);
        assert!(b
            .lignes
            .iter()
            .find(|l| l.nom == "Restaurant")
            .unwrap()
            .budget
            .is_none());
        assert!(definir(&mut f, resto.0, "EUR", "-5", "mensuel", false).is_err());
        assert!(definir(&mut f, resto.0, "EUR", "abc", "mensuel", false).is_err());
    }

    #[test]
    fn sous_categorie_a_budget_sous_une_parente_sans_budget() {
        let (mut f, c) = fichier();
        depense(&mut f, c, jour(11, 3), -12_000, "Supermarché");
        depense(&mut f, c, jour(11, 5), -3_000, "Restaurant");
        let resto = f.categorie_par_nom("Restaurant").unwrap().unwrap();
        definir(&mut f, resto.0, "EUR", "40", "mensuel", false).unwrap();
        let b = construire(&f, &param(), jour(11, 15)).unwrap();
        assert_eq!(b.total_budget, "40,00");
        assert_eq!(b.total_realise, "30,00");
        assert_eq!(b.hors_budget, "120,00");
    }

    #[test]
    fn un_salaire_ne_compte_pas_dans_le_hors_budget() {
        let (mut f, c) = fichier();
        depense(&mut f, c, jour(11, 3), -2_000, "Loisirs");
        depense(&mut f, c, jour(11, 5), 245_000, "Salaire");
        let alim = f.categorie_par_nom("Alimentation").unwrap().unwrap();
        definir(&mut f, alim.0, "EUR", "100", "mensuel", false).unwrap();
        let b = construire(&f, &param(), jour(11, 15)).unwrap();
        assert_eq!(b.hors_budget, "20,00");
    }

    #[test]
    fn douze_mois_avant_janvier() {
        let (d, f) = douze_mois_avant(2026, 1).unwrap();
        assert_eq!(d, pointo_core::date::nouvelle(2025, 1, 1).unwrap());
        assert_eq!(f, pointo_core::date::nouvelle(2025, 12, 31).unwrap());
    }

    #[test]
    fn alertes_de_l_accueil() {
        let (mut f, c) = fichier();
        assert!(alertes_accueil(&f, jour(11, 10)).unwrap().is_empty());
        depense(&mut f, c, jour(11, 3), -8_500, "Loisirs");
        depense(&mut f, c, jour(11, 4), -1_000, "Restaurant");
        let loisirs = f.categorie_par_nom("Loisirs").unwrap().unwrap();
        definir(&mut f, loisirs.0, "EUR", "100", "mensuel", false).unwrap();
        let resto = f.categorie_par_nom("Restaurant").unwrap().unwrap();
        definir(&mut f, resto.0, "EUR", "100", "mensuel", false).unwrap();
        let a = alertes_accueil(&f, jour(11, 10)).unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].libelle, "Loisirs");
        assert_eq!(a[0].motif, MotifAlerte::BientotAtteint);
        assert_eq!(a[0].pourcent, 85);
        // Le mois suivant repart de zéro.
        assert!(alertes_accueil(&f, jour(12, 10)).unwrap().is_empty());
    }

    #[test]
    fn budget_annuel_report_et_bilan() {
        let (mut f, c) = fichier();
        depense(&mut f, c, jour(2, 3), -40_000, "Vacances");
        depense(&mut f, c, jour(11, 3), -20_000, "Vacances");
        depense(&mut f, c, jour(10, 5), -13_000, "Restaurant");
        depense(&mut f, c, jour(11, 5), -2_000, "Restaurant");
        let vacances = f.categorie_par_nom("Vacances").unwrap().unwrap();
        definir(&mut f, vacances.0, "EUR", "1500", "annuel", false).unwrap();
        let resto = f.categorie_par_nom("Restaurant").unwrap().unwrap();
        definir(&mut f, resto.0, "EUR", "100", "mensuel", true).unwrap();
        assert!(definir(&mut f, resto.0, "EUR", "100", "hebdo", false).is_err());

        let b = construire(&f, &param(), jour(11, 15)).unwrap();
        let ligne = |nom: &str| b.lignes.iter().find(|l| l.nom == nom).unwrap();
        let v = ligne("Vacances");
        assert_eq!(v.periode, Some(PeriodeBudget::Annuel));
        assert_eq!(v.realise_centimes, 60_000); // février + novembre
        assert_eq!(v.budget_saisie, "1500,00");
        let r = ligne("Restaurant");
        assert!(r.report_actif);
        // 10 mois × 100 € prévus, 130 € dépensés avant novembre → 870 € reportés.
        assert_eq!(r.report_centimes, 87_000);
        assert_eq!(r.budget_saisie, "100,00");
        // Totaux : seuls les budgets mensuels ; Vacances n'est pas hors budget.
        assert_eq!(b.total_budget, "970,00");
        assert_eq!(b.hors_budget, "0,00");

        assert_eq!(detail(&f, &param(), vacances.0).unwrap().len(), 2);
        let bilan = bilan(&f, &param(), resto.0).unwrap();
        assert_eq!(bilan.mois.len(), 11);
        assert_eq!(bilan.mois[10].report_centimes, 87_000);
        assert_eq!(bilan.mois[9].realise, "130,00");
        assert!(super::bilan(&f, &param(), 9_999).is_err());

        let a = alertes_accueil(&f, jour(11, 15)).unwrap();
        assert!(a.iter().all(|x| x.libelle != "Restaurant"));
    }
}

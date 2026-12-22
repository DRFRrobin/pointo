//! Écran « Catégories et tiers » : liste des tiers, renommage, fusion, catégorie par défaut,
//! et fiche détaillée d'une catégorie ou d'un tiers (totaux du mois et de l'année, 12 mois,
//! dernières opérations, budget). Montants dans la devise de référence, sur les comptes de
//! cette devise.

use std::collections::{HashMap, HashSet};

use pointo_core::analyse::mois_glissants;
use pointo_core::budget::PeriodeBudget;
use pointo_core::date::{self, Date};
use pointo_core::recapitulatif::bornes_du_mois;
use pointo_core::{CategorieId, Devise, Montant, Operation, TiersId};
use pointo_store::Fichier;
use serde::Serialize;

use crate::rapports::libelle_mois;
use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

#[derive(Debug, Serialize)]
pub struct TiersDto {
    pub id: i64,
    pub nom: String,
    pub categorie_id: Option<i64>,
    pub categorie: String,
    pub usages: i64,
    pub libelles: Vec<String>,
    pub beneficiaire: bool,
}

#[tauri::command(async)]
pub fn liste_tiers(etat: tauri::State<'_, Etat>) -> Resultat<Vec<TiersDto>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let usages = f.usages_tiers().map_err(msg)?;
        let libelles = f.libelles_categories().map_err(msg)?;
        Ok(f.lister_tiers()
            .map_err(msg)?
            .into_iter()
            .map(|t| TiersDto {
                id: t.id.0,
                categorie: t
                    .categorie_par_defaut
                    .and_then(|c| libelles.get(&c.0).cloned())
                    .unwrap_or_default(),
                categorie_id: t.categorie_par_defaut.map(|c| c.0),
                usages: usages.get(&t.id.0).copied().unwrap_or(0),
                nom: t.nom,
                libelles: t.libelles_bancaires,
                beneficiaire: t.beneficiaire,
            })
            .collect())
    })
}

#[tauri::command(async)]
pub fn renommer_tiers(etat: tauri::State<'_, Etat>, id: i64, nom: String) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .renommer_tiers(TiersId(id), &nom)
            .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn fusionner_tiers(etat: tauri::State<'_, Etat>, source: i64, cible: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .fusionner_tiers(TiersId(source), TiersId(cible))
            .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn supprimer_tiers(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.supprimer_tiers(TiersId(id)).map_err(msg))
}

#[tauri::command(async)]
pub fn definir_categorie_tiers(
    etat: tauri::State<'_, Etat>,
    id: i64,
    categorie_id: Option<i64>,
) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .definir_categorie_du_tiers(TiersId(id), categorie_id.map(CategorieId))
            .map_err(msg)
    })
}

/// Ajoute un bénéficiaire de virements ; un tiers du même nom le devient.
#[tauri::command(async)]
pub fn creer_beneficiaire(etat: tauri::State<'_, Etat>, nom: String) -> Resultat<i64> {
    etat.avec(|s| {
        s.fichier_mut()?
            .creer_beneficiaire(&nom)
            .map(|id| id.0)
            .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn definir_beneficiaire(
    etat: tauri::State<'_, Etat>,
    id: i64,
    beneficiaire: bool,
) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .definir_beneficiaire(TiersId(id), beneficiaire)
            .map_err(msg)
    })
}

// --- Fiches détaillées ------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct PointMoisDto {
    pub libelle: String,
    pub montant: String,
    pub centimes: i64,
}

#[derive(Debug, Serialize)]
pub struct OperationFicheDto {
    pub id: i64,
    pub compte_id: i64,
    pub compte: String,
    pub date: String,
    pub tiers: String,
    pub categorie: String,
    pub memo: String,
    pub montant: String,
    pub centimes: i64,
}

#[derive(Debug, Serialize)]
pub struct FicheDto {
    pub titre: String,
    pub devise: String,
    pub total_mois: String,
    pub total_annee: String,
    pub moyenne_12_mois: String,
    pub serie: Vec<PointMoisDto>,
    pub dernieres: Vec<OperationFicheDto>,
    pub nombre_operations: usize,
    /// Budget de la catégorie (« 350,00 € par mois »), le cas échéant.
    pub budget: Option<String>,
    /// Catégorie : nombre de sous-catégories. Tiers : catégorie par défaut et libellés.
    pub details: Vec<String>,
}

struct Contexte {
    devise: Devise,
    operations: Vec<Operation>,
    comptes: HashMap<i64, String>,
    tiers: HashMap<i64, String>,
    categories: HashMap<i64, String>,
}

fn contexte(f: &Fichier) -> Resultat<Contexte> {
    let devise = f.devise_reference().map_err(msg)?;
    let tous = f.lister_comptes().map_err(msg)?;
    let mut operations = Vec::new();
    for c in tous.iter().filter(|c| c.devise == devise) {
        operations.extend(f.operations_du_compte(c.id).map_err(msg)?);
    }
    Ok(Contexte {
        devise,
        operations,
        comptes: tous.iter().map(|c| (c.id.0, c.nom.clone())).collect(),
        tiers: f
            .lister_tiers()
            .map_err(msg)?
            .into_iter()
            .map(|t| (t.id.0, t.nom))
            .collect(),
        categories: f.libelles_categories().map_err(msg)?,
    })
}

/// Total de `parts` (montant retenu pour chaque opération) par mois, sur 12 mois, et sommes du
/// mois en cours et de l'année civile.
fn construire_fiche(
    cx: &Contexte,
    titre: String,
    aujourd_hui: Date,
    part: impl Fn(&Operation) -> Option<Montant>,
) -> FicheDto {
    let d = cx.devise;
    let (a, m) = (date::annee(aujourd_hui), date::mois(aujourd_hui));
    let somme_entre = |debut: Date, fin: Date| -> Montant {
        cx.operations
            .iter()
            .filter(|o| !o.est_virement() && o.date >= debut && o.date <= fin)
            .filter_map(&part)
            .sum()
    };
    let serie: Vec<(String, Montant)> = mois_glissants(a, m, 12)
        .into_iter()
        .map(|(an, mo)| {
            let total = bornes_du_mois(an, mo)
                .map(|(debut, fin)| somme_entre(debut, fin))
                .unwrap_or(Montant::ZERO);
            (libelle_mois(an, mo), total)
        })
        .collect();
    let total_mois = serie.last().map_or(Montant::ZERO, |(_, t)| *t);
    let debut_annee = date::nouvelle(a, 1, 1).unwrap_or(aujourd_hui);
    let total_annee = somme_entre(debut_annee, aujourd_hui);
    // Moyenne des 12 mois précédant le mois en cours (11 derniers points + celui d'avant).
    let precedents: Montant = mois_glissants(a, m, 13)
        .into_iter()
        .take(12)
        .filter_map(|(an, mo)| bornes_du_mois(an, mo))
        .map(|(debut, fin)| somme_entre(debut, fin))
        .sum();
    let mut concernees: Vec<(&Operation, Montant)> = cx
        .operations
        .iter()
        .filter(|o| !o.est_virement())
        .filter_map(|o| part(o).map(|p| (o, p)))
        .collect();
    concernees.sort_by_key(|x| std::cmp::Reverse((x.0.date, x.0.id)));
    let nombre_operations = concernees.len();
    let dernieres = concernees
        .into_iter()
        .take(15)
        .map(|(o, p)| OperationFicheDto {
            id: o.id.0,
            compte_id: o.compte_id.0,
            compte: cx.comptes.get(&o.compte_id.0).cloned().unwrap_or_default(),
            date: o.date.to_string(),
            tiers: o
                .tiers_id
                .and_then(|t| cx.tiers.get(&t.0).cloned())
                .or_else(|| o.libelle_bancaire.clone())
                .unwrap_or_default(),
            categorie: if o.ventilation.is_empty() {
                o.categorie_id
                    .and_then(|c| cx.categories.get(&c.0).cloned())
                    .unwrap_or_default()
            } else {
                "Ventilation".to_owned()
            },
            memo: o.memo.clone(),
            montant: p.formater(d),
            centimes: p.en_centimes(),
        })
        .collect();
    FicheDto {
        titre,
        devise: d.code().to_owned(),
        total_mois: total_mois.formater(d),
        total_annee: total_annee.formater(d),
        moyenne_12_mois: Montant::centimes(precedents.en_centimes() / 12).formater(d),
        serie: serie
            .into_iter()
            .map(|(libelle, t)| PointMoisDto {
                libelle,
                montant: t.formater(d),
                centimes: t.en_centimes(),
            })
            .collect(),
        dernieres,
        nombre_operations,
        budget: None,
        details: Vec::new(),
    }
}

pub fn construire_fiche_categorie(f: &Fichier, id: i64, aujourd_hui: Date) -> Resultat<FicheDto> {
    let cx = contexte(f)?;
    let cats = f.lister_categories().map_err(msg)?;
    let cible = CategorieId(id);
    if !cats.iter().any(|c| c.id == cible) {
        return Err("Catégorie introuvable.".into());
    }
    let mut ensemble: HashSet<CategorieId> = cats
        .iter()
        .filter(|c| c.parent_id == Some(cible))
        .map(|c| c.id)
        .collect();
    let sous = ensemble.len();
    ensemble.insert(cible);
    let titre = cx.categories.get(&id).cloned().unwrap_or_default();
    let mut fiche = construire_fiche(&cx, titre, aujourd_hui, |o| {
        let parts: Vec<Montant> = o
            .parts_par_categorie()
            .into_iter()
            .filter(|(c, _)| c.is_some_and(|c| ensemble.contains(&c)))
            .map(|(_, m)| m)
            .collect();
        (!parts.is_empty()).then(|| parts.into_iter().sum())
    });
    fiche.budget = f
        .budgets(cx.devise)
        .map_err(msg)?
        .into_iter()
        .find(|b| b.categorie == cible)
        .map(|b| {
            format!(
                "{} {}",
                b.montant.formater(cx.devise),
                match b.periode {
                    PeriodeBudget::Annuel => "par an",
                    PeriodeBudget::Mensuel => "par mois",
                }
            )
        });
    if sous > 0 {
        fiche.details.push(format!(
            "{sous} sous-catégorie{} comprise{}",
            if sous > 1 { "s" } else { "" },
            if sous > 1 { "s" } else { "" }
        ));
    }
    Ok(fiche)
}

pub fn construire_fiche_tiers(f: &Fichier, id: i64, aujourd_hui: Date) -> Resultat<FicheDto> {
    let cx = contexte(f)?;
    let t = f
        .lister_tiers()
        .map_err(msg)?
        .into_iter()
        .find(|t| t.id.0 == id)
        .ok_or("Tiers introuvable.")?;
    let cible = Some(t.id);
    let mut fiche = construire_fiche(&cx, t.nom.clone(), aujourd_hui, |o| {
        (o.tiers_id == cible).then_some(o.montant)
    });
    if let Some(c) = t.categorie_par_defaut.and_then(|c| cx.categories.get(&c.0)) {
        fiche.details.push(format!("Catégorie par défaut : {c}"));
    }
    if !t.libelles_bancaires.is_empty() {
        fiche.details.push(format!(
            "Reconnu à l'import sous : {}",
            t.libelles_bancaires.join(", ")
        ));
    }
    Ok(fiche)
}

#[tauri::command(async)]
pub fn fiche_categorie(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<FicheDto> {
    etat.avec(|s| construire_fiche_categorie(s.fichier()?, id, date::aujourd_hui()))
}

#[tauri::command(async)]
pub fn fiche_tiers(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<FicheDto> {
    etat.avec(|s| construire_fiche_tiers(s.fichier()?, id, date::aujourd_hui()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour() -> Date {
        date::nouvelle(2026, 11, 20).unwrap()
    }

    #[test]
    fn fiches_de_la_demonstration() {
        let f = Fichier::demonstration(jour()).unwrap();
        let alim = f.categorie_par_nom("Alimentation").unwrap().unwrap();
        let fiche = construire_fiche_categorie(&f, alim.0, jour()).unwrap();
        assert_eq!(fiche.serie.len(), 12);
        assert!(fiche.nombre_operations > 0);
        assert!(fiche.dernieres.len() <= 15);
        assert!(fiche.dernieres.windows(2).all(|w| w[0].date >= w[1].date));
        assert!(
            !fiche.details.is_empty(),
            "Alimentation a des sous-catégories"
        );

        let t = &f.lister_tiers().unwrap()[0];
        let ft = construire_fiche_tiers(&f, t.id.0, jour()).unwrap();
        assert_eq!(ft.titre, t.nom);
        assert_eq!(ft.serie.len(), 12);
        assert!(construire_fiche_tiers(&f, -1, jour()).is_err());
    }
}

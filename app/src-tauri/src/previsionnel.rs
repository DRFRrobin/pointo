//! Prévisionnel (étape 3, tâche 3.7) : solde projeté de chaque compte sur 3, 6 ou 12 mois,
//! d'après les opérations futures déjà saisies, les échéances et, au choix, les budgets.
//! Le calcul est dans `pointo_core::previsionnel`.
//!
//! Une dépense budgétée n'a pas de compte : elle est imputée au compte où la catégorie a été
//! le plus dépensée ces 12 derniers mois, à défaut au premier compte courant. Le total ne
//! réunit que les comptes dans la devise de référence.

use std::collections::{BTreeMap, HashMap};

use pointo_core::budget::depenses_cumulees;
use pointo_core::date::{self, Date};
use pointo_core::previsionnel::{
    courbe, depenses_budgetees, fin_horizon, point_bas, Mouvement, Origine, PointPrevu,
    HORIZONS_MOIS,
};
use pointo_core::{
    solde, CategorieId, Compte, CompteId, Montant, Operation, OperationId, TypeCompte,
};
use pointo_store::Fichier;
use serde::Serialize;

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

#[derive(Debug, Serialize)]
pub struct SerieDto {
    /// `None` pour le total.
    pub compte_id: Option<i64>,
    pub nom: String,
    pub devise: String,
    pub solde_du_jour: String,
    pub solde_fin: String,
    pub solde_fin_centimes: i64,
    pub point_bas: String,
    pub point_bas_centimes: i64,
    pub date_point_bas: String,
    /// Premier jour où le solde passe sous zéro, s'il y en a un.
    pub date_decouvert: Option<String>,
    /// Solde prévu chaque jour (centimes), aligné sur `dates`.
    pub soldes: Vec<i64>,
}

#[derive(Debug, Serialize)]
pub struct MouvementDto {
    pub date: String,
    pub compte_id: i64,
    pub compte: String,
    pub libelle: String,
    /// « operation » ou « echeance ».
    pub origine: Origine,
    pub montant: String,
    pub montant_centimes: i64,
    /// Solde prévu du compte après ce mouvement (et les autres du même jour).
    pub solde_apres: String,
}

#[derive(Debug, Serialize)]
pub struct PrevisionnelDto {
    pub horizon_mois: u32,
    pub avec_budgets: bool,
    pub devise_reference: String,
    /// Un jour par point, d'aujourd'hui à la fin de l'horizon.
    pub dates: Vec<String>,
    /// Le total en premier, puis un compte par série.
    pub series: Vec<SerieDto>,
    /// Opérations futures et échéances, par date (les dépenses budgétées n'y figurent pas).
    pub mouvements: Vec<MouvementDto>,
    /// Dépenses budgétées prévues sur tout l'horizon (positif), en devise de référence.
    pub depenses_budgetees: String,
    /// Comptes ouverts dans une autre devise, hors du total.
    pub comptes_hors_total: usize,
}

fn serie(
    compte_id: Option<i64>,
    nom: String,
    devise: pointo_core::Devise,
    points: &[PointPrevu],
) -> SerieDto {
    let premier = points.first().map(|p| p.solde).unwrap_or(Montant::ZERO);
    let dernier = points.last().map(|p| p.solde).unwrap_or(Montant::ZERO);
    let bas = point_bas(points).unwrap_or(PointPrevu {
        date: date::aujourd_hui(),
        solde: premier,
    });
    SerieDto {
        compte_id,
        nom,
        devise: devise.code().to_owned(),
        solde_du_jour: premier.formater(devise),
        solde_fin: dernier.formater(devise),
        solde_fin_centimes: dernier.en_centimes(),
        point_bas: bas.solde.formater(devise),
        point_bas_centimes: bas.solde.en_centimes(),
        date_point_bas: bas.date.to_string(),
        date_decouvert: points
            .iter()
            .find(|p| p.solde.est_debit())
            .map(|p| p.date.to_string()),
        soldes: points.iter().map(|p| p.solde.en_centimes()).collect(),
    }
}

/// Compte auquel imputer les dépenses budgétées de chaque catégorie : celui où elle a été le
/// plus dépensée ces 12 derniers mois.
fn compte_par_categorie(
    comptes: &[(Compte, Vec<Operation>)],
    categories: &[pointo_core::Categorie],
    aujourd_hui: Date,
) -> HashMap<CategorieId, CompteId> {
    let debut = date::ajouter_jours(aujourd_hui, -365).unwrap_or(aujourd_hui);
    let mut meilleur: HashMap<CategorieId, (Montant, CompteId)> = HashMap::new();
    for (c, ops) in comptes {
        for (cat, depense) in depenses_cumulees(ops, categories, debut, aujourd_hui) {
            let e = meilleur.entry(cat).or_insert((Montant::ZERO, c.id));
            if depense > e.0 {
                *e = (depense, c.id);
            }
        }
    }
    meilleur.into_iter().map(|(cat, (_, c))| (cat, c)).collect()
}

pub fn construire(
    f: &Fichier,
    horizon_mois: u32,
    avec_budgets: bool,
    aujourd_hui: Date,
) -> Resultat<PrevisionnelDto> {
    if !HORIZONS_MOIS.contains(&horizon_mois) {
        return Err("L'horizon doit être de 3, 6 ou 12 mois.".into());
    }
    let fin = fin_horizon(aujourd_hui, horizon_mois).ok_or("Date hors calendrier.")?;
    let reference = f.devise_reference().map_err(msg)?;

    let mut comptes: Vec<(Compte, Vec<Operation>)> = Vec::new();
    for c in f.lister_comptes().map_err(msg)? {
        if !c.ferme {
            let ops = f.operations_du_compte(c.id).map_err(msg)?;
            comptes.push((c, ops));
        }
    }
    let noms: HashMap<CompteId, String> =
        comptes.iter().map(|(c, _)| (c.id, c.nom.clone())).collect();
    let tiers: HashMap<i64, String> = f
        .lister_tiers()
        .map_err(msg)?
        .into_iter()
        .map(|t| (t.id.0, t.nom))
        .collect();

    // Mouvements connus : opérations futures, puis échéances (en retard ou à venir).
    let mut mouvements: Vec<(Mouvement, String)> = Vec::new();
    for (_, ops) in &comptes {
        for o in ops.iter().filter(|o| o.date > aujourd_hui) {
            let libelle = o
                .tiers_id
                .and_then(|t| tiers.get(&t.0).cloned())
                .or_else(|| o.libelle_bancaire.clone())
                .unwrap_or_else(|| o.memo.clone());
            mouvements.push((
                Mouvement {
                    date: o.date,
                    compte_id: o.compte_id,
                    montant: o.montant,
                    origine: Origine::Operation,
                },
                libelle,
            ));
        }
    }
    let jours = date::jours_entre(aujourd_hui, fin);
    let mut occurrences = f.echeances_dues(aujourd_hui).map_err(msg)?;
    occurrences.extend(f.echeances_a_venir(aujourd_hui, jours).map_err(msg)?);
    let echeances: HashMap<_, _> = f
        .lister_echeances()
        .map_err(msg)?
        .into_iter()
        .map(|s| (s.echeance.id, s.echeance))
        .collect();
    // Les occurrences comptent aussi contre les budgets, comme des opérations.
    let mut engagees: Vec<Operation> = comptes
        .iter()
        .filter(|(c, _)| c.devise == reference)
        .flat_map(|(_, ops)| ops.iter().cloned())
        .collect();
    for o in &occurrences {
        let ouvert = |id: &CompteId| noms.contains_key(id);
        match o.compte_destination {
            Some(dest) => {
                for (compte, montant) in [(o.compte_id, -o.montant.abs()), (dest, o.montant.abs())]
                {
                    if ouvert(&compte) {
                        mouvements.push((
                            Mouvement {
                                date: o.date,
                                compte_id: compte,
                                montant,
                                origine: Origine::Echeance,
                            },
                            o.libelle.clone(),
                        ));
                    }
                }
            }
            None if ouvert(&o.compte_id) => {
                mouvements.push((
                    Mouvement {
                        date: o.date,
                        compte_id: o.compte_id,
                        montant: o.montant,
                        origine: Origine::Echeance,
                    },
                    o.libelle.clone(),
                ));
                if let Some(e) = echeances.get(&o.echeance_id) {
                    let mut op = Operation::nouvelle(
                        OperationId(0),
                        o.compte_id,
                        o.date.max(aujourd_hui),
                        o.montant,
                    );
                    op.categorie_id = e.categorie_id;
                    op.ventilation.clone_from(&e.ventilation);
                    engagees.push(op);
                }
            }
            None => {}
        }
    }

    // Dépenses budgétées, imputées à un compte dans la devise de référence.
    let mut budgetees = Montant::ZERO;
    if avec_budgets {
        let categories = f.lister_categories().map_err(msg)?;
        let budgets = f.budgets(reference).map_err(msg)?;
        let en_reference: Vec<(Compte, Vec<Operation>)> = comptes
            .iter()
            .filter(|(c, _)| c.devise == reference)
            .cloned()
            .collect();
        let par_defaut = en_reference
            .iter()
            .find(|(c, _)| c.type_compte == TypeCompte::CompteCourant)
            .or(en_reference.first())
            .map(|(c, _)| c.id);
        let imputation = compte_par_categorie(&en_reference, &categories, aujourd_hui);
        if let Some(par_defaut) = par_defaut {
            for (jour, cat, montant) in
                depenses_budgetees(&budgets, &categories, &engagees, aujourd_hui, fin)
            {
                budgetees -= montant;
                mouvements.push((
                    Mouvement {
                        date: jour,
                        compte_id: imputation.get(&cat).copied().unwrap_or(par_defaut),
                        montant,
                        origine: Origine::Budget,
                    },
                    String::new(),
                ));
            }
        }
    }

    // Une courbe par compte, puis le total des comptes en devise de référence.
    let mut series = Vec::new();
    let mut total: Vec<PointPrevu> = Vec::new();
    let mut soldes_par_compte: HashMap<CompteId, BTreeMap<Date, Montant>> = HashMap::new();
    let mut hors_total = 0;
    for (c, ops) in &comptes {
        let du_jour = solde::calculer(c, ops, aujourd_hui).actuel;
        let points = courbe(
            du_jour,
            mouvements
                .iter()
                .map(|(m, _)| m)
                .filter(|m| m.compte_id == c.id),
            aujourd_hui,
            fin,
        );
        if c.devise == reference {
            if total.is_empty() {
                total = points.clone();
            } else {
                for (t, p) in total.iter_mut().zip(&points) {
                    t.solde += p.solde;
                }
            }
        } else {
            hors_total += 1;
        }
        soldes_par_compte.insert(c.id, points.iter().map(|p| (p.date, p.solde)).collect());
        series.push(serie(Some(c.id.0), c.nom.clone(), c.devise, &points));
    }
    if total.is_empty() {
        total = courbe(Montant::ZERO, &[], aujourd_hui, fin);
    }
    let dates: Vec<String> = total.iter().map(|p| p.date.to_string()).collect();
    series.insert(0, serie(None, "Tous les comptes".into(), reference, &total));

    let devises: HashMap<CompteId, pointo_core::Devise> =
        comptes.iter().map(|(c, _)| (c.id, c.devise)).collect();
    let mut liste: Vec<MouvementDto> = mouvements
        .into_iter()
        .filter(|(m, _)| m.origine != Origine::Budget && m.date <= fin)
        .map(|(m, libelle)| {
            let devise = devises.get(&m.compte_id).copied().unwrap_or(reference);
            let jour = m.date.max(aujourd_hui);
            let apres = soldes_par_compte
                .get(&m.compte_id)
                .and_then(|s| s.get(&jour))
                .copied()
                .unwrap_or(Montant::ZERO);
            MouvementDto {
                date: jour.to_string(),
                compte_id: m.compte_id.0,
                compte: noms.get(&m.compte_id).cloned().unwrap_or_default(),
                libelle,
                origine: m.origine,
                montant: m.montant.formater(devise),
                montant_centimes: m.montant.en_centimes(),
                solde_apres: apres.formater(devise),
            }
        })
        .collect();
    liste.sort_by(|a, b| a.date.cmp(&b.date).then(a.compte.cmp(&b.compte)));

    Ok(PrevisionnelDto {
        horizon_mois,
        avec_budgets,
        devise_reference: reference.code().to_owned(),
        dates,
        series,
        mouvements: liste,
        depenses_budgetees: budgetees.formater(reference),
        comptes_hors_total: hors_total,
    })
}

#[tauri::command]
pub fn previsionnel(
    etat: tauri::State<'_, Etat>,
    horizon_mois: u32,
    avec_budgets: bool,
) -> Resultat<PrevisionnelDto> {
    etat.avec(|s| {
        construire(
            s.fichier()?,
            horizon_mois,
            avec_budgets,
            date::aujourd_hui(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Devise, Duree, Echeance, EcheanceId, Frequence, JourEcheance, ModeEcheance};

    fn d(m: u32, j: u32) -> Date {
        date::nouvelle(2026, m, j).unwrap()
    }

    fn echeance(compte: CompteId, montant: i64, debut: Date) -> Echeance {
        Echeance {
            id: EcheanceId(0),
            compte_id: compte,
            compte_destination: None,
            tiers_id: None,
            categorie_id: None,
            ventilation: vec![],
            montant: Montant::centimes(montant),
            memo: String::new(),
            frequence: Frequence::MENSUELLE,
            jour: JourEcheance::CommeLaDateDeDebut,
            date_debut: debut,
            duree: Duree::SansFin,
            mode: ModeEcheance::Automatique,
            report_jour_ouvre: false,
        }
    }

    #[test]
    fn loyer_salaire_et_budget_sur_trois_mois() {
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
        let mut loyer = echeance(courant, -75_000, d(10, 5));
        loyer.memo = "Loyer".into();
        f.creer_echeance(&loyer).unwrap();
        f.creer_echeance(&echeance(courant, 250_000, d(9, 28)))
            .unwrap();

        let p = construire(&f, 3, false, d(9, 15)).unwrap();
        assert_eq!(p.dates.len(), 92);
        let total = &p.series[0];
        assert_eq!(total.compte_id, None);
        assert_eq!(total.soldes[0], 120_000);
        assert_eq!(total.solde_fin_centimes, 120_000 + 3 * 250_000 - 3 * 75_000);
        assert_eq!(p.series[1].nom, "Courant");
        assert_eq!(p.mouvements.len(), 6);
        assert_eq!(p.mouvements[1].libelle, "Loyer");
        assert_eq!(p.mouvements[1].date, "2026-10-05");

        // Avec un budget « Alimentation » de 300 € par mois.
        let alim = f.categorie_par_nom("Alimentation").unwrap().unwrap();
        f.definir_budget(alim, Devise::EUR, Some(Montant::centimes(30_000)))
            .unwrap();
        let p = construire(&f, 3, true, d(9, 15)).unwrap();
        // Rien n'est encore dépensé en septembre : les 300 € restent à dépenser d'ici la fin
        // du mois. Puis octobre, novembre, et 15 jours sur 31 de décembre.
        let attendu = 30_000 + 30_000 + 30_000 + 15 * 968;
        assert_eq!(p.depenses_budgetees, Montant::centimes(attendu).formater(Devise::EUR));
        assert_eq!(
            p.series[0].solde_fin_centimes,
            120_000 + 3 * 250_000 - 3 * 75_000 - attendu
        );
        assert!(construire(&f, 4, false, d(9, 15)).is_err());
    }
}

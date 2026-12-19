//! Alertes d'anomalies de l'Accueil (étape 3, tâche 3.6) : montants inhabituels, frais
//! bancaires nouveaux, prélèvements en double, rappels d'échéance en retard. La détection est
//! dans `pointo_core::anomalie`.

use std::collections::{HashMap, HashSet};

use pointo_core::anomalie::{detecter, echeance_en_retard, Anomalie, TypeAnomalie};
use pointo_core::date::Date;
use pointo_core::{CategorieId, CompteId, Devise, ModeEcheance};
use pointo_store::echeances::Occurrence;
use pointo_store::Fichier;
use serde::Serialize;

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

#[derive(Debug, Serialize)]
pub struct AnomalieDto {
    pub cle: String,
    /// « montant_inhabituel », « frais_nouveaux », « double », « echeance_en_retard ».
    pub genre: &'static str,
    /// Phrase courte : « Montant inhabituel : EDF ».
    pub titre: String,
    /// Précision : « 270,00 € au lieu de 89,50 € d'habitude ».
    pub detail: String,
    pub compte_id: i64,
    pub compte: String,
    pub date: String,
}

#[derive(Debug, Serialize, Default)]
pub struct AnomaliesDto {
    pub anomalies: Vec<AnomalieDto>,
    pub nombre_ecartees: usize,
}

/// Catégories « Frais bancaires » et leurs sous-catégories.
fn categories_de_frais(f: &Fichier) -> Resultat<HashSet<CategorieId>> {
    let Some(frais) = f.categorie_par_nom("Frais bancaires").map_err(msg)? else {
        return Ok(HashSet::new());
    };
    Ok(f.lister_categories()
        .map_err(msg)?
        .into_iter()
        .filter(|c| c.id == frais || c.parent_id == Some(frais))
        .map(|c| c.id)
        .collect())
}

pub fn lister(f: &Fichier, aujourd_hui: Date) -> Resultat<AnomaliesDto> {
    let mut operations = Vec::new();
    let mut comptes: HashMap<CompteId, (String, Devise)> = HashMap::new();
    for c in f.lister_comptes().map_err(msg)? {
        comptes.insert(c.id, (c.nom.clone(), c.devise));
        if !c.ferme {
            operations.extend(f.operations_du_compte(c.id).map_err(msg)?);
        }
    }
    let ecartees = f.anomalies_ecartees().map_err(msg)?;
    let mut anomalies = detecter(
        &operations,
        &categories_de_frais(f)?,
        &ecartees,
        aujourd_hui,
    );
    // Une alerte par échéance, sur sa dernière date passée : écarter celle-ci suffit, et des
    // rappels oubliés depuis des années ne remplissent pas l'Accueil.
    let mut retards: HashMap<_, (Occurrence, Date, usize)> = HashMap::new();
    for o in f.echeances_dues(aujourd_hui).map_err(msg)? {
        if o.mode != ModeEcheance::Rappel || !echeance_en_retard(o.date, aujourd_hui) {
            continue;
        }
        let (premiere, nombre) = retards
            .get(&o.echeance_id)
            .map_or((o.date, 0), |(_, p, n)| (*p, *n));
        retards.insert(o.echeance_id, (o, premiere, nombre + 1));
    }
    for (o, _, _) in retards.values() {
        let a = Anomalie {
            genre: TypeAnomalie::EcheanceEnRetard {
                echeance: o.echeance_id,
                date: o.date,
            },
            compte_id: o.compte_id,
            date: o.date,
            montant: o.montant,
            tiers_id: None,
        };
        if !ecartees.contains(&a.cle()) {
            anomalies.push(a);
        }
    }
    let tiers: HashMap<i64, String> = f
        .lister_tiers()
        .map_err(msg)?
        .into_iter()
        .map(|t| (t.id.0, t.nom))
        .collect();
    let libelles_operations: HashMap<i64, String> = operations
        .iter()
        .map(|o| {
            let nom = o
                .tiers_id
                .and_then(|t| tiers.get(&t.0).cloned())
                .or_else(|| o.libelle_bancaire.clone())
                .unwrap_or_else(|| o.memo.clone());
            (o.id.0, nom)
        })
        .collect();

    let mut dtos: Vec<AnomalieDto> = anomalies
        .iter()
        .map(|a| {
            let (compte, devise) = comptes
                .get(&a.compte_id)
                .cloned()
                .unwrap_or_else(|| (String::new(), Devise::EUR));
            let montant = (-a.montant).formater(devise);
            let nom = |id: i64| libelles_operations.get(&id).cloned().unwrap_or_default();
            let (genre, titre, detail) = match &a.genre {
                TypeAnomalie::MontantInhabituel {
                    operation,
                    habituel,
                } => (
                    "montant_inhabituel",
                    format!("Montant inhabituel : {}", nom(operation.0)),
                    format!(
                        "{montant} au lieu de {} d'habitude",
                        habituel.formater(devise)
                    ),
                ),
                TypeAnomalie::FraisNouveaux { operation } => (
                    "frais_nouveaux",
                    format!("Nouveaux frais bancaires : {}", nom(operation.0)),
                    format!("{montant}, jamais prélevés ces 12 derniers mois"),
                ),
                TypeAnomalie::Double { seconde, .. } => (
                    "double",
                    format!("Prélèvement en double ? {}", nom(seconde.0)),
                    format!("deux fois {montant} en moins de 3 jours"),
                ),
                TypeAnomalie::EcheanceEnRetard { echeance, date } => (
                    "echeance_en_retard",
                    format!(
                        "Échéance non validée : {}",
                        retards
                            .get(echeance)
                            .map(|(o, _, _)| o.libelle.clone())
                            .unwrap_or_default()
                    ),
                    match retards.get(echeance) {
                        Some((_, premiere, nombre)) if *nombre > 1 => format!(
                            "{montant} attendus le {}, {nombre} en attente depuis le {}",
                            date.strftime("%d/%m/%Y"),
                            premiere.strftime("%d/%m/%Y")
                        ),
                        _ => format!(
                            "{montant} attendus le {}, toujours en attente",
                            date.strftime("%d/%m/%Y")
                        ),
                    },
                ),
            };
            AnomalieDto {
                cle: a.cle(),
                genre,
                titre,
                detail,
                compte_id: a.compte_id.0,
                compte,
                date: a.date.to_string(),
            }
        })
        .collect();
    dtos.sort_by(|a, b| b.date.cmp(&a.date).then(a.cle.cmp(&b.cle)));
    Ok(AnomaliesDto {
        anomalies: dtos,
        nombre_ecartees: ecartees.len(),
    })
}

#[tauri::command(async)]
pub fn ecarter_anomalie(etat: tauri::State<'_, Etat>, cle: String) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.ecarter_anomalie(&cle).map_err(msg))
}

#[tauri::command(async)]
pub fn retablir_anomalies(etat: tauri::State<'_, Etat>) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.retablir_anomalies_ecartees().map_err(msg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{
        Compte, Duree, Echeance, EcheanceId, Frequence, JourEcheance, Montant, Operation,
        OperationId, TypeCompte,
    };

    fn d(m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(2026, m, j).unwrap()
    }

    #[test]
    fn anomalies_de_l_accueil() {
        let mut f = Fichier::en_memoire().unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                d(1, 1),
            ))
            .unwrap();
        let edf = f.tiers_ou_creer("EDF").unwrap();
        for (m, centimes) in [
            (7, -8_900),
            (8, -9_100),
            (9, -8_700),
            (10, -9_000),
            (11, -27_000),
        ] {
            let mut o =
                Operation::nouvelle(OperationId(0), c, d(m, 10), Montant::centimes(centimes));
            o.tiers_id = Some(edf);
            f.ajouter_operation(&o).unwrap();
        }
        let mut frais = Operation::nouvelle(OperationId(0), c, d(11, 12), Montant::centimes(-800));
        frais.libelle_bancaire = Some("COMMISSION INTERVENTION".into());
        frais.categorie_id = f.categorie_par_nom("Frais bancaires").unwrap();
        f.ajouter_operation(&frais).unwrap();
        let loyer = f.tiers_ou_creer("Propriétaire").unwrap();
        f.creer_echeance(&Echeance {
            id: EcheanceId(0),
            compte_id: c,
            compte_destination: None,
            tiers_id: Some(loyer),
            categorie_id: None,
            ventilation: vec![],
            montant: Montant::centimes(-75_000),
            memo: String::new(),
            frequence: Frequence::MENSUELLE,
            jour: JourEcheance::CommeLaDateDeDebut,
            date_debut: d(11, 5),
            duree: Duree::SansFin,
            mode: ModeEcheance::Rappel,
            report_jour_ouvre: false,
        })
        .unwrap();

        let l = lister(&f, d(11, 20)).unwrap();
        let genres: Vec<_> = l.anomalies.iter().map(|a| a.genre).collect();
        assert_eq!(
            genres,
            vec!["frais_nouveaux", "montant_inhabituel", "echeance_en_retard"]
        );
        let edf_alerte = &l.anomalies[1];
        assert_eq!(edf_alerte.titre, "Montant inhabituel : EDF");
        assert!(
            edf_alerte.detail.contains("270,00"),
            "{}",
            edf_alerte.detail
        );
        assert_eq!(l.anomalies[2].titre, "Échéance non validée : Propriétaire");

        f.ecarter_anomalie(&edf_alerte.cle).unwrap();
        let l = lister(&f, d(11, 20)).unwrap();
        assert_eq!(l.anomalies.len(), 2);
        assert_eq!(l.nombre_ecartees, 1);
        f.retablir_anomalies_ecartees().unwrap();
        assert_eq!(lister(&f, d(11, 20)).unwrap().anomalies.len(), 3);

        // Deux loyers oubliés : une seule alerte, qu'on écarte en une fois.
        let retards = |f: &Fichier| -> Vec<AnomalieDto> {
            let l = lister(f, d(12, 20)).unwrap().anomalies;
            l.into_iter()
                .filter(|a| a.genre == "echeance_en_retard")
                .collect()
        };
        let l = retards(&f);
        assert_eq!(l.len(), 1);
        assert!(
            l[0].detail
                .ends_with("attendus le 05/12/2026, 2 en attente depuis le 05/11/2026"),
            "{}",
            l[0].detail
        );
        f.ecarter_anomalie(&l[0].cle).unwrap();
        assert!(retards(&f).is_empty());
    }
}

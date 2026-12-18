//! Commandes des abonnements détectés (étape 3, tâche 3.5) : liste des propositions, création
//! de l'échéance en un clic, propositions écartées. La détection est dans
//! `pointo_core::abonnement`.

use std::collections::HashMap;

use pointo_core::abonnement::{detecter, Abonnement, Rythme};
use pointo_core::date::Date;
use pointo_core::{
    CompteId, Devise, Duree, Echeance, EcheanceId, JourEcheance, ModeEcheance, Montant,
};
use pointo_store::Fichier;
use serde::Serialize;

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

#[derive(Debug, Serialize)]
pub struct AbonnementDto {
    /// « compte:tiers », pour créer l'échéance ou écarter la proposition.
    pub cle: String,
    pub compte: String,
    pub tiers: String,
    pub categorie: Option<String>,
    pub rythme: Rythme,
    /// « par mois », « par trimestre », « par an ».
    pub rythme_libelle: &'static str,
    pub montant: String,
    pub nombre_paiements: usize,
    pub premier_paiement: String,
    pub dernier_paiement: String,
    pub prochain_paiement: String,
    pub cout_annuel: String,
    pub cout_annuel_centimes: i64,
    pub devise: String,
}

#[derive(Debug, Serialize)]
pub struct AbonnementsDto {
    pub abonnements: Vec<AbonnementDto>,
    /// Coût annuel cumulé des abonnements des comptes en devise de référence.
    pub total_annuel: String,
    pub devise_reference: String,
    pub nombre_ecartes: usize,
}

fn libelle_rythme(r: Rythme) -> &'static str {
    match r {
        Rythme::Mensuel => "par mois",
        Rythme::Trimestriel => "par trimestre",
        Rythme::Annuel => "par an",
    }
}

/// Abonnements détectés, avec la devise du compte de chacun.
fn detectes(f: &Fichier, aujourd_hui: Date) -> Resultat<Vec<(Abonnement, Devise)>> {
    let mut operations = Vec::new();
    let mut devises: HashMap<CompteId, Devise> = HashMap::new();
    for c in f.lister_comptes().map_err(msg)? {
        if c.ferme {
            continue;
        }
        devises.insert(c.id, c.devise);
        operations.extend(f.operations_du_compte(c.id).map_err(msg)?);
    }
    let echeances: Vec<Echeance> = f
        .lister_echeances()
        .map_err(msg)?
        .into_iter()
        .map(|s| s.echeance)
        .collect();
    let ecartes = f.abonnements_ecartes().map_err(msg)?;
    Ok(detecter(&operations, &echeances, &ecartes, aujourd_hui)
        .into_iter()
        .map(|a| {
            let devise = devises.get(&a.compte_id).copied().unwrap_or(Devise::EUR);
            (a, devise)
        })
        .collect())
}

pub fn lister(f: &Fichier, aujourd_hui: Date) -> Resultat<AbonnementsDto> {
    let reference = f.devise_reference().map_err(msg)?;
    let comptes: HashMap<i64, String> = f
        .lister_comptes()
        .map_err(msg)?
        .into_iter()
        .map(|c| (c.id.0, c.nom))
        .collect();
    let tiers: HashMap<i64, String> = f
        .lister_tiers()
        .map_err(msg)?
        .into_iter()
        .map(|t| (t.id.0, t.nom))
        .collect();
    let libelles = f.libelles_categories().map_err(msg)?;
    let mut total = Montant::ZERO;
    let abonnements = detectes(f, aujourd_hui)?
        .into_iter()
        .map(|(a, devise)| {
            if devise == reference {
                total += a.cout_annuel;
            }
            AbonnementDto {
                cle: a.cle(),
                compte: comptes.get(&a.compte_id.0).cloned().unwrap_or_default(),
                tiers: tiers.get(&a.tiers_id.0).cloned().unwrap_or_default(),
                categorie: a.categorie_id.and_then(|c| libelles.get(&c.0).cloned()),
                rythme: a.rythme,
                rythme_libelle: libelle_rythme(a.rythme),
                montant: a.montant.formater(devise),
                nombre_paiements: a.nombre_paiements,
                premier_paiement: a.premier_paiement.to_string(),
                dernier_paiement: a.dernier_paiement.to_string(),
                prochain_paiement: a.prochain_paiement.to_string(),
                cout_annuel: a.cout_annuel.formater(devise),
                cout_annuel_centimes: a.cout_annuel.en_centimes(),
                devise: devise.code().to_owned(),
            }
        })
        .collect();
    Ok(AbonnementsDto {
        abonnements,
        total_annuel: total.formater(reference),
        devise_reference: reference.code().to_owned(),
        nombre_ecartes: f.abonnements_ecartes().map_err(msg)?.len(),
    })
}

/// Crée l'échéance d'un abonnement détecté : en mode rappel (chaque paiement se valide), à
/// partir du prochain paiement attendu, sans fin.
pub fn creer_echeance(f: &mut Fichier, cle: &str, aujourd_hui: Date) -> Resultat<i64> {
    let (a, _) = detectes(f, aujourd_hui)?
        .into_iter()
        .find(|(a, _)| a.cle() == cle)
        .ok_or("Cet abonnement n'est plus proposé (échéance déjà créée ou paiements changés).")?;
    let e = Echeance {
        id: EcheanceId(0),
        compte_id: a.compte_id,
        compte_destination: None,
        tiers_id: Some(a.tiers_id),
        categorie_id: a.categorie_id,
        ventilation: Vec::new(),
        montant: a.montant,
        memo: String::new(),
        frequence: a.rythme.frequence(),
        jour: JourEcheance::CommeLaDateDeDebut,
        date_debut: a.prochain_paiement,
        duree: Duree::SansFin,
        mode: ModeEcheance::Rappel,
        report_jour_ouvre: false,
    };
    Ok(f.creer_echeance(&e).map_err(msg)?.0)
}

#[tauri::command(async)]
pub fn abonnements_detectes(etat: tauri::State<'_, Etat>) -> Resultat<AbonnementsDto> {
    etat.avec(|s| lister(s.fichier()?, pointo_core::date::aujourd_hui()))
}

#[tauri::command(async)]
pub fn creer_echeance_abonnement(etat: tauri::State<'_, Etat>, cle: String) -> Resultat<i64> {
    etat.avec(|s| creer_echeance(s.fichier_mut()?, &cle, pointo_core::date::aujourd_hui()))
}

#[tauri::command(async)]
pub fn ecarter_abonnement(etat: tauri::State<'_, Etat>, cle: String) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.ecarter_abonnement(&cle).map_err(msg))
}

#[tauri::command(async)]
pub fn retablir_abonnements(etat: tauri::State<'_, Etat>) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.retablir_abonnements_ecartes().map_err(msg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Operation, OperationId, TypeCompte};

    fn d(m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(2026, m, j).unwrap()
    }

    #[test]
    fn detecter_creer_l_echeance_puis_ne_plus_proposer() {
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
        let tiers = f.tiers_ou_creer("Netflix").unwrap();
        let cat = f.categorie_par_nom("Abonnements").unwrap();
        for (i, m) in [8, 9, 10, 11].into_iter().enumerate() {
            let mut o = Operation::nouvelle(OperationId(0), c, d(m, 5), Montant::centimes(-1_399));
            o.tiers_id = Some(tiers);
            o.categorie_id = cat;
            o.memo = format!("{i}");
            f.ajouter_operation(&o).unwrap();
        }
        let l = lister(&f, d(11, 20)).unwrap();
        assert_eq!(l.abonnements.len(), 1);
        let a = &l.abonnements[0];
        assert_eq!(a.tiers, "Netflix");
        assert_eq!(a.rythme_libelle, "par mois");
        assert_eq!(a.prochain_paiement, "2026-12-05");
        assert_eq!(a.categorie.as_deref(), Some("Loisirs : Abonnements"));
        assert_eq!(
            l.total_annuel,
            Montant::centimes(16_788).formater(Devise::EUR)
        );

        let cle = a.cle.clone();
        let id = creer_echeance(&mut f, &cle, d(11, 20)).unwrap();
        let e = f.obtenir_echeance(EcheanceId(id)).unwrap().echeance;
        assert_eq!(e.date_debut, d(12, 5));
        assert_eq!(e.mode, ModeEcheance::Rappel);
        assert_eq!(e.montant, Montant::centimes(-1_399));
        assert!(lister(&f, d(11, 20)).unwrap().abonnements.is_empty());
        assert!(creer_echeance(&mut f, &cle, d(11, 20)).is_err());

        // Annuler la création repropose l'abonnement ; l'écarter le masque.
        f.annuler().unwrap();
        assert_eq!(lister(&f, d(11, 20)).unwrap().abonnements.len(), 1);
        f.ecarter_abonnement(&cle).unwrap();
        let l = lister(&f, d(11, 20)).unwrap();
        assert!(l.abonnements.is_empty());
        assert_eq!(l.nombre_ecartes, 1);
        f.retablir_abonnements_ecartes().unwrap();
        assert_eq!(lister(&f, d(11, 20)).unwrap().abonnements.len(), 1);
    }
}

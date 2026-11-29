//! Point d'entrée de l'application de bureau Pointo (Tauri 2).
//!
//! L'interface (dossier `app/ui`) appelle les commandes ci-dessous via `invoke`.
//! Toute la logique vit dans `pointo-core` / `pointo-store` : ce fichier ne fait que relayer.

// Pas de console noire derrière la fenêtre sous Windows, en version publiée.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::BTreeMap;
use std::sync::Mutex;

use pointo_core::date::Date;
use pointo_core::{
    solde, Compte, CompteId, Devise, EtatPointage, GroupeCompte, Montant, Operation, OperationId,
    TypeCompte,
};
use pointo_store::Fichier;
use serde::Serialize;

/// Fichier de comptes ouvert (un seul à la fois, F-01).
struct Etat {
    fichier: Mutex<Fichier>,
}

/// Un compte sur l'Accueil.
#[derive(Serialize)]
struct LigneAccueil {
    id: i64,
    nom: String,
    type_compte: &'static str,
    devise: String,
    solde_actuel: String,
    solde_pointe: String,
    solde_a_venir: String,
    /// Montant brut en centimes, pour colorer les soldes négatifs côté interface.
    actuel_centimes: i64,
}

#[derive(Serialize)]
struct GroupeAccueil {
    titre: &'static str,
    comptes: Vec<LigneAccueil>,
}

#[derive(Serialize)]
struct TotalAccueil {
    devise: String,
    actuel: String,
    pointe: String,
    a_venir: String,
}

/// Vue « Accueil » (F-07) : comptes groupés et patrimoine par devise.
#[derive(Serialize)]
struct Accueil {
    groupes: Vec<GroupeAccueil>,
    totaux: Vec<TotalAccueil>,
}

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[tauri::command]
fn accueil(etat: tauri::State<'_, Etat>) -> Result<Accueil, String> {
    let fichier = etat.fichier.lock().map_err(|e| e.to_string())?;
    construire_accueil(&fichier, pointo_core::date::aujourd_hui())
}

fn construire_accueil(fichier: &Fichier, aujourd_hui: Date) -> Result<Accueil, String> {
    let mut par_groupe: BTreeMap<GroupeCompte, Vec<LigneAccueil>> = BTreeMap::new();
    let mut a_totaliser = Vec::new();
    for compte in fichier.lister_comptes().map_err(|e| e.to_string())? {
        if compte.ferme {
            continue;
        }
        let ops = fichier
            .operations_du_compte(compte.id)
            .map_err(|e| e.to_string())?;
        let s = solde::calculer(&compte, &ops, aujourd_hui);
        a_totaliser.push((compte.devise, s));
        par_groupe
            .entry(compte.groupe)
            .or_default()
            .push(LigneAccueil {
                id: compte.id.0,
                nom: compte.nom.clone(),
                type_compte: compte.type_compte.libelle(),
                devise: compte.devise.code().to_owned(),
                solde_actuel: s.actuel.formater(compte.devise),
                solde_pointe: s.pointe.formater(compte.devise),
                solde_a_venir: s.a_venir.formater(compte.devise),
                actuel_centimes: s.actuel.en_centimes(),
            });
    }
    let groupes = par_groupe
        .into_iter()
        .map(|(groupe, comptes)| GroupeAccueil {
            titre: groupe.libelle(),
            comptes,
        })
        .collect();
    let totaux = solde::totaux_par_devise(a_totaliser)
        .into_iter()
        .map(|(devise, t)| TotalAccueil {
            devise: devise.code().to_owned(),
            actuel: t.actuel.formater(devise),
            pointe: t.pointe.formater(devise),
            a_venir: t.a_venir.formater(devise),
        })
        .collect();
    Ok(Accueil { groupes, totaux })
}

/// Fichier de démonstration en mémoire, en attendant l'écran « Ouvrir un fichier » (tâche 1a.2).
fn fichier_de_demo() -> Result<Fichier, Box<dyn std::error::Error>> {
    let mut f = Fichier::en_memoire()?;
    let jour = |m, j| pointo_core::date::nouvelle(2026, m, j).ok_or("date invalide");
    let ouverture = jour(11, 1)?;
    let nouveau = |nom: &str, type_c: TypeCompte, solde: i64| {
        Compte::nouveau(
            CompteId(0),
            nom,
            type_c,
            Devise::EUR,
            Montant::centimes(solde),
            ouverture,
        )
    };
    let courant = f.creer_compte(&nouveau(
        "Compte courant",
        TypeCompte::CompteCourant,
        150_000,
    ))?;
    f.creer_compte(&nouveau("Livret A", TypeCompte::LivretA, 500_000))?;
    f.creer_compte(&nouveau("PEA", TypeCompte::Pea, 1_200_000))?;
    f.creer_compte(&nouveau(
        "Prêt immobilier",
        TypeCompte::PretImmobilier,
        -9_800_000,
    ))?;

    let mut ajouter =
        |date: Date, centimes: i64, etat: EtatPointage| -> Result<(), Box<dyn std::error::Error>> {
            let mut op =
                Operation::nouvelle(OperationId(0), courant, date, Montant::centimes(centimes));
            op.etat = etat;
            f.ajouter_operation(&op)?;
            Ok(())
        };
    ajouter(jour(11, 3)?, -75_000, EtatPointage::Rapproche)?;
    ajouter(jour(11, 10)?, -4_520, EtatPointage::Pointe)?;
    ajouter(jour(11, 27)?, -1_999, EtatPointage::NonPointe)?;
    ajouter(jour(12, 28)?, 250_000, EtatPointage::NonPointe)?; // salaire à venir
    Ok(f)
}

fn main() {
    let fichier = fichier_de_demo().expect("création du fichier de démonstration");
    tauri::Builder::default()
        .manage(Etat {
            fichier: Mutex::new(fichier),
        })
        .invoke_handler(tauri::generate_handler![version, accueil])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de Pointo");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accueil_de_demonstration() {
        let f = fichier_de_demo().unwrap();
        let a = construire_accueil(&f, pointo_core::date::nouvelle(2026, 11, 29).unwrap()).unwrap();
        let titres: Vec<_> = a.groupes.iter().map(|g| g.titre).collect();
        assert_eq!(
            titres,
            ["Comptes courants", "Épargne", "Placements", "Crédits"]
        );
        let courant = &a.groupes[0].comptes[0];
        // 1 500 − 750 − 45,20 − 19,99 = 684,81 ; pointé : 1 500 − 750 − 45,20 = 704,80
        assert_eq!(courant.actuel_centimes, 68_481);
        assert_eq!(courant.solde_pointe, "704,80\u{a0}€".replace('\u{a0}', " "));
        assert_eq!(a.totaux.len(), 1);
    }
}

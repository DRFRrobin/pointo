//! Point d'entrée de l'application de bureau Pointo (Tauri 2).
//!
//! L'interface (dossier `app/ui`) appelle les commandes ci-dessous via `invoke`.
//! Toute la logique vit dans `pointo-core` / `pointo-store` : ce fichier ne fait que relayer.

// Pas de console noire derrière la fenêtre sous Windows, en version publiée.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;

use pointo_core::{solde, CompteId, Devise, Montant, Operation, OperationId, TypeCompte};
use pointo_store::Fichier;
use serde::Serialize;

/// Fichier de comptes ouvert (un seul à la fois, F-01).
struct Etat {
    fichier: Mutex<Fichier>,
}

/// Ligne de la vue « Accueil » envoyée à l'interface.
#[derive(Serialize)]
struct LigneAccueil {
    id: i64,
    nom: String,
    type_compte: &'static str,
    groupe: String,
    solde_actuel: String,
    solde_pointe: String,
    solde_a_venir: String,
}

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[tauri::command]
fn accueil(etat: tauri::State<'_, Etat>) -> Result<Vec<LigneAccueil>, String> {
    let fichier = etat.fichier.lock().map_err(|e| e.to_string())?;
    let aujourd_hui = pointo_core::date::aujourd_hui();
    let mut lignes = Vec::new();
    for compte in fichier.lister_comptes().map_err(|e| e.to_string())? {
        let ops = fichier
            .operations_du_compte(compte.id)
            .map_err(|e| e.to_string())?;
        let s = solde::calculer(&compte, &ops, aujourd_hui);
        lignes.push(LigneAccueil {
            id: compte.id.0,
            nom: compte.nom.clone(),
            type_compte: compte.type_compte.libelle(),
            groupe: format!("{:?}", compte.groupe),
            solde_actuel: s.actuel.formater(compte.devise),
            solde_pointe: s.pointe.formater(compte.devise),
            solde_a_venir: s.a_venir.formater(compte.devise),
        });
    }
    Ok(lignes)
}

/// Fichier de démonstration en mémoire, en attendant l'écran « Ouvrir un fichier » (étape 1a).
fn fichier_de_demo() -> Result<Fichier, Box<dyn std::error::Error>> {
    let mut f = Fichier::en_memoire()?;
    let ouverture = pointo_core::date::nouvelle(2026, 11, 1).ok_or("date")?;
    let courant = f.creer_compte(&pointo_core::Compte::nouveau(
        CompteId(0),
        "Compte courant",
        TypeCompte::CompteCourant,
        Devise::EUR,
        Montant::centimes(150_000),
        ouverture,
    ))?;
    f.creer_compte(&pointo_core::Compte::nouveau(
        CompteId(0),
        "Livret A",
        TypeCompte::LivretA,
        Devise::EUR,
        Montant::centimes(500_000),
        ouverture,
    ))?;
    let date = pointo_core::date::nouvelle(2026, 11, 27).ok_or("date")?;
    f.ajouter_operation(&Operation::nouvelle(
        OperationId(0),
        courant,
        date,
        Montant::centimes(-1_999),
    ))?;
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

//! Point d'entrée de l'application de bureau Pointo (Tauri 2).
//!
//! L'interface (dossier `app/src`, Svelte) appelle les commandes ci-dessous via `invoke`.
//! Toute la logique vit dans `pointo-core` / `pointo-store` ; ce crate ne fait que relayer
//! (la logique propre à l'application est dans `session` et `comptes`, testée sans fenêtre).

// Pas de console noire derrière la fenêtre sous Windows, en version publiée.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bce;
mod comptes;
mod echeances;
mod exports;
mod import;
mod maj;
mod rapprochement;
mod recapitulatif;
mod registre;
mod session;

use std::collections::BTreeMap;
use std::sync::Mutex;

use comptes::CompteForm;
use pointo_core::date::Date;
use pointo_core::{
    solde, Compte, CompteId, Devise, EtatPointage, GroupeCompte, Montant, Operation, OperationId,
    TypeCompte,
};
use pointo_store::Fichier;
use serde::Serialize;
use session::{Etat, EtatFichier, Resultat, Session};
use tauri::{Emitter, Manager};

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
    /// Solde à 30 jours : solde à venir + échéances des 30 prochains jours et rappels en attente (F-25).
    solde_prevu: String,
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
    /// Patrimoine converti dans la devise de référence (F-07, F-09), si tous les taux sont connus.
    patrimoine: Option<TotalAccueil>,
    /// Devises dont aucun taux n'est saisi : le patrimoine converti est alors incomplet.
    devises_sans_taux: Vec<String>,
    /// Échéances des 30 prochains jours (F-25).
    a_venir: Vec<echeances::OccurrenceDto>,
}

#[derive(Serialize)]
struct TypeCompteDto {
    code: TypeCompte,
    libelle: &'static str,
    groupe: GroupeCompte,
}

#[tauri::command]
fn etat_fichier(etat: tauri::State<'_, Etat>) -> Resultat<EtatFichier> {
    etat.avec(|s| Ok(s.etat()))
}

#[tauri::command]
fn fichiers_recents(etat: tauri::State<'_, Etat>) -> Resultat<Vec<String>> {
    etat.avec(|s| Ok(s.recents()))
}

#[tauri::command]
fn nouveau_fichier(etat: tauri::State<'_, Etat>, chemin: String) -> Resultat<EtatFichier> {
    etat.avec(|s| {
        s.creer(&chemin)?;
        Ok(s.etat())
    })
}

#[tauri::command]
fn ouvrir_fichier(
    etat: tauri::State<'_, Etat>,
    chemin: String,
    forcer: bool,
) -> Resultat<EtatFichier> {
    etat.avec(|s| {
        s.ouvrir(&chemin, forcer)?;
        Ok(s.etat())
    })
}

#[tauri::command]
fn ouvrir_demo(etat: tauri::State<'_, Etat>) -> Resultat<EtatFichier> {
    etat.avec(|s| {
        s.ouvrir_demo(fichier_de_demo().map_err(|e| e.to_string())?);
        Ok(s.etat())
    })
}

/// Erreur d'ouverture du fichier passé au lancement, rendue une seule fois.
#[tauri::command]
fn erreur_lancement(etat: tauri::State<'_, Etat>) -> Option<String> {
    etat.erreur_lancement.lock().ok()?.take()
}

/// Résultat d'une ouverture demandée par Windows pendant que Pointo tourne déjà.
#[derive(Clone, Serialize)]
struct OuvertureExterne {
    etat: Option<EtatFichier>,
    erreur: Option<String>,
}

/// Deuxième lancement (double-clic sur un `.pointo` alors que Pointo est ouvert) : le fichier
/// s'ouvre dans la fenêtre existante, mise au premier plan.
fn lancement_secondaire(app: &tauri::AppHandle, arguments: Vec<String>, dossier: String) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    let Some(chemin) = session::fichier_en_argument(&arguments, std::path::Path::new(&dossier))
    else {
        return;
    };
    let etat = app.state::<Etat>();
    let resultat = etat.avec(|s| s.ouvrir_externe(&chemin).map(|_| s.etat()));
    let charge = match resultat {
        Ok(e) => OuvertureExterne {
            etat: Some(e),
            erreur: None,
        },
        Err(e) => OuvertureExterne {
            etat: None,
            erreur: Some(e),
        },
    };
    let _ = app.emit("ouverture-externe", charge);
}

#[tauri::command]
fn fermer_fichier(etat: tauri::State<'_, Etat>) -> Resultat<EtatFichier> {
    etat.avec(|s| {
        s.fermer();
        Ok(s.etat())
    })
}

#[tauri::command]
fn types_de_compte() -> Vec<TypeCompteDto> {
    TypeCompte::TOUS
        .iter()
        .map(|t| TypeCompteDto {
            code: *t,
            libelle: t.libelle(),
            groupe: t.groupe_par_defaut(),
        })
        .collect()
}

#[tauri::command]
fn liste_comptes(etat: tauri::State<'_, Etat>) -> Resultat<Vec<CompteForm>> {
    etat.avec(|s| {
        let comptes = s.fichier()?.lister_comptes().map_err(|e| e.to_string())?;
        Ok(comptes.iter().map(CompteForm::depuis_compte).collect())
    })
}

/// Crée (`id` = 0) ou modifie un compte (F-04, F-05).
#[tauri::command]
fn enregistrer_compte(etat: tauri::State<'_, Etat>, compte: CompteForm) -> Resultat<i64> {
    etat.avec(|s| {
        let compte = compte.vers_compte()?;
        let fichier = s.fichier_mut()?;
        if compte.id.0 == 0 {
            Ok(fichier.creer_compte(&compte).map_err(|e| e.to_string())?.0)
        } else {
            fichier
                .modifier_compte(&compte)
                .map_err(|e| e.to_string())?;
            Ok(compte.id.0)
        }
    })
}

#[tauri::command]
fn fermer_compte(etat: tauri::State<'_, Etat>, id: i64, ferme: bool) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .fermer_compte(CompteId(id), ferme)
            .map_err(|e| e.to_string())
    })
}

#[tauri::command]
fn supprimer_compte(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .supprimer_compte(CompteId(id))
            .map_err(|e| e.to_string())
    })
}

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[tauri::command]
fn accueil(etat: tauri::State<'_, Etat>) -> Resultat<Accueil> {
    etat.avec(|s| construire_accueil(s.fichier()?, pointo_core::date::aujourd_hui()))
}

fn construire_accueil(fichier: &Fichier, aujourd_hui: Date) -> Resultat<Accueil> {
    let mut par_groupe: BTreeMap<GroupeCompte, Vec<LigneAccueil>> = BTreeMap::new();
    let mut a_totaliser = Vec::new();
    let reference = fichier.devise_reference().map_err(|e| e.to_string())?;
    // Échéances des 30 prochains jours et rappels en attente : elles pèsent sur le solde prévu.
    let a_venir = fichier
        .echeances_a_venir(aujourd_hui, 30)
        .map_err(|e| e.to_string())?;
    let en_attente: Vec<_> = fichier
        .echeances_dues(aujourd_hui)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|o| o.mode == pointo_core::ModeEcheance::Rappel)
        .collect();
    let mut converti = [Montant::ZERO; 3];
    let mut sans_taux: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for compte in fichier.lister_comptes().map_err(|e| e.to_string())? {
        if compte.ferme {
            continue;
        }
        let ops = fichier
            .operations_du_compte(compte.id)
            .map_err(|e| e.to_string())?;
        let s = solde::calculer(&compte, &ops, aujourd_hui);
        a_totaliser.push((compte.devise, s));
        let en_reference = |montant: Montant| {
            fichier
                .convertir_en_reference(montant, compte.devise, aujourd_hui)
                .map_err(|e| e.to_string())
        };
        match (
            en_reference(s.actuel)?,
            en_reference(s.pointe)?,
            en_reference(s.a_venir)?,
        ) {
            (Some(a), Some(p), Some(v)) => {
                converti[0] += a;
                converti[1] += p;
                converti[2] += v;
            }
            _ => {
                sans_taux.insert(compte.devise.code().to_owned());
            }
        }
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
                solde_prevu: (s.a_venir
                    + a_venir
                        .iter()
                        .chain(&en_attente)
                        .map(|o| echeances::impact_sur(o, compte.id))
                        .fold(Montant::ZERO, |a, b| a + b))
                .formater(compte.devise),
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
    let patrimoine = sans_taux.is_empty().then(|| TotalAccueil {
        devise: reference.code().to_owned(),
        actuel: converti[0].formater(reference),
        pointe: converti[1].formater(reference),
        a_venir: converti[2].formater(reference),
    });
    Ok(Accueil {
        groupes,
        totaux,
        patrimoine,
        devises_sans_taux: sans_taux.into_iter().collect(),
        a_venir: a_venir
            .iter()
            .map(|o| echeances::occurrence_en_dto(fichier, o))
            .collect::<Result<Vec<_>, String>>()?,
    })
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
    tauri::Builder::default()
        // En premier : un deuxième lancement est renvoyé à la fenêtre déjà ouverte.
        .plugin(tauri_plugin_single_instance::init(lancement_secondaire))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            maj::nettoyer_ancien();
            let maj_active = maj::brancher(app);
            app.manage(maj::MiseAJourActive(maj_active));
            let recents = app
                .path()
                .app_data_dir()
                .ok()
                .map(|d| d.join("fichiers_recents.json"));
            let mut session = Session::nouvelle(recents);
            let arguments: Vec<String> = std::env::args().collect();
            let dossier = std::env::current_dir().unwrap_or_default();
            let erreur = session::fichier_en_argument(&arguments, &dossier)
                .and_then(|chemin| session.ouvrir_externe(&chemin).err());
            app.manage(Etat {
                session: Mutex::new(session),
                erreur_lancement: Mutex::new(erreur),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            version,
            accueil,
            etat_fichier,
            fichiers_recents,
            nouveau_fichier,
            ouvrir_fichier,
            ouvrir_demo,
            erreur_lancement,
            fermer_fichier,
            types_de_compte,
            liste_comptes,
            enregistrer_compte,
            fermer_compte,
            supprimer_compte,
            registre::registre,
            registre::detail_operation,
            registre::enregistrer_operation,
            registre::supprimer_operation,
            registre::suggestions_tiers,
            registre::liste_categories,
            registre::creer_categorie,
            registre::renommer_categorie,
            registre::fusionner_categories,
            registre::supprimer_categorie,
            registre::liste_regles,
            registre::enregistrer_regle,
            registre::supprimer_regle,
            registre::liste_taux,
            registre::definir_taux,
            registre::supprimer_taux,
            registre::enregistrer_virement,
            registre::detail_virement,
            registre::supprimer_virement,
            registre::generer_prelevements_carte,
            registre::etat_annuler,
            registre::annuler,
            registre::refaire,
            registre::liste_pieces,
            registre::ajouter_piece,
            registre::supprimer_piece,
            bce::actualiser_taux_bce,
            bce::etat_taux_bce,
            bce::activer_taux_bce,
            exports::exporter_operations,
            exports::exporter_archive,
            exports::liste_sauvegardes,
            exports::restaurer_sauvegarde,
            recapitulatif::recapitulatif,
            recapitulatif::operations_recap,
            recapitulatif::exporter_recap_pdf,
            rapprochement::vue_rapprochement,
            rapprochement::demarrer_rapprochement,
            rapprochement::modifier_rapprochement,
            rapprochement::abandonner_rapprochement,
            rapprochement::terminer_rapprochement,
            rapprochement::annuler_dernier_rapprochement,
            rapprochement::basculer_pointage,
            rapprochement::journal_audit,
            echeances::liste_echeances,
            echeances::enregistrer_echeance,
            echeances::supprimer_echeance,
            echeances::traiter_echeances,
            echeances::valider_occurrence,
            echeances::ignorer_occurrence,
            echeances::echeances_a_venir,
            maj::verifier_mise_a_jour,
            maj::installer_mise_a_jour,
            import::apercu_fichier,
            import::analyser_import,
            import::valider_import,
            import::enregistrer_profil_import,
            import::supprimer_profil_import,
        ])
        .build(tauri::generate_context!())
        .expect("erreur au lancement de Pointo")
        .run(|app, evenement| {
            // À la sortie, fermer le fichier : sauvegarde s'il a été modifié, verrou libéré.
            if let tauri::RunEvent::Exit = evenement {
                let _ = app.state::<Etat>().avec(|s| {
                    s.fermer();
                    Ok(())
                });
            }
        });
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
        let p = a
            .patrimoine
            .expect("une seule devise : conversion triviale");
        assert_eq!(p.devise, "EUR");
        assert!(a.devises_sans_taux.is_empty());
    }

    #[test]
    fn patrimoine_converti_avec_une_devise_etrangere() {
        let mut f = fichier_de_demo().unwrap();
        f.creer_compte(&Compte::nouveau(
            CompteId(0),
            "Compte USD",
            TypeCompte::CompteCourant,
            Devise::USD,
            Montant::centimes(10_000),
            pointo_core::date::nouvelle(2026, 11, 1).unwrap(),
        ))
        .unwrap();
        let jour = pointo_core::date::nouvelle(2026, 11, 29).unwrap();
        let a = construire_accueil(&f, jour).unwrap();
        assert!(a.patrimoine.is_none());
        assert_eq!(a.devises_sans_taux, ["USD"]);
        f.definir_taux(Devise::USD, jour, 920_000).unwrap();
        let b = construire_accueil(&f, jour).unwrap();
        // 684,81 + 5 000 + 12 000 − 98 000 = −80 315,19 ; plus 100 USD à 0,92 = 92,00 €.
        let attendu = Montant::centimes(-8_031_519 + 9_200).formater(Devise::EUR);
        assert_eq!(b.patrimoine.unwrap().actuel, attendu);
    }
}

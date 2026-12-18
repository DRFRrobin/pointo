//! Point d'entrée de l'application de bureau Pointo (Tauri 2).
//!
//! L'interface (dossier `app/src`, Svelte) appelle les commandes ci-dessous via `invoke`.
//! Toute la logique vit dans `pointo-core` / `pointo-store` ; ce crate ne fait que relayer
//! (la logique propre à l'application est dans `session` et `comptes`, testée sans fenêtre).

// Pas de console noire derrière la fenêtre sous Windows, en version publiée.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod abonnements;
mod anomalies;
mod assistant;
mod association;
mod bce;
mod brouillons;
mod budgets;
mod chiffrement;
mod claude_desktop;
mod comptes;
mod demarrage;
mod echeances;
mod exports;
mod fenetre;
mod fiches;
mod ia;
mod icone_fichiers;
mod import;
mod maj;
mod mcp;
mod memoire;
mod money;
mod navigation;
mod nouveau_fichier;
mod ocr;
mod partage;
mod placements;
mod prets;
mod prevision;
mod rangement;
mod rapports;
mod rapprochement;
mod recapitulatif;
mod registre;
mod ressources;
mod session;
mod telephone;
mod ticket;

use std::sync::Mutex;

use comptes::CompteForm;
use pointo_core::date::Date;
use pointo_core::{solde, CompteId, GroupeCompte, Montant, TypeCompte};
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
    titre: String,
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
    /// Budgets du mois dépassés, bientôt atteints ou en avance sur le rythme (3.3).
    budgets: Vec<budgets::AlerteBudgetDto>,
    /// Points à vérifier dans les opérations récentes (3.6).
    anomalies: anomalies::AnomaliesDto,
}

#[derive(Serialize)]
struct TypeCompteDto {
    code: TypeCompte,
    libelle: &'static str,
    groupe: GroupeCompte,
}

#[tauri::command(async)]
fn etat_fichier(etat: tauri::State<'_, Etat>) -> Resultat<EtatFichier> {
    etat.avec(|s| Ok(s.etat()))
}

#[tauri::command(async)]
fn fichiers_recents(etat: tauri::State<'_, Etat>) -> Resultat<Vec<String>> {
    etat.avec(|s| Ok(s.recents()))
}

/// Retire un fichier de la liste des récents ; renvoie la liste à jour.
#[tauri::command(async)]
fn oublier_fichier_recent(etat: tauri::State<'_, Etat>, chemin: String) -> Resultat<Vec<String>> {
    etat.avec(|s| Ok(s.oublier_recent(&chemin)))
}

/// Vide la liste des fichiers récents (les fichiers eux-mêmes ne sont pas supprimés).
#[tauri::command(async)]
fn vider_fichiers_recents(etat: tauri::State<'_, Etat>) -> Resultat<Vec<String>> {
    etat.avec(|s| Ok(s.vider_recents()))
}

#[tauri::command(async)]
fn nouveau_fichier(etat: tauri::State<'_, Etat>, chemin: String) -> Resultat<EtatFichier> {
    etat.avec(|s| {
        s.creer(&chemin)?;
        Ok(s.etat())
    })
}

/// Ouvre un fichier ; `secret` pour un fichier chiffré (sinon le secret mémorisé sur ce PC).
#[tauri::command(async)]
fn ouvrir_fichier(
    etat: tauri::State<'_, Etat>,
    chemin: String,
    forcer: bool,
    secret: Option<chiffrement::Secret>,
) -> Resultat<EtatFichier> {
    let phrase = match &secret {
        Some(s) => chiffrement::phrase(s)?,
        None => None,
    };
    etat.avec(|s| {
        s.ouvrir_protege(&chemin, forcer, phrase.as_deref())?;
        Ok(s.etat())
    })
}

#[tauri::command(async)]
fn ouvrir_demo(etat: tauri::State<'_, Etat>) -> Resultat<EtatFichier> {
    etat.avec(|s| {
        s.ouvrir_demo(
            Fichier::demonstration(pointo_core::date::aujourd_hui()).map_err(|e| e.to_string())?,
        );
        Ok(s.etat())
    })
}

/// Fichier protégé dont l'ouverture (au lancement ou par Windows) attend le mot de passe,
/// rendu une seule fois.
#[tauri::command]
fn fichier_protege_en_attente(etat: tauri::State<'_, Etat>) -> Option<String> {
    etat.protege_en_attente.lock().ok()?.take()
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
    if let Some(chemin) = session::fichier_en_argument(&arguments, std::path::Path::new(&dossier)) {
        ouvrir_en_arriere_plan(app, chemin);
    }
}

/// Ouvre un fichier demandé par Windows **sans bloquer** : l'ouverture (avec une éventuelle
/// migration et sa sauvegarde) se fait dans un fil à part, la session n'est verrouillée que
/// pour installer le fichier ouvert. L'interface affiche « Ouverture de … » en attendant
/// (`ouverture_en_cours`) puis reçoit l'événement `ouverture-externe`.
fn ouvrir_en_arriere_plan(app: &tauri::AppHandle, chemin: std::path::PathBuf) {
    let etat = app.state::<Etat>();
    if etat.avec(|s| Ok(s.deja_ouvert(&chemin))).unwrap_or(false) {
        return;
    }
    if let Ok(mut o) = etat.ouverture.lock() {
        *o = Some(session::nom_de(&chemin));
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let etat = app.state::<Etat>();
        let charge = match session::ouvrir_seul(&chemin).and_then(|f| {
            etat.avec(|s| {
                s.remplacer(f, &chemin);
                Ok(s.etat())
            })
        }) {
            Ok(e) => OuvertureExterne {
                etat: Some(e),
                erreur: None,
            },
            Err(e) => {
                // Un fichier protégé : l'interface demandera son mot de passe.
                if pointo_store::fichier_chiffre(&chemin) {
                    if let Ok(mut p) = etat.protege_en_attente.lock() {
                        *p = Some(chemin.display().to_string());
                    }
                }
                // Gardée aussi pour une interface pas encore prête à écouter l'événement.
                if let Ok(mut l) = etat.erreur_lancement.lock() {
                    *l = Some(e.clone());
                }
                OuvertureExterne {
                    etat: None,
                    erreur: Some(e),
                }
            }
        };
        if let Ok(mut o) = etat.ouverture.lock() {
            *o = None;
        }
        let _ = app.emit("ouverture-externe", charge);
    });
}

/// Nom du fichier en cours d'ouverture en arrière-plan, s'il y en a un.
#[tauri::command]
fn ouverture_en_cours(etat: tauri::State<'_, Etat>) -> Option<String> {
    etat.ouverture.lock().ok()?.clone()
}

/// Bouton « Enregistrer » (Ctrl+S) : tout est recopié dans le fichier `.pointo` lui-même.
#[tauri::command(async)]
fn enregistrer_fichier(etat: tauri::State<'_, Etat>) -> Resultat<()> {
    etat.avec(|s| s.enregistrer())
}

/// Menu Fichier › « Enregistrer sous… » : copie complète du fichier ouvert (même protection)
/// vers `chemin` ; Pointo reste sur le fichier ouvert.
#[tauri::command(async)]
fn enregistrer_copie(etat: tauri::State<'_, Etat>, chemin: String) -> Resultat<()> {
    etat.avec(|s| s.enregistrer_copie(&chemin))
}

/// Menu Fichier › « Enregistrer et quitter » : enregistre, ferme le fichier (sauvegarde de
/// fermeture, verrou libéré), puis ferme la fenêtre, ce qui quitte Pointo. Si l'enregistrement échoue, rien n'est fermé
/// et Pointo reste ouvert (message à l'utilisateur).
#[tauri::command(async)]
fn enregistrer_et_quitter(
    fenetre: tauri::WebviewWindow,
    etat: tauri::State<'_, Etat>,
) -> Resultat<()> {
    etat.avec(|s| {
        if s.fichier().is_ok() {
            s.enregistrer()?;
        }
        s.fermer();
        Ok(())
    })?;
    // Fermer les fenêtres (et non `exit`) : la taille et la position de la fenêtre principale
    // sont retenues comme d'habitude, et Pointo s'arrête avec la dernière.
    for (etiquette, w) in fenetre.app_handle().webview_windows() {
        if etiquette != fenetre.label() {
            let _ = w.close();
        }
    }
    fenetre.close().map_err(|e| e.to_string())
}

#[tauri::command(async)]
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

#[tauri::command(async)]
fn liste_comptes(etat: tauri::State<'_, Etat>) -> Resultat<Vec<CompteForm>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let comptes = f.lister_comptes().map_err(|e| e.to_string())?;
        let rubriques = f.lister_rubriques().map_err(|e| e.to_string())?;
        let places = f
            .places_des_comptes(&comptes, &rubriques)
            .map_err(|e| e.to_string())?;
        Ok(comptes
            .iter()
            .map(|c| CompteForm {
                rubrique_id: places.get(&c.id).map(|p| p.rubrique),
                ..CompteForm::depuis_compte(c)
            })
            .collect())
    })
}

/// Crée (`id` = 0) ou modifie un compte (F-04, F-05).
#[tauri::command(async)]
fn enregistrer_compte(etat: tauri::State<'_, Etat>, compte: CompteForm) -> Resultat<i64> {
    etat.avec(|s| {
        let rubrique = compte.rubrique_id;
        let compte = compte.vers_compte()?;
        let fichier = s.fichier_mut()?;
        // Le compte et sa catégorie dans la barre latérale : une seule commande (un Ctrl+Z).
        fichier
            .en_un_lot(|f| {
                let id = if compte.id.0 == 0 {
                    f.creer_compte(&compte)?
                } else {
                    f.modifier_compte(&compte)?;
                    compte.id
                };
                if let Some(r) = rubrique {
                    f.changer_rubrique_du_compte(id, r)?;
                }
                Ok(id.0)
            })
            .map_err(|e| e.to_string())
    })
}

#[tauri::command(async)]
fn fermer_compte(etat: tauri::State<'_, Etat>, id: i64, ferme: bool) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .fermer_compte(CompteId(id), ferme)
            .map_err(|e| e.to_string())
    })
}

#[tauri::command(async)]
fn supprimer_compte(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .supprimer_compte(CompteId(id))
            .map_err(|e| e.to_string())
    })
}

/// Langue de l'interface (Paramètres › Apparence) : l'IA répond dans cette langue.
#[tauri::command]
fn definir_langue(code: String) {
    pointo_ia::langue::definir_langue(&code);
}

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[tauri::command(async)]
fn accueil(etat: tauri::State<'_, Etat>) -> Resultat<Accueil> {
    etat.avec(|s| construire_accueil(s.fichier()?, pointo_core::date::aujourd_hui()))
}

fn construire_accueil(fichier: &Fichier, aujourd_hui: Date) -> Resultat<Accueil> {
    let mut lignes: Vec<(pointo_core::Compte, LigneAccueil)> = Vec::new();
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
        let s = placements::avec_titres(
            fichier,
            compte.id,
            fichier
                .soldes_du_compte(&compte, aujourd_hui)
                .map_err(|e| e.to_string())?,
            aujourd_hui,
        )?;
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
        let ligne = LigneAccueil {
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
        };
        lignes.push((compte, ligne));
    }
    // Mêmes catégories et même ordre que la barre latérale (Gérer › Comptes).
    let tri = fichier.tri_comptes().map_err(|e| e.to_string())?;
    let groupes = rangement::regrouper(fichier, lignes, tri, |l| l.actuel_centimes)?
        .into_iter()
        .filter(|(_, comptes)| !comptes.is_empty())
        .map(|(r, comptes)| GroupeAccueil {
            titre: r.nom,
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
        budgets: budgets::alertes_accueil(fichier, aujourd_hui)?,
        anomalies: anomalies::lister(fichier, aujourd_hui)?,
    })
}

/// Donne régulièrement signe de vie dans le verrou du fichier ouvert : un autre PC voit
/// ainsi si ce Pointo tourne encore. Si un autre PC a repris la main entre-temps, le fichier
/// passe en lecture seule ici et l'interface est prévenue (`verrou-perdu`).
fn signes_de_vie(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(
            pointo_store::verrou::INTERVALLE_SIGNE_DE_VIE_SECONDES,
        ));
        let perdu = app
            .state::<Etat>()
            .avec(|s| Ok(s.signe_de_vie() == Some(false)))
            .unwrap_or(false);
        if perdu {
            let _ = app.emit("verrou-perdu", ());
        }
    });
}

fn main() {
    // `Pointo.exe --mcp` : pont stdio pour Claude Desktop, sans fenêtre (2.5).
    if let Some(port) = mcp::port_du_pont(&std::env::args().collect::<Vec<_>>()) {
        std::process::exit(mcp::pont(port));
    }
    // Relancé par une mise à jour : l'ancienne version tient encore le verrou « une seule
    // instance » pendant qu'elle se ferme ; sans attendre, ce lancement lui serait renvoyé et
    // se fermerait aussitôt (« la mise à jour ferme Pointo »).
    maj::attendre_fin_ancienne_version(&std::env::args().collect::<Vec<_>>());
    tauri::Builder::default()
        // En premier : un deuxième lancement est renvoyé à la fenêtre déjà ouverte.
        .plugin(tauri_plugin_single_instance::init(lancement_secondaire))
        .plugin(tauri_plugin_dialog::init())
        // Survol du bouton Agrandir de la barre bleue : dispositions d'ancrage de Windows 11.
        .plugin(
            tauri_plugin_snap_layout::init()
                .button_id("fenetre-agrandir")
                .build(),
        )
        .setup(|app| {
            // Les fenêtres existent déjà quand `setup` s'exécute : l'état est installé en
            // premier, sinon l'interface peut l'interroger avant qu'il existe (écran bloqué sur
            // « Chargement… »). Le fichier passé au lancement s'ouvre ensuite en arrière-plan.
            // Copies de justificatifs laissées par une session arrêtée brutalement.
            registre::effacer_copies_temporaires();
            let donnees = app.path().app_data_dir().ok();
            app.manage(Etat {
                session: Mutex::new(Session::nouvelle(
                    donnees.as_ref().map(|d| d.join("fichiers_recents.json")),
                )),
                erreur_lancement: Mutex::new(None),
                ouverture: Mutex::new(None),
                protege_en_attente: Mutex::new(None),
            });
            let arguments: Vec<String> = std::env::args().collect();
            let dossier = std::env::current_dir().unwrap_or_default();
            if let Some(chemin) = session::fichier_en_argument(&arguments, &dossier) {
                ouvrir_en_arriere_plan(app.handle(), chemin);
            }
            fenetre::brancher(app, donnees.as_deref());
            signes_de_vie(app.handle().clone());
            demarrage::brancher(app);
            maj::nettoyer_ancien();
            let maj_active = maj::brancher(app);
            app.manage(maj::MiseAJourActive(maj_active));
            app.manage(mcp::EtatMcp::nouveau(
                donnees.as_ref().map(|d| d.join("mcp.json")),
            ));
            app.manage(ocr::EtatOcr::nouveau(
                donnees.clone(),
                ocr::cle_publique(app),
            ));
            app.manage(telephone::EtatTelephone::nouveau(donnees.as_deref()));
            app.manage(assistant::EtatAssistant::default());
            app.manage(ia::EtatIa::nouveau(
                donnees.as_ref().map(|d| d.join("ia.json")),
            ));
            icone_fichiers::verifier(app.path().resource_dir().ok());
            association::verifier();
            mcp::brancher(app);
            app.manage(ressources::EtatRessources::nouveau(
                donnees.as_ref().map(|d| d.join("ressources.json")),
            ));
            memoire::brancher(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            version,
            definir_langue,
            ressources::etat_ressources,
            ressources::regler_ressources,
            demarrage::demarrage_pret,
            demarrage::fermer_demarrage,
            fenetre::menu_fenetre,
            accueil,
            etat_fichier,
            fichiers_recents,
            oublier_fichier_recent,
            vider_fichiers_recents,
            nouveau_fichier,
            ouvrir_fichier,
            ouvrir_demo,
            erreur_lancement,
            fichier_protege_en_attente,
            ouverture_en_cours,
            ia::reglages_ia,
            ia::enregistrer_reglages_ia,
            ia::enregistrer_secours_ia,
            ia::enregistrer_cle_ia,
            ia::tester_ia,
            ia::etat_node,
            ia::installer_node,
            ia::ouvrir_page_aide,
            ia::lire_ticket,
            ia::arreter_lecture_ticket,
            ia::categoriser_import,
            ocr::etat_module_ocr,
            ocr::telecharger_module_ocr,
            ocr::annuler_module_ocr,
            ocr::activer_module_ocr,
            ocr::supprimer_module_ocr,
            ocr::rechercher_maj_module_ocr,
            association::association_fichiers,
            association::associer_fichiers,
            association::dissocier_fichiers,
            association::ouvrir_applications_par_defaut,
            mcp::reglages_mcp,
            mcp::enregistrer_reglages_mcp,
            mcp::connecter_claude_desktop,
            mcp::deconnecter_claude_desktop,
            mcp::regenerer_jeton_mcp,
            mcp::confirmations_mcp,
            mcp::repondre_confirmation_mcp,
            mcp::annuler_action_mcp,
            brouillons::liste_brouillons,
            brouillons::valider_brouillon,
            brouillons::rejeter_brouillon,
            ticket::apercu_ticket,
            ticket::image_ticket,
            ticket::image_piece,
            ticket::candidats_ticket,
            ticket::valider_ticket,
            telephone::demarrer_envoi_telephone,
            telephone::etat_envoi_telephone,
            telephone::arreter_envoi_telephone,
            telephone::retirer_photo_telephone,
            telephone::prendre_photo_telephone,
            telephone::recevoir_photo_telephone,
            partage::photo_discussion,
            partage::enregistrer_pdf_discussion,
            partage::ouvrir_pdf_discussion,
            enregistrer_fichier,
            enregistrer_copie,
            enregistrer_et_quitter,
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
            registre::supprimer_operations,
            registre::suggestions_tiers,
            registre::tiers_du_compte,
            navigation::resume_comptes,
            navigation::rechercher_operations,
            rangement::rangement_comptes,
            rangement::definir_compte_par_defaut,
            rangement::ranger_comptes,
            rangement::creer_rubrique,
            rangement::renommer_rubrique,
            rangement::supprimer_rubrique,
            rangement::definir_tri_comptes,
            prevision::prevision_compte,
            rapports::rapport_mensuel,
            rapports::rapport_tiers,
            rapports::operations_rapport,
            rapports::rapport_patrimoine,
            rapports::rapport_prevision,
            rapports::rapports_favoris,
            rapports::enregistrer_rapports_favoris,
            fiches::liste_tiers,
            fiches::renommer_tiers,
            fiches::fusionner_tiers,
            fiches::supprimer_tiers,
            fiches::definir_categorie_tiers,
            fiches::fiche_categorie,
            fiches::fiche_tiers,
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
            registre::contenu_piece,
            registre::contenu_pdf,
            registre::enregistrer_piece,
            registre::ouvrir_piece,
            registre::copie_piece,
            registre::tourner_piece,
            bce::actualiser_taux_bce,
            bce::etat_taux_bce,
            bce::activer_taux_bce,
            exports::exporter_operations,
            exports::exporter_archive,
            exports::liste_sauvegardes,
            exports::restaurer_sauvegarde,
            recapitulatif::recapitulatif,
            budgets::budgets,
            budgets::operations_budget,
            budgets::definir_budget,
            budgets::bilan_budget,
            abonnements::abonnements_detectes,
            abonnements::creer_echeance_abonnement,
            abonnements::ecarter_abonnement,
            abonnements::retablir_abonnements,
            anomalies::ecarter_anomalie,
            anomalies::retablir_anomalies,
            prets::pret_compte,
            prets::definir_pret,
            prets::inscrire_echeances_pret,
            assistant::poser_question,
            assistant::regenerer_reponse,
            assistant::modifier_question,
            assistant::arreter_question,
            assistant::lister_discussions,
            assistant::ouvrir_discussion,
            assistant::renommer_discussion,
            assistant::titrer_discussion,
            assistant::supprimer_discussion,
            assistant::decider_action,
            assistant::annuler_action_assistant,
            assistant::mode_assistant,
            assistant::enregistrer_mode_assistant,
            chiffrement::etat_chiffrement,
            nouveau_fichier::nouveau_fichier_guide,
            chiffrement::definir_chiffrement,
            chiffrement::creer_fichier_cle,
            chiffrement::copier_fichier_cle,
            placements::placements_compte,
            placements::ajouter_mouvement,
            placements::supprimer_mouvement,
            placements::definir_cours,
            prets::ignorer_echeances_pret,
            recapitulatif::operations_recap,
            recapitulatif::exporter_recap_pdf,
            rapprochement::vue_rapprochement,
            rapprochement::demarrer_rapprochement,
            rapprochement::modifier_rapprochement,
            rapprochement::abandonner_rapprochement,
            rapprochement::terminer_rapprochement,
            rapprochement::annuler_dernier_rapprochement,
            rapprochement::basculer_pointage,
            rapprochement::pointer_operations,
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
            money::lire_money,
            money::reprendre_money,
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
                registre::effacer_copies_temporaires();
                // L'adaptateur Claude (cmd → npx → node) ne meurt pas avec Pointo sous Windows :
                // il est arrêté, sans retarder la sortie de plus de 3 s si une question est en
                // cours (son verrou est alors tenu).
                let (fin, attente) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    ia::arreter_agent_acp();
                    let _ = fin.send(());
                });
                let _ = attente.recv_timeout(std::time::Duration::from_secs(3));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise};

    fn jour() -> Date {
        pointo_core::date::nouvelle(2026, 11, 29).unwrap()
    }

    #[test]
    fn accueil_de_demonstration() {
        let f = Fichier::demonstration(jour()).unwrap();
        let a = construire_accueil(&f, jour()).unwrap();
        let titres: Vec<_> = a.groupes.iter().map(|g| g.titre.as_str()).collect();
        assert_eq!(
            titres,
            ["Comptes courants", "Épargne", "Placements", "Crédits"]
        );
        let courant = &a.groupes[0].comptes[0];
        assert!(
            courant.actuel_centimes > 0,
            "le compte courant reste positif"
        );
        assert_eq!(a.totaux.len(), 1);
        let p = a
            .patrimoine
            .expect("une seule devise : conversion triviale");
        assert_eq!(p.devise, "EUR");
        assert!(a.devises_sans_taux.is_empty());
        assert!(!a.a_venir.is_empty(), "le prochain loyer est annoncé");
    }

    #[test]
    fn patrimoine_converti_avec_une_devise_etrangere() {
        let mut f = Fichier::demonstration(jour()).unwrap();
        let en_euros: i64 = construire_accueil(&f, jour())
            .unwrap()
            .groupes
            .iter()
            .flat_map(|g| &g.comptes)
            .map(|c| c.actuel_centimes)
            .sum();
        f.creer_compte(&Compte::nouveau(
            CompteId(0),
            "Compte USD",
            TypeCompte::CompteCourant,
            Devise::USD,
            Montant::centimes(10_000),
            pointo_core::date::nouvelle(2026, 11, 1).unwrap(),
        ))
        .unwrap();
        let a = construire_accueil(&f, jour()).unwrap();
        assert!(a.patrimoine.is_none());
        assert_eq!(a.devises_sans_taux, ["USD"]);
        f.definir_taux(Devise::USD, jour(), 920_000).unwrap();
        let b = construire_accueil(&f, jour()).unwrap();
        // 100 USD à 0,92 = 92,00 € en plus des comptes en euros.
        let attendu = Montant::centimes(en_euros + 9_200).formater(Devise::EUR);
        assert_eq!(b.patrimoine.unwrap().actuel, attendu);
    }
}

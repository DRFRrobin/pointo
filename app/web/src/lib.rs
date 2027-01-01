//! Pointo dans le navigateur (prototype) : les commandes de l'application, compilées en
//! WebAssembly, sur un fichier .pointo chargé en mémoire.
//!
//! Les modules des écrans sont ceux de l'application (`app/src-tauri/src`), repris tels quels ;
//! `tauri::command` n'y fait rien et `tauri::State` est une simple référence. L'aiguillage
//! des commandes est généré par `build.rs`. Le fichier est chargé dans le système de fichiers en
//! mémoire de SQLite (chiffrement SQLCipher compris) et l'interface l'enregistre elle-même.

// Code généré (une fermeture par commande) et modules repris où `tauri::State` est une référence.
#![allow(clippy::redundant_closure_call, clippy::needless_borrow)]

use pointo_store::Fichier;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use wasm_bindgen::prelude::*;

mod session;

// Modules de l'application repris tels quels (même liste que dans build.rs).
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/abonnements.rs"]
mod abonnements;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/anomalies.rs"]
mod anomalies;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/brouillons.rs"]
mod brouillons;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/budgets.rs"]
mod budgets;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/commandes.rs"]
mod commandes;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/comptes.rs"]
mod comptes;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/echeances.rs"]
mod echeances;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/fiches.rs"]
mod fiches;
#[cfg(feature = "parcours")]
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/import.rs"]
mod import;
#[allow(dead_code)]
#[path = "../../src-tauri/src/lecture.rs"]
mod lecture;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/navigation.rs"]
mod navigation;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/objectifs.rs"]
mod objectifs;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/placements.rs"]
mod placements;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/prets.rs"]
mod prets;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/prevision.rs"]
mod prevision;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/rangement.rs"]
mod rangement;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/rapports.rs"]
mod rapports;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/rapprochement.rs"]
mod rapprochement;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/recapitulatif.rs"]
mod recapitulatif;
#[allow(dead_code, unused_imports)]
#[path = "../../src-tauri/src/registre.rs"]
mod registre;

thread_local! {
    static ETAT: session::Etat = session::Etat::default();
}

fn arg<T: DeserializeOwned>(a: &Value, nom: &str) -> Result<T, String> {
    serde_json::from_value(a.get(nom).cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("Argument « {nom} » : {e}"))
}

fn valeur<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

fn resultat<T: Serialize>(r: Result<T, String>) -> Result<Value, String> {
    r.and_then(valeur)
}

include!(concat!(env!("OUT_DIR"), "/aiguillage.rs"));

/// Commandes propres au navigateur (fichier, version…) ; `None` si inconnue ici.
fn commande_web(commande: &str, a: &Value) -> Option<Result<Value, String>> {
    let etat = || ETAT.with(|e| e.avec(|s| valeur(s.etat())));
    Some(match commande {
        "etat_fichier" => etat(),
        "ouvrir_demo" => ETAT
            .with(|e| {
                e.avec(|s| {
                    let f = Fichier::demonstration(pointo_core::date::aujourd_hui())
                        .map_err(|e| e.to_string())?;
                    fermer(s);
                    s.fichier = Some(f);
                    s.nom = "Démonstration".into();
                    s.demo = true;
                    Ok(())
                })
            })
            .and_then(|()| etat()),
        "fermer_fichier" => ETAT
            .with(|e| {
                e.avec(|s| {
                    fermer(s);
                    Ok(())
                })
            })
            .and_then(|()| etat()),
        "fichiers_recents" | "oublier_fichier_recent" | "vider_fichiers_recents" => {
            Ok(Value::Array(Vec::new()))
        }
        "version" => Ok(Value::String(env!("POINTO_VERSION").into())),
        "nouveau_fichier_guide" => arg(a, "fichier")
            .and_then(|n: NouveauFichier| ETAT.with(|e| e.avec(|s| nouveau_guide(s, &n)))),
        "enregistrer_fichier"
        | "definir_langue"
        | "erreur_lancement"
        | "fichier_protege_en_attente"
        | "ouverture_en_cours" => Ok(Value::Null),
        _ => return None,
    })
}

/// Un premier compte saisi dans l'assistant de nouveau fichier.
#[derive(serde::Deserialize)]
struct PremierCompte {
    nom: String,
    type_compte: pointo_core::TypeCompte,
    #[serde(default)]
    banque: String,
    #[serde(default)]
    solde_ouverture: String,
    date_ouverture: String,
}

#[derive(serde::Deserialize, Default)]
struct SecretWeb {
    #[serde(default)]
    mot_de_passe: String,
    #[serde(default)]
    fichier_cle: Option<String>,
}

/// Assistant de nouveau fichier (comme app/src-tauri/src/nouveau_fichier.rs) : dans le
/// navigateur, seule la protection par mot de passe existe.
#[derive(serde::Deserialize)]
struct NouveauFichier {
    chemin: String,
    #[serde(default)]
    devise: String,
    #[serde(default)]
    secret: Option<SecretWeb>,
    #[serde(default)]
    comptes: Vec<PremierCompte>,
}

fn nouveau_guide(s: &mut session::Session, n: &NouveauFichier) -> Result<Value, String> {
    use pointo_core::{Compte, CompteId, Devise, Montant};
    let devise = if n.devise.trim().is_empty() {
        Devise::EUR
    } else {
        Devise::nouvelle(n.devise.trim()).map_err(|e| e.to_string())?
    };
    let mut comptes = Vec::new();
    for c in &n.comptes {
        if c.nom.trim().is_empty() {
            return Err("Donnez un nom à chaque compte.".into());
        }
        let solde = if c.solde_ouverture.trim().is_empty() {
            Montant::ZERO
        } else {
            Montant::analyser(&c.solde_ouverture, devise)
                .map_err(|_| format!("Solde invalide : « {} ».", c.solde_ouverture))?
        };
        let date: pointo_core::Date = c
            .date_ouverture
            .parse()
            .map_err(|_| "Date d'ouverture invalide.".to_owned())?;
        let mut compte = Compte::nouveau(
            CompteId(0),
            c.nom.trim(),
            c.type_compte,
            devise,
            solde,
            date,
        );
        compte.banque = Some(c.banque.trim().to_owned()).filter(|b| !b.is_empty());
        comptes.push(compte);
    }
    let secret = n.secret.as_ref();
    if secret.is_some_and(|x| x.fichier_cle.is_some()) {
        return Err(
            "Le fichier-clé n'est pas disponible dans le navigateur : choisissez un mot de passe."
                .into(),
        );
    }
    let mot_de_passe = secret
        .map(|x| x.mot_de_passe.as_str())
        .filter(|m| !m.is_empty());
    fermer(s);
    let base = vfs::nom_libre();
    let mut f = Fichier::ouvrir_base(&base, mot_de_passe).map_err(|e| e.to_string())?;
    f.definir_devise_reference(devise)
        .map_err(|e| e.to_string())?;
    for c in &comptes {
        f.creer_compte(c).map_err(|e| e.to_string())?;
    }
    f.vider_annulation().map_err(|e| e.to_string())?;
    s.fichier = Some(f);
    s.base = Some(base);
    s.nom = n.chemin.trim_end_matches(".pointo").to_owned();
    valeur(s.etat())
}

fn fermer(s: &mut session::Session) {
    s.fichier = None;
    s.demo = false;
    if let Some(base) = s.base.take() {
        vfs::supprimer(&base);
    }
}

/// Exécute une commande de Pointo. `args` et la réponse sont du JSON.
#[wasm_bindgen]
pub fn appeler(commande: &str, args: &str) -> Result<String, String> {
    let a: Value = if args.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(args).map_err(|e| e.to_string())?
    };
    let r = commande_web(commande, &a)
        .or_else(|| commande_application(commande, &a))
        .ok_or_else(|| format!("INCONNUE:{commande}"))??;
    serde_json::to_string(&r).map_err(|e| e.to_string())
}

/// Vrai si la commande existe dans la version navigateur.
#[wasm_bindgen]
pub fn connait(commande: &str) -> bool {
    COMMANDES.contains(&commande)
        || matches!(
            commande,
            "etat_fichier"
                | "ouvrir_demo"
                | "fermer_fichier"
                | "fichiers_recents"
                | "oublier_fichier_recent"
                | "vider_fichiers_recents"
                | "version"
                | "nouveau_fichier_guide"
                | "enregistrer_fichier"
                | "definir_langue"
                | "erreur_lancement"
                | "fichier_protege_en_attente"
                | "ouverture_en_cours"
        )
}

/// Charge un fichier .pointo (ses octets) et l'ouvre ; `mot_de_passe` pour un fichier protégé.
/// Rend l'état du fichier (JSON).
#[wasm_bindgen]
pub fn charger(nom: &str, octets: &[u8], mot_de_passe: Option<String>) -> Result<String, String> {
    ETAT.with(|e| {
        e.avec(|s| {
            fermer(s);
            let base = vfs::importer(octets)?;
            match Fichier::ouvrir_base(&base, mot_de_passe.as_deref()) {
                Ok(f) => {
                    s.fichier = Some(f);
                    s.base = Some(base);
                    s.nom = nom.trim_end_matches(".pointo").to_owned();
                    valeur(s.etat()).map(|v| v.to_string())
                }
                Err(err) => {
                    vfs::supprimer(&base);
                    Err(match err {
                        pointo_store::ErreurStockage::MotDePasseRequis => {
                            "MOT_DE_PASSE_REQUIS".into()
                        }
                        pointo_store::ErreurStockage::MotDePasseIncorrect => {
                            "MOT_DE_PASSE_INCORRECT".into()
                        }
                        autre => autre.to_string(),
                    })
                }
            }
        })
    })
}

/// Crée un fichier de comptes vide, protégé si `mot_de_passe` est donné.
#[wasm_bindgen]
pub fn nouveau(nom: &str, mot_de_passe: Option<String>) -> Result<String, String> {
    ETAT.with(|e| {
        e.avec(|s| {
            fermer(s);
            let base = vfs::nom_libre();
            let f =
                Fichier::ouvrir_base(&base, mot_de_passe.as_deref()).map_err(|e| e.to_string())?;
            s.fichier = Some(f);
            s.base = Some(base);
            s.nom = nom.trim_end_matches(".pointo").to_owned();
            valeur(s.etat()).map(|v| v.to_string())
        })
    })
}

/// Octets du fichier ouvert, à écrire sur le disque (Enregistrer).
#[wasm_bindgen]
pub fn exporter() -> Result<Vec<u8>, String> {
    ETAT.with(|e| {
        e.avec(|s| {
            let base = s
                .base
                .clone()
                .ok_or("La démonstration ne s'enregistre pas : créez ou ouvrez un fichier.")?;
            vfs::exporter(&base)
        })
    })
}

/// Système de fichiers en mémoire de SQLite.
#[cfg(target_family = "wasm")]
#[allow(unsafe_code)]
mod vfs {
    use sqlite_wasm_rs::vfs::memvfs::MemVfsUtil;
    use sqlite_wasm_rs::vfs::transfer::DbTransfer;
    use sqlite_wasm_rs::vfs::VfsFilesManager;

    fn util() -> Result<MemVfsUtil, String> {
        // SAFETY : un seul fil d'exécution dans le navigateur ; SQLite et la mémoire y restent.
        unsafe { MemVfsUtil::get() }.map_err(|e| format!("{e:?}"))
    }

    pub fn nom_libre() -> String {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        format!("fichier-{}.pointo", N.fetch_add(1, Ordering::Relaxed))
    }

    /// Importe les octets d'un fichier et rend le nom de la base. Un fichier en clair est
    /// remis en journal classique ; un fichier chiffré est importé tel quel.
    pub fn importer(octets: &[u8]) -> Result<String, String> {
        let u = util()?;
        let nom = nom_libre();
        if u.import_db(&nom, octets).is_err() {
            u.import_db_unchecked(&nom, octets)
                .map_err(|e| format!("Fichier illisible : {e:?}"))?;
        }
        Ok(nom)
    }

    pub fn exporter(nom: &str) -> Result<Vec<u8>, String> {
        util()?.export_db(nom).map_err(|e| format!("{e:?}"))
    }

    pub fn supprimer(nom: &str) {
        if let Ok(u) = util() {
            for suffixe in ["", "-journal", "-wal", "-shm"] {
                let _ = u.remove(&format!("{nom}{suffixe}"));
            }
        }
    }
}

/// Hors navigateur (vérifications de compilation) : pas de système de fichiers en mémoire.
#[cfg(not(target_family = "wasm"))]
mod vfs {
    pub fn nom_libre() -> String {
        ":memory:".into()
    }
    pub fn importer(_: &[u8]) -> Result<String, String> {
        Err("Version navigateur seulement.".into())
    }
    pub fn exporter(_: &str) -> Result<Vec<u8>, String> {
        Err("Version navigateur seulement.".into())
    }
    pub fn supprimer(_: &str) {}
}

/// Contenu d'une pièce jointe (visionneuse), sans passer par le JSON.
#[wasm_bindgen]
pub fn piece(id: i64) -> Result<Vec<u8>, String> {
    ETAT.with(|e| {
        e.avec(|s| {
            s.fichier()?
                .contenu_piece(id)
                .map(|(_, c)| c)
                .map_err(|e| e.to_string())
        })
    })
}

/// Type MIME d'une pièce jointe (image/jpeg, application/pdf…).
#[wasm_bindgen]
pub fn type_piece(id: i64) -> Result<String, String> {
    ETAT.with(|e| {
        e.avec(|s| {
            s.fichier()?
                .contenu_piece(id)
                .map(|(t, _)| t)
                .map_err(|e| e.to_string())
        })
    })
}

/// Joint un fichier choisi dans le navigateur (photo ou PDF) à une opération.
#[wasm_bindgen]
pub fn ajouter_piece(operation_id: i64, nom: &str, octets: &[u8]) -> Result<i64, String> {
    ETAT.with(|e| {
        e.avec(|s| {
            s.fichier_mut()?
                .ajouter_piece_jointe(pointo_core::OperationId(operation_id), nom, octets)
                .map_err(|e| e.to_string())
        })
    })
}

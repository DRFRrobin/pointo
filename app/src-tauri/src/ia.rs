//! Réglages de l'IA (2.1, F-57 à F-59) : fournisseur choisi (désactivée, LM Studio ou
//! Claude), mémorisé sur ce PC ; clé d'API Claude dans le gestionnaire d'identifiants de
//! Windows, jamais dans un fichier ; bouton « Tester la connexion ».

use std::path::PathBuf;

use pointo_ia::client::{lire_reponse_test, requete_test, RequeteHttp};
use pointo_ia::ReglagesIa;
use serde::Serialize;

use crate::session::Resultat;

/// Emplacement des réglages (`ia.json` dans le dossier de données de l'application).
pub struct EtatIa {
    pub chemin: Option<PathBuf>,
}

#[derive(Serialize)]
pub struct VueIa {
    reglages: ReglagesIa,
    cle_enregistree: bool,
    /// Faux hors de Windows : la clé ne peut pas être rangée en lieu sûr.
    coffre_disponible: bool,
}

pub fn lire_reglages(chemin: Option<&std::path::Path>) -> ReglagesIa {
    chemin
        .and_then(|c| std::fs::read_to_string(c).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn ecrire_reglages(chemin: Option<&std::path::Path>, r: &ReglagesIa) -> Resultat<()> {
    let chemin = chemin.ok_or("dossier de données introuvable")?;
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let texte = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
    std::fs::write(chemin, texte).map_err(|e| e.to_string())
}

/// Coffre de la clé : gestionnaire d'identifiants de Windows.
mod coffre {
    #[cfg(windows)]
    fn entree() -> Result<keyring::Entry, String> {
        keyring::Entry::new("Pointo", "cle-api-claude").map_err(|e| e.to_string())
    }

    #[cfg(windows)]
    pub fn lire() -> Option<String> {
        entree().ok()?.get_password().ok()
    }

    #[cfg(windows)]
    pub fn ecrire(cle: Option<&str>) -> Result<(), String> {
        let e = entree()?;
        match cle {
            Some(c) => e.set_password(c).map_err(|e| e.to_string()),
            None => match e.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(e.to_string()),
            },
        }
    }

    pub const DISPONIBLE: bool = cfg!(windows);

    #[cfg(not(windows))]
    pub fn lire() -> Option<String> {
        None
    }

    #[cfg(not(windows))]
    pub fn ecrire(_cle: Option<&str>) -> Result<(), String> {
        Err("le gestionnaire d'identifiants n'existe que sous Windows".into())
    }
}

#[tauri::command]
pub fn reglages_ia(etat: tauri::State<'_, EtatIa>) -> VueIa {
    VueIa {
        reglages: lire_reglages(etat.chemin.as_deref()),
        cle_enregistree: coffre::lire().is_some(),
        coffre_disponible: coffre::DISPONIBLE,
    }
}

#[tauri::command]
pub fn enregistrer_reglages_ia(
    etat: tauri::State<'_, EtatIa>,
    reglages: ReglagesIa,
) -> Resultat<()> {
    ecrire_reglages(etat.chemin.as_deref(), &reglages)
}

/// Enregistre la clé d'API Claude, ou l'efface si elle est vide.
#[tauri::command]
pub fn enregistrer_cle_ia(cle: String) -> Resultat<()> {
    let cle = cle.trim();
    coffre::ecrire((!cle.is_empty()).then_some(cle))
}

/// Envoie une requête préparée par `pointo-ia` ; renvoie le statut et le corps.
pub async fn envoyer(requete: RequeteHttp, delai_s: u64) -> Resultat<(u16, String)> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(delai_s))
        .user_agent(concat!("Pointo/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
    let mut r = match requete.methode {
        "GET" => client.get(&requete.url),
        _ => client.post(&requete.url),
    };
    for (nom, valeur) in &requete.entetes {
        r = r.header(nom, valeur);
    }
    if let Some(corps) = &requete.corps {
        r = r.body(corps.to_string());
    }
    let reponse = r.send().await.map_err(|e| {
        if e.is_connect() {
            "service injoignable : LM Studio est-il lancé, avec le serveur local démarré ?".into()
        } else if e.is_timeout() {
            "le service n'a pas répondu à temps".into()
        } else {
            e.to_string()
        }
    })?;
    let statut = reponse.status().as_u16();
    Ok((statut, reponse.text().await.map_err(|e| e.to_string())?))
}

/// « Tester la connexion » avec les réglages affichés (pas forcément enregistrés).
#[tauri::command]
pub async fn tester_ia(reglages: ReglagesIa) -> Resultat<String> {
    let cle = coffre::lire();
    let requete = requete_test(&reglages, cle.as_deref()).map_err(|e| e.to_string())?;
    let (statut, corps) = envoyer(requete, 15).await?;
    lire_reponse_test(&reglages, statut, &corps).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reglages_memorises_sur_le_pc() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("donnees").join("ia.json");
        assert_eq!(lire_reglages(Some(&chemin)), ReglagesIa::Desactivee);
        let lm = ReglagesIa::LmStudio {
            adresse: "http://localhost:1234".into(),
            modele: "qwen".into(),
        };
        ecrire_reglages(Some(&chemin), &lm).unwrap();
        assert_eq!(lire_reglages(Some(&chemin)), lm);
        // Jamais de clé dans le fichier.
        let texte = std::fs::read_to_string(&chemin).unwrap();
        assert!(!texte.contains("cle"));
        std::fs::write(&chemin, "illisible").unwrap();
        assert_eq!(lire_reglages(Some(&chemin)), ReglagesIa::Desactivee);
    }
}

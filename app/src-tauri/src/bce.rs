//! Taux BCE automatiques (F-11) : au plus une fois par jour, à l'ouverture d'un fichier qui
//! utilise des devises étrangères, si le réglage est actif. Hors connexion, rien ne change :
//! les taux déjà connus (ou saisis à la main) continuent de servir.

use pointo_core::bce::{taux_du_jour, URL_QUOTIDIEN};
use pointo_core::date::aujourd_hui;
use serde::Serialize;

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

async fn telecharger() -> Resultat<String> {
    // Même fournisseur cryptographique que le module de mise à jour.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(concat!("Pointo/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(msg)?;
    let reponse = client
        .get(URL_QUOTIDIEN)
        .send()
        .await
        .map_err(|e| format!("BCE injoignable : {e}"))?;
    if !reponse.status().is_success() {
        return Err(format!("BCE : réponse {}", reponse.status()));
    }
    // Le fichier du jour fait quelques Kio.
    let corps = crate::ia::lire_corps(reponse, 4 * 1024 * 1024).await?;
    String::from_utf8(corps).map_err(msg)
}

/// Récupère les taux du jour si nécessaire (ou toujours avec `forcer`). Renvoie un message
/// pour l'interface, ou `None` s'il n'y avait rien à faire.
#[tauri::command]
pub async fn actualiser_taux_bce(
    etat: tauri::State<'_, Etat>,
    forcer: bool,
) -> Resultat<Option<String>> {
    let aujourd = aujourd_hui();
    let reference = etat.avec(|s| {
        let f = s.fichier()?;
        let utile = if forcer {
            !f.lecture_seule() && !f.devises_etrangeres().map_err(msg)?.is_empty()
        } else {
            f.taux_bce_a_recuperer(aujourd).map_err(msg)?
        };
        utile.then(|| f.devise_reference()).transpose().map_err(msg)
    })?;
    let Some(reference) = reference else {
        return Ok(None);
    };
    // Verrou relâché pendant le téléchargement : l'interface reste utilisable.
    let xml = telecharger().await?;
    let (date, taux) = taux_du_jour(&xml, reference).map_err(msg)?;
    let n = etat.avec(|s| {
        s.fichier_mut()?
            .enregistrer_taux_bce(date, &taux, aujourd)
            .map_err(msg)
    })?;
    Ok(Some(if n == 0 {
        format!("Taux BCE du {date} : déjà à jour.")
    } else if n == 1 {
        format!("Taux BCE du {date} : 1 taux ajouté.")
    } else {
        format!("Taux BCE du {date} : {n} taux ajoutés.")
    }))
}

#[derive(Debug, Serialize)]
pub struct EtatBce {
    pub actif: bool,
    pub dernier: Option<String>,
    pub devises: Vec<String>,
}

#[tauri::command(async)]
pub fn etat_taux_bce(etat: tauri::State<'_, Etat>) -> Resultat<EtatBce> {
    etat.avec(|s| {
        let f = s.fichier()?;
        Ok(EtatBce {
            actif: f.taux_bce_actifs().map_err(msg)?,
            dernier: f.derniers_taux_bce().map_err(msg)?,
            devises: f
                .devises_etrangeres()
                .map_err(msg)?
                .iter()
                .map(|d| d.code().to_owned())
                .collect(),
        })
    })
}

#[tauri::command(async)]
pub fn activer_taux_bce(etat: tauri::State<'_, Etat>, actif: bool) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.activer_taux_bce(actif).map_err(msg))
}

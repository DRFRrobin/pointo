//! Réglages de l'IA (2.1, F-57 à F-59) : fournisseur choisi (désactivée, LM Studio ou
//! Claude), mémorisé sur ce PC ; clé d'API Claude dans le gestionnaire d'identifiants de
//! Windows, jamais dans un fichier ; bouton « Tester la connexion ».

use std::path::PathBuf;

use pointo_ia::client::{
    lire_reponse_test, lire_reponse_ticket, requete_modeles_openai, requete_test, requete_ticket,
    RequeteHttp, ResultatTest,
};
use pointo_ia::{photo, verifier_coherence, ReglagesIa, TicketExtrait};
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
pub async fn tester_ia(reglages: ReglagesIa) -> Resultat<ResultatTest> {
    let cle = coffre::lire();
    let requete = requete_test(&reglages, cle.as_deref()).map_err(|e| e.to_string())?;
    let (mut statut, mut corps) = envoyer(requete, 15).await?;
    // Anciennes versions de LM Studio sans l'API native : on retombe sur /v1/models.
    if let (404, ReglagesIa::LmStudio { adresse, .. }) = (statut, &reglages) {
        (statut, corps) = envoyer(requete_modeles_openai(adresse), 15).await?;
    }
    lire_reponse_test(&reglages, statut, &corps).map_err(|e| e.to_string())
}

/// Un article lu, prêt à afficher.
#[derive(Debug, Serialize)]
pub struct ArticleDto {
    libelle: String,
    quantite: Option<u32>,
    prix: String,
    centimes: i64,
    categorie: Option<String>,
}

/// Résultat de la lecture d'un ticket (2.2) : champs extraits et alertes de cohérence.
#[derive(Debug, Serialize)]
pub struct LectureTicketDto {
    commercant: Option<String>,
    date: Option<String>,
    total: String,
    total_centimes: i64,
    devise: String,
    moyen_paiement: Option<String>,
    articles: Vec<ArticleDto>,
    /// Confiance par champ (commerçant, date, total), de 0 à 100.
    confiance: Vec<(String, u8)>,
    alertes: Vec<String>,
    /// Dimensions de l'image réellement envoyée, pour information.
    image: (u32, u32),
    duree_ms: u64,
}

fn vers_dto(t: &TicketExtrait, aujourd_hui: pointo_core::date::Date) -> LectureTicketDto {
    LectureTicketDto {
        commercant: t.commercant.clone(),
        date: t.date.map(|d| d.to_string()),
        total: t.total_ttc.formater(t.devise),
        total_centimes: t.total_ttc.en_centimes(),
        devise: t.devise.code().to_owned(),
        moyen_paiement: t.moyen_paiement.clone(),
        articles: t
            .articles
            .iter()
            .map(|a| ArticleDto {
                libelle: a.libelle.clone(),
                quantite: a.quantite,
                prix: a.prix.formater(t.devise),
                centimes: a.prix.en_centimes(),
                categorie: a.categorie_proposee.clone(),
            })
            .collect(),
        confiance: t.confiance.clone(),
        alertes: verifier_coherence(t, aujourd_hui)
            .iter()
            .map(|a| a.message(t.devise))
            .collect(),
        image: (0, 0),
        duree_ms: 0,
    }
}

/// Lit un ticket de caisse photographié avec l'IA réglée (2.2) : la photo est redressée,
/// contrastée et réduite sur le PC, puis envoyée ; rien n'est enregistré, l'IA propose.
#[tauri::command]
pub async fn lire_ticket(
    etat: tauri::State<'_, EtatIa>,
    comptes: tauri::State<'_, crate::session::Etat>,
    chemin: String,
) -> Resultat<LectureTicketDto> {
    let reglages = lire_reglages(etat.chemin.as_deref());
    // Les dernières corrections de l'utilisateur servent de modèles (F-61).
    let exemples = comptes
        .avec(|s| Ok(crate::ticket::exemples_dans(s.fichier()?, 5)))
        .unwrap_or_default();
    let octets = std::fs::read(&chemin).map_err(|e| format!("Lecture impossible : {e}"))?;
    let debut = std::time::Instant::now();
    let photo = tauri::async_runtime::spawn_blocking(move || photo::preparer(&octets))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let cle = coffre::lire();
    let requete = requete_ticket(&reglages, cle.as_deref(), &photo.jpeg, &exemples)
        .map_err(|e| e.to_string())?;
    let (statut, corps) = envoyer(requete, 120).await?;
    let ticket = lire_reponse_ticket(&reglages, statut, &corps).map_err(|e| e.to_string())?;
    let mut dto = vers_dto(&ticket, pointo_core::date::aujourd_hui());
    dto.image = (photo.largeur, photo.hauteur);
    dto.duree_ms = u64::try_from(debut.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(dto)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticket_lu_mis_en_forme_avec_alertes() {
        use pointo_core::{Devise, Montant};
        let d = |j| pointo_core::date::nouvelle(2026, 11, j).unwrap();
        let t = TicketExtrait {
            commercant: Some("Primeur du coin".into()),
            date: Some(d(28)),
            total_ttc: Montant::centimes(1_250),
            devise: Devise::EUR,
            moyen_paiement: Some("CB".into()),
            articles: vec![pointo_ia::ArticleExtrait {
                libelle: "Pommes".into(),
                quantite: Some(2),
                prix: Montant::centimes(1_000),
                categorie_proposee: Some("Alimentation".into()),
            }],
            confiance: vec![("total".into(), 90)],
        };
        let dto = vers_dto(&t, d(29));
        assert_eq!(dto.total_centimes, 1_250);
        assert_eq!(dto.date.as_deref(), Some("2026-11-28"));
        assert_eq!(dto.articles[0].centimes, 1_000);
        assert_eq!(dto.alertes.len(), 1);
        assert!(
            dto.alertes[0].contains("somme des articles"),
            "{:?}",
            dto.alertes
        );
    }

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

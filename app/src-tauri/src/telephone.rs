//! Envoi de photos de tickets depuis un téléphone (QR code ou code à taper).
//!
//! Pointo tire un code ; la fenêtre (`lib/telephone.svelte.js`) s'enregistre auprès du service
//! de mise en relation PeerJS sous l'identifiant dérivé du code et accepte les liaisons WebRTC
//! de la page du téléphone. Chaque photo reçue, chiffrée par le téléphone, est passée ici :
//! `pointo-telephone` la déchiffre et la vérifie, puis la range dans la file des tickets reçus
//! (`tickets-recus` dans le dossier de données). Le registre la propose ensuite à la
//! validation, comme une photo choisie sur le PC. La clé ne quitte jamais Rust.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use pointo_telephone::{file, Session, DUREE_SECONDES, PHOTOS_MAX};
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};

use crate::session::Resultat;

struct EnCours {
    session: Session,
    expire: i64,
    recues: u32,
    refusees: u32,
}

/// File des tickets reçus et session en cours.
pub struct EtatTelephone {
    dossier: Option<PathBuf>,
    en_cours: Mutex<Option<EnCours>>,
}

impl EtatTelephone {
    pub fn nouveau(donnees: Option<&Path>) -> Self {
        EtatTelephone {
            dossier: donnees.map(|d| d.join("tickets-recus")),
            en_cours: Mutex::new(None),
        }
    }

    fn dossier(&self) -> Resultat<&Path> {
        self.dossier
            .as_deref()
            .ok_or_else(|| "Dossier de données de Pointo introuvable.".to_owned())
    }
}

/// Ce que montre la fenêtre « Envoyer depuis le téléphone ».
#[derive(Debug, Serialize)]
pub struct VueTelephone {
    en_marche: bool,
    code: Option<String>,
    url: Option<String>,
    qr: Option<String>,
    /// Identifiant de mise en relation (PeerJS) sous lequel la fenêtre attend le téléphone.
    pair: Option<String>,
    restant_s: i64,
    recues: u32,
    refusees: u32,
    photos_max: u32,
    /// Photos reçues qui attendent d'être validées (chemins).
    en_attente: Vec<String>,
}

fn maintenant() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn active(e: &EnCours) -> bool {
    maintenant() < e.expire && e.recues < PHOTOS_MAX
}

fn vue(etat: &EtatTelephone) -> VueTelephone {
    let en_attente = etat
        .dossier
        .as_deref()
        .map(file::en_attente)
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.display().to_string())
        .collect();
    let garde = etat.en_cours.lock().ok();
    let en_cours = garde.as_ref().and_then(|g| g.as_ref());
    let ouverte = en_cours.filter(|e| active(e));
    VueTelephone {
        en_marche: ouverte.is_some(),
        code: ouverte.map(|e| e.session.code_affiche()),
        url: ouverte.map(|e| e.session.url_telephone()),
        qr: ouverte.and_then(|e| pointo_telephone::qr::svg(&e.session.url_telephone())),
        pair: ouverte.map(|e| e.session.id_pair().to_owned()),
        restant_s: ouverte.map_or(0, |e| (e.expire - maintenant()).max(0)),
        recues: en_cours.map_or(0, |e| e.recues),
        refusees: en_cours.map_or(0, |e| e.refusees),
        photos_max: PHOTOS_MAX,
        en_attente,
    }
}

/// Nouveau code et nouvelle session (l'éventuelle session en cours ne sert plus).
#[tauri::command]
pub fn demarrer_envoi_telephone(etat: tauri::State<'_, EtatTelephone>) -> Resultat<VueTelephone> {
    std::fs::create_dir_all(etat.dossier()?).map_err(|e| e.to_string())?;
    let session = Session::nouvelle(pointo_telephone::PAGE_DEFAUT).map_err(|e| e.to_string())?;
    if let Ok(mut place) = etat.en_cours.lock() {
        *place = Some(EnCours {
            session,
            expire: maintenant() + DUREE_SECONDES as i64,
            recues: 0,
            refusees: 0,
        });
    }
    Ok(vue(&etat))
}

#[tauri::command]
pub fn etat_envoi_telephone(etat: tauri::State<'_, EtatTelephone>) -> VueTelephone {
    vue(&etat)
}

/// Arrête la réception : le code ne sert plus.
#[tauri::command]
pub fn arreter_envoi_telephone(etat: tauri::State<'_, EtatTelephone>) -> VueTelephone {
    if let Ok(mut place) = etat.en_cours.lock() {
        *place = None;
    }
    vue(&etat)
}

/// Photo chiffrée reçue du téléphone (corps brut de l'appel) : déchiffrée, vérifiée et rangée
/// dans la file. Renvoie le chemin de la photo, ou la raison du refus (montrée au téléphone).
pub fn recevoir_dans(etat: &EtatTelephone, octets: &[u8]) -> Resultat<String> {
    let dossier = etat.dossier()?.to_path_buf();
    let session = {
        let garde = etat.en_cours.lock().map_err(|e| e.to_string())?;
        match garde.as_ref() {
            Some(e) if active(e) => e.session.clone(),
            _ => return Err("La réception est arrêtée dans Pointo.".into()),
        }
    };
    let resultat = session.recevoir(octets, &dossier);
    if let Ok(mut garde) = etat.en_cours.lock() {
        if let Some(e) = garde
            .as_mut()
            .filter(|e| e.session.id_pair() == session.id_pair())
        {
            match resultat {
                Ok(_) => e.recues += 1,
                Err(_) => e.refusees += 1,
            }
        }
    }
    resultat
        .map(|p| p.display().to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn recevoir_photo_telephone(
    etat: tauri::State<'_, EtatTelephone>,
    requete: Request<'_>,
) -> Resultat<String> {
    let InvokeBody::Raw(octets) = requete.body() else {
        return Err("Photo attendue en octets.".into());
    };
    recevoir_dans(&etat, octets)
}

/// Retire une photo de la file une fois validée (elle est désormais jointe à l'opération) ou
/// écartée par l'utilisateur.
#[tauri::command]
pub fn retirer_photo_telephone(
    etat: tauri::State<'_, EtatTelephone>,
    chemin: String,
) -> Resultat<()> {
    file::retirer(etat.dossier()?, Path::new(&chemin)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg() -> Vec<u8> {
        let mut octets = Vec::new();
        image::RgbImage::from_pixel(200, 400, image::Rgb([240, 240, 230]))
            .write_to(
                &mut std::io::Cursor::new(&mut octets),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        octets
    }

    fn ouvrir(etat: &EtatTelephone, code: &str) -> Session {
        let session = Session::avec_code(pointo_telephone::PAGE_DEFAUT, code).unwrap();
        *etat.en_cours.lock().unwrap() = Some(EnCours {
            session: session.clone(),
            expire: maintenant() + 600,
            recues: 0,
            refusees: 0,
        });
        session
    }

    #[test]
    fn sans_session_la_file_reste_visible() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        let v = vue(&etat);
        assert!(!v.en_marche && v.code.is_none() && v.qr.is_none() && v.pair.is_none());
        assert!(v.en_attente.is_empty());
        std::fs::create_dir_all(d.path().join("tickets-recus")).unwrap();
        std::fs::write(d.path().join("tickets-recus/ticket-telephone-1.jpg"), b"x").unwrap();
        assert_eq!(vue(&etat).en_attente.len(), 1);
    }

    #[test]
    fn session_affichee_puis_arretee() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        let session = ouvrir(&etat, "K7QM2XPA9FDTH4NC");
        let v = vue(&etat);
        assert!(v.en_marche);
        assert_eq!(v.code.as_deref(), Some("K7QM-2XPA-9FDT-H4NC"));
        assert_eq!(v.pair.as_deref(), Some(session.id_pair()));
        assert!(v.qr.unwrap().starts_with("<svg"));
        assert!(v.restant_s > 590 && v.restant_s <= 600);
        *etat.en_cours.lock().unwrap() = None;
        assert!(!vue(&etat).en_marche);
    }

    #[test]
    fn photo_du_telephone_rangee_et_comptee() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        ouvrir(&etat, "K7QM2XPA9FDTH4NC");
        // Le téléphone chiffre avec la clé dérivée du code ; ici, on la refait de même.
        let (cle, _) = pointo_telephone::chiffrement::deriver("K7QM2XPA9FDTH4NC");
        let chiffree = pointo_telephone::chiffrement::chiffrer(&cle, &jpeg()).unwrap();
        let chemin = recevoir_dans(&etat, &chiffree).unwrap();
        assert!(Path::new(&chemin).exists());
        // Une photo chiffrée avec un autre code est refusée et comptée.
        let (autre, _) = pointo_telephone::chiffrement::deriver("0000000000000000");
        let etrangere = pointo_telephone::chiffrement::chiffrer(&autre, &jpeg()).unwrap();
        assert!(recevoir_dans(&etat, &etrangere).is_err());
        let v = vue(&etat);
        assert_eq!((v.recues, v.refusees, v.en_attente.len()), (1, 1, 1));
    }

    #[test]
    fn rien_n_entre_une_fois_arretee_ou_expiree() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        let (cle, _) = pointo_telephone::chiffrement::deriver("K7QM2XPA9FDTH4NC");
        let chiffree = pointo_telephone::chiffrement::chiffrer(&cle, &jpeg()).unwrap();
        assert!(recevoir_dans(&etat, &chiffree).is_err());
        ouvrir(&etat, "K7QM2XPA9FDTH4NC");
        etat.en_cours.lock().unwrap().as_mut().unwrap().expire = maintenant() - 1;
        assert!(recevoir_dans(&etat, &chiffree).is_err());
        assert!(vue(&etat).en_attente.is_empty());
    }
}

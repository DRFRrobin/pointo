//! Envoi de photos de tickets depuis un téléphone (QR code ou code à taper).
//!
//! Pointo tire un code ; la fenêtre (`lib/telephone.svelte.js`) s'enregistre auprès du service
//! de mise en relation PeerJS sous l'identifiant dérivé du code et accepte les liaisons WebRTC
//! de la page du téléphone. Chaque photo reçue, chiffrée par le téléphone, est passée ici avec
//! son identifiant : `pointo-telephone` la déchiffre et la vérifie, puis la range dans la file
//! des tickets reçus (`tickets-recus` dans le dossier de données). Le registre la propose
//! ensuite à la validation, comme une photo choisie sur le PC.
//!
//! Fiabilité : une photo déjà rangée (même identifiant, renvoyée après une coupure) n'est pas
//! rangée deux fois ; la session (code, durée, photos déjà reçues) est gardée dans
//! `telephone-session.json`, si bien qu'un redémarrage de Pointo ne coupe pas l'envoi : le
//! téléphone se relie de lui-même avec le même code.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use pointo_telephone::{file, Session, DUREE_SECONDES, PHOTOS_MAX};
use serde::{Deserialize, Serialize};
use tauri::ipc::{InvokeBody, Request};

use crate::session::Resultat;

/// Identifiants de photos déjà rangées gardés pour reconnaître un renvoi.
const DEJA_MAX: usize = 1_000;

/// Session en cours, telle qu'elle est gardée sur le disque.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Sauvegarde {
    code: String,
    expire: i64,
    recues: u32,
    refusees: u32,
    /// Identifiant de chaque photo déjà rangée, et son chemin.
    deja: Vec<(String, String)>,
}

struct EnCours {
    session: Session,
    etat: Sauvegarde,
}

/// File des tickets reçus et session en cours.
pub struct EtatTelephone {
    dossier: Option<PathBuf>,
    /// Photos envoyées vers l'assistant, sorties de la file (`tickets-assistant`).
    dossier_assistant: Option<PathBuf>,
    fichier_session: Option<PathBuf>,
    en_cours: Mutex<Option<EnCours>>,
}

fn maintenant() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl EtatTelephone {
    pub fn nouveau(donnees: Option<&Path>) -> Self {
        let fichier_session = donnees.map(|d| d.join("telephone-session.json"));
        // Session encore ouverte avant un redémarrage de Pointo : elle reprend.
        let en_cours = fichier_session
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| serde_json::from_str::<Sauvegarde>(&t).ok())
            .filter(|s| s.expire > maintenant())
            .and_then(|etat| {
                let session = Session::avec_code(pointo_telephone::PAGE_DEFAUT, &etat.code).ok()?;
                Some(EnCours { session, etat })
            });
        EtatTelephone {
            dossier: donnees.map(|d| d.join("tickets-recus")),
            dossier_assistant: donnees.map(|d| d.join("tickets-assistant")),
            fichier_session,
            en_cours: Mutex::new(en_cours),
        }
    }

    fn dossier(&self) -> Resultat<&Path> {
        self.dossier
            .as_deref()
            .ok_or_else(|| "Dossier de données de Pointo introuvable.".to_owned())
    }

    /// Garde la session sur le disque (ou l'efface). Sans effet si le dossier manque.
    fn enregistrer(&self, en_cours: Option<&EnCours>) {
        let Some(f) = &self.fichier_session else {
            return;
        };
        match en_cours {
            Some(e) => {
                if let Ok(texte) = serde_json::to_string(&e.etat) {
                    let _ = std::fs::write(f, texte);
                }
            }
            None => {
                let _ = std::fs::remove_file(f);
            }
        }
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

fn active(e: &EnCours) -> bool {
    maintenant() < e.etat.expire && e.etat.recues < PHOTOS_MAX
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
        restant_s: ouverte.map_or(0, |e| (e.etat.expire - maintenant()).max(0)),
        recues: en_cours.map_or(0, |e| e.etat.recues),
        refusees: en_cours.map_or(0, |e| e.etat.refusees),
        photos_max: PHOTOS_MAX,
        en_attente,
    }
}

pub fn demarrer_dans(etat: &EtatTelephone) -> Resultat<VueTelephone> {
    std::fs::create_dir_all(etat.dossier()?).map_err(|e| e.to_string())?;
    let session = Session::nouvelle(pointo_telephone::PAGE_DEFAUT).map_err(|e| e.to_string())?;
    let nouvelle = EnCours {
        etat: Sauvegarde {
            code: session.code().to_owned(),
            expire: maintenant() + DUREE_SECONDES as i64,
            ..Sauvegarde::default()
        },
        session,
    };
    etat.enregistrer(Some(&nouvelle));
    if let Ok(mut place) = etat.en_cours.lock() {
        *place = Some(nouvelle);
    }
    Ok(vue(etat))
}

/// Nouveau code et nouvelle session (l'éventuelle session en cours ne sert plus).
#[tauri::command(async)]
pub fn demarrer_envoi_telephone(etat: tauri::State<'_, EtatTelephone>) -> Resultat<VueTelephone> {
    demarrer_dans(&etat)
}

#[tauri::command(async)]
pub fn etat_envoi_telephone(etat: tauri::State<'_, EtatTelephone>) -> VueTelephone {
    vue(&etat)
}

/// Arrête la réception : le code ne sert plus.
#[tauri::command(async)]
pub fn arreter_envoi_telephone(etat: tauri::State<'_, EtatTelephone>) -> VueTelephone {
    if let Ok(mut place) = etat.en_cours.lock() {
        *place = None;
    }
    etat.enregistrer(None);
    vue(&etat)
}

/// Photo chiffrée reçue du téléphone : déchiffrée, vérifiée et rangée dans la file. Renvoie le
/// chemin de la photo, ou la raison du refus (montrée au téléphone). Une photo déjà rangée sous
/// le même identifiant (renvoyée après une coupure) n'est pas rangée une seconde fois.
pub fn recevoir_dans(etat: &EtatTelephone, id: &str, octets: &[u8]) -> Resultat<String> {
    let dossier = etat.dossier()?.to_path_buf();
    let session = {
        let garde = etat.en_cours.lock().map_err(|e| e.to_string())?;
        match garde.as_ref() {
            Some(e) if active(e) => {
                if let Some((_, chemin)) = e.etat.deja.iter().find(|(i, _)| i == id) {
                    return Ok(chemin.clone());
                }
                e.session.clone()
            }
            _ => return Err("La réception est arrêtée dans Pointo.".into()),
        }
    };
    let resultat = session
        .recevoir(octets, &dossier)
        .map(|p| p.display().to_string())
        .map_err(|e| e.to_string());
    if let Ok(mut garde) = etat.en_cours.lock() {
        if let Some(e) = garde
            .as_mut()
            .filter(|e| e.session.id_pair() == session.id_pair())
        {
            match &resultat {
                Ok(chemin) => {
                    e.etat.recues += 1;
                    e.etat.deja.push((id.to_owned(), chemin.clone()));
                    if e.etat.deja.len() > DEJA_MAX {
                        e.etat.deja.remove(0);
                    }
                }
                Err(_) => e.etat.refusees += 1,
            }
            etat.enregistrer(Some(e));
        }
    }
    resultat
}

/// Identifiant de photo valide (128 bits en hexadécimal, tiré par le téléphone).
fn identifiant_valide(id: &str) -> bool {
    (16..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Octets de la photo dans le corps de l'appel. D'ordinaire, le corps est brut ; mais si la
/// fenêtre a dû se rabattre sur l'autre canal de Tauri (`postMessage`, quand le protocole `ipc:`
/// est bloqué), le même `Uint8Array` arrive en tableau JSON de nombres : on l'accepte aussi,
/// plutôt que de refuser toutes les photos.
fn octets_du_corps(corps: &InvokeBody) -> Resultat<std::borrow::Cow<'_, [u8]>> {
    match corps {
        InvokeBody::Raw(octets) => Ok(std::borrow::Cow::Borrowed(octets)),
        InvokeBody::Json(serde_json::Value::Array(valeurs))
            if !valeurs.is_empty() && valeurs.len() as u64 <= pointo_telephone::TAILLE_MAX =>
        {
            valeurs
                .iter()
                .map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok()))
                .collect::<Option<Vec<u8>>>()
                .map(std::borrow::Cow::Owned)
                .ok_or_else(|| "Photo attendue en octets.".into())
        }
        _ => Err("Photo attendue en octets.".into()),
    }
}

/// Corps : la photo chiffrée ; en-tête `x-photo` : son identifiant.
#[tauri::command]
pub async fn recevoir_photo_telephone(
    etat: tauri::State<'_, EtatTelephone>,
    requete: Request<'_>,
) -> Resultat<String> {
    let octets = octets_du_corps(requete.body())?;
    let id = requete
        .headers()
        .get("x-photo")
        .and_then(|v| v.to_str().ok())
        .filter(|id| identifiant_valide(id))
        .ok_or("Identifiant de photo manquant.")?;
    recevoir_dans(&etat, id, &octets)
}

/// Retire une photo de la file une fois validée (elle est désormais jointe à l'opération) ou
/// écartée par l'utilisateur.
#[tauri::command(async)]
pub fn retirer_photo_telephone(
    etat: tauri::State<'_, EtatTelephone>,
    chemin: String,
) -> Resultat<()> {
    file::retirer(etat.dossier()?, Path::new(&chemin)).map_err(|e| e.to_string())
}

/// Les photos sorties vers l'assistant sont gardées ce temps-là, pour les modifications
/// proposées plus tard dans la même discussion.
const GARDE_ASSISTANT: std::time::Duration = std::time::Duration::from_secs(90 * 24 * 3600);

/// Photo reçue pendant que la discussion avec l'IA attendait le téléphone : elle quitte la file
/// du registre et devient le ticket joint à la discussion. Renvoie son nouveau chemin.
pub fn prendre_dans(etat: &EtatTelephone, chemin: &str) -> Resultat<String> {
    let vers = etat
        .dossier_assistant
        .as_deref()
        .ok_or("Dossier de données introuvable.")?;
    file::nettoyer(vers, GARDE_ASSISTANT);
    file::sortir(etat.dossier()?, Path::new(chemin), vers)
        .map(|p| p.display().to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn prendre_photo_telephone(
    etat: tauri::State<'_, EtatTelephone>,
    chemin: String,
) -> Resultat<String> {
    prendre_dans(&etat, &chemin)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";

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

    fn chiffree(code: &str) -> Vec<u8> {
        // Le téléphone chiffre avec la clé dérivée du code ; ici, on la refait de même.
        let (cle, _) = pointo_telephone::chiffrement::deriver(code);
        pointo_telephone::chiffrement::chiffrer(&cle, &jpeg()).unwrap()
    }

    fn ouvrir(etat: &EtatTelephone, code: &str) -> Session {
        let session = Session::avec_code(pointo_telephone::PAGE_DEFAUT, code).unwrap();
        let e = EnCours {
            session: session.clone(),
            etat: Sauvegarde {
                code: code.into(),
                expire: maintenant() + 600,
                ..Sauvegarde::default()
            },
        };
        etat.enregistrer(Some(&e));
        *etat.en_cours.lock().unwrap() = Some(e);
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
        etat.enregistrer(None);
        assert!(!vue(&etat).en_marche);
        assert!(!EtatTelephone::nouveau(Some(d.path()))
            .en_cours
            .lock()
            .unwrap()
            .is_some());
    }

    #[test]
    fn photo_rangee_une_seule_fois_meme_renvoyee() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        ouvrir(&etat, "K7QM2XPA9FDTH4NC");
        let photo = chiffree("K7QM2XPA9FDTH4NC");
        let chemin = recevoir_dans(&etat, ID, &photo).unwrap();
        assert!(Path::new(&chemin).exists());
        // Renvoyée après une coupure (l'accusé s'était perdu) : même chemin, pas de doublon.
        assert_eq!(recevoir_dans(&etat, ID, &photo).unwrap(), chemin);
        // Une photo chiffrée avec un autre code est refusée et comptée.
        assert!(recevoir_dans(
            &etat,
            "ffffffffffffffffffffffffffffffff",
            &chiffree("0000000000000000")
        )
        .is_err());
        let v = vue(&etat);
        assert_eq!((v.recues, v.refusees, v.en_attente.len()), (1, 1, 1));
    }

    #[test]
    fn photo_prise_par_l_assistant_quitte_la_file() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        ouvrir(&etat, "K7QM2XPA9FDTH4NC");
        let chemin = recevoir_dans(&etat, ID, &chiffree("K7QM2XPA9FDTH4NC")).unwrap();
        let prise = prendre_dans(&etat, &chemin).unwrap();
        assert!(Path::new(&prise).starts_with(d.path().join("tickets-assistant")));
        assert!(Path::new(&prise).exists() && !Path::new(&chemin).exists());
        assert!(vue(&etat).en_attente.is_empty());
        // Renvoi de la même photo après une coupure : déjà prise, rien à reprendre.
        assert_eq!(
            recevoir_dans(&etat, ID, &chiffree("K7QM2XPA9FDTH4NC")).unwrap(),
            chemin
        );
        assert!(prendre_dans(&etat, &chemin).is_err());
        assert!(prendre_dans(&etat, &prise).is_err());
    }

    #[test]
    fn session_reprise_apres_redemarrage() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        let session = ouvrir(&etat, "K7QM2XPA9FDTH4NC");
        let photo = chiffree("K7QM2XPA9FDTH4NC");
        let chemin = recevoir_dans(&etat, ID, &photo).unwrap();
        drop(etat);
        // Pointo relancé : même code, même identifiant de mise en relation, renvois reconnus.
        let relance = EtatTelephone::nouveau(Some(d.path()));
        let v = vue(&relance);
        assert!(v.en_marche);
        assert_eq!(v.pair.as_deref(), Some(session.id_pair()));
        assert_eq!(v.recues, 1);
        assert_eq!(recevoir_dans(&relance, ID, &photo).unwrap(), chemin);
        assert_eq!(vue(&relance).en_attente.len(), 1);
    }

    #[test]
    fn rien_n_entre_une_fois_arretee_ou_expiree() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        let photo = chiffree("K7QM2XPA9FDTH4NC");
        assert!(recevoir_dans(&etat, ID, &photo).is_err());
        ouvrir(&etat, "K7QM2XPA9FDTH4NC");
        etat.en_cours.lock().unwrap().as_mut().unwrap().etat.expire = maintenant() - 1;
        assert!(recevoir_dans(&etat, ID, &photo).is_err());
        assert!(vue(&etat).en_attente.is_empty());
        // Une session expirée n'est pas reprise au redémarrage.
        etat.enregistrer(etat.en_cours.lock().unwrap().as_ref());
        assert!(!vue(&EtatTelephone::nouveau(Some(d.path()))).en_marche);
    }

    #[test]
    fn corps_brut_ou_tableau_json() {
        // Canal ordinaire : octets bruts, pris tels quels.
        let brut = InvokeBody::Raw(vec![1, 2, 255]);
        assert_eq!(&*octets_du_corps(&brut).unwrap(), &[1, 2, 255]);
        // Canal de secours (postMessage) : le Uint8Array arrive en tableau JSON.
        let json = InvokeBody::Json(serde_json::json!([1, 2, 255]));
        assert_eq!(&*octets_du_corps(&json).unwrap(), &[1, 2, 255]);
        // Tout le reste est refusé.
        for v in [
            serde_json::json!([]),
            serde_json::json!([256]),
            serde_json::json!([-1]),
            serde_json::json!([1.5]),
            serde_json::json!(["1"]),
            serde_json::json!({ "octets": [1] }),
            serde_json::json!(null),
        ] {
            assert!(octets_du_corps(&InvokeBody::Json(v)).is_err());
        }
    }

    /// Photo d'origine d'environ 24 Mo (PNG de bruit, incompressible), chiffrée comme sur le
    /// téléphone, passée par le canal de secours : déchiffrée, vérifiée et rangée.
    #[test]
    fn grosse_photo_par_le_canal_de_secours() {
        let mut graine: u32 = 0x1234_5678;
        let image = image::RgbImage::from_fn(2_800, 2_800, |_, _| {
            let mut p = [0u8; 3];
            for o in &mut p {
                graine ^= graine << 13;
                graine ^= graine >> 17;
                graine ^= graine << 5;
                *o = graine as u8;
            }
            image::Rgb(p)
        });
        let mut png = Vec::new();
        image
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        assert!(png.len() > 22 * 1024 * 1024);
        let code = "K7QM2XPA9FDTH4NC";
        let (cle, _) = pointo_telephone::chiffrement::deriver(code);
        let photo = pointo_telephone::chiffrement::chiffrer(&cle, &png).unwrap();
        assert!(photo.len() as u64 <= pointo_telephone::TAILLE_MAX);
        let json = InvokeBody::Json(serde_json::Value::Array(
            photo.iter().map(|&o| o.into()).collect(),
        ));
        let octets = octets_du_corps(&json).unwrap();
        assert_eq!(&*octets, &photo[..]);
        let d = tempfile::tempdir().unwrap();
        let etat = EtatTelephone::nouveau(Some(d.path()));
        ouvrir(&etat, code);
        let chemin = recevoir_dans(&etat, ID, &octets).unwrap();
        assert_eq!(std::fs::read(chemin).unwrap(), png);
    }

    #[test]
    fn identifiants_de_photo() {
        assert!(identifiant_valide(ID));
        assert!(!identifiant_valide("court"));
        assert!(!identifiant_valide("../../../../etc/passwd/xxxxxxxxx"));
    }
}

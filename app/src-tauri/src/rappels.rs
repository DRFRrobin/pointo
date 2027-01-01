//! Rappels d'échéances dans Windows. Les notifications sont **confiées à Windows à l'avance**
//! (notifications programmées) : elles apparaissent à l'heure choisie même si Pointo est fermé.
//! Windows abandonne un rappel si le PC est éteint à l'heure prévue (marge de 5 minutes).
//!
//! L'interface compose les textes (`lib/rappels.js`, dans la langue choisie) et redonne la liste
//! entière à chaque changement ; ce module remplace alors les rappels du même fichier. Chaque
//! fichier de comptes a son groupe : ouvrir un deuxième fichier n'efface pas les rappels du premier.

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::session::Resultat;

/// Rappels programmés au plus par fichier (Windows en accepte 4 096 par application).
const MAX_RAPPELS: usize = 100;

/// Un rappel composé par l'interface : toutes les échéances d'un même jour.
#[derive(Debug, Deserialize)]
pub struct RappelDto {
    /// Date de l'échéance (AAAA-MM-JJ).
    pub date: String,
    pub titre: String,
    pub corps: String,
}

/// Rappel prêt à être confié à Windows.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub struct Programme {
    pub etiquette: String,
    /// Heure d'apparition, en secondes Unix.
    pub instant: i64,
    pub xml: String,
}

/// Groupe des rappels d'un fichier : une empreinte, jamais le chemin en clair.
pub fn groupe(chemin: &str) -> String {
    Sha256::digest(chemin.to_lowercase().as_bytes())
        .iter()
        .take(8)
        .map(|o| format!("{o:02x}"))
        .collect()
}

/// Texte placé dans le XML d'une notification (les caractères de contrôle y sont interdits).
fn echapper(texte: &str) -> String {
    let mut r = String::with_capacity(texte.len());
    for c in texte.chars() {
        match c {
            '&' => r.push_str("&amp;"),
            '<' => r.push_str("&lt;"),
            '>' => r.push_str("&gt;"),
            '"' => r.push_str("&quot;"),
            '\'' => r.push_str("&apos;"),
            '\n' => r.push('\n'),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => r.push(c),
        }
    }
    r
}

/// Adresse `file:` du fichier de comptes, ouverte par un clic sur le rappel. Seulement sur un
/// lecteur du PC (`C:\…`) : un chemin réseau ne part jamais dans une adresse.
fn adresse_fichier(chemin: &str) -> Option<String> {
    let o = chemin.as_bytes();
    if !(o.len() > 3 && o[0].is_ascii_alphabetic() && o[1] == b':' && o[2] == b'\\') {
        return None;
    }
    let mut r = String::from("file:///");
    for &b in o {
        match b {
            b'\\' => r.push('/'),
            b':' | b'/' | b'-' | b'_' | b'.' => r.push(char::from(b)),
            b if b.is_ascii_alphanumeric() => r.push(char::from(b)),
            b => r.push_str(&format!("%{b:02X}")),
        }
    }
    Some(r)
}

pub fn xml(titre: &str, corps: &str, chemin: Option<&str>) -> String {
    let clic = chemin
        .and_then(adresse_fichier)
        .map(|a| format!(" activationType=\"protocol\" launch=\"{}\"", echapper(&a)))
        .unwrap_or_default();
    format!(
        "<toast{clic}><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        echapper(titre),
        echapper(corps)
    )
}

/// Rappels à programmer : `jours` avant chaque échéance, à `heure` (heure du PC). Ceux dont
/// l'heure est passée sont laissés : Pointo est ouvert, ses échéances sont déjà à l'écran.
pub fn preparer(
    rappels: &[RappelDto],
    jours: i64,
    heure: i8,
    chemin: &str,
    maintenant: i64,
    fuseau: &jiff::tz::TimeZone,
) -> Resultat<Vec<Programme>> {
    let jours = jours.clamp(0, 30);
    let heure = heure.clamp(0, 23);
    let mut res = Vec::new();
    for r in rappels {
        let date: jiff::civil::Date = r
            .date
            .parse()
            .map_err(|_| format!("Date d'échéance invalide : « {} ».", r.date))?;
        let Ok(jour) = date.checked_sub(jiff::Span::new().days(jours)) else {
            continue;
        };
        let Ok(quand) = fuseau.to_timestamp(jour.at(heure, 0, 0, 0)) else {
            continue;
        };
        let instant = quand.as_second();
        // Une minute de marge : Windows refuse une heure déjà passée.
        if instant <= maintenant + 60 {
            continue;
        }
        res.push(Programme {
            etiquette: r.date.clone(),
            instant,
            xml: xml(&r.titre, &r.corps, Some(chemin)),
        });
    }
    res.sort_by_key(|p| p.instant);
    res.truncate(MAX_RAPPELS);
    Ok(res)
}

/// Remplace les rappels du fichier `chemin`. `actif` à faux : retire tous ceux de Pointo, quel
/// que soit le fichier. Renvoie le nombre de rappels programmés.
#[tauri::command(async)]
pub fn planifier_rappels(
    actif: bool,
    chemin: Option<String>,
    jours: i64,
    heure: i8,
    rappels: Vec<RappelDto>,
) -> Resultat<usize> {
    if !actif {
        return systeme::remplacer(None, &[]).map(|()| 0);
    }
    let Some(chemin) = chemin else { return Ok(0) };
    let prets = preparer(
        &rappels,
        jours,
        heure,
        &chemin,
        jiff::Timestamp::now().as_second(),
        &jiff::tz::TimeZone::system(),
    )?;
    systeme::remplacer(Some(&groupe(&chemin)), &prets).map(|()| prets.len())
}

/// Windows laisse-t-il Pointo afficher des notifications ?
#[tauri::command(async)]
pub fn rappels_autorises() -> bool {
    systeme::autorises()
}

/// Bouton « Essayer » des Paramètres : une notification tout de suite.
#[tauri::command(async)]
pub fn essayer_rappel(titre: String, corps: String) -> Resultat<()> {
    systeme::afficher(&xml(&titre, &corps, None))
}

#[cfg(windows)]
mod systeme {
    use std::sync::Mutex;

    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::DateTime;
    use windows::UI::Notifications::{
        NotificationSetting, ScheduledToastNotification, ToastNotification,
        ToastNotificationManager, ToastNotifier,
    };
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    use super::Programme;
    use crate::session::Resultat;

    /// Identifiant de l'application pour Windows : celui du raccourci posé par l'installateur
    /// (`identifier` de tauri.conf.json).
    const IDENTIFIANT: &str = "fr.pointo.app";
    /// Secondes entre 1601 (origine des dates de Windows) et 1970.
    const DEPUIS_1601: i64 = 11_644_473_600;

    /// Un seul remplacement à la fois : deux à la suite laisseraient des doublons.
    static VERROU: Mutex<()> = Mutex::new(());

    fn erreur(e: windows::core::Error) -> String {
        format!("Windows a refusé la notification : {}", e.message())
    }

    /// Sans nom déclaré, Windows n'affiche rien pour la version portable (pas de raccourci).
    fn declarer() {
        if let Ok((cle, _)) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(format!(r"Software\Classes\AppUserModelId\{IDENTIFIANT}"))
        {
            let _ = cle.set_value("DisplayName", &"Pointo");
        }
    }

    fn notifieur() -> Resultat<ToastNotifier> {
        declarer();
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(IDENTIFIANT))
            .map_err(erreur)
    }

    fn document(xml: &str) -> windows::core::Result<XmlDocument> {
        let d = XmlDocument::new()?;
        d.LoadXml(&HSTRING::from(xml))?;
        Ok(d)
    }

    fn programmer(n: &ToastNotifier, groupe: &str, p: &Programme) -> windows::core::Result<()> {
        let t = ScheduledToastNotification::CreateScheduledToastNotification(
            &document(&p.xml)?,
            DateTime {
                UniversalTime: (p.instant + DEPUIS_1601) * 10_000_000,
            },
        )?;
        t.SetTag(&HSTRING::from(&p.etiquette))?;
        t.SetGroup(&HSTRING::from(groupe))?;
        n.AddToSchedule(&t)
    }

    pub fn remplacer(groupe: Option<&str>, rappels: &[Programme]) -> Resultat<()> {
        let _garde = VERROU.lock().map_err(|e| e.to_string())?;
        let n = notifieur()?;
        let anciens = n.GetScheduledToastNotifications().map_err(erreur)?;
        // Copie d'abord : la liste ne doit pas changer pendant qu'on la parcourt.
        let anciens: Vec<ScheduledToastNotification> = anciens.into_iter().collect();
        for a in anciens {
            let du_fichier = match groupe {
                None => true,
                Some(g) => a.Group().is_ok_and(|x| x == g),
            };
            if du_fichier {
                n.RemoveFromSchedule(&a).map_err(erreur)?;
            }
        }
        if let Some(g) = groupe {
            for p in rappels {
                programmer(&n, g, p).map_err(erreur)?;
            }
        }
        Ok(())
    }

    /// Dans le doute (réglage illisible avant la première notification), on ne dit pas « bloqué ».
    pub fn autorises() -> bool {
        notifieur()
            .ok()
            .and_then(|n| n.Setting().ok())
            .is_none_or(|s| s == NotificationSetting::Enabled)
    }

    pub fn afficher(xml: &str) -> Resultat<()> {
        let n = notifieur()?;
        let t = ToastNotification::CreateToastNotification(&document(xml).map_err(erreur)?)
            .map_err(erreur)?;
        n.Show(&t).map_err(erreur)
    }
}

/// Hors de Windows (tests, développement) : rien à programmer.
#[cfg(not(windows))]
mod systeme {
    use super::Programme;
    use crate::session::Resultat;

    pub fn remplacer(_groupe: Option<&str>, _rappels: &[Programme]) -> Resultat<()> {
        Ok(())
    }

    pub fn autorises() -> bool {
        true
    }

    pub fn afficher(_xml: &str) -> Resultat<()> {
        Err("Les notifications demandent Windows.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rappel(date: &str) -> RappelDto {
        RappelDto {
            date: date.into(),
            titre: "Échéance demain".into(),
            corps: "EDF & fils : -68,00 €".into(),
        }
    }

    #[test]
    fn heure_du_rappel_et_rappels_passes() {
        let paris = jiff::tz::TimeZone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
        // 1er janvier 2027, 20 h 00 à Paris.
        let maintenant = 1_798_830_000;
        let r = preparer(
            &[
                rappel("2027-07-10"),
                rappel("2027-01-03"),
                rappel("2027-01-02"),
            ],
            1,
            9,
            r"C:\a.pointo",
            maintenant,
            &paris,
        )
        .unwrap();
        // Celui du 2 janvier (à afficher le 1er à 9 h) est passé ; les autres sont triés.
        let instants: Vec<_> = r
            .iter()
            .map(|p| (p.etiquette.as_str(), p.instant))
            .collect();
        assert_eq!(
            instants,
            [
                ("2027-01-03", maintenant + 13 * 3600),
                // 9 juillet, 9 h en heure d'été : 7 h UTC.
                ("2027-07-10", 1_815_116_400),
            ]
        );
        assert!(preparer(&[rappel("x")], 1, 9, "", maintenant, &paris).is_err());
    }

    #[test]
    fn xml_sans_injection_et_clic_sur_un_lecteur_local() {
        let x = xml("<b>\"", "a & b\u{1}", Some(r"C:\Mes comptes\é&1.pointo"));
        assert!(x.contains("<text>&lt;b&gt;&quot;</text><text>a &amp; b</text>"));
        assert!(x.contains("launch=\"file:///C:/Mes%20comptes/%C3%A9%261.pointo\""));
        assert!(!xml("a", "b", Some(r"\\serveur\c.pointo")).contains("launch"));
        assert!(!xml("a", "b", None).contains("launch"));
    }

    #[test]
    fn un_groupe_par_fichier() {
        assert_eq!(groupe(r"C:\A.pointo"), groupe(r"c:\a.pointo"));
        assert_ne!(groupe(r"C:\A.pointo"), groupe(r"C:\B.pointo"));
        assert_eq!(groupe("x").len(), 16);
    }
}

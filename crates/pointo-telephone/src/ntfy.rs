//! Boîte aux lettres ntfy : lecture du flux d'abonnement (`GET /<sujet>/json`, un objet JSON
//! par ligne). Le téléphone y dépose chaque photo chiffrée en pièce jointe (`PUT /<sujet>`).
//!
//! N'importe qui connaissant le nom de la boîte pourrait y déposer quelque chose : Pointo ne
//! télécharge que des pièces jointes hébergées par le serveur choisi, de taille raisonnable, et
//! les refuse si elles ne se déchiffrent pas avec la clé de la session.

use serde::Deserialize;

use crate::TAILLE_MAX;

/// Photo déposée dans la boîte, à télécharger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Depot {
    /// Identifiant du message, pour reprendre le flux après une coupure (`since=`).
    pub id: String,
    pub url: String,
    pub taille: u64,
}

/// Ce qu'une ligne du flux apprend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ligne {
    /// Le flux est ouvert (ou message sans pièce jointe, à ignorer).
    Rien,
    Depot(Depot),
    /// Pièce jointe ignorée (hébergée ailleurs, trop grosse) ; l'identifiant fait avancer le flux.
    Ignore {
        id: String,
    },
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    id: String,
    #[serde(default)]
    event: String,
    attachment: Option<PieceJointe>,
}

#[derive(Deserialize)]
struct PieceJointe {
    url: String,
    #[serde(default)]
    size: u64,
}

/// Interprète une ligne du flux. `serveur` est l'adresse normalisée de la boîte aux lettres.
pub fn lire_ligne(serveur: &str, ligne: &str) -> Ligne {
    let Ok(m) = serde_json::from_str::<Message>(ligne.trim()) else {
        return Ligne::Rien;
    };
    if m.event != "message" {
        return Ligne::Rien;
    }
    let Some(pj) = m.attachment else {
        return Ligne::Ignore { id: m.id };
    };
    let prefixe = format!("{serveur}/file/");
    let chez_le_serveur = pj.url.strip_prefix(&prefixe).is_some_and(|reste| {
        !reste.is_empty()
            && reste
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    });
    if !chez_le_serveur || pj.size == 0 || pj.size > TAILLE_MAX {
        return Ligne::Ignore { id: m.id };
    }
    Ligne::Depot(Depot {
        id: m.id,
        url: pj.url,
        taille: pj.size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = "https://ntfy.sh";

    #[test]
    fn photo_deposee() {
        let l = r#"{"id":"aB3","time":1,"event":"message","topic":"pointo-x","attachment":{"name":"t.bin","type":"application/octet-stream","size":51234,"expires":2,"url":"https://ntfy.sh/file/aB3.bin"}}"#;
        assert_eq!(
            lire_ligne(S, l),
            Ligne::Depot(Depot {
                id: "aB3".into(),
                url: "https://ntfy.sh/file/aB3.bin".into(),
                taille: 51234
            })
        );
    }

    #[test]
    fn ouverture_et_messages_sans_photo() {
        assert_eq!(
            lire_ligne(S, r#"{"id":"x","event":"open","topic":"t"}"#),
            Ligne::Rien
        );
        assert_eq!(lire_ligne(S, r#"{"event":"keepalive"}"#), Ligne::Rien);
        assert_eq!(lire_ligne(S, "pas du json"), Ligne::Rien);
        assert_eq!(
            lire_ligne(S, r#"{"id":"m","event":"message","message":"coucou"}"#),
            Ligne::Ignore { id: "m".into() }
        );
    }

    #[test]
    fn pieces_jointes_suspectes_ignorees() {
        for (url, taille) in [
            ("https://ailleurs.example/file/a.bin", 10),
            ("https://ntfy.sh.ailleurs.example/file/a.bin", 10),
            ("https://ntfy.sh/file/../../etc", 10),
            ("http://127.0.0.1:22/", 10),
            ("https://ntfy.sh/file/a.bin", TAILLE_MAX + 1),
            ("https://ntfy.sh/file/a.bin", 0),
        ] {
            let l = format!(
                r#"{{"id":"z","event":"message","attachment":{{"url":"{url}","size":{taille}}}}}"#
            );
            assert_eq!(lire_ligne(S, &l), Ligne::Ignore { id: "z".into() }, "{url}");
        }
    }
}

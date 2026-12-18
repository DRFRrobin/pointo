//! Chiffrement du fichier de comptes (1d.6) : le fichier entier est chiffré par SQLCipher
//! (AES-256, clé dérivée du secret par PBKDF2-HMAC-SHA512). Quatre façons de fournir le
//! secret, au choix :
//!
//! - **mot de passe**, demandé à chaque ouverture ;
//! - **mot de passe mémorisé sur ce PC**, rangé dans le gestionnaire d'identifiants de
//!   Windows : le fichier s'ouvre sans rien taper sur ce PC, mais une copie emportée ailleurs
//!   reste illisible sans le mot de passe ;
//! - **fichier-clé** : un fichier de 64 octets aléatoires (sur une clé USB, par exemple) ;
//! - **mot de passe et fichier-clé** : il faut les deux.
//!
//! Le secret passé à SQLCipher est le mot de passe, l'empreinte SHA-256 du fichier-clé, ou
//! les deux ; il n'est jamais écrit sur le disque (sauf dans le gestionnaire d'identifiants,
//! sur demande).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ia::coffre;
use crate::session::{Etat, Resultat};

/// Taille d'un fichier-clé créé par Pointo.
const TAILLE_CLE: usize = 64;
/// Un fichier-clé plus gros est refusé (ce n'est sans doute pas le bon fichier).
const TAILLE_MAX_CLE: u64 = 1024 * 1024;

/// Ce que l'utilisateur fournit pour ouvrir ou protéger un fichier.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Secret {
    pub mot_de_passe: String,
    /// Chemin du fichier-clé, s'il y en a un.
    pub fichier_cle: Option<String>,
}

/// Méthode choisie à la protection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Methode {
    MotDePasse,
    MotDePasseMemorise,
    FichierCle,
    MotDePasseEtFichierCle,
}

impl Methode {
    pub fn verifier(self, s: &Secret) -> Resultat<()> {
        let mdp = !s.mot_de_passe.is_empty();
        let cle = s.fichier_cle.as_deref().is_some_and(|c| !c.is_empty());
        match self {
            Methode::MotDePasse | Methode::MotDePasseMemorise if !mdp => {
                Err("Saisissez un mot de passe.".into())
            }
            Methode::FichierCle if !cle => Err("Choisissez ou créez un fichier-clé.".into()),
            Methode::MotDePasseEtFichierCle if !mdp || !cle => {
                Err("Saisissez un mot de passe et choisissez un fichier-clé.".into())
            }
            _ => Ok(()),
        }
    }

    /// Ne garde du secret que ce que la méthode utilise : un mot de passe resté dans le
    /// formulaire ne doit pas s'ajouter en silence à un fichier-clé (ni l'inverse), sinon le
    /// fichier demanderait à l'ouverture un secret que l'utilisateur ne sait pas avoir donné.
    pub fn restreindre(self, s: &Secret) -> Secret {
        let mdp = !matches!(self, Methode::FichierCle);
        let cle = matches!(self, Methode::FichierCle | Methode::MotDePasseEtFichierCle);
        Secret {
            mot_de_passe: if mdp {
                s.mot_de_passe.clone()
            } else {
                String::new()
            },
            fichier_cle: if cle { s.fichier_cle.clone() } else { None },
        }
    }
}

fn empreinte_cle(chemin: &Path) -> Resultat<String> {
    let taille = std::fs::metadata(chemin)
        .map_err(|_| format!("Fichier-clé introuvable : {}", chemin.display()))?
        .len();
    if taille == 0 || taille > TAILLE_MAX_CLE {
        return Err("Ce fichier ne peut pas servir de fichier-clé (vide ou trop gros).".into());
    }
    let octets = std::fs::read(chemin).map_err(|e| e.to_string())?;
    Ok(Sha256::digest(&octets)
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect())
}

/// Le secret transmis à SQLCipher, ou `None` si rien n'est fourni.
pub fn phrase(s: &Secret) -> Resultat<Option<String>> {
    let cle = match s.fichier_cle.as_deref().filter(|c| !c.is_empty()) {
        Some(c) => Some(empreinte_cle(Path::new(c))?),
        None => None,
    };
    Ok(match (s.mot_de_passe.as_str(), cle) {
        ("", None) => None,
        (m, None) => Some(m.to_owned()),
        ("", Some(h)) => Some(format!("fichier-cle:{h}")),
        (m, Some(h)) => Some(format!("{m}\u{1f}fichier-cle:{h}")),
    })
}

/// Nom du secret mémorisé d'un fichier dans le gestionnaire d'identifiants, d'après son
/// chemin (versions avant 0.1.86, et repli).
fn nom_coffre(chemin: &Path) -> String {
    let absolu = std::fs::canonicalize(chemin).unwrap_or_else(|_| chemin.to_path_buf());
    format!("fichier:{}", absolu.display().to_string().to_lowercase())
}

/// Nom du secret mémorisé d'après le « sel » du fichier chiffré : ses 16 premiers octets,
/// tirés au hasard par SQLCipher et propres à ce fichier. Il le suit quand le fichier est
/// déplacé, renommé, ou que la clé USB change de lettre (E: puis F:). `None` pour un
/// fichier en clair (son en-tête est le même pour tous).
fn nom_coffre_sel(chemin: &Path) -> Option<String> {
    use std::io::Read;
    let mut sel = [0u8; 16];
    std::fs::File::open(chemin)
        .ok()?
        .read_exact(&mut sel)
        .ok()?;
    if &sel == b"SQLite format 3\0" {
        return None;
    }
    Some(format!(
        "fichier-sel:{}",
        sel.iter().map(|o| format!("{o:02x}")).collect::<String>()
    ))
}

fn noms_coffre(chemin: &Path) -> Vec<String> {
    nom_coffre_sel(chemin)
        .into_iter()
        .chain([nom_coffre(chemin)])
        .collect()
}

/// Secret mémorisé sur ce PC pour ce fichier, s'il y en a un.
pub fn phrase_memorisee(chemin: &Path) -> Option<String> {
    noms_coffre(chemin).iter().find_map(|n| coffre::lire_nom(n))
}

/// Mémorise (ou oublie, `None`) le secret du fichier sur ce PC, sous son sel et sous son
/// chemin.
pub fn memoriser(chemin: &Path, phrase: Option<&str>) -> Resultat<()> {
    for nom in noms_coffre(chemin) {
        coffre::ecrire_nom(&nom, phrase)?;
    }
    Ok(())
}

/// Crée un fichier-clé de 64 octets aléatoires. Refuse d'écraser un fichier existant.
pub fn creer_cle(chemin: &Path) -> Resultat<()> {
    if chemin.exists() {
        return Err("Ce fichier existe déjà : choisissez un autre nom.".into());
    }
    let mut octets = [0u8; TAILLE_CLE];
    getrandom::fill(&mut octets).map_err(|e| e.to_string())?;
    std::fs::write(chemin, octets).map_err(|e| e.to_string())
}

/// Message clair pour une erreur d'ouverture liée au chiffrement.
pub fn message_ouverture(e: &pointo_store::ErreurStockage) -> Option<String> {
    match e {
        pointo_store::ErreurStockage::MotDePasseRequis => Some(
            "Ce fichier est protégé par un mot de passe : saisissez-le (ou choisissez son \
             fichier-clé)."
                .into(),
        ),
        pointo_store::ErreurStockage::MotDePasseIncorrect => {
            Some("Mot de passe incorrect (ou mauvais fichier-clé).".into())
        }
        _ => None,
    }
}

#[derive(Debug, Serialize)]
pub struct EtatChiffrement {
    pub chiffre: bool,
    /// Le secret est mémorisé sur ce PC.
    pub memorise: bool,
    /// Le gestionnaire d'identifiants existe (Windows).
    pub coffre_disponible: bool,
    /// Fichier en mémoire (démonstration) : rien à chiffrer.
    pub demo: bool,
    pub lecture_seule: bool,
}

#[tauri::command(async)]
pub fn etat_chiffrement(etat: tauri::State<'_, Etat>) -> Resultat<EtatChiffrement> {
    etat.avec(|s| {
        let f = s.fichier()?;
        Ok(EtatChiffrement {
            chiffre: f.est_chiffre(),
            memorise: f.chemin().and_then(phrase_memorisee).is_some(),
            coffre_disponible: coffre::DISPONIBLE,
            demo: f.chemin().is_none(),
            lecture_seule: f.lecture_seule(),
        })
    })
}

/// Protège le fichier ouvert, change sa protection (`methode`), ou la retire (`None`).
/// Si le fichier est déjà chiffré, `actuel` doit redonner son secret.
pub fn definir_dans(
    f: &mut pointo_store::Fichier,
    actuel: &Secret,
    methode: Option<Methode>,
    nouveau: &Secret,
) -> Resultat<()> {
    let chemin: PathBuf = f
        .chemin()
        .ok_or("Le fichier de démonstration ne se chiffre pas.")?
        .to_path_buf();
    if f.est_chiffre() {
        // Secret mémorisé sur ce PC : l'écran ne le redemande pas, il vaut secret actuel.
        let donne = match phrase(actuel)? {
            Some(p) => Some(p),
            None => phrase_memorisee(&chemin),
        };
        let ok = donne.as_deref().is_some_and(|p| f.verifier_mot_de_passe(p));
        if !ok {
            return Err(
                "Le mot de passe actuel (ou le fichier-clé actuel) ne correspond pas.".into(),
            );
        }
    }
    let nouvelle = match methode {
        None => None,
        Some(m) => {
            m.verifier(nouveau)?;
            phrase(&m.restreindre(nouveau))?
        }
    };
    f.definir_mot_de_passe(nouvelle.as_deref())
        .map_err(|e| e.to_string())?;
    let a_memoriser = (methode == Some(Methode::MotDePasseMemorise))
        .then_some(nouvelle.as_deref())
        .flatten();
    memoriser(&chemin, a_memoriser)
}

#[tauri::command(async)]
pub fn definir_chiffrement(
    etat: tauri::State<'_, Etat>,
    actuel: Secret,
    methode: Option<Methode>,
    nouveau: Secret,
) -> Resultat<()> {
    etat.avec(|s| definir_dans(s.fichier_mut()?, &actuel, methode, &nouveau))
}

#[tauri::command(async)]
pub fn creer_fichier_cle(chemin: String) -> Resultat<()> {
    creer_cle(Path::new(&chemin))
}

/// Copie de secours d'un fichier-clé, vérifiée octet par octet : sans elle, la perte de la
/// clé USB rend le fichier de comptes et toutes ses sauvegardes illisibles, sans recours.
pub fn copier_cle(source: &Path, cible: &Path) -> Resultat<()> {
    if cible.exists() {
        return Err("Ce fichier existe déjà : choisissez un autre nom.".into());
    }
    let octets = std::fs::read(source)
        .map_err(|_| format!("Fichier-clé introuvable : {}", source.display()))?;
    std::fs::write(cible, &octets).map_err(|e| e.to_string())?;
    if std::fs::read(cible).ok().as_deref() != Some(octets.as_slice()) {
        let _ = std::fs::remove_file(cible);
        return Err(
            "La copie du fichier-clé n'a pas pu être vérifiée : essayez un autre emplacement."
                .into(),
        );
    }
    Ok(())
}

#[tauri::command(async)]
pub fn copier_fichier_cle(source: String, cible: String) -> Resultat<()> {
    copier_cle(Path::new(&source), Path::new(&cible))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_store::Fichier;

    #[test]
    fn methodes_mot_de_passe_et_fichier_cle() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("c.pointo");
        let cle = d.path().join("ma.cle");
        creer_cle(&cle).unwrap();
        assert_eq!(std::fs::metadata(&cle).unwrap().len(), 64);
        assert!(creer_cle(&cle).is_err());
        let secours = d.path().join("secours.cle");
        copier_cle(&cle, &secours).unwrap();
        assert_eq!(
            std::fs::read(&cle).unwrap(),
            std::fs::read(&secours).unwrap()
        );
        assert!(copier_cle(&cle, &secours).is_err(), "jamais écrasée");

        let mut f = Fichier::creer(&chemin).unwrap();
        let rien = Secret::default();
        let mdp = Secret {
            mot_de_passe: "pomme-poire".into(),
            fichier_cle: None,
        };
        let les_deux = Secret {
            mot_de_passe: "pomme-poire".into(),
            fichier_cle: Some(cle.display().to_string()),
        };
        // Méthode sans ce qu'il faut : refusée.
        assert!(definir_dans(&mut f, &rien, Some(Methode::FichierCle), &mdp).is_err());
        definir_dans(&mut f, &rien, Some(Methode::MotDePasse), &mdp).unwrap();
        assert!(f.est_chiffre());
        // Changer demande le secret actuel.
        assert!(definir_dans(
            &mut f,
            &rien,
            Some(Methode::MotDePasseEtFichierCle),
            &les_deux
        )
        .is_err());
        definir_dans(
            &mut f,
            &mdp,
            Some(Methode::MotDePasseEtFichierCle),
            &les_deux,
        )
        .unwrap();
        f.fermer();

        // Le mot de passe seul ne suffit plus ; avec le fichier-clé, si.
        let p = phrase(&mdp).unwrap();
        assert!(Fichier::ouvrir_avec_mot_de_passe(&chemin, p.as_deref()).is_err());
        let p = phrase(&les_deux).unwrap();
        let mut f = Fichier::ouvrir_avec_mot_de_passe(&chemin, p.as_deref()).unwrap();

        // Fichier-clé seul, puis retrait de la protection.
        let cle_seule = Secret {
            mot_de_passe: String::new(),
            fichier_cle: Some(cle.display().to_string()),
        };
        definir_dans(&mut f, &les_deux, Some(Methode::FichierCle), &cle_seule).unwrap();
        definir_dans(&mut f, &cle_seule, None, &rien).unwrap();
        assert!(!f.est_chiffre());
        assert_eq!(phrase(&rien).unwrap(), None);
        assert!(message_ouverture(&pointo_store::ErreurStockage::MotDePasseRequis).is_some());
    }
}

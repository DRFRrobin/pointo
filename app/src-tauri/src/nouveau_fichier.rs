//! Assistant de nouveau fichier : en quelques écrans, la devise de référence, la protection
//! du fichier (aucune, mot de passe, mot de passe mémorisé, fichier-clé, ou les deux) et les
//! premiers comptes, créés d'un coup.

use pointo_core::{Compte, CompteId, Date, Devise, Montant, TypeCompte};
use serde::Deserialize;

use crate::chiffrement::{phrase, Methode, Secret};
use crate::session::{Etat, EtatFichier, Resultat, Session};

/// Un premier compte saisi dans l'assistant.
#[derive(Debug, Clone, Deserialize)]
pub struct PremierCompte {
    pub nom: String,
    pub type_compte: TypeCompte,
    #[serde(default)]
    pub banque: String,
    /// « 1 234,56 », vide pour zéro.
    #[serde(default)]
    pub solde_ouverture: String,
    /// AAAA-MM-JJ.
    pub date_ouverture: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NouveauFichier {
    pub chemin: String,
    /// Code ISO, « EUR » par défaut.
    #[serde(default)]
    pub devise: String,
    /// `None` : pas de protection.
    #[serde(default)]
    pub methode: Option<Methode>,
    #[serde(default)]
    pub secret: Secret,
    #[serde(default)]
    pub comptes: Vec<PremierCompte>,
}

pub fn creer_dans(s: &mut Session, n: &NouveauFichier) -> Resultat<()> {
    let devise = if n.devise.trim().is_empty() {
        Devise::EUR
    } else {
        Devise::nouvelle(n.devise.trim()).map_err(|e| e.to_string())?
    };
    // Tout est vérifié avant de créer le fichier.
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
        let date: Date = c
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
    let secret = match n.methode {
        Some(m) => {
            m.verifier(&n.secret)?;
            phrase(&m.restreindre(&n.secret))?
        }
        None => None,
    };
    s.creer_protege(&n.chemin, secret.as_deref())?;
    let f = s.fichier_mut()?;
    f.definir_devise_reference(devise)
        .map_err(|e| e.to_string())?;
    for c in &comptes {
        f.creer_compte(c).map_err(|e| e.to_string())?;
    }
    if n.methode == Some(Methode::MotDePasseMemorise) {
        if let Some(chemin) = f.chemin().map(std::path::Path::to_path_buf) {
            crate::chiffrement::memoriser(&chemin, secret.as_deref())?;
        }
    }
    // Le fichier tout neuf n'a rien à annuler.
    f.vider_annulation().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command(async)]
pub fn nouveau_fichier_guide(
    etat: tauri::State<'_, Etat>,
    fichier: NouveauFichier,
) -> Resultat<EtatFichier> {
    etat.avec(|s| {
        creer_dans(s, &fichier)?;
        Ok(s.etat())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_store::Fichier;

    #[test]
    fn fichier_chiffre_avec_devise_et_deux_comptes() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("Mes comptes");
        let mut s = Session::nouvelle(None);
        let n = NouveauFichier {
            chemin: chemin.display().to_string(),
            devise: "CHF".into(),
            methode: Some(Methode::MotDePasse),
            secret: Secret {
                mot_de_passe: "edelweiss".into(),
                fichier_cle: None,
            },
            comptes: vec![
                PremierCompte {
                    nom: "Compte courant".into(),
                    type_compte: TypeCompte::CompteCourant,
                    banque: "Ma banque".into(),
                    solde_ouverture: "1 250,40".into(),
                    date_ouverture: "2026-12-01".into(),
                },
                PremierCompte {
                    nom: "Épargne".into(),
                    type_compte: TypeCompte::LivretA,
                    banque: String::new(),
                    solde_ouverture: String::new(),
                    date_ouverture: "2026-12-01".into(),
                },
            ],
        };
        // Un compte sans nom : rien n'est créé.
        let mut mauvais = n.clone();
        mauvais.comptes[1].nom = " ".into();
        assert!(creer_dans(&mut s, &mauvais).is_err());
        assert!(!chemin.with_extension("pointo").exists());

        creer_dans(&mut s, &n).unwrap();
        let f = s.fichier().unwrap();
        assert!(f.est_chiffre());
        assert_eq!(f.devise_reference().unwrap().code(), "CHF");
        let comptes = f.lister_comptes().unwrap();
        assert_eq!(comptes.len(), 2);
        assert_eq!(comptes[0].solde_ouverture, Montant::centimes(125_040));
        assert_eq!(comptes[0].banque.as_deref(), Some("Ma banque"));
        assert!(!f.peut_annuler().unwrap());
        s.fermer();
        assert!(Fichier::ouvrir(&chemin.with_extension("pointo")).is_err());
        assert!(Fichier::ouvrir_avec_mot_de_passe(
            &chemin.with_extension("pointo"),
            Some("edelweiss")
        )
        .is_ok());
    }
}

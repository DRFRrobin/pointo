//! Reprise d'un fichier Microsoft Money (.mny, étape 2.7) : lecture avec le mot de passe
//! éventuel, aperçu des comptes, puis reprise des comptes choisis en un lot annulable.
//!
//! Le mot de passe n'est jamais conservé : l'écran le renvoie à chaque appel.

use pointo_core::date;
use pointo_money::{CompteMoney, ErreurMoney, FichierMoney};
use pointo_store::reprise_money::{type_compte, BilanReprise};
use pointo_store::Fichier;
use serde::Serialize;

use crate::session::{Etat, Resultat};

/// Comptes Money proposés à la reprise.
#[derive(Debug, Serialize)]
pub struct CompteMoneyDto {
    pub id: i64,
    pub nom: String,
    pub type_compte: &'static str,
    pub devise: String,
    pub ferme: bool,
    /// Ni opération ni solde : décoché au départ.
    pub vide: bool,
    pub nb_operations: usize,
    pub premiere: Option<String>,
    pub derniere: Option<String>,
    /// Solde d'ouverture et solde calculé (ouverture + opérations), formatés.
    pub solde_ouverture: String,
    pub solde: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "statut", rename_all = "snake_case")]
pub enum LectureMoneyDto {
    /// Fichier protégé : demander le mot de passe.
    MotDePasseRequis,
    MotDePasseIncorrect,
    Lu {
        comptes: Vec<CompteMoneyDto>,
        nb_categories: usize,
        nb_tiers: usize,
        nb_echeances: usize,
        nb_ventilees: usize,
        nb_virements: usize,
        nb_annulees: usize,
    },
}

/// Type proposé : celui que la reprise créera, sauf quand Money est plus précis.
fn libelle_type(c: &CompteMoney) -> &'static str {
    match c.type_money {
        1 => "Carte de crédit",
        2 => "Espèces",
        3 => "Actif",
        4 => "Passif",
        6 => "Prêt",
        _ => type_compte(c).libelle(),
    }
}

fn lire_fichier(chemin: &str, mot_de_passe: Option<&str>) -> Result<FichierMoney, ErreurMoney> {
    let octets = std::fs::read(chemin)
        .map_err(|e| ErreurMoney::Corrompu(format!("lecture impossible : {e}")))?;
    pointo_money::lire(&octets, mot_de_passe)
}

pub fn lecture(chemin: &str, mot_de_passe: Option<&str>) -> Resultat<LectureMoneyDto> {
    let f = match lire_fichier(chemin, mot_de_passe) {
        Ok(f) => f,
        Err(ErreurMoney::MotDePasseRequis) => return Ok(LectureMoneyDto::MotDePasseRequis),
        Err(ErreurMoney::MotDePasseIncorrect) => return Ok(LectureMoneyDto::MotDePasseIncorrect),
        Err(e) => return Err(format!("Ce fichier Money ne peut pas être lu : {e}.")),
    };
    let comptes = f
        .comptes
        .iter()
        .map(|c| {
            let ops: Vec<_> = f.operations.iter().filter(|o| o.compte == c.id).collect();
            let devise = c
                .devise
                .as_deref()
                .and_then(|d| pointo_core::Devise::nouvelle(d).ok())
                .unwrap_or(pointo_core::Devise::EUR);
            let total: i64 = ops.iter().map(|o| o.montant.en_centimes()).sum();
            CompteMoneyDto {
                id: c.id,
                nom: c.nom.clone(),
                type_compte: libelle_type(c),
                devise: devise.code().to_string(),
                ferme: c.ferme,
                vide: ops.is_empty() && c.solde_initial.est_nul(),
                nb_operations: ops.len(),
                premiere: ops.iter().map(|o| o.date).min().map(|d| d.to_string()),
                derniere: ops.iter().map(|o| o.date).max().map(|d| d.to_string()),
                solde_ouverture: c.solde_initial.formater(devise),
                solde: pointo_core::Montant::centimes(c.solde_initial.en_centimes() + total)
                    .formater(devise),
            }
        })
        .collect();
    Ok(LectureMoneyDto::Lu {
        comptes,
        nb_categories: f.categories.len(),
        nb_tiers: f.tiers.len(),
        nb_echeances: f.echeances.len(),
        nb_ventilees: f
            .operations
            .iter()
            .filter(|o| !o.ventilation.is_empty())
            .count(),
        nb_virements: f
            .operations
            .iter()
            .filter(|o| o.compte_lie.is_some())
            .count(),
        nb_annulees: f.nb_annulees,
    })
}

pub fn reprise_dans(
    fichier: &mut Fichier,
    chemin: &str,
    mot_de_passe: Option<&str>,
    comptes: &[i64],
) -> Resultat<BilanReprise> {
    let f = lire_fichier(chemin, mot_de_passe)
        .map_err(|e| format!("Ce fichier Money ne peut pas être lu : {e}."))?;
    fichier
        .reprendre_money(&f, comptes, date::aujourd_hui())
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn lire_money(chemin: String, mot_de_passe: Option<String>) -> Resultat<LectureMoneyDto> {
    lecture(&chemin, mot_de_passe.as_deref())
}

#[tauri::command(async)]
pub fn reprendre_money(
    etat: tauri::State<'_, Etat>,
    chemin: String,
    mot_de_passe: Option<String>,
    comptes: Vec<i64>,
) -> Resultat<BilanReprise> {
    etat.avec(|s| reprise_dans(s.fichier_mut()?, &chemin, mot_de_passe.as_deref(), &comptes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple() -> String {
        let chemin = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/pointo-money/tests/donnees/exemple.mny"
        );
        chemin.to_string()
    }

    #[test]
    fn mot_de_passe_puis_apercu_puis_reprise() {
        let chemin = exemple();
        assert!(matches!(
            lecture(&chemin, None).unwrap(),
            LectureMoneyDto::MotDePasseRequis
        ));
        assert!(matches!(
            lecture(&chemin, Some("non")).unwrap(),
            LectureMoneyDto::MotDePasseIncorrect
        ));
        let LectureMoneyDto::Lu {
            comptes,
            nb_echeances,
            ..
        } = lecture(&chemin, Some("exemple")).unwrap()
        else {
            panic!("fichier non lu");
        };
        assert_eq!(comptes.len(), 4);
        assert_eq!(comptes[0].type_compte, "Compte courant");
        assert!(comptes.iter().all(|c| !c.vide));
        assert_eq!(comptes[3].devise, "USD");
        assert_eq!(nb_echeances, 1);

        let mut f = Fichier::en_memoire().unwrap();
        let bilan = reprise_dans(&mut f, &chemin, Some("Exemple"), &[1, 2]).unwrap();
        assert_eq!((bilan.comptes, bilan.virements), (2, 1));
        assert!(reprise_dans(&mut f, &chemin, Some("faux"), &[1]).is_err());
    }
}

//! Lecture CSV avec profil réutilisable (assistant F-30) — étape 1b.
//!
//! Le profil Crédit Mutuel / CIC sera écrit à partir d'un relevé réel anonymisé (F-32).

use pointo_core::{Devise, Montant};
use serde::{Deserialize, Serialize};

use super::Lecteur;
use crate::{ErreurImport, LigneImportee};

/// Comment trouver le montant dans une ligne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColonnesMontant {
    /// Une seule colonne signée.
    Unique(usize),
    /// Deux colonnes : débit (positif ou négatif selon la banque) et crédit.
    DebitCredit { debit: usize, credit: usize },
}

/// Profil d'import CSV, mémorisé pour les imports suivants (F-30).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilCsv {
    pub nom: String,
    pub separateur: u8,
    pub lignes_entete: usize,
    /// Format `strftime`, ex. `%d/%m/%Y`.
    pub format_date: String,
    pub colonne_date: usize,
    pub colonne_date_valeur: Option<usize>,
    pub colonne_libelle: usize,
    pub montant: ColonnesMontant,
    // À venir : encodage (encoding_rs, Windows-1252 fréquent), devise.
}

impl ProfilCsv {
    /// Profil de départ, à valider sur un vrai relevé Crédit Mutuel (F-32).
    pub fn credit_mutuel_provisoire() -> Self {
        ProfilCsv {
            nom: "Crédit Mutuel / CIC (provisoire)".into(),
            separateur: b';',
            lignes_entete: 1,
            format_date: "%d/%m/%Y".into(),
            colonne_date: 0,
            colonne_date_valeur: Some(1),
            colonne_libelle: 4,
            montant: ColonnesMontant::DebitCredit {
                debit: 2,
                credit: 3,
            },
        }
    }
}

/// Lecteur CSV paramétré par un profil.
#[derive(Debug, Clone)]
pub struct LecteurCsv {
    pub profil: ProfilCsv,
}

impl Lecteur for LecteurCsv {
    fn lire(&self, contenu: &[u8]) -> Result<Vec<LigneImportee>, ErreurImport> {
        let p = &self.profil;
        let mut lecteur = ::csv::ReaderBuilder::new()
            .delimiter(p.separateur)
            .has_headers(false)
            .flexible(true)
            .from_reader(contenu);
        let mut lignes = Vec::new();
        for (numero, enregistrement) in lecteur.records().enumerate().skip(p.lignes_entete) {
            let e = enregistrement?;
            let erreur = |message: String| ErreurImport::LigneInvalide {
                ligne: numero + 1,
                message,
            };
            let champ = |i: usize| e.get(i).map(str::trim).unwrap_or("");
            let date = |i: usize| {
                pointo_core::date::analyser(champ(i), &p.format_date)
                    .ok_or_else(|| erreur(format!("date « {} »", champ(i))))
            };
            let montant = |i: usize| -> Result<Montant, ErreurImport> {
                if champ(i).is_empty() {
                    return Ok(Montant::ZERO);
                }
                Montant::analyser(champ(i), Devise::EUR).map_err(|e| erreur(e.to_string()))
            };
            let valeur = match p.montant {
                ColonnesMontant::Unique(i) => montant(i)?,
                ColonnesMontant::DebitCredit { debit, credit } => {
                    -montant(debit)?.abs() + montant(credit)?.abs()
                }
            };
            lignes.push(LigneImportee {
                date: date(p.colonne_date)?,
                date_valeur: p.colonne_date_valeur.map(date).transpose()?,
                montant: valeur,
                libelle: champ(p.colonne_libelle).to_owned(),
                id_bancaire: None,
                numero_cheque: None,
            });
        }
        Ok(lignes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lecture_csv_debit_credit() {
        // Exemple fictif au format supposé du Crédit Mutuel, à remplacer par un relevé réel anonymisé.
        let contenu = "Date;Date de valeur;Débit;Crédit;Libellé;Solde\n\
                       27/11/2026;27/11/2026;-19,99;;CB CARREF MKT 2711 LYON;1480,01\n\
                       28/11/2026;28/11/2026;;2 500,00;VIR SALAIRE ACME;3980,01\n";
        let lecteur = LecteurCsv {
            profil: ProfilCsv::credit_mutuel_provisoire(),
        };
        let lignes = lecteur.lire(contenu.as_bytes()).unwrap();
        assert_eq!(lignes.len(), 2);
        assert_eq!(lignes[0].montant, Montant::centimes(-1_999));
        assert_eq!(lignes[0].libelle, "CB CARREF MKT 2711 LYON");
        assert_eq!(lignes[1].montant, Montant::centimes(250_000));
    }

    #[test]
    fn date_invalide_signalee_avec_le_numero_de_ligne() {
        let contenu = "entete\n32/13/2026;;-1,00;;X;0\n";
        let lecteur = LecteurCsv {
            profil: ProfilCsv::credit_mutuel_provisoire(),
        };
        let erreur = lecteur.lire(contenu.as_bytes()).unwrap_err();
        assert!(matches!(
            erreur,
            ErreurImport::LigneInvalide { ligne: 2, .. }
        ));
    }
}

//! Lecture CSV avec profil réutilisable (assistant F-30), et devinette du profil.
//!
//! Le profil Crédit Mutuel / CIC ([`ProfilCsv::credit_mutuel`], F-32) a été validé sur un relevé réel :
//! `Date;Date de valeur;Débit;Crédit;Libellé;Solde`, séparateur « ; », virgule décimale,
//! dates `JJ/MM/AAAA`, Windows-1252. La colonne `Solde` n'est pas importée.

use pointo_core::{Devise, Montant};
use serde::{Deserialize, Serialize};

use super::texte;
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

/// Profil d'import CSV (ou tableur), mémorisé pour les imports suivants (F-30).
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
    /// Inverse le signe des montants (relevés de carte où les achats sont positifs).
    #[serde(default)]
    pub inverser_signe: bool,
}

impl ProfilCsv {
    /// Profil Crédit Mutuel / CIC, validé sur un relevé réel (F-32).
    pub fn credit_mutuel() -> Self {
        ProfilCsv {
            nom: "Crédit Mutuel / CIC".into(),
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
            inverser_signe: false,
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
        let lignes = lire_cellules(contenu, self.profil.separateur)?;
        lignes_depuis_cellules(&lignes, &self.profil)
    }
}

/// Découpe un CSV en cellules (texte décodé : UTF-8 ou Windows-1252).
pub fn lire_cellules(contenu: &[u8], separateur: u8) -> Result<Vec<Vec<String>>, ErreurImport> {
    let texte = texte::decoder(contenu);
    let mut lecteur = ::csv::ReaderBuilder::new()
        .delimiter(separateur)
        .has_headers(false)
        .flexible(true)
        .from_reader(texte.as_bytes());
    let mut lignes = Vec::new();
    for enregistrement in lecteur.records() {
        lignes.push(
            enregistrement?
                .iter()
                .map(|c| c.trim().to_owned())
                .collect(),
        );
    }
    Ok(lignes)
}

/// Applique un profil à des cellules déjà découpées (CSV ou feuille de tableur).
pub fn lignes_depuis_cellules(
    cellules: &[Vec<String>],
    p: &ProfilCsv,
) -> Result<Vec<LigneImportee>, ErreurImport> {
    let mut lignes = Vec::new();
    for (numero, e) in cellules.iter().enumerate().skip(p.lignes_entete) {
        if e.iter().all(String::is_empty) {
            continue;
        }
        let erreur = |message: String| ErreurImport::LigneInvalide {
            ligne: numero + 1,
            message,
        };
        let champ = |i: usize| e.get(i).map_or("", String::as_str);
        let date = |i: usize| {
            pointo_core::date::analyser(champ(i), &p.format_date)
                .ok_or_else(|| erreur(format!("date « {} »", champ(i))))
        };
        let montant = |i: usize| -> Result<Montant, ErreurImport> {
            if champ(i).is_empty() {
                return Ok(Montant::ZERO);
            }
            texte::montant(champ(i), Devise::EUR)
                .ok_or_else(|| erreur(format!("montant « {} »", champ(i))))
        };
        let mut valeur = match p.montant {
            ColonnesMontant::Unique(i) => montant(i)?,
            ColonnesMontant::DebitCredit { debit, credit } => {
                -montant(debit)?.abs() + montant(credit)?.abs()
            }
        };
        if p.inverser_signe {
            valeur = -valeur;
        }
        lignes.push(LigneImportee::nouvelle(
            date(p.colonne_date)?,
            valeur,
            champ(p.colonne_libelle),
        ));
        if let Some(derniere) = lignes.last_mut() {
            derniere.date_valeur = p
                .colonne_date_valeur
                .and_then(|i| pointo_core::date::analyser(champ(i), &p.format_date));
        }
    }
    Ok(lignes)
}

/// Séparateur le plus probable d'un CSV : celui qui apparaît le plus dans les premières lignes.
pub fn detecter_separateur(texte: &str) -> u8 {
    let extrait: String = texte.lines().take(10).collect::<Vec<_>>().join("\n");
    b";\t,|"
        .iter()
        .copied()
        .max_by_key(|s| extrait.bytes().filter(|b| b == s).count())
        .unwrap_or(b';')
}

const FORMATS_DATE: [&str; 6] = [
    "%d/%m/%Y", "%d/%m/%y", "%Y-%m-%d", "%d-%m-%Y", "%d.%m.%Y", "%Y/%m/%d",
];

fn est_montant(cellule: &str) -> bool {
    !cellule.is_empty() && texte::montant(cellule, Devise::EUR).is_some()
}

/// Devine un profil à partir des premières lignes (aperçu de l'assistant, F-30). L'utilisateur
/// peut tout corriger ensuite ; la devinette ne sert qu'à pré-remplir les listes déroulantes.
pub fn deviner_profil(cellules: &[Vec<String>], separateur: u8) -> Option<ProfilCsv> {
    let largeur = cellules.iter().map(Vec::len).max()?;
    // Première ligne de données : la première où une cellule ressemble à une date.
    let echantillon: Vec<&Vec<String>> = cellules.iter().take(200).collect();
    let mut meilleur: Option<(&str, Vec<usize>, usize)> = None;
    for format in FORMATS_DATE {
        let colonnes_date: Vec<usize> = (0..largeur)
            .filter(|&c| {
                let non_vides: Vec<&str> = echantillon
                    .iter()
                    .skip(1)
                    .filter_map(|l| l.get(c).map(String::as_str))
                    .filter(|v| !v.is_empty())
                    .collect();
                !non_vides.is_empty()
                    && non_vides
                        .iter()
                        .filter(|v| pointo_core::date::analyser(v, format).is_some())
                        .count()
                        * 10
                        >= non_vides.len() * 8
            })
            .collect();
        let total = colonnes_date.len();
        if total > 0 && meilleur.as_ref().is_none_or(|(_, _, t)| total > *t) {
            meilleur = Some((format, colonnes_date, total));
        }
    }
    let (format, colonnes_date, _) = meilleur?;
    let colonne_date = colonnes_date[0];
    let entete = cellules.first().is_some_and(|l| {
        pointo_core::date::analyser(l.get(colonne_date).map_or("", String::as_str), format)
            .is_none()
    });
    let lignes_entete = usize::from(entete);
    let noms: Vec<String> = if entete {
        cellules[0].iter().map(|n| n.to_lowercase()).collect()
    } else {
        vec![String::new(); largeur]
    };
    let nom_contient = |c: usize, mots: &[&str]| {
        noms.get(c)
            .is_some_and(|n| mots.iter().any(|m| n.contains(m)))
    };
    let donnees = &cellules[lignes_entete..];
    let numerique = |c: usize| {
        let non_vides: Vec<&str> = donnees
            .iter()
            .filter_map(|l| l.get(c).map(String::as_str))
            .filter(|v| !v.is_empty())
            .collect();
        // Une colonne Débit ou Crédit peut être vide d'un bout à l'autre (livret : que des crédits) :
        // son titre suffit alors à la reconnaître.
        let vide_mais_nommee = non_vides.is_empty()
            && nom_contient(c, &["débit", "debit", "crédit", "credit", "montant"]);
        (!non_vides.is_empty() || vide_mais_nommee) && non_vides.iter().all(|v| est_montant(v))
    };
    let candidates: Vec<usize> = (0..largeur)
        .filter(|c| {
            !colonnes_date.contains(c) && numerique(*c) && !nom_contient(*c, &["solde", "balance"])
        })
        .collect();
    let debit = candidates
        .iter()
        .copied()
        .find(|&c| nom_contient(c, &["débit", "debit"]));
    let credit = candidates
        .iter()
        .copied()
        .find(|&c| nom_contient(c, &["crédit", "credit"]));
    let montant = match (debit, credit, candidates.as_slice()) {
        (Some(debit), Some(credit), _) => ColonnesMontant::DebitCredit { debit, credit },
        (_, _, [seule]) => ColonnesMontant::Unique(*seule),
        (_, _, [a, b, ..]) if nom_contient(*a, &["montant", "amount"]) => {
            let _ = b;
            ColonnesMontant::Unique(*a)
        }
        (_, _, [a, b, ..]) => ColonnesMontant::DebitCredit {
            debit: *a,
            credit: *b,
        },
        _ => return None,
    };
    let utilisees: Vec<usize> = match montant {
        ColonnesMontant::Unique(c) => vec![c],
        ColonnesMontant::DebitCredit { debit, credit } => vec![debit, credit],
    };
    let colonne_libelle = (0..largeur)
        .filter(|c| !colonnes_date.contains(c) && !utilisees.contains(c) && !candidates.contains(c))
        .max_by_key(|&c| {
            let bonus = usize::from(nom_contient(
                c,
                &["libellé", "libelle", "description", "label", "intitulé"],
            )) * 10_000;
            let longueur: usize = donnees
                .iter()
                .map(|l| l.get(c).map_or(0, String::len))
                .sum();
            bonus + longueur
        })?;
    Some(ProfilCsv {
        nom: "Profil deviné".into(),
        separateur,
        lignes_entete,
        format_date: format.into(),
        colonne_date,
        colonne_date_valeur: colonnes_date.get(1).copied(),
        colonne_libelle,
        montant,
        inverser_signe: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXEMPLE: &str = "Date;Date de valeur;Débit;Crédit;Libellé;Solde\n\
                       27/11/2026;27/11/2026;-19,99;;CB CARREF MKT 2711 LYON;1480,01\n\
                       28/11/2026;28/11/2026;;2 500,00;VIR SALAIRE ACME;3980,01\n";

    #[test]
    fn lecture_csv_debit_credit() {
        // Exemple fictif au format supposé du Crédit Mutuel, à remplacer par un relevé réel anonymisé.
        let lecteur = LecteurCsv {
            profil: ProfilCsv::credit_mutuel(),
        };
        let lignes = lecteur.lire(EXEMPLE.as_bytes()).unwrap();
        assert_eq!(lignes.len(), 2);
        assert_eq!(lignes[0].montant, Montant::centimes(-1_999));
        assert_eq!(lignes[0].libelle, "CB CARREF MKT 2711 LYON");
        assert_eq!(lignes[1].montant, Montant::centimes(250_000));
        assert!(lignes[0].date_valeur.is_some());
    }

    #[test]
    fn windows_1252_lu_correctement() {
        let mut octets =
            b"Date;Valeur;Debit;Credit;Libelle\n01/11/2026;01/11/2026;-5,00;;Caf".to_vec();
        octets.extend_from_slice(b"\xE9 de la gare\n");
        let profil = ProfilCsv {
            colonne_libelle: 4,
            ..ProfilCsv::credit_mutuel()
        };
        let lignes = LecteurCsv { profil }.lire(&octets).unwrap();
        assert_eq!(lignes[0].libelle, "Café de la gare");
    }

    #[test]
    fn date_invalide_signalee_avec_le_numero_de_ligne() {
        let contenu = "entete\n32/13/2026;;-1,00;;X;0\n";
        let lecteur = LecteurCsv {
            profil: ProfilCsv::credit_mutuel(),
        };
        let erreur = lecteur.lire(contenu.as_bytes()).unwrap_err();
        assert!(matches!(
            erreur,
            ErreurImport::LigneInvalide { ligne: 2, .. }
        ));
    }

    #[test]
    fn signe_inverse_pour_les_releves_de_carte() {
        let profil = ProfilCsv {
            montant: ColonnesMontant::Unique(2),
            inverser_signe: true,
            ..ProfilCsv::credit_mutuel()
        };
        let lignes = LecteurCsv { profil }
            .lire(b"h\n01/11/2026;01/11/2026;12,50;;ACHAT\n")
            .unwrap();
        assert_eq!(lignes[0].montant, Montant::centimes(-1_250));
    }

    #[test]
    fn separateur_et_profil_devines() {
        let sep = detecter_separateur(EXEMPLE);
        assert_eq!(sep, b';');
        let cellules = lire_cellules(EXEMPLE.as_bytes(), sep).unwrap();
        let profil = deviner_profil(&cellules, sep).unwrap();
        assert_eq!(profil.format_date, "%d/%m/%Y");
        assert_eq!(profil.lignes_entete, 1);
        assert_eq!(profil.colonne_date, 0);
        assert_eq!(profil.colonne_date_valeur, Some(1));
        assert_eq!(profil.colonne_libelle, 4);
        assert_eq!(
            profil.montant,
            ColonnesMontant::DebitCredit {
                debit: 2,
                credit: 3
            }
        );
        let lignes = lignes_depuis_cellules(&cellules, &profil).unwrap();
        assert_eq!(lignes.len(), 2);
    }

    #[test]
    fn annees_sur_deux_chiffres_devinees() {
        let csv = "Date;Libellé;Montant\n25/11/26;Café;-3,50\n26/11/26;Salaire;2000,00\n";
        let cellules = lire_cellules(csv.as_bytes(), b';').unwrap();
        let profil = deviner_profil(&cellules, b';').unwrap();
        assert_eq!(profil.format_date, "%d/%m/%y");
        let lignes = lignes_depuis_cellules(&cellules, &profil).unwrap();
        assert_eq!(
            lignes[0].date,
            pointo_core::date::nouvelle(2026, 11, 25).unwrap()
        );
    }

    #[test]
    fn profil_devine_avec_une_colonne_montant_sans_entete() {
        let csv = "2026-11-27,Café,-3.50\n2026-11-28,Salaire,2000.00\n";
        let cellules = lire_cellules(csv.as_bytes(), b',').unwrap();
        let profil = deviner_profil(&cellules, b',').unwrap();
        assert_eq!(profil.lignes_entete, 0);
        assert_eq!(profil.format_date, "%Y-%m-%d");
        assert_eq!(profil.montant, ColonnesMontant::Unique(2));
        assert_eq!(profil.colonne_libelle, 1);
    }
}

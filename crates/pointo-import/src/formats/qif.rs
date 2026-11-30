//! Lecture QIF (export depuis Microsoft Money, compte par compte) — F-31.
//!
//! Format ligne à ligne : `D` date, `T` montant, `P` tiers, `M` mémo, `N` numéro,
//! `C` état (`*` pointé, `X` rapproché), `^` fin d'enregistrement.
//! Les dates dépendent des réglages régionaux de Money : jour en premier par défaut
//! (JJ/MM/AAAA, JJ/MM/AA, JJ/MM'AA), réglable avec [`LecteurQif::mois_en_premier`].
//! Lus aussi : catégorie (`L`), ventilations (`S` catégorie, `E` mémo, `$` montant de la part).
//! Une catégorie entre crochets (`[Livret A]`) désigne un virement : elle n'est pas reprise
//! comme catégorie. Les en-têtes de comptes (`!Account`) sont ignorés : exportez compte par compte.
//! Money commence l'export par un enregistrement « Solde initial » (catégorie `[Nom du compte]`) :
//! [`extraire_solde_initial`] le retire des opérations.

use pointo_core::date::{self, Date};
use pointo_core::Devise;

use super::texte;
use super::Lecteur;
use crate::LigneVentilationImportee;
use crate::{ErreurImport, LigneImportee};

#[derive(Debug, Default)]
pub struct LecteurQif {
    /// Mettre à `true` pour un export américain (MM/JJ/AAAA).
    pub mois_en_premier: bool,
}

#[derive(Default)]
struct Brouillon {
    date: Option<(usize, String)>,
    montant: Option<(usize, String)>,
    tiers: String,
    memo: String,
    numero: Option<String>,
    pointee: bool,
    categorie: Option<String>,
    parts: Vec<(String, Option<String>, String)>,
}

impl Lecteur for LecteurQif {
    fn lire(&self, contenu: &[u8]) -> Result<Vec<LigneImportee>, ErreurImport> {
        let texte = texte::decoder(contenu);
        if !texte.lines().any(|l| l.trim_start().starts_with('!')) {
            return Err(ErreurImport::FormatInconnu);
        }
        let mut lignes = Vec::new();
        let mut courant = Brouillon::default();
        for (indice, ligne) in texte.lines().enumerate() {
            let numero = indice + 1;
            let ligne = ligne.trim_end();
            let Some(code) = ligne.chars().next() else {
                continue;
            };
            let valeur = ligne[code.len_utf8()..].trim();
            match code {
                '!' => {}
                'D' => courant.date = Some((numero, valeur.to_owned())),
                'T' | 'U' => courant.montant = Some((numero, valeur.to_owned())),
                'P' => courant.tiers = valeur.to_owned(),
                'M' => courant.memo = valeur.to_owned(),
                'N' => courant.numero = Some(valeur.to_owned()).filter(|n| !n.is_empty()),
                'C' => courant.pointee = matches!(valeur, "*" | "c" | "C" | "X" | "R"),
                'L' => courant.categorie = Some(valeur.to_owned()).filter(|n| !n.is_empty()),
                'S' => courant.parts.push((valeur.to_owned(), None, String::new())),
                'E' => {
                    if let Some(p) = courant.parts.last_mut() {
                        p.2 = valeur.to_owned();
                    }
                }
                '$' => {
                    if let Some(p) = courant.parts.last_mut() {
                        p.1 = Some(valeur.to_owned());
                    }
                }
                '^' => {
                    let fini = std::mem::take(&mut courant);
                    if fini.date.is_some() || fini.montant.is_some() {
                        lignes.push(self.convertir(fini)?);
                    }
                }
                _ => {} // A (adresse), etc. : sans intérêt ici
            }
        }
        Ok(lignes)
    }
}

impl LecteurQif {
    fn convertir(&self, b: Brouillon) -> Result<LigneImportee, ErreurImport> {
        let (ligne_date, brut_date) = b.date.ok_or(ErreurImport::LigneInvalide {
            ligne: 0,
            message: "enregistrement sans date (D)".into(),
        })?;
        let date = self
            .lire_date(&brut_date)
            .ok_or(ErreurImport::LigneInvalide {
                ligne: ligne_date,
                message: format!("date « {brut_date} »"),
            })?;
        let (ligne_montant, brut_montant) = b.montant.ok_or(ErreurImport::LigneInvalide {
            ligne: ligne_date,
            message: "enregistrement sans montant (T)".into(),
        })?;
        let montant =
            texte::montant(&brut_montant, Devise::EUR).ok_or(ErreurImport::LigneInvalide {
                ligne: ligne_montant,
                message: format!("montant « {brut_montant} »"),
            })?;
        let libelle = match (b.tiers.is_empty(), b.memo.is_empty()) {
            (false, false) if b.tiers != b.memo => format!("{} {}", b.tiers, b.memo),
            (false, _) => b.tiers.clone(),
            (true, _) => b.memo.clone(),
        };
        let mut ventilation = Vec::new();
        for (categorie, brut, memo) in b.parts {
            let brut = brut.ok_or(ErreurImport::LigneInvalide {
                ligne: ligne_date,
                message: "ventilation sans montant ($)".into(),
            })?;
            let part = texte::montant(&brut, Devise::EUR).ok_or(ErreurImport::LigneInvalide {
                ligne: ligne_date,
                message: format!("montant de ventilation « {brut} »"),
            })?;
            ventilation.push(LigneVentilationImportee {
                categorie,
                montant: part,
                memo,
            });
        }
        let somme: pointo_core::Montant = ventilation.iter().map(|v| v.montant).sum();
        if !ventilation.is_empty() && somme != montant {
            return Err(ErreurImport::LigneInvalide {
                ligne: ligne_date,
                message: format!("la ventilation ({somme}) ne totalise pas le montant ({montant})"),
            });
        }
        let mut ligne = LigneImportee::nouvelle(date, montant, libelle);
        ligne.numero_cheque = b.numero;
        ligne.tiers = Some(b.tiers).filter(|t| !t.is_empty());
        ligne.pointee = b.pointee;
        ligne.categorie = b.categorie.filter(|c| !c.starts_with('['));
        ligne.ventilation = ventilation;
        Ok(ligne)
    }

    fn lire_date(&self, texte: &str) -> Option<Date> {
        // `29/11/2026`, `29/11/26`, `29/11'26`, `29-11-2026`, `29.11.2026`
        let morceaux: Vec<&str> = texte
            .split(['/', '\'', '-', '.', ' '])
            .filter(|m| !m.is_empty())
            .collect();
        let [a, b, c] = morceaux[..] else { return None };
        let (jour, mois) = if self.mois_en_premier { (b, a) } else { (a, b) };
        let mut annee: i32 = c.trim().parse().ok()?;
        if c.trim().len() <= 2 {
            annee += if annee < 70 { 2000 } else { 1900 };
        }
        date::nouvelle(annee, mois.trim().parse().ok()?, jour.trim().parse().ok()?)
    }
}

/// Retire le « Solde initial » placé par Money en tête d'export et le renvoie.
pub fn extraire_solde_initial(lignes: &mut Vec<LigneImportee>) -> Option<crate::SoldeInitial> {
    const NOMS: [&str; 4] = [
        "solde initial",
        "solde d'ouverture",
        "solde de départ",
        "opening balance",
    ];
    let premiere = lignes.first()?;
    let nom = premiere.libelle.trim().to_lowercase();
    if !NOMS.contains(&nom.as_str()) {
        return None;
    }
    let l = lignes.remove(0);
    Some(crate::SoldeInitial {
        date: l.date,
        montant: l.montant,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::Montant;

    /// Exemple fictif au style d'un export Money, à remplacer par un export réel anonymisé.
    const EXEMPLE: &str = "!Type:Bank\nD27/11/2026\nT-19,99\nPCarrefour\nMCourses\nCX\n^\n\
D28/11'26\nT2 500,00\nPSalaire ACME\nN0042\n^\n";

    #[test]
    fn export_money_jour_en_premier() {
        let lignes = LecteurQif::default().lire(EXEMPLE.as_bytes()).unwrap();
        assert_eq!(lignes.len(), 2);
        assert_eq!(lignes[0].date, date::nouvelle(2026, 11, 27).unwrap());
        assert_eq!(lignes[0].montant, Montant::centimes(-1_999));
        assert_eq!(lignes[0].libelle, "Carrefour Courses");
        assert_eq!(lignes[1].date, date::nouvelle(2026, 11, 28).unwrap());
        assert_eq!(lignes[1].montant, Montant::centimes(250_000));
        assert_eq!(lignes[1].numero_cheque.as_deref(), Some("0042"));
    }

    #[test]
    fn date_americaine_et_annee_a_deux_chiffres() {
        let lecteur = LecteurQif {
            mois_en_premier: true,
        };
        let lignes = lecteur.lire(b"!Type:Bank\nD11/29/26\nT-1.00\n^\n").unwrap();
        assert_eq!(lignes[0].date, date::nouvelle(2026, 11, 29).unwrap());
    }

    #[test]
    fn categorie_etat_et_ventilation() {
        let qif = "!Type:Bank\nD27/11/2026\nT-61,50\nPCarrefour\nCc\nLAlimentation:Supermarché\n\
SAlimentation:Supermarché\nEcourses\n$-42,10\nSMaison\n$-12,90\nSHygiène\n$-6,50\n^\n\
D28/11/2026\nT-100,00\nPLivret\nL[Livret A]\n^\n";
        let lignes = LecteurQif::default().lire(qif.as_bytes()).unwrap();
        assert!(lignes[0].pointee);
        assert_eq!(lignes[0].tiers.as_deref(), Some("Carrefour"));
        assert_eq!(
            lignes[0].categorie.as_deref(),
            Some("Alimentation:Supermarché")
        );
        assert_eq!(lignes[0].ventilation.len(), 3);
        assert_eq!(lignes[0].ventilation[0].memo, "courses");
        assert_eq!(lignes[0].ventilation[2].montant, Montant::centimes(-650));
        assert_eq!(
            lignes[1].categorie, None,
            "un virement n'est pas une catégorie"
        );
        let faux = "!Type:Bank\nD27/11/2026\nT-61,50\nSA\n$-1,00\n^\n";
        assert!(LecteurQif::default().lire(faux.as_bytes()).is_err());
    }

    #[test]
    fn erreurs_signalees() {
        assert!(matches!(
            LecteurQif::default().lire(b"Date;Libelle"),
            Err(ErreurImport::FormatInconnu)
        ));
        assert!(matches!(
            LecteurQif::default().lire(b"!Type:Bank\nD32/13/2026\nT-1\n^\n"),
            Err(ErreurImport::LigneInvalide { ligne: 2, .. })
        ));
    }
}

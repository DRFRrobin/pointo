//! Chèque photographié, lu sur le PC sans IA : montant (en chiffres, vérifié avec le montant
//! en lettres quand il est lisible), bénéficiaire (« à l'ordre de »), date d'émission
//! (« À Lyon, le 12/12/2026 »), numéro du chèque et titulaire du compte.
//!
//! L'écriture à la main est souvent mal lue : chaque champ reçoit une confiance prudente et
//! l'écran de validation met en orange ce qui doit être vérifié.

use std::sync::LazyLock;

use pointo_core::date::Date;
use pointo_core::{Devise, Montant};
use pointo_ia::TicketExtrait;
use regex::Regex;

use crate::extraction::{dates, montants, nom_lisible, re};

/// Plus gros montant accepté (centimes) : au-delà, c'est une erreur de lecture.
const MONTANT_MAX: i64 = 10_000_000;

/// Mentions imprimées sur tout chèque français, jamais sur un ticket de caisse.
static MENTIONS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"\b(PAYEZ CONTRE CE CHEQUE|CONTRE CE CHEQUE|NON ENDOSSABLE|SAUF AU PROFIT D)")
});
/// Ligne du bénéficiaire : « à Garage Martin », « à l'ordre de Garage Martin ».
static BENEFICIAIRE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(?:A L.?\s?ORDRE DE|A L.?\s?ORDRE D.|ORDRE DE|A)\s*:?\s+(.+)$"));
/// La mention « à » ou « à l'ordre de » seule sur sa ligne (le nom écrit à la main suit).
static A_SEUL: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:A|A L.?\s?ORDRE DE|ORDRE DE)\s*:?$"));
/// Lignes qui commencent par « à » sans être celle du bénéficiaire.
static PAS_BENEFICIAIRE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"\b(PAYABLE|PAYEZ|ENDOSSABLE|CHEQUE|BANQUE|COMPTE|AGENCE|SOMME DE|EUROS?|LE \d)\b|€")
});
/// Numéro imprimé : « Chèque n° 8123456 », « N° de chèque : 8123456 », « N° 8123456 ».
static NUMERO: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?:CHEQUE\s*N\s*[°O]?|N\s*[°O]\s*(?:DE\s+)?(?:CHEQUE)?|NUMERO(?:\s+DE\s+CHEQUE)?)\s*\.?\s*:?\s*(\d[\d ]{5,9}\d)\b",
    )
});
/// Premier groupe de sept chiffres d'une ligne de chiffres (bande magnétique CMC7).
static GROUPE_CMC7: LazyLock<Regex> = LazyLock::new(|| re(r"^\D{0,3}(\d{7})\b"));
/// Montant sans centimes près de « € » ou « EUR » : « 125 € », « EUR 125 ».
static EUROS_ENTIERS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?:^|[^\d,.])(\d{1,7})\s?(?:€|EUROS?\b|EUR\b)|(?:€|\bEUR)\s?(\d{1,7})(?:\s|$)")
});
/// Titulaire imprimé : « M. Jean Exemple », « Mme Exemple », « M ou Mme Exemple ».
static TITULAIRE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"^(?:M\.?|MR|MME|MLLE|MONSIEUR|MADAME|M OU MME|M\. OU MME|M ET MME|M\. ET MME)\s+[A-Z]")
});

/// Les lignes lues (normalisées) sont-elles celles d'un chèque ?
pub fn est_un_cheque(normalisees: &[String]) -> bool {
    normalisees.iter().any(|l| MENTIONS.is_match(l))
}

/// Une ligne de la bande du bas : surtout des chiffres (au moins 20).
fn ligne_cmc7(l: &str) -> bool {
    let chiffres = l.chars().filter(char::is_ascii_digit).count();
    chiffres >= 20 && chiffres * 10 >= l.chars().filter(|c| !c.is_whitespace()).count() * 7
}

/// Numéro du chèque et sa confiance : imprimé en clair, sinon le début de la bande du bas.
fn numero(normalisees: &[String]) -> Option<(String, u8)> {
    for l in normalisees {
        if let Some(c) = NUMERO.captures(l) {
            if let Some(n) = pointo_ia::numero_de_cheque(&c[1]) {
                return Some((n, 85));
            }
        }
    }
    normalisees
        .iter()
        .filter(|l| ligne_cmc7(l))
        .find_map(|l| GROUPE_CMC7.captures(l).map(|c| (c[1].to_owned(), 60)))
}

/// Montant écrit en chiffres (centimes) : de préférence sur une ligne avec « € ».
fn montant_en_chiffres(normalisees: &[String]) -> Option<i64> {
    let utiles = || {
        normalisees
            .iter()
            .filter(|l| !ligne_cmc7(l) && !NUMERO.is_match(l))
    };
    let valide = |m: &i64| (1..=MONTANT_MAX).contains(m);
    let avec_devise = |l: &&String| l.contains('€') || l.contains("EUR");
    utiles()
        .filter(avec_devise)
        .find_map(|l| montants(l).into_iter().find(valide))
        .or_else(|| utiles().find_map(|l| montants(l).into_iter().find(valide)))
        .or_else(|| {
            utiles().find_map(|l| {
                EUROS_ENTIERS.captures(l).and_then(|c| {
                    let e: i64 = c.get(1).or(c.get(2))?.as_str().parse().ok()?;
                    Some(e * 100).filter(valide)
                })
            })
        })
}

/// Valeur d'un mot de nombre en français (normalisé, sans accents).
fn valeur(mot: &str) -> Option<i64> {
    Some(match mot {
        "ZERO" => 0,
        "UN" | "UNE" => 1,
        "DEUX" => 2,
        "TROIS" => 3,
        "QUATRE" => 4,
        "CINQ" => 5,
        "SIX" => 6,
        "SEPT" => 7,
        "HUIT" => 8,
        "NEUF" => 9,
        "DIX" => 10,
        "ONZE" => 11,
        "DOUZE" => 12,
        "TREIZE" => 13,
        "QUATORZE" => 14,
        "QUINZE" => 15,
        "SEIZE" => 16,
        "VINGT" | "VINGTS" => 20,
        "TRENTE" => 30,
        "QUARANTE" => 40,
        "CINQUANTE" => 50,
        "SOIXANTE" => 60,
        "SEPTANTE" => 70,
        "HUITANTE" | "OCTANTE" => 80,
        "NONANTE" => 90,
        _ => return None,
    })
}

/// Un nombre écrit en lettres (« deux mille trois cent quatre-vingt-dix-sept »). `None` si un
/// mot n'est pas un mot de nombre.
fn nombre_en_lettres(mots: &[&str]) -> Option<i64> {
    if mots.is_empty() {
        return None;
    }
    let (mut total, mut courant) = (0_i64, 0_i64);
    for mot in mots {
        match *mot {
            "ET" => {}
            "CENT" | "CENTS" => courant = courant.max(1) * 100,
            "MILLE" => {
                total += courant.max(1) * 1_000;
                courant = 0;
            }
            "MILLION" | "MILLIONS" => {
                total += courant.max(1) * 1_000_000;
                courant = 0;
            }
            m => {
                let v = valeur(m)?;
                // « quatre-vingt » : 4 × 20.
                if v == 20 && courant % 100 == 4 {
                    courant += 76;
                } else {
                    courant += v;
                }
            }
        }
    }
    Some(total + courant)
}

/// Montant écrit en lettres sur le chèque (« cent vingt-cinq euros cinquante »), en centimes.
pub fn montant_en_lettres(normalisees: &[String]) -> Option<i64> {
    let texte = normalisees
        .iter()
        .filter(|l| !ligne_cmc7(l))
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    let mots: Vec<&str> = texte
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|m| !m.is_empty())
        .collect();
    let i = mots.iter().position(|m| *m == "EURO" || *m == "EUROS")?;
    // Les mots de nombre juste avant « euros ».
    let debut = mots[..i]
        .iter()
        .rposition(|m| {
            valeur(m).is_none()
                && !matches!(
                    *m,
                    "ET" | "CENT" | "CENTS" | "MILLE" | "MILLION" | "MILLIONS"
                )
        })
        .map_or(0, |p| p + 1);
    let euros = nombre_en_lettres(&mots[debut..i])?;
    // Les centimes, après « euros » (« et cinquante centimes », « cinquante »).
    let suite: Vec<&str> = mots[i + 1..]
        .iter()
        .copied()
        .skip_while(|m| *m == "ET")
        .take_while(|m| valeur(m).is_some() || matches!(*m, "ET" | "CENT" | "CENTS"))
        .collect();
    let centimes = nombre_en_lettres(&suite).filter(|c| *c < 100).unwrap_or(0);
    let total = euros * 100 + centimes;
    (1..=MONTANT_MAX).contains(&total).then_some(total)
}

/// Bénéficiaire : le nom écrit après « à » (ou sur la ligne qui suit un « à » seul).
fn beneficiaire(lignes: &[String], normalisees: &[String]) -> Option<String> {
    for (i, n) in normalisees.iter().enumerate() {
        let n = n.trim();
        let original = || lignes[i].trim();
        let nom = if A_SEUL.is_match(n) {
            match (lignes.get(i + 1), normalisees.get(i + 1)) {
                (Some(l), Some(suivante)) if !PAS_BENEFICIAIRE.is_match(suivante) => {
                    l.trim().to_owned()
                }
                _ => continue,
            }
        } else if let Some(c) = BENEFICIAIRE.captures(n) {
            if PAS_BENEFICIAIRE.is_match(n) || !dates(n).is_empty() {
                continue;
            }
            // Même nombre de caractères avant le nom dans la ligne lue et normalisée.
            let avant = n[..c.get(1).map_or(0, |m| m.start())].chars().count();
            original().chars().skip(avant).collect()
        } else {
            continue;
        };
        let nom = nom.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
        if nom.chars().filter(|c| c.is_alphabetic()).count() >= 3 {
            return Some(nom_lisible(&nom));
        }
    }
    None
}

/// Date d'émission : celle de la ligne « … le 12/12/2026 », sinon la première lue.
fn date_d_emission(normalisees: &[String]) -> Option<(Date, u8)> {
    let avec_le = normalisees
        .iter()
        .filter(|l| l.contains("LE ") || l.contains(" LE"))
        .find_map(|l| dates(l).into_iter().next());
    match avec_le {
        Some(d) => Some((d, 80)),
        None => normalisees
            .iter()
            .filter(|l| !ligne_cmc7(l))
            .find_map(|l| dates(l).into_iter().next())
            .map(|d| (d, 50)),
    }
}

/// Titulaire du compte imprimé sur le chèque (« M. Jean Exemple »).
fn titulaire(lignes: &[String], normalisees: &[String]) -> Option<String> {
    normalisees
        .iter()
        .position(|l| TITULAIRE.is_match(l.trim()))
        .map(|i| nom_lisible(lignes[i].trim()))
}

/// Le chèque lu, rangé comme un ticket : le bénéficiaire dans `commercant`, aucun article,
/// « Chèque » comme moyen de paiement.
pub fn lire(lignes: &[String], normalisees: &[String], _aujourd_hui: Date) -> TicketExtrait {
    let chiffres = montant_en_chiffres(normalisees);
    let lettres = montant_en_lettres(normalisees);
    // En cas de désaccord, le montant en lettres fait foi : il est gardé, en orange.
    let (total, confiance_total) = match (chiffres, lettres) {
        (Some(c), Some(l)) if c == l => (c, 95),
        (_, Some(l)) if chiffres.is_some() => (l, 40),
        (Some(c), None) => (c, 60),
        (None, Some(l)) => (l, 65),
        _ => (0, 0),
    };
    let mut confiance = vec![("total".to_owned(), confiance_total)];
    let date = date_d_emission(normalisees);
    if let Some((_, c)) = date {
        confiance.push(("date".into(), c));
    }
    let beneficiaire = beneficiaire(lignes, normalisees);
    confiance.push((
        "commercant".into(),
        if beneficiaire.is_some() { 55 } else { 0 },
    ));
    let numero = numero(normalisees);
    if let Some((_, c)) = &numero {
        confiance.push(("numero".into(), *c));
    }
    TicketExtrait {
        commercant: beneficiaire,
        date: date.map(|(d, _)| d),
        total_ttc: Montant::centimes(total),
        devise: Devise::EUR,
        moyen_paiement: Some("Chèque".into()),
        articles: Vec::new(),
        confiance,
        numero_cheque: numero.map(|(n, _)| n),
        emetteur_cheque: titulaire(lignes, normalisees),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extraction::{analyser, normaliser};

    fn jour(a: i32, m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(a, m, j).unwrap()
    }

    fn lignes(texte: &str) -> Vec<String> {
        texte.lines().map(|l| l.trim().to_owned()).collect()
    }

    fn normalisees(texte: &str) -> Vec<String> {
        lignes(texte).iter().map(|l| normaliser(l)).collect()
    }

    const CHEQUE: &str = "BANQUE EXEMPLE                Chèque n° 8123456
        Payez contre ce chèque   cent vingt-cinq euros cinquante     € 125,50
        à Garage Martin
        Payable à Agence Centre          À Lyon, le 10/12/2026
        M. Jean Exemple
        12 rue des Lilas 69002 Lyon
        Chèque non endossable sauf au profit d'une banque
        8123456 069001234567 012345678901";

    fn confiance(t: &TicketExtrait, champ: &str) -> Option<u8> {
        t.confiance
            .iter()
            .find(|(c, _)| c == champ)
            .map(|(_, v)| *v)
    }

    #[test]
    fn cheque_complet() {
        let a = analyser(&lignes(CHEQUE), jour(2026, 12, 13));
        let t = a.ticket;
        assert_eq!(t.total_ttc, Montant::centimes(12_550));
        assert_eq!(confiance(&t, "total"), Some(95));
        assert_eq!(t.commercant.as_deref(), Some("Garage Martin"));
        assert_eq!(t.date, Some(jour(2026, 12, 10)));
        assert_eq!(t.numero_cheque.as_deref(), Some("8123456"));
        assert_eq!(t.emetteur_cheque.as_deref(), Some("M. Jean Exemple"));
        assert_eq!(t.moyen_paiement.as_deref(), Some("Chèque"));
        assert!(t.articles.is_empty());
        assert!(t.est_un_cheque());
        assert!(a.genre.is_none());
    }

    #[test]
    fn un_ticket_n_est_pas_un_cheque() {
        let n = normalisees("CARREFOUR\nTOTAL TTC 4,50\nCHEQUE 4,50");
        assert!(!est_un_cheque(&n));
        assert!(est_un_cheque(&normalisees("Payez contre ce chèque")));
    }

    #[test]
    fn numero_de_la_bande_du_bas_si_rien_n_est_imprime() {
        let n = normalisees("Payez contre ce chèque\n8123456 069001234567 012345678901");
        assert_eq!(numero(&n), Some(("8123456".into(), 60)));
        let n = normalisees("N° 0001234\n");
        assert_eq!(numero(&n), Some(("0001234".into(), 85)));
    }

    #[test]
    fn montants_en_lettres() {
        let m = |t: &str| montant_en_lettres(&normalisees(t));
        assert_eq!(m("cent vingt-cinq euros cinquante"), Some(12_550));
        assert_eq!(
            m("Payez contre ce chèque quatre-vingt-dix-sept euros"),
            Some(9_700)
        );
        assert_eq!(
            m("deux mille trois cent soixante-et-onze euros et dix centimes"),
            Some(237_110)
        );
        assert_eq!(m("mille euros"), Some(100_000));
        assert_eq!(m("quatre-vingts euros"), Some(8_000));
        assert_eq!(m("deux cents euros"), Some(20_000));
        assert_eq!(m("aucun montant"), None);
    }

    #[test]
    fn desaccord_chiffres_et_lettres_les_lettres_font_foi() {
        let t = lire(
            &lignes("Payez contre ce chèque cent euros\n€ 1000,00\nà Exemple SARL"),
            &normalisees("Payez contre ce chèque cent euros\n€ 1000,00\nà Exemple SARL"),
            jour(2026, 12, 13),
        );
        assert_eq!(t.total_ttc, Montant::centimes(10_000));
        assert_eq!(confiance(&t, "total"), Some(40));
    }

    #[test]
    fn beneficiaire_sur_la_ligne_suivante_et_montant_sans_centimes() {
        let texte = "Payez contre ce chèque\nà\nLéa Dupont\n45 €\nÀ Paris le 01/12/2026";
        let t = lire(&lignes(texte), &normalisees(texte), jour(2026, 12, 13));
        assert_eq!(t.commercant.as_deref(), Some("Léa Dupont"));
        assert_eq!(t.total_ttc, Montant::centimes(4_500));
        assert_eq!(t.date, Some(jour(2026, 12, 1)));
        assert_eq!(t.numero_cheque, None);
    }
}

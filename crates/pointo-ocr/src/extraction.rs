//! Du texte lu au ticket : montant, date, commerçant et moyen de paiement, trouvés par des
//! règles écrites pour les tickets de caisse français (« TOTAL TTC », « NET À PAYER »,
//! 28/11/2026, « 28 nov. 2026 »…). Sans IA : ce qui n'est pas sûr reçoit une confiance basse
//! et apparaît en orange sur l'écran de validation.

use std::sync::LazyLock;

use pointo_core::date::{self, Date};
use pointo_core::{Devise, Montant};
use pointo_ia::{ArticleExtrait, TicketExtrait};
use regex::Regex;

/// Plus gros total accepté (centimes) : au-delà, c'est une erreur de lecture.
const TOTAL_MAX: i64 = 10_000_000;
/// Nombre de lignes du haut où chercher le nom du commerçant.
const LIGNES_ENTETE: usize = 6;

fn re(motif: &str) -> Regex {
    // Motifs écrits ici, vérifiés par les tests : ne peuvent pas échouer.
    Regex::new(motif).unwrap_or_else(|e| panic!("motif invalide {motif} : {e}"))
}

/// Un montant à deux décimales, éventuellement suivi de « € » (souvent lu « E » ou « C »).
static MONTANT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?:^|[^\d,.])(-?\d{1,3}(?:[ .]\d{3})+|-?\d{1,6})\s?[,.]\s?(\d{2})(?:\s?(?:€|EUR|E|C))?(?:[^\d]|$)",
    )
});
static DATE_CHIFFRES: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?:^|\D)(\d{1,2})\s?[/.\-]\s?(\d{1,2})\s?[/.\-]\s?(\d{4}|\d{2})(?:\D|$)")
});
static DATE_ISO: LazyLock<Regex> = LazyLock::new(|| re(r"(?:^|\D)(\d{4})-(\d{2})-(\d{2})(?:\D|$)"));
static DATE_MOIS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(\d{1,2})(?:ER)?\s+(JANV|FEVR|FEV|MARS|AVR|MAI|JUIN|JUIL|AOUT|SEPT|OCT|NOV|DEC)[A-Z]*\.?\s+(\d{4})\b",
    )
});
/// Lignes qui contiennent un montant mais pas le total.
static EXCLUSIONS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(SOUS[ -]?TOTAL|S/TOTAL|HT|TVA|REMISES?|ECONOMIES?|RENDU|RENDUE|MONNAIE|AVANTAGES?|FIDELITE|CAGNOTTE|POINTS?|BON D.ACHAT|COUPONS?)\b",
    )
});
static TOTAL_FORT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(NET A PAYER|A PAYER|TOTAL TTC|MONTANT TTC|TOTAL EUR|TOTAL EUROS?|MONTANT DU|TOTAL A REGLER|TOTAL DU)\b",
    )
});
static TOTAL: LazyLock<Regex> = LazyLock::new(|| re(r"\bTOTAL\b"));
static PAIEMENT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(CB|C\.B\.?|CARTE|CARTE BANCAIRE|VISA|MASTERCARD|MAESTRO|PAIEMENT|REGLEMENT|ESPECES|MONTANT|SANS CONTACT|DEBIT)\b",
    )
});
static CARTE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"\b(CB|C\.B\.?|CARTE|VISA|MASTERCARD|MAESTRO|SANS CONTACT|CONTACTLESS)\b")
});
static ESPECES: LazyLock<Regex> = LazyLock::new(|| re(r"\bESPECES\b"));
static CHEQUE: LazyLock<Regex> = LazyLock::new(|| re(r"\bCHEQUES?\b"));
/// Lignes d'en-tête qui ne sont pas le nom du commerçant.
static PAS_UN_NOM: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(TICKET|BIENVENUE|MERCI|TEL|FAX|SIRET|SIREN|RCS|TVA|NAF|APE|WWW|HTTPS?|RUE|AVENUE|AV|BD|BOULEVARD|ROUTE|PLACE|CHEMIN|ALLEE|IMPASSE|QUAI|CEDEX|CAISSE|CAISSIER|CAISSIERE|DATE|HEURE|MAGASIN N|CLIENT|FACTURE|DUPLICATA)\b|@|\b\d{5}\b|\d{2}[ .]\d{2}[ .]\d{2}[ .]\d{2}",
    )
});

/// Majuscules sans accents, pour comparer sans se soucier de la façon dont le ticket est écrit.
pub fn normaliser(texte: &str) -> String {
    texte
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'À' | 'Á' | 'Â' | 'Ä' | 'Ã' => 'A',
            'ç' | 'Ç' => 'C',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'î' | 'ï' | 'í' | 'Î' | 'Ï' | 'Í' => 'I',
            'ô' | 'ö' | 'ó' | 'Ô' | 'Ö' | 'Ó' => 'O',
            'ù' | 'û' | 'ü' | 'ú' | 'Ù' | 'Û' | 'Ü' | 'Ú' => 'U',
            'ÿ' | 'Ÿ' => 'Y',
            c => c.to_ascii_uppercase(),
        })
        .collect()
}

/// Montants (centimes) trouvés sur une ligne normalisée, de gauche à droite.
pub fn montants(ligne: &str) -> Vec<i64> {
    // Le « O » lu à la place d'un zéro entre deux chiffres ou avant la virgule.
    let corrigee: String = {
        let c: Vec<char> = ligne.chars().collect();
        c.iter()
            .enumerate()
            .map(|(i, &x)| {
                let chiffre = |j: Option<usize>| {
                    j.and_then(|j| c.get(j))
                        .is_some_and(|y| y.is_ascii_digit() || *y == ',' || *y == '.')
                };
                let bord =
                    |j: Option<usize>| j.and_then(|j| c.get(j)).is_none_or(|y| !y.is_alphabetic());
                let (avant, apres) = (i.checked_sub(1), Some(i + 1));
                if x == 'O' && ((chiffre(avant) && bord(apres)) || (bord(avant) && chiffre(apres)))
                {
                    '0'
                } else {
                    x
                }
            })
            .collect()
    };
    let mut trouves = Vec::new();
    let mut debut = 0;
    while let Some(c) = MONTANT.captures_at(&corrigee, debut) {
        let entier: String = c[1].chars().filter(|x| x.is_ascii_digit()).collect();
        let negatif = c[1].starts_with('-');
        if let (Ok(e), Ok(d)) = (entier.parse::<i64>(), c[2].parse::<i64>()) {
            let v = e * 100 + d;
            trouves.push(if negatif { -v } else { v });
        }
        // Reprendre juste après les décimales (le caractère final peut ouvrir le montant suivant).
        debut = c.get(2).map_or(corrigee.len(), |m| m.end());
    }
    trouves
}

fn a_des_lettres(ligne: &str, minimum: usize) -> bool {
    ligne.chars().filter(|c| c.is_alphabetic()).count() >= minimum
}

/// Total le plus probable, avec sa confiance (0 à 100) et l'index de sa ligne.
fn total(lignes: &[String]) -> Option<(i64, u8, usize)> {
    let mut candidats: Vec<(u8, i64, usize)> = Vec::new();
    for (i, l) in lignes.iter().enumerate() {
        if EXCLUSIONS.is_match(l) {
            continue;
        }
        let force = if TOTAL_FORT.is_match(l) {
            3
        } else if TOTAL.is_match(l) {
            2
        } else if PAIEMENT.is_match(l) {
            1
        } else {
            continue;
        };
        // Le montant est sur la ligne, ou seul sur la suivante.
        let montant = montants(l).last().copied().or_else(|| {
            lignes
                .get(i + 1)
                .filter(|s| !a_des_lettres(s, 3))
                .and_then(|s| montants(s).last().copied())
        });
        if let Some(m) = montant.filter(|m| *m > 0 && *m < TOTAL_MAX) {
            candidats.push((force, m, i));
        }
    }
    let meilleur = candidats
        .iter()
        .copied()
        .max_by_key(|(force, m, _)| (*force, *m))?;
    let confirmations = candidats
        .iter()
        .filter(|c| c.1 == meilleur.1 && c.2 != meilleur.2)
        .count();
    let base: u8 = match meilleur.0 {
        3 => 85,
        2 => 75,
        _ => 60,
    };
    let confiance = if confirmations > 0 {
        base.saturating_add(10).min(95)
    } else {
        base
    };
    Some((meilleur.1, confiance, meilleur.2))
}

/// À défaut de ligne « TOTAL » : le montant le plus souvent écrit, puis le plus grand.
fn total_de_secours(lignes: &[String]) -> Option<i64> {
    let mut tous: Vec<i64> = lignes
        .iter()
        .filter(|l| !EXCLUSIONS.is_match(l))
        .flat_map(|l| montants(l))
        .filter(|m| *m > 0 && *m < TOTAL_MAX)
        .collect();
    tous.sort_unstable();
    let mut meilleur: Option<(usize, i64)> = None;
    for groupe in tous.chunk_by(|a, b| a == b) {
        let cle = (groupe.len(), groupe[0]);
        if meilleur.is_none_or(|m| cle > m) {
            meilleur = Some(cle);
        }
    }
    meilleur.map(|(_, m)| m)
}

const MOIS: [&str; 12] = [
    "JANV", "FEV", "MARS", "AVR", "MAI", "JUIN", "JUIL", "AOUT", "SEPT", "OCT", "NOV", "DEC",
];

fn annee(texte: &str) -> Option<i32> {
    let a: i32 = texte.parse().ok()?;
    Some(if texte.len() == 2 { 2000 + a } else { a })
}

/// Dates écrites sur une ligne normalisée.
fn dates(ligne: &str) -> Vec<Date> {
    let mut d = Vec::new();
    for c in DATE_ISO.captures_iter(ligne) {
        if let (Ok(a), Ok(m), Ok(j)) = (c[1].parse(), c[2].parse(), c[3].parse()) {
            d.extend(date::nouvelle(a, m, j));
        }
    }
    for c in DATE_CHIFFRES.captures_iter(ligne) {
        if let (Ok(j), Ok(m), Some(a)) = (c[1].parse(), c[2].parse(), annee(&c[3])) {
            d.extend(date::nouvelle(a, m, j));
        }
    }
    for c in DATE_MOIS.captures_iter(ligne) {
        let mois = MOIS
            .iter()
            .position(|m| c[2].starts_with(m) || (*m == "FEV" && c[2].starts_with("FEVR")));
        if let (Ok(j), Some(m), Ok(a)) = (c[1].parse(), mois, c[3].parse()) {
            d.extend(date::nouvelle(a, m as u32 + 1, j));
        }
    }
    d
}

/// Date du ticket : la première plausible (pas dans le futur, moins de trois ans).
fn date_du_ticket(lignes: &[String], aujourd_hui: Date) -> Option<(Date, u8)> {
    let toutes: Vec<Date> = lignes.iter().flat_map(|l| dates(l)).collect();
    let plausible = toutes.iter().copied().find(|d| {
        let ecart = date::jours_entre(*d, aujourd_hui);
        (-1..=3 * 366).contains(&ecart)
    });
    match plausible {
        Some(d) => Some((d, 85)),
        None => toutes.first().map(|d| (*d, 40)),
    }
}

/// « CARREFOUR MARKET » devient « Carrefour Market » ; un nom déjà en minuscules est gardé.
fn nom_lisible(texte: &str) -> String {
    let propre = texte.split_whitespace().collect::<Vec<_>>().join(" ");
    let lettres: Vec<char> = propre.chars().filter(|c| c.is_alphabetic()).collect();
    if lettres.iter().any(|c| c.is_lowercase()) {
        return propre;
    }
    let mut precedent_lettre = false;
    propre
        .chars()
        .map(|c| {
            let sortie: String = if precedent_lettre {
                c.to_lowercase().collect()
            } else {
                c.to_uppercase().collect()
            };
            precedent_lettre = c.is_alphabetic();
            sortie
        })
        .collect()
}

/// Nom du commerçant : première ligne du haut qui ressemble à un nom (pas une adresse, un
/// téléphone ou un message d'accueil).
fn commercant(lignes: &[String], normalisees: &[String]) -> Option<String> {
    lignes
        .iter()
        .zip(normalisees)
        .take(LIGNES_ENTETE)
        .find(|(_, n)| {
            let lettres = n.chars().filter(|c| c.is_alphabetic()).count();
            let visibles = n.chars().filter(|c| !c.is_whitespace()).count();
            lettres >= 3
                && lettres * 2 >= visibles
                && !PAS_UN_NOM.is_match(n)
                && montants(n).is_empty()
                && dates(n).is_empty()
        })
        .map(|(l, _)| nom_lisible(l))
}

fn moyen_paiement(normalisees: &[String]) -> Option<String> {
    let cherche = |r: &Regex| normalisees.iter().any(|l| r.is_match(l));
    if cherche(&CARTE) {
        Some("Carte bancaire".into())
    } else if cherche(&ESPECES) {
        Some("Espèces".into())
    } else if cherche(&CHEQUE) {
        Some("Chèque".into())
    } else {
        None
    }
}

/// Lignes d'articles (libellé et prix) au-dessus du total. Elles ne sont gardées que si leur
/// somme tombe juste : une erreur de lecture sur un prix rendrait la liste trompeuse.
fn articles(lignes: &[String], normalisees: &[String], ligne_total: usize) -> Vec<ArticleExtrait> {
    let mut trouves = Vec::new();
    for (l, n) in lignes.iter().zip(normalisees).take(ligne_total) {
        if EXCLUSIONS.is_match(n) || TOTAL.is_match(n) || PAIEMENT.is_match(n) {
            continue;
        }
        let Some(&prix) = montants(n).last() else {
            continue;
        };
        // Libellé : ce qui précède le dernier chiffre du prix, sans le prix lui-même.
        let libelle: String = l
            .split("  ")
            .next()
            .unwrap_or(l)
            .trim_end_matches(|c: char| !c.is_alphabetic())
            .trim()
            .to_owned();
        if prix <= 0 || !a_des_lettres(&libelle, 2) {
            continue;
        }
        trouves.push(ArticleExtrait {
            libelle: nom_lisible(&libelle),
            quantite: None,
            prix: Montant::centimes(prix),
            categorie_proposee: None,
        });
    }
    trouves
}

/// Ticket proposé à partir des lignes lues, de haut en bas.
pub fn extraire(lignes: &[String], aujourd_hui: Date) -> TicketExtrait {
    let normalisees: Vec<String> = lignes.iter().map(|l| normaliser(l)).collect();
    let (total_centimes, confiance_total, ligne_total) = match total(&normalisees) {
        Some(t) => t,
        None => (
            total_de_secours(&normalisees).unwrap_or(0),
            40,
            normalisees.len(),
        ),
    };
    let mut articles = articles(lignes, &normalisees, ligne_total);
    let somme: i64 = articles.iter().map(|a| a.prix.en_centimes()).sum();
    if somme != total_centimes {
        articles.clear();
    }
    let date = date_du_ticket(&normalisees, aujourd_hui);
    let commercant = commercant(lignes, &normalisees);
    let mut confiance = vec![("total".to_owned(), confiance_total)];
    if let Some((_, c)) = date {
        confiance.push(("date".into(), c));
    }
    if commercant.is_some() {
        confiance.push(("commercant".into(), 55));
    }
    TicketExtrait {
        commercant,
        date: date.map(|(d, _)| d),
        total_ttc: Montant::centimes(total_centimes),
        devise: Devise::EUR,
        moyen_paiement: moyen_paiement(&normalisees),
        articles,
        confiance,
    }
}

/// Clé de comparaison d'un nom : lettres et chiffres seulement, sans accents.
fn cle(nom: &str) -> String {
    normaliser(nom)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// Rapproche le commerçant lu d'un nom déjà connu de Pointo (tiers existants, tickets déjà
/// corrigés) : « CARREFOUR MKT » lu devient « Carrefour Market » s'il est connu ainsi. Cherche
/// aussi un nom connu dans les premières lignes, quand le nom lu n'a rien donné.
pub fn nom_connu(commercant: Option<&str>, lignes: &[String], connus: &[String]) -> Option<String> {
    const SIMILITUDE_MIN: f64 = 0.92;
    const LONGUEUR_MIN: usize = 4;
    let connus: Vec<(&String, String)> = connus
        .iter()
        .map(|n| (n, cle(n)))
        .filter(|(_, c)| c.len() >= 3)
        .collect();
    if let Some(lu) = commercant.map(cle).filter(|c| !c.is_empty()) {
        let exact = connus.iter().find(|(_, c)| *c == lu);
        let proche = || {
            connus
                .iter()
                .map(|(n, c)| (n, strsim::jaro_winkler(c, &lu)))
                .filter(|(_, s)| *s >= SIMILITUDE_MIN)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(n, _)| *n)
        };
        if let Some(n) = exact.map(|(n, _)| *n).or_else(proche) {
            return Some(n.clone());
        }
    }
    // Un nom connu (assez long pour ne pas tomber par hasard) écrit en haut du ticket.
    let haut: Vec<String> = lignes.iter().take(LIGNES_ENTETE).map(|l| cle(l)).collect();
    connus
        .iter()
        .filter(|(_, c)| c.len() >= LONGUEUR_MIN)
        .filter(|(_, c)| haut.iter().any(|l| l.contains(c.as_str())))
        .max_by_key(|(_, c)| c.len())
        .map(|(n, _)| (*n).clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour(a: i32, m: u32, j: u32) -> Date {
        date::nouvelle(a, m, j).unwrap()
    }

    fn lignes(texte: &str) -> Vec<String> {
        texte.lines().map(|l| l.trim().to_owned()).collect()
    }

    fn confiance(t: &TicketExtrait, champ: &str) -> Option<u8> {
        t.confiance
            .iter()
            .find(|(c, _)| c == champ)
            .map(|(_, v)| *v)
    }

    #[test]
    fn montants_francais() {
        assert_eq!(montants("PAIN  1,20"), vec![120]);
        assert_eq!(montants("TOTAL TTC 12.50 €"), vec![1_250]);
        assert_eq!(montants("TOTAL 1 234,56E"), vec![123_456]);
        assert_eq!(montants("2 X 1,50  3,00"), vec![150, 300]);
        assert_eq!(montants("REMISE -0,80"), vec![-80]);
        assert_eq!(montants("TOTAL 1O,5O"), vec![1_050]);
        assert!(montants("TEL 04 78 12 34 56").is_empty());
        assert!(montants("28/11/2026 14:32").is_empty());
    }

    #[test]
    fn ticket_de_supermarche() {
        let t = extraire(
            &lignes(
                "CARREFOUR MARKET
                 12 RUE DE LA REPUBLIQUE
                 69002 LYON
                 TEL 04 78 12 34 56
                 PAIN COMPLET  1,20
                 LAIT DEMI-ECREME  0,95
                 POMMES GOLDEN  2,35
                 SOUS-TOTAL  4,50
                 TOTAL TTC  4,50
                 CB SANS CONTACT  4,50
                 TVA 5,5%  0,23
                 28/11/2026 14:32 CAISSE 03
                 MERCI DE VOTRE VISITE",
            ),
            jour(2026, 11, 29),
        );
        assert_eq!(t.commercant.as_deref(), Some("Carrefour Market"));
        assert_eq!(t.total_ttc, Montant::centimes(450));
        assert_eq!(t.date, Some(jour(2026, 11, 28)));
        assert_eq!(t.moyen_paiement.as_deref(), Some("Carte bancaire"));
        assert_eq!(confiance(&t, "total"), Some(95));
        assert_eq!(t.articles.len(), 3);
        assert_eq!(t.articles[1].libelle, "Lait Demi-Ecreme");
        assert!(pointo_ia::verifier_coherence(&t, jour(2026, 11, 29)).is_empty());
    }

    #[test]
    fn net_a_payer_avec_accents_et_montant_a_la_ligne() {
        let t = extraire(
            &lignes(
                "Boulangerie Ange
                 Bienvenue !
                 2 croissants  2,40
                 Baguette  1,10
                 Net à payer
                 3,50 €
                 Espèces 5,00
                 Rendu monnaie 1,50
                 Le 3 déc. 2026",
            ),
            jour(2026, 12, 3),
        );
        assert_eq!(t.commercant.as_deref(), Some("Boulangerie Ange"));
        assert_eq!(t.total_ttc, Montant::centimes(350));
        assert_eq!(t.date, Some(jour(2026, 12, 3)));
        assert_eq!(t.moyen_paiement.as_deref(), Some("Espèces"));
        assert_eq!(t.articles.len(), 2);
    }

    #[test]
    fn articles_ecartes_si_la_somme_ne_tombe_pas_juste() {
        let t = extraire(
            &lignes("LIDL\nBANANES  1,99\nYAOURTS  2,1O\nTOTAL  4,49\n01.12.26"),
            jour(2026, 12, 1),
        );
        assert_eq!(t.total_ttc, Montant::centimes(449));
        assert_eq!(t.date, Some(jour(2026, 12, 1)));
        // 1,99 + 2,10 = 4,09 : un prix est mal lu, on n'affiche pas une liste fausse.
        assert!(t.articles.is_empty());
        assert_eq!(t.commercant.as_deref(), Some("Lidl"));
    }

    #[test]
    fn sans_mot_total_le_montant_le_plus_repete() {
        let t = extraire(
            &lignes("STATION ESSO\nGAZOLE 32,10 L  1,799\n57,75\nMERCI 57,75"),
            jour(2026, 12, 1),
        );
        assert_eq!(t.total_ttc, Montant::centimes(5_775));
        assert_eq!(confiance(&t, "total"), Some(40));
        assert_eq!(t.date, None);
    }

    #[test]
    fn date_future_ou_ancienne_moins_sure() {
        let l = lignes("X\nTOTAL 2,00\n2019-05-04");
        let t = extraire(&l, jour(2026, 12, 1));
        assert_eq!(t.date, Some(jour(2019, 5, 4)));
        assert_eq!(confiance(&t, "date"), Some(40));
    }

    #[test]
    fn nom_rapproche_des_tiers_connus() {
        let connus = vec!["Carrefour Market".to_owned(), "Lidl".into(), "Ed".into()];
        let l = lignes("CARREFOUR MARKET\nTOTAL 3,00");
        assert_eq!(
            nom_connu(Some("Carrefour Markt"), &l, &connus).as_deref(),
            Some("Carrefour Market")
        );
        assert_eq!(
            nom_connu(Some("LIDL"), &l, &connus).as_deref(),
            Some("Lidl")
        );
        // Nom lu inconnu, mais un nom connu figure dans l'en-tête.
        let l = lignes("Bienvenue chez\nLIDL FRANCE SNC\nTOTAL 3,00");
        assert_eq!(
            nom_connu(Some("Bienvenue"), &l, &connus).as_deref(),
            Some("Lidl")
        );
        // Trop court pour être cherché dans le texte (« ED » est partout).
        let l = lignes("MERCI DE VOTRE VISITE");
        assert_eq!(nom_connu(None, &l, &connus), None);
    }

    #[test]
    fn rien_de_lisible() {
        let t = extraire(&[], jour(2026, 12, 1));
        assert_eq!(t.total_ttc, Montant::ZERO);
        assert!(t.commercant.is_none() && t.date.is_none());
    }
}

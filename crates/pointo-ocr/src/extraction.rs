//! Du texte lu au ticket : montant, date, commerçant et moyen de paiement, trouvés par des
//! règles écrites pour les tickets de caisse français (« TOTAL TTC », « NET À PAYER »,
//! 28/11/2026, « 28 nov. 2026 »…). Sans IA : ce qui n'est pas sûr reçoit une confiance basse
//! et apparaît en orange sur l'écran de validation.

use std::sync::LazyLock;

use pointo_core::date::{self, Date};
use pointo_core::{Devise, Montant};
use pointo_ia::{ArticleExtrait, TicketExtrait};
use regex::Regex;

use crate::commerce::{self, Genre};

/// Plus gros total accepté (centimes) : au-delà, c'est une erreur de lecture.
const TOTAL_MAX: i64 = 10_000_000;
/// Nombre de lignes du haut où chercher le nom du commerçant.
const LIGNES_ENTETE: usize = 8;

pub(crate) fn re(motif: &str) -> Regex {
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
        r"\b(NET A PAYER|A PAYER|PAYE|MONTANT DEBITE|TOTAL TTC|MONTANT TTC|TOTAL EUR|TOTAL EUROS?|MONTANT DU|TOTAL A REGLER|TOTAL DU)\b",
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
        r"\b(TICKET|BIENVENUE|MERCI|TEL|FAX|SIRET|SIREN|RCS|TVA|NAF|APE|WWW|HTTPS?|RUE|AVENUE|AV|BD|BOULEVARD|ROUTE|PLACE|CHEMIN|ALLEE|IMPASSE|QUAI|CEDEX|CAISSE|CAISSIER|CAISSIERE|DATE|HEURE|MAGASIN N|CLIENT|FACTURE|DUPLICATA|RECU|ACHAT|QUITTANCE|COPIE|ORIGINAL|SUPPORT|QUANTITE|NOTE)\b|JUSTIFICATIF|@|\b\d{5}\b|\d{2}[ .]\d{2}[ .]\d{2}[ .]\d{2}",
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
                .filter(|s| !a_des_lettres(&s.replace("EUR", ""), 3))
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
pub(crate) fn dates(ligne: &str) -> Vec<Date> {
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
pub(crate) fn nom_lisible(texte: &str) -> String {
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

/// Formes juridiques et mots vides retirés d'un nom de commerce.
static FORME_JURIDIQUE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\b(SAS|SASU|SARL|SNC|EURL|SA|SCI|ETS|STE)\b\.?"));
/// « Bienvenue chez X », « Merci de votre visite chez X ».
static CHEZ: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(?:BIENVENUE|MERCI(?: DE VOTRE (?:VISITE|ACHAT))?|A BIENTOT)\s+(?:CHEZ|A|AU|DANS VOTRE MAGASIN)\s+(.{3,})$",
    )
});

/// « Le réseau X vous remercie », « X vous remercie de votre visite ».
static REMERCIE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^(?:LE RESEAU|LA SOCIETE|L.EQUIPE(?: DE| D.)?|LE MAGASIN|LA BOUTIQUE|VOTRE MAGASIN)?\s*(.{2,}?)\s+VOUS REMERCIE\b",
    )
});

/// La ligne ressemble-t-elle à un nom (assez de lettres, peu de bruit de lecture) ?
/// Mots qui ne désignent jamais le magasin : moyen de paiement, type de document, mots vides.
const MOTS_GENERIQUES: &[&str] = &[
    "A",
    "ACHAT",
    "AMEX",
    "AU",
    "B",
    "BANCAIRE",
    "BANCAIRES",
    "BANQUE",
    "BOUTIQUE",
    "C",
    "CAISSE",
    "CARTE",
    "CARTES",
    "CB",
    "CHEQUE",
    "CLIENT",
    "COMMERCANT",
    "COMMERCE",
    "CONSERVER",
    "CONTACT",
    "CONTACTLESS",
    "COPIE",
    "CREDIT",
    "D",
    "DE",
    "DEBIT",
    "DES",
    "DU",
    "DUPLICATA",
    "ELECTRON",
    "ESPECES",
    "EUR",
    "EUROS",
    "FACTURE",
    "FACTURETTE",
    "INCONNU",
    "JUSTIFICATIF",
    "L",
    "LA",
    "LE",
    "LES",
    "MAESTRO",
    "MAGASIN",
    "MASTERCARD",
    "MONTANT",
    "PAIEMENT",
    "PAYE",
    "PAYPAL",
    "RECU",
    "REGLEMENT",
    "SANS",
    "TICKET",
    "TPE",
    "TRANSACTION",
    "VENTE",
    "VISA",
];

/// Le « nom » lu n'est qu'une mention générique (« Carte Bancaire », « CB sans contact »,
/// « Ticket client ») : ce n'est pas le nom du magasin, il faut le chercher ailleurs.
pub fn mention_generique(nom: &str) -> bool {
    let n = normaliser(nom);
    let mut mots = n
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|m| !m.is_empty())
        .peekable();
    mots.peek().is_some() && mots.all(|m| MOTS_GENERIQUES.contains(&m))
}

fn ressemble_a_un_nom(n: &str) -> bool {
    let lettres = n.chars().filter(|c| c.is_alphabetic()).count();
    let visibles = n.chars().filter(|c| !c.is_whitespace()).count();
    let mot_long = n
        .split(|c: char| !c.is_alphabetic())
        .any(|m| m.chars().count() >= 3);
    let voyelle = n.chars().any(|c| "AEIOUY".contains(c));
    lettres >= 3
        && lettres * 10 >= visibles * 7
        && mot_long
        && voyelle
        && !PAS_UN_NOM.is_match(n)
        && !mention_generique(n)
        && montants(n).is_empty()
        && dates(n).is_empty()
}

/// Nom nettoyé : sans forme juridique ni bruit en début ou fin.
fn nettoyer_nom(texte: &str) -> String {
    let sans_forme = FORME_JURIDIQUE.replace_all(texte, " ");
    let net = sans_forme.trim_matches(|c: char| !c.is_alphanumeric());
    nom_lisible(net)
}

/// Commerçant trouvé, avec sa confiance et le genre de commerce qu'il indique.
struct Commercant {
    nom: String,
    confiance: u8,
    genre: Option<Genre>,
}

/// Nom du commerçant, par ordre de sûreté :
/// 1. une enseigne connue écrite n'importe où (site web, SIRET, pied de ticket) ;
/// 2. « Bienvenue chez X », « Merci de votre visite chez X » ou « Le réseau X vous remercie » ;
/// 3. une ligne d'en-tête qui porte un métier (« PHARMACIE DU CENTRE ») ;
/// 4. la première ligne d'en-tête qui ressemble à un nom (ni adresse, ni téléphone, ni bruit).
fn commercant(lignes: &[String], normalisees: &[String]) -> Option<Commercant> {
    if let Some((nom, genre)) = commerce::enseigne(normalisees) {
        return Some(Commercant {
            nom: nom.to_owned(),
            confiance: 85,
            genre: Some(genre),
        });
    }
    for (l, n) in lignes.iter().zip(normalisees) {
        if let Some(c) = CHEZ.captures(n) {
            // Même portion du texte d'origine (la normalisation garde le nombre de caractères).
            let debut = n[..c.get(1).map_or(0, |m| m.start())].chars().count();
            let nom: String = l.chars().skip(debut).collect();
            let nom = nettoyer_nom(&nom);
            if ressemble_a_un_nom(&normaliser(&nom)) {
                return Some(Commercant {
                    genre: commerce::metier(&normaliser(&nom)),
                    nom,
                    confiance: 75,
                });
            }
        }
    }
    for (l, n) in lignes.iter().zip(normalisees) {
        if let Some(m) = REMERCIE.captures(n).and_then(|c| c.get(1)) {
            let debut = n[..m.start()].chars().count();
            let longueur = m.as_str().chars().count();
            let nom: String = l.chars().skip(debut).take(longueur).collect();
            let nom = nettoyer_nom(&nom);
            let cle = normaliser(&nom);
            // Les sigles courts (« TCL ») sont admis ici : la tournure suffit à désigner le nom.
            if nom.chars().filter(|c| c.is_alphabetic()).count() >= 2
                && !PAS_UN_NOM.is_match(&cle)
                && montants(&cle).is_empty()
            {
                return Some(Commercant {
                    genre: commerce::metier(&cle),
                    nom,
                    confiance: 70,
                });
            }
        }
    }
    let entete = || lignes.iter().zip(normalisees).take(LIGNES_ENTETE);
    if let Some((l, n, g)) = entete().find_map(|(l, n)| {
        commerce::metier(n)
            .filter(|_| ressemble_a_un_nom(n))
            .map(|g| (l, n, g))
    }) {
        let _ = n;
        return Some(Commercant {
            nom: nettoyer_nom(l),
            confiance: 70,
            genre: Some(g),
        });
    }
    entete()
        .find(|(_, n)| ressemble_a_un_nom(n))
        .map(|(l, _)| Commercant {
            nom: nettoyer_nom(l),
            confiance: 50,
            genre: None,
        })
        .filter(|c| c.nom.chars().filter(|x| x.is_alphabetic()).count() >= 3)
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

/// Ce que l'on tire des lignes lues : le ticket proposé et le genre de commerce (qui sert à
/// proposer une catégorie chez un commerçant inconnu).
#[derive(Debug, Clone)]
pub struct Analyse {
    pub ticket: TicketExtrait,
    pub genre: Option<Genre>,
}

/// Ticket proposé à partir des lignes lues, de haut en bas.
pub fn extraire(lignes: &[String], aujourd_hui: Date) -> TicketExtrait {
    analyser(lignes, aujourd_hui).ticket
}

/// Ticket proposé et genre de commerce, à partir des lignes lues de haut en bas.
pub fn analyser(lignes: &[String], aujourd_hui: Date) -> Analyse {
    let normalisees: Vec<String> = lignes.iter().map(|l| normaliser(l)).collect();
    // Un chèque photographié se lit autrement : bénéficiaire, montant en lettres, numéro.
    if crate::cheque::est_un_cheque(&normalisees) {
        return Analyse {
            ticket: crate::cheque::lire(lignes, &normalisees, aujourd_hui),
            genre: None,
        };
    }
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
    if let Some(c) = &commercant {
        confiance.push(("commercant".into(), c.confiance));
    }
    let genre = commercant
        .as_ref()
        .and_then(|c| c.genre)
        .or_else(|| commerce::genre_par_produits(&normalisees));
    let ticket = TicketExtrait {
        commercant: commercant.map(|c| c.nom),
        date: date.map(|(d, _)| d),
        total_ttc: Montant::centimes(total_centimes),
        devise: Devise::EUR,
        moyen_paiement: moyen_paiement(&normalisees),
        articles,
        confiance,
        numero_cheque: None,
        emetteur_cheque: None,
    };
    Analyse { ticket, genre }
}

/// Clé de comparaison d'un nom : lettres et chiffres seulement, sans accents.
fn cle(nom: &str) -> String {
    normaliser(nom)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// Comme [`cle`], mais les mots restent séparés par une espace, avec une espace au début et à
/// la fin : « E.Leclerc - Total » → « E LECLERC TOTAL » entouré d'espaces, pour chercher un
/// nom par mots entiers.
fn cle_en_mots(texte: &str) -> String {
    let mots: Vec<String> = normaliser(texte)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|m| !m.is_empty())
        .map(str::to_owned)
        .collect();
    format!(" {} ", mots.join(" "))
}

/// Mots imprimés sur tous les tickets : un tiers qui porte l'un de ces noms n'est pas cherché
/// dans le texte (il y serait toujours trouvé).
const MOTS_DE_TICKET: &[&str] = &[
    "TOTAL", "TTC", "MONTANT", "PAYE", "PAYER", "ESPECES", "CREDIT", "DEBIT", "RENDU",
    "REMISE", "MERCI", "TICKET", "SOLDE", "ARTICLES", "ARTICLE", "PAIEMENT", "FACTURE",
];

/// Rapproche le commerçant lu d'un nom déjà connu de Pointo (tiers existants, tickets déjà
/// corrigés) : « CARREFOUR MKT » lu devient « Carrefour Market » s'il est connu ainsi. À défaut,
/// cherche un nom connu sur tout le ticket (en-tête, site web, pied de page), y compris avec
/// une ou deux lettres mal lues dans l'en-tête.
pub fn nom_connu(commercant: Option<&str>, lignes: &[String], connus: &[String]) -> Option<String> {
    const SIMILITUDE_MIN: f64 = 0.92;
    /// Longueur minimale d'un nom connu cherché dans le texte (« ED » ou « U » sont partout).
    const LONGUEUR_ENTETE: usize = 4;
    const LONGUEUR_PARTOUT: usize = 5;
    let connus: Vec<(&String, String)> = connus
        .iter()
        .map(|n| (n, cle(n)))
        .filter(|(_, c)| c.len() >= 3)
        .collect();
    let plus_long = |v: Vec<&(&String, String)>| {
        v.into_iter()
            .max_by_key(|(_, c)| c.len())
            .map(|(n, _)| (*n).clone())
    };
    if let Some(lu) = commercant.map(cle).filter(|c| c.len() >= 3) {
        if let Some((n, _)) = connus.iter().find(|(_, c)| *c == lu) {
            return Some((*n).clone());
        }
        let proche = connus
            .iter()
            .map(|(n, c)| (n, strsim::jaro_winkler(c, &lu)))
            .filter(|(_, s)| *s >= SIMILITUDE_MIN)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(n, _)| (*n).clone());
        if proche.is_some() {
            return proche;
        }
        // « Leclerc » connu, « E.Leclerc » lu (ou l'inverse).
        let inclus: Vec<_> = connus
            .iter()
            .filter(|(_, c)| {
                c.len() >= LONGUEUR_ENTETE && (lu.contains(c.as_str()) || c.contains(&lu))
            })
            .collect();
        if let Some(n) = plus_long(inclus) {
            return Some(n);
        }
    }
    let cles: Vec<String> = lignes.iter().map(|l| cle(l)).collect();
    // Recherche par mots entiers : un tiers « Total » ne doit pas se reconnaître dans « TOTAL
    // TTC », ni « Carte » dans « CARTE BANCAIRE ». Un commerçant déjà lu en tête de ticket
    // n'est pas remplacé par un nom trouvé plus bas (pied de page, ligne de total).
    let mots: Vec<String> = lignes.iter().map(|l| cle_en_mots(l)).collect();
    let lignes_cherchees = if commercant.is_some_and(|c| cle(c).len() >= 3) {
        LIGNES_ENTETE
    } else {
        usize::MAX
    };
    let present = |n: &String, c: &str, i: usize, l: &String| {
        let longueur = if i < LIGNES_ENTETE {
            LONGUEUR_ENTETE
        } else {
            LONGUEUR_PARTOUT
        };
        c.len() >= longueur
            && !MOTS_DE_TICKET.contains(&c)
            && !MOTS_GENERIQUES.contains(&c)
            && l.contains(&cle_en_mots(n))
    };
    let trouves: Vec<_> = connus
        .iter()
        .filter(|(n, c)| {
            mots.iter()
                .take(lignes_cherchees)
                .enumerate()
                .any(|(i, l)| present(n, c, i, l))
        })
        .collect();
    if let Some(n) = plus_long(trouves) {
        return Some(n);
    }
    // Une ligne d'en-tête presque identique à un nom connu (lettres mal lues).
    cles.iter()
        .take(LIGNES_ENTETE)
        .filter(|l| l.len() >= LONGUEUR_ENTETE)
        .flat_map(|l| {
            connus
                .iter()
                .filter(|(_, c)| c.len() >= LONGUEUR_ENTETE)
                .map(move |(n, c)| (n, strsim::jaro_winkler(c, l)))
        })
        .filter(|(_, s)| *s >= SIMILITUDE_MIN)
        .max_by(|a, b| a.1.total_cmp(&b.1))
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
    fn commande_en_ligne_le_total_paye_pas_le_sous_total() {
        // Capture d'une commande en ligne : sous-total 31,92 €, expédition 3,90 €, payé 35,82 €.
        let commande = |total: &str| {
            extraire(
                &lignes(&format!(
                    "Commande HOP149001
                     Confirmée le 10 déc.
                     Enfile-couette Hopoli 39,90 €
                     Bleu / Standard 31,92 €
                     OFFRE DE NOËL (-7,98 €)
                     Sous-total 31,92 €
                     Expédition 3,90 €
                     {total}
                     Taxes de 5,97 € incluses
                     ÉCONOMIES TOTALES 7,98 €
                     Paiement
                     MasterCard · 8777
                     35,82 € EUR · Payé · 10 déc."
                )),
                jour(2026, 12, 10),
            )
        };
        // Le libellé et le montant du total sur la même ligne, ou sur deux lignes.
        for total in [
            "Total EUR 35,82 €",
            "Total\n EUR 35,82 €",
            "Total\nEUR 35,82 €",
        ] {
            let t = commande(total);
            assert_eq!(t.total_ttc, Montant::centimes(3_582), "{total}");
        }
        // Sans ligne « Total » lisible : le montant payé.
        let t = commande("");
        assert_eq!(t.total_ttc, Montant::centimes(3_582));
        assert_eq!(
            confiance(&commande("Total\nEUR 35,82 €"), "total"),
            Some(95)
        );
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
    fn facturette_cb_carte_bancaire_n_est_pas_le_commercant() {
        assert!(mention_generique("Carte Bancaire"));
        assert!(mention_generique("CB SANS CONTACT"));
        assert!(mention_generique("Ticket client"));
        assert!(mention_generique("C.B."));
        assert!(!mention_generique("Carrefour Market"));
        assert!(!mention_generique("La Carte des Vins"));
        assert!(!mention_generique(""));
        let t = extraire(
            &lignes(
                "CARTE BANCAIRE
                 SANS CONTACT
                 BOULANGERIE ANGE
                 69002 LYON
                 A0000000421010
                 LE 04/12/26 A 10:12
                 MONTANT 23,00 EUR
                 DEBIT
                 TICKET CLIENT A CONSERVER",
            ),
            jour(2026, 12, 8),
        );
        assert_eq!(t.commercant.as_deref(), Some("Boulangerie Ange"));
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
    fn tiers_au_nom_de_mot_de_ticket_ignore() {
        // La station « Total » est un tiers connu : un ticket Lidl qui porte « TOTAL TTC »
        // ne devient pas « Total », ni un ticket où « TOTALEMENT » apparaît.
        let connus = vec!["Total".to_owned(), "Martin".into()];
        let l = lignes("SUPERETTE DU PORT\nPAIN 1,20\nTOTAL TTC 1,20");
        assert_eq!(nom_connu(Some("Superette du Port"), &l, &connus), None);
        assert_eq!(nom_connu(None, &l, &connus), None);
        // Mot entier seulement : « MARTINEZ » n'est pas « Martin ».
        let l = lignes("xx\nPAIN 1,20\nMERCI MARTINEZ");
        assert_eq!(nom_connu(None, &l, &connus), None);
        let l = lignes("xx\nPAIN 1,20\nMERCI MARTIN");
        assert_eq!(nom_connu(None, &l, &connus).as_deref(), Some("Martin"));
    }

    /// Cas réalistes : logo illisible en tête, nom ailleurs sur le ticket.
    fn analyse(texte: &str) -> Analyse {
        analyser(&lignes(texte), jour(2026, 12, 1))
    }

    #[test]
    fn supermarche_logo_illisible_nom_dans_le_siret() {
        let a = analyse(
            "@#&%
             Bienvenue
             ZA DES PRES 38200 VIENNE
             Tel 04 74 00 00 00
             LAIT 1L 1,05
             BANANES 1,98
             TOTAL 3,03
             CB 3,03
             SAS DISTRILECLERC SIRET 123 456 789 00012",
        );
        assert_eq!(a.ticket.commercant.as_deref(), Some("E.Leclerc"));
        assert_eq!(a.genre, Some(Genre::Supermarche));
        assert_eq!(confiance(&a.ticket, "commercant"), Some(85));
    }

    #[test]
    fn site_web_en_pied_de_ticket() {
        let a = analyse("ii1l\nPOMMES 2,10\nA PAYER 2,10\nMerci et a bientot\nwww.lidl.fr");
        assert_eq!(a.ticket.commercant.as_deref(), Some("Lidl"));
    }

    #[test]
    fn station_service_inconnue_par_les_produits() {
        let a = analyse(
            "STATION DU PONT
             RN7 26000 VALENCE
             POMPE 4 GAZOLE
             38,20 L x 1,749
             TOTAL TTC 66,81
             CB 66,81",
        );
        assert_eq!(a.ticket.commercant.as_deref(), Some("Station Du Pont"));
        assert_eq!(a.genre, Some(Genre::Carburant));
        assert_eq!(a.ticket.total_ttc, Montant::centimes(6_681));
    }

    #[test]
    fn pharmacie_par_son_metier() {
        let a = analyse(
            "Ticket N 4512
             PHARMACIE DU MARCHE SARL
             3 PLACE DU MARCHE
             DOLIPRANE 1000MG 2,18
             PART MUTUELLE 1,50
             NET A PAYER 0,68",
        );
        assert_eq!(a.ticket.commercant.as_deref(), Some("Pharmacie Du Marche"));
        assert_eq!(a.genre, Some(Genre::Pharmacie));
    }

    #[test]
    fn restaurant_bienvenue_chez() {
        let a = analyse(
            "Bienvenue chez LE PETIT ZINC
             Table 7 Couverts 2
             PLAT DU JOUR 2 x 14,50 29,00
             CAFE 2,00
             TOTAL 31,00",
        );
        assert_eq!(a.ticket.commercant.as_deref(), Some("Le Petit Zinc"));
        assert_eq!(a.genre, Some(Genre::Restaurant));
    }

    /// Ticket de transport réel (réseau TCL, Lyon), tel que lu par le module ; les numéros de
    /// support, de carte et d'autorisation sont remplacés par des chiffres quelconques.
    const TICKET_TCL: &str = "Justificatifd'ac
        30/09/2026 11 :27
        01DIMA--CHA231-0647
        No recu : 1234
        Support : 6-11111111111111111111
        TCL
        TCL - 1 VOYAGE ZONE 1 + ZONE 2
        Quantite : 1
        Prix unitaire : 2,10 EUR
        TVA 10,00% : 0.19 EUR
        HT : 1,91 EUR
        TTC : 2,10 EUR
        PAIEMENT CARTE BANCAIRE
        CARTE BANCAIRE
        SANS CONTACT
        A0000000000000
        CB
        le 30/09/26 a 11:27:39
        SPL RU
        LYON
        69003
        ************0000
        No AUTO : 000000
        MONTANT REEL=
        2,10 EUR
        DEBIT
        TICKET CLIENT
        A CONSERVER
        Le réseau TCL vous remercie";

    #[test]
    fn ticket_de_transport_tcl() {
        let a = analyser(&lignes(TICKET_TCL), jour(2026, 12, 1));
        assert_eq!(a.ticket.commercant.as_deref(), Some("TCL"));
        assert_eq!(a.genre, Some(Genre::TransportEnCommun));
        assert_eq!(a.ticket.total_ttc, Montant::centimes(210));
        assert_eq!(a.ticket.date, Some(jour(2026, 9, 30)));
        // Même lu proprement, le titre « Justificatif d'achat » n'est pas un commerçant.
        let propre = TICKET_TCL.replacen("Justificatifd'ac", "Justificatif d'achat", 1);
        let a = analyser(&lignes(&propre), jour(2026, 12, 1));
        assert_eq!(a.ticket.commercant.as_deref(), Some("TCL"));
    }

    #[test]
    fn titres_generiques_ignores_et_reseau_inconnu() {
        let a = analyse(
            "TICKET CLIENT
             Justificatif d'achat
             Duplicata
             1 VOYAGE ZONE 1
             TOTAL 1,80
             Le réseau Tango vous remercie",
        );
        assert_eq!(a.ticket.commercant.as_deref(), Some("Tango"));
        assert_eq!(a.genre, Some(Genre::TransportEnCommun));
    }

    #[test]
    fn peage_et_parking() {
        let a = analyse("VINCI AUTOROUTES\nGARE DE PEAGE DE VIENNE\nCLASSE 1\nMONTANT 4,20");
        assert_eq!(a.ticket.commercant.as_deref(), Some("Vinci Autoroutes"));
        assert_eq!(a.genre, Some(Genre::PeageParking));
        assert_eq!(a.ticket.total_ttc, Montant::centimes(420));
    }

    #[test]
    fn boulangerie_sans_nom_lisible() {
        let a = analyse("~~ ** ~~\nBAGUETTE TRADITION 1,30\n2 CROISSANTS 2,40\nTOTAL 3,70");
        assert_eq!(a.genre, Some(Genre::Boulangerie));
    }

    #[test]
    fn nom_connu_dans_le_pied_ou_mal_lu() {
        let connus = vec!["Primeur Martin".to_owned(), "Leclerc".into()];
        // Nom connu écrit en pied de ticket.
        let l = lignes("xx\nTOTAL 3,00\nPRIMEUR MARTIN VOUS REMERCIE");
        assert_eq!(
            nom_connu(None, &l, &connus).as_deref(),
            Some("Primeur Martin")
        );
        // Enseigne reconnue « E.Leclerc », tiers « Leclerc ».
        assert_eq!(
            nom_connu(Some("E.Leclerc"), &[], &connus).as_deref(),
            Some("Leclerc")
        );
        // En-tête mal lu d'une lettre.
        let l = lignes("PRIMEUR MART1N\nTOTAL 3,00");
        assert_eq!(
            nom_connu(Some("zz"), &l, &connus).as_deref(),
            Some("Primeur Martin")
        );
    }

    #[test]
    fn rien_de_lisible() {
        let t = extraire(&[], jour(2026, 12, 1));
        assert_eq!(t.total_ttc, Montant::ZERO);
        assert!(t.commercant.is_none() && t.date.is_none());
    }
}

//! Le genre de commerce, pour proposer une catégorie même chez un commerçant inconnu de Pointo :
//! d'abord les enseignes connues (leur nom revient souvent ailleurs que dans le logo, qui est
//! une image : site web, ligne SIRET, « Merci de votre visite chez… »), sinon les produits lus
//! (« GAZOLE », « DOLIPRANE », « COUVERTS »…).

use std::sync::LazyLock;

use regex::Regex;

/// Genre de commerce.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Genre {
    Supermarche,
    Carburant,
    Pharmacie,
    Restaurant,
    Boulangerie,
    Bricolage,
    Maison,
    Electronique,
    Sport,
    Habillement,
    Beaute,
    Jardinage,
    TabacPresse,
    /// Bus, tram, métro, train, car, covoiturage.
    TransportEnCommun,
    /// Péage d'autoroute ou parking.
    PeageParking,
    /// Taxi ou VTC.
    Taxi,
}

impl Genre {
    /// Noms de catégorie qui conviennent, du plus précis au plus large (comparés sans accents ni
    /// majuscules au nom de la catégorie ou de la sous-catégorie).
    pub fn categories(self) -> &'static [&'static str] {
        match self {
            Genre::Supermarche => &["supermarche", "courses", "alimentation"],
            Genre::Carburant => &["carburant", "carburants", "essence", "gasoil", "gazole"],
            Genre::Pharmacie => &["pharmacie", "medicaments", "sante"],
            Genre::Restaurant => &["restaurant", "restaurants", "restauration", "repas"],
            Genre::Boulangerie => &["boulangerie", "alimentation"],
            Genre::Bricolage => &["bricolage", "maison"],
            Genre::Maison => &["equipement", "ameublement", "maison"],
            Genre::Electronique => &["informatique", "high-tech", "equipement"],
            Genre::Sport => &["sport", "loisirs"],
            Genre::Habillement => &["vetements", "habillement", "habits"],
            Genre::Beaute => &["hygiene", "beaute", "parfumerie"],
            Genre::Jardinage => &["jardin", "jardinage", "maison"],
            Genre::TabacPresse => &["tabac", "presse", "journaux"],
            Genre::TransportEnCommun => &[
                "transports en commun",
                "transport en commun",
                "train",
                "transports",
                "transport",
                "deplacements",
            ],
            Genre::PeageParking => &[
                "peage",
                "peages",
                "autoroute",
                "parking",
                "stationnement",
                "transports",
                "transport",
                "deplacements",
            ],
            Genre::Taxi => &["taxi", "vtc", "transports", "transport", "deplacements"],
        }
    }
}

fn re(motif: &str) -> Regex {
    Regex::new(motif).unwrap_or_else(|e| panic!("motif invalide {motif} : {e}"))
}

/// Enseignes connues : motif cherché dans les lignes normalisées (majuscules sans accents), nom
/// affiché, genre. Les motifs trop courants (« TOTAL », « BUT », « BP », « PAUL ») sont écrits
/// de façon à ne pas se déclencher sur une ligne ordinaire.
const ENSEIGNES: &[(&str, &str, Genre)] = &[
    (
        r"CARREFOUR\s*MARKET",
        "Carrefour Market",
        Genre::Supermarche,
    ),
    (r"CARREFOUR\s*CITY", "Carrefour City", Genre::Supermarche),
    (
        r"CARREFOUR\s*CONTACT",
        "Carrefour Contact",
        Genre::Supermarche,
    ),
    (
        r"CARREFOUR\s*EXPRESS",
        "Carrefour Express",
        Genre::Supermarche,
    ),
    (r"CARREFOUR", "Carrefour", Genre::Supermarche),
    (r"LECLERC|DISTRILECLERC", "E.Leclerc", Genre::Supermarche),
    (r"AUCHAN", "Auchan", Genre::Supermarche),
    (r"INTERMARCHE|INTERMARCH", "Intermarché", Genre::Supermarche),
    (r"\bLIDL\b", "Lidl", Genre::Supermarche),
    (r"\bALDI\b", "Aldi", Genre::Supermarche),
    (
        r"\bSUPER\s*U\b|\bHYPER\s*U\b|\bU\s*EXPRESS\b|MAGASINS?\s*U\b|SYSTEME\s*U\b|\bCOOPERATIVE U\b",
        "Super U",
        Genre::Supermarche,
    ),
    (r"MONOPRIX", "Monoprix", Genre::Supermarche),
    (r"FRANPRIX", "Franprix", Genre::Supermarche),
    (r"\bCASINO\b", "Casino", Genre::Supermarche),
    (r"\bNETTO\b", "Netto", Genre::Supermarche),
    (r"LEADER\s*PRICE", "Leader Price", Genre::Supermarche),
    (r"\bCORA\b", "Cora", Genre::Supermarche),
    (r"\bSPAR\b", "Spar", Genre::Supermarche),
    (r"\bVIVAL\b", "Vival", Genre::Supermarche),
    (r"BIOCOOP", "Biocoop", Genre::Supermarche),
    (r"NATURALIA", "Naturalia", Genre::Supermarche),
    (r"GRAND\s*FRAIS", "Grand Frais", Genre::Supermarche),
    (r"\bPICARD\b", "Picard", Genre::Supermarche),
    (r"COCCINELLE", "Coccinelle", Genre::Supermarche),
    (r"LA VIE CLAIRE", "La Vie Claire", Genre::Supermarche),
    (
        r"TOTAL\s*ENERGIES|TOTALENERGIES|TOTAL\s*ACCESS|RELAIS\s*TOTAL",
        "TotalEnergies",
        Genre::Carburant,
    ),
    (r"\bESSO\b", "Esso", Genre::Carburant),
    (r"\bSHELL\b", "Shell", Genre::Carburant),
    (r"STATION\s*BP\b|\bBP\s*FRANCE\b", "BP", Genre::Carburant),
    (r"\bAVIA\b", "Avia", Genre::Carburant),
    (r"\bAGIP\b|\bENI\s*FRANCE\b", "Eni", Genre::Carburant),
    (r"DYNEFF", "Dyneff", Genre::Carburant),
    (r"MC\s*DONALD|MCDONALD", "McDonald's", Genre::Restaurant),
    (r"BURGER\s*KING", "Burger King", Genre::Restaurant),
    (r"\bKFC\b", "KFC", Genre::Restaurant),
    (r"\bQUICK\b", "Quick", Genre::Restaurant),
    (r"SUBWAY", "Subway", Genre::Restaurant),
    (r"DOMINO.?S\s*PIZZA", "Domino's Pizza", Genre::Restaurant),
    (r"PIZZA\s*HUT", "Pizza Hut", Genre::Restaurant),
    (r"BUFFALO\s*GRILL", "Buffalo Grill", Genre::Restaurant),
    (r"HIPPOPOTAMUS", "Hippopotamus", Genre::Restaurant),
    (r"COURTEPAILLE", "Courtepaille", Genre::Restaurant),
    (r"\bFLUNCH\b", "Flunch", Genre::Restaurant),
    (r"STARBUCKS", "Starbucks", Genre::Restaurant),
    (r"BRIOCHE\s*DOREE", "Brioche Dorée", Genre::Boulangerie),
    (r"MARIE\s*BLACHERE", "Marie Blachère", Genre::Boulangerie),
    (r"LEROY\s*MERLIN", "Leroy Merlin", Genre::Bricolage),
    (r"CASTORAMA", "Castorama", Genre::Bricolage),
    (r"BRICOMARCHE", "Bricomarché", Genre::Bricolage),
    (r"BRICO\s*DEPOT", "Brico Dépôt", Genre::Bricolage),
    (r"MR\.?\s*BRICOLAGE", "Mr.Bricolage", Genre::Bricolage),
    (r"WELDOM", "Weldom", Genre::Bricolage),
    (r"\bIKEA\b", "Ikea", Genre::Maison),
    (r"CONFORAMA", "Conforama", Genre::Maison),
    (r"MAISONS?\s*DU\s*MONDE", "Maisons du Monde", Genre::Maison),
    (r"\bGIFI\b", "Gifi", Genre::Maison),
    (r"FOIR.?FOUILLE", "La Foir'Fouille", Genre::Maison),
    (
        r"\bACTION\s*(FRANCE|\.FR)|WWW\.ACTION\.COM",
        "Action",
        Genre::Maison,
    ),
    (r"\bDARTY\b", "Darty", Genre::Electronique),
    (r"\bFNAC\b", "Fnac", Genre::Electronique),
    (r"DECATHLON", "Decathlon", Genre::Sport),
    (r"INTERSPORT", "Intersport", Genre::Sport),
    (r"GO\s*SPORT", "Go Sport", Genre::Sport),
    (r"\bKIABI\b", "Kiabi", Genre::Habillement),
    (r"PRIMARK", "Primark", Genre::Habillement),
    (r"\bCELIO\b", "Celio", Genre::Habillement),
    (r"SEPHORA", "Sephora", Genre::Beaute),
    (r"MARIONNAUD", "Marionnaud", Genre::Beaute),
    (r"NOCIBE", "Nocibé", Genre::Beaute),
    (r"YVES\s*ROCHER", "Yves Rocher", Genre::Beaute),
    (r"JARDILAND", "Jardiland", Genre::Jardinage),
    (r"TRUFFAUT", "Truffaut", Genre::Jardinage),
    (r"GAMM\s*VERT", "Gamm Vert", Genre::Jardinage),
    (r"\bBOTANIC\b", "Botanic", Genre::Jardinage),
    (r"\bRELAY\b", "Relay", Genre::TabacPresse),
    // Transports en commun : réseaux urbains, trains, cars, covoiturage.
    (r"\bTCL\b", "TCL", Genre::TransportEnCommun),
    (r"\bRATP\b", "RATP", Genre::TransportEnCommun),
    (r"\bNAVIGO\b", "Navigo", Genre::TransportEnCommun),
    (r"\bOUIGO\b", "Ouigo", Genre::TransportEnCommun),
    (r"\bINOUI\b", "SNCF", Genre::TransportEnCommun),
    (
        r"\bTER\s+(SNCF|AURA|AUVERGNE|GRAND EST|HAUTS DE FRANCE|NORMANDIE|BFC|BOURGOGNE|CENTRE|OCCITANIE|NOUVELLE.AQUITAINE|PAYS DE LA LOIRE|BRETAGNE|SUD|PACA)\b|\bBILLET TER\b",
        "TER",
        Genre::TransportEnCommun,
    ),
    (r"\bSNCF\b", "SNCF", Genre::TransportEnCommun),
    (r"TRAINLINE", "Trainline", Genre::TransportEnCommun),
    (r"\bTISSEO\b", "Tisséo", Genre::TransportEnCommun),
    (r"\bILEVIA\b", "Ilévia", Genre::TransportEnCommun),
    (r"\bTBM\b", "TBM", Genre::TransportEnCommun),
    (r"\bRTM\b", "RTM", Genre::TransportEnCommun),
    (r"\bKEOLIS\b", "Keolis", Genre::TransportEnCommun),
    (r"\bTRANSDEV\b", "Transdev", Genre::TransportEnCommun),
    (r"FLIX\s*BUS", "FlixBus", Genre::TransportEnCommun),
    (r"BLA\s*BLA\s*CAR", "BlaBlaCar", Genre::TransportEnCommun),
    // Péages et parkings.
    (
        r"VINCI\s*AUTOROUTES?",
        "Vinci Autoroutes",
        Genre::PeageParking,
    ),
    (
        r"AUTOROUTES DU SUD",
        "Vinci Autoroutes",
        Genre::PeageParking,
    ),
    (r"\bAPRR\b", "APRR", Genre::PeageParking),
    (r"\bSANEF\b", "Sanef", Genre::PeageParking),
    (r"\bESCOTA\b", "Escota", Genre::PeageParking),
    (r"COFIROUTE", "Cofiroute", Genre::PeageParking),
    (r"\bBIP\s*&?\s*GO\b", "Bip&Go", Genre::PeageParking),
    (r"\bULYS\b", "Ulys", Genre::PeageParking),
    (r"\bINDIGO\b", "Indigo", Genre::PeageParking),
    (r"\bEFFIA\b", "Effia", Genre::PeageParking),
    (r"\bSAEMES\b", "Saemes", Genre::PeageParking),
    (r"ONEPARK", "Onepark", Genre::PeageParking),
    (r"ZENPARK", "Zenpark", Genre::PeageParking),
    (r"\bQ.?PARK\b", "Q-Park", Genre::PeageParking),
    // Taxis et VTC (Uber Eats est un repas, pas une course).
    (r"UBER\s*EATS", "Uber Eats", Genre::Restaurant),
    (r"\bUBER\b", "Uber", Genre::Taxi),
    (r"\bTAXIS?\s*G7\b|\bG7\s*TAXI", "G7", Genre::Taxi),
    (r"\bHEETCH\b", "Heetch", Genre::Taxi),
];

static MOTIFS: LazyLock<Vec<(Regex, &'static str, Genre)>> =
    LazyLock::new(|| ENSEIGNES.iter().map(|(m, n, g)| (re(m), *n, *g)).collect());

/// Mots de métier en tête de ticket : la ligne qui les porte est le nom du commerce
/// (« PHARMACIE DU CENTRE », « BOULANGERIE ANGE »).
const METIERS: &[(&str, Genre)] = &[
    (r"\bPARAPHARMACIE\b|\bPHARMACIE\b", Genre::Pharmacie),
    (
        r"\bBOULANGERIE\b|\bPATISSERIE\b|\bBOULANGER\b",
        Genre::Boulangerie,
    ),
    (
        r"\bRESTAURANT\b|\bBRASSERIE\b|\bPIZZERIA\b|\bBISTRO\w*|\bCREPERIE\b|\bTRAITEUR\b|\bSNACK\b|\bKEBAB\b|\bSUSHI\w*",
        Genre::Restaurant,
    ),
    (
        r"\bSTATION\b.*\bSERVICE\b|\bSTATION SERVICE\b",
        Genre::Carburant,
    ),
    (r"\bTABAC\b|\bPRESSE\b|\bLIBRAIRIE\b", Genre::TabacPresse),
    (
        r"\bBOUCHERIE\b|\bCHARCUTERIE\b|\bPRIMEUR\b|\bFROMAGERIE\b|\bEPICERIE\b|\bSUPERMARCHE\b|\bHYPERMARCHE\b",
        Genre::Supermarche,
    ),
    (r"\bQUINCAILLERIE\b", Genre::Bricolage),
    (r"\bFLEURISTE\b|\bJARDINERIE\b", Genre::Jardinage),
    (r"\bTAXIS?\b|\bVTC\b", Genre::Taxi),
    (
        r"\bPEAGE\b|\bAUTOROUTES?\b|\bPARKING\b",
        Genre::PeageParking,
    ),
];

static METIERS_RE: LazyLock<Vec<(Regex, Genre)>> =
    LazyLock::new(|| METIERS.iter().map(|(m, g)| (re(m), *g)).collect());

/// Produits ou mentions qui trahissent le genre de commerce, à défaut d'enseigne.
const PRODUITS: &[(&str, Genre)] = &[
    (
        r"\b(GAZOLE|GASOIL|GAS OIL|SP ?95|SP ?98|SP95-?E10|E ?10|E ?85|GPL|SANS PLOMB|CARBURANT|DIESEL|ADBLUE|POMPE ?N?\D?\d)\b",
        Genre::Carburant,
    ),
    (
        r"\b(PARACETAMOL|DOLIPRANE|EFFERALGAN|IBUPROFENE|ADVIL|SPASFON|ORDONNANCE|TIERS PAYANT|PART (SECU|MUTUELLE|AMO|AMC)|REMB\.? ?(SECU|AMO)|VIGNETTE)\b",
        Genre::Pharmacie,
    ),
    (
        r"\b(TABLE ?N?\D?\d+|COUVERTS?|SERVEUR|SERVEUSE|PLAT DU JOUR|SERVICE COMPRIS|POURBOIRE|MENU|ENTREE|DESSERT|CAFE GOURMAND|CARAFE|PICHET)\b",
        Genre::Restaurant,
    ),
    (
        r"\b(BAGUETTES?|TRADITION|CROISSANTS?|PAINS? AU CHOCOLAT|CHOCOLATINES?|VIENNOISERIES?|FLAN|ECLAIR|TARTELETTE)\b",
        Genre::Boulangerie,
    ),
    (
        r"\b(FIDELITE|CARTE (U|CLUB|PASS|PLUS)|NB(RE)? ?D?.?ARTICLES|NOMBRE D.ARTICLES|ARTICLES VENDUS|CAGNOTTE|ECONOMIES)\b",
        Genre::Supermarche,
    ),
    (
        r"\b(TITRES? DE TRANSPORT|\d+ VOYAGES?|VOYAGE ZONE|ZONES? \d+ ?[+-] ?(ZONE )?\d+|TICKET T\+|PASS NAVIGO|ALLER (SIMPLE|RETOUR))\b",
        Genre::TransportEnCommun,
    ),
    (
        r"\b(GARE DE PEAGE|PEAGE|DUREE DE STATIONNEMENT|STATIONNEMENT|HEURE D.ENTREE)\b",
        Genre::PeageParking,
    ),
];

static PRODUITS_RE: LazyLock<Vec<(Regex, Genre)>> =
    LazyLock::new(|| PRODUITS.iter().map(|(m, g)| (re(m), *g)).collect());

/// Enseigne connue trouvée n'importe où sur le ticket (normalisé), la plus précise d'abord.
pub fn enseigne(normalisees: &[String]) -> Option<(&'static str, Genre)> {
    MOTIFS
        .iter()
        .find(|(r, _, _)| normalisees.iter().any(|l| r.is_match(l)))
        .map(|(_, n, g)| (*n, *g))
}

/// Genre donné par un mot de métier sur une ligne (« PHARMACIE », « BOULANGERIE »…).
pub fn metier(ligne_normalisee: &str) -> Option<Genre> {
    METIERS_RE
        .iter()
        .find(|(r, _)| r.is_match(ligne_normalisee))
        .map(|(_, g)| *g)
}

/// Genre deviné d'après les produits : celui qui revient sur le plus de lignes.
pub fn genre_par_produits(normalisees: &[String]) -> Option<Genre> {
    let mut meilleur: Option<(usize, Genre)> = None;
    for (r, g) in PRODUITS_RE.iter() {
        let n = normalisees.iter().filter(|l| r.is_match(l)).count();
        // À égalité, l'ordre de la liste départage (carburant et pharmacie sont plus sûrs).
        if n > 0 && meilleur.is_none_or(|(m, _)| n > m) {
            meilleur = Some((n, *g));
        }
    }
    meilleur.map(|(_, g)| g)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(texte: &str) -> Vec<String> {
        texte
            .lines()
            .map(|l| crate::extraction::normaliser(l.trim()))
            .collect()
    }

    #[test]
    fn enseigne_reconnue_hors_du_logo() {
        assert_eq!(
            enseigne(&n("ticket\nMerci de votre visite\nwww.lidl.fr")),
            Some(("Lidl", Genre::Supermarche))
        );
        assert_eq!(
            enseigne(&n("SAS DISTRILECLERC\nSIRET 123")),
            Some(("E.Leclerc", Genre::Supermarche))
        );
        assert_eq!(
            enseigne(&n("CARREFOUR MARKET LYON")),
            Some(("Carrefour Market", Genre::Supermarche))
        );
        assert_eq!(
            enseigne(&n("Relais TotalEnergies A6")),
            Some(("TotalEnergies", Genre::Carburant))
        );
    }

    #[test]
    fn mots_courants_sans_fausse_enseigne() {
        // « TOTAL », « BP 12 » (boîte postale), « CASINO » mal placé ne doivent pas tromper.
        assert_eq!(enseigne(&n("TOTAL TTC 12,50\nBP 12 69002 LYON")), None);
        assert_eq!(enseigne(&n("Boulangerie Paul Martin")), None);
    }

    #[test]
    fn genre_d_apres_les_produits() {
        assert_eq!(
            genre_par_produits(&n("POMPE 3 GAZOLE\n32,10 L x 1,799")),
            Some(Genre::Carburant)
        );
        assert_eq!(
            genre_par_produits(&n("DOLIPRANE 1000MG\nPART MUTUELLE 2,10")),
            Some(Genre::Pharmacie)
        );
        assert_eq!(
            genre_par_produits(&n("TABLE 12 COUVERTS 2\nPLAT DU JOUR 14,50\nCAFE 2,00")),
            Some(Genre::Restaurant)
        );
        assert_eq!(
            genre_par_produits(&n("BAGUETTE TRADITION 1,30\n2 CROISSANTS 2,40")),
            Some(Genre::Boulangerie)
        );
        assert_eq!(genre_par_produits(&n("ARTICLE 1,00")), None);
        assert_eq!(metier("PHARMACIE DU CENTRE"), Some(Genre::Pharmacie));
    }
}

//! Lecture seule d'une base Jet 4 (le moteur des fichiers Money, en version MSISAM).
//!
//! Ce qui est lu : le catalogue (`MSysObjects`), la définition de chaque table (colonnes) et ses
//! lignes, en suivant la carte des pages qui lui appartiennent. Les index ne servent pas : les
//! tables sont lues en entier. Rien n'est jamais écrit.

use std::collections::{HashMap, HashSet};

use crate::chiffrement;
use crate::ErreurMoney;

pub(crate) const TAILLE_PAGE: usize = 4096;
/// Page de la définition de `MSysObjects`, le catalogue des tables.
const PAGE_CATALOGUE: u32 = 2;

const PAGE_DONNEES: u8 = 0x01;
const PAGE_DEFINITION: u8 = 0x02;

/// Drapeaux d'une ligne dans la table des positions d'une page de données.
const LIGNE_SUPPRIMEE: u16 = 0x8000;
const LIGNE_DEPLACEE: u16 = 0x4000;
const MASQUE_POSITION: u16 = 0x1FFF;

/// Garde-fou contre les chaînes de pages bouclées d'un fichier abîmé.
const MAX_MAILLONS: usize = 100_000;
/// Large : Jet n'accepte que 255 colonnes par table.
const MAX_COLONNES: usize = 1_024;

fn corrompu(message: impl Into<String>) -> ErreurMoney {
    ErreurMoney::Corrompu(message.into())
}

fn u16_a(o: &[u8], p: usize) -> Result<u16, ErreurMoney> {
    o.get(p..p + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or_else(|| corrompu("lecture hors limites"))
}

fn u32_a(o: &[u8], p: usize) -> Result<u32, ErreurMoney> {
    o.get(p..p + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| corrompu("lecture hors limites"))
}

fn tranche(o: &[u8], debut: usize, fin: usize) -> Result<&[u8], ErreurMoney> {
    o.get(debut..fin)
        .ok_or_else(|| corrompu("lecture hors limites"))
}

/// Pointeur vers une ligne : numéro de ligne sur 1 octet, page sur 3.
fn pointeur(valeur: u32) -> (u32, usize) {
    (valeur >> 8, (valeur & 0xFF) as usize)
}

/// Valeur d'une colonne.
#[derive(Debug, Clone, PartialEq)]
pub enum Valeur {
    Nul,
    Booleen(bool),
    Entier(i64),
    /// Type « monétaire » de Jet : dix-millièmes d'unité.
    Monnaie(i64),
    Reel(f64),
    /// Jours depuis le 30 décembre 1899 (partie décimale : l'heure).
    DateHeure(f64),
    Texte(String),
    Binaire(Vec<u8>),
}

/// Une colonne d'une table.
#[derive(Debug, Clone)]
pub struct Colonne {
    pub nom: String,
    pub type_jet: u8,
    numero: u16,
    indice_variable: u16,
    decalage_fixe: u16,
    taille: u16,
    fixe: bool,
}

/// Définition d'une table.
#[derive(Debug, Clone)]
pub struct Table {
    pub nom: String,
    page: u32,
    pub nb_lignes: u32,
    pub colonnes: Vec<Colonne>,
    carte: (u32, usize),
}

/// Une ligne lue : valeur de chaque colonne, par nom.
#[derive(Debug, Clone, Default)]
pub struct Ligne(HashMap<String, Valeur>);

impl Ligne {
    #[cfg(test)]
    pub(crate) fn de(entiers: &[(&str, i64)]) -> Ligne {
        Ligne(
            entiers
                .iter()
                .map(|&(c, n)| (c.to_string(), Valeur::Entier(n)))
                .collect(),
        )
    }

    pub fn valeur(&self, colonne: &str) -> &Valeur {
        self.0.get(colonne).unwrap_or(&Valeur::Nul)
    }

    pub fn entier(&self, colonne: &str) -> Option<i64> {
        match self.valeur(colonne) {
            Valeur::Entier(n) => Some(*n),
            _ => None,
        }
    }

    pub fn texte(&self, colonne: &str) -> Option<&str> {
        match self.valeur(colonne) {
            Valeur::Texte(t) => Some(t.as_str()),
            _ => None,
        }
    }

    pub fn booleen(&self, colonne: &str) -> bool {
        matches!(self.valeur(colonne), Valeur::Booleen(true))
    }

    pub fn monnaie(&self, colonne: &str) -> Option<i64> {
        match self.valeur(colonne) {
            Valeur::Monnaie(n) => Some(*n),
            _ => None,
        }
    }

    pub fn reel(&self, colonne: &str) -> Option<f64> {
        match self.valeur(colonne) {
            Valeur::Reel(x) => Some(*x),
            Valeur::Entier(n) => Some(*n as f64),
            _ => None,
        }
    }

    pub fn date(&self, colonne: &str) -> Option<f64> {
        match self.valeur(colonne) {
            Valeur::DateHeure(x) => Some(*x),
            _ => None,
        }
    }
}

/// Base ouverte en mémoire, pages déchiffrées.
pub struct Base {
    octets: Vec<u8>,
    tables: HashMap<String, (u32, i64)>,
}

impl Base {
    /// Ouvre une base MSISAM (fichier Money) : vérifie le mot de passe, déchiffre les pages
    /// chiffrées et lit le catalogue. `mot_de_passe` vide ou absent : fichier sans mot de passe.
    pub fn ouvrir(octets: &[u8], mot_de_passe: Option<&str>) -> Result<Base, ErreurMoney> {
        let diagnostic = crate::diagnostiquer(octets, octets.len() as u64)?;
        if !diagnostic.est_money() {
            return Err(ErreurMoney::PasUneBase);
        }
        if octets.len() < TAILLE_PAGE * 3 {
            return Err(ErreurMoney::Tronque);
        }
        let entete = chiffrement::entete_en_clair(&octets[..TAILLE_PAGE])?;
        let base = chiffrement::cle_de_base(&entete, mot_de_passe)?;
        let mut copie = octets.to_vec();
        let nb_pages = copie.len() / TAILLE_PAGE;
        for numero in 1..=chiffrement::DERNIERE_PAGE_CHIFFREE {
            let n = numero as usize;
            if n >= nb_pages {
                break;
            }
            chiffrement::dechiffrer_page(
                &base,
                numero,
                &mut copie[n * TAILLE_PAGE..(n + 1) * TAILLE_PAGE],
            );
        }
        let mut base = Base {
            octets: copie,
            tables: HashMap::new(),
        };
        // Une page de catalogue illisible après déchiffrement : mot de passe accepté par les
        // octets de contrôle mais faux (ne devrait pas arriver), ou fichier abîmé.
        let catalogue = base
            .definition(PAGE_CATALOGUE, "MSysObjects")
            .map_err(|_| ErreurMoney::Corrompu("catalogue illisible".into()))?;
        let mut tables = HashMap::new();
        for ligne in base.lignes(&catalogue)? {
            // Type 1 : table locale ; l'identifiant donne la page de sa définition.
            if ligne.entier("Type") != Some(1) {
                continue;
            }
            if let (Some(nom), Some(id)) = (ligne.texte("Name"), ligne.entier("Id")) {
                let page = (id & 0x00FF_FFFF) as u32;
                tables.insert(nom.to_string(), (page, ligne.entier("Flags").unwrap_or(0)));
            }
        }
        base.tables = tables;
        Ok(base)
    }

    /// Noms des tables de la base (tables système comprises).
    pub fn noms_tables(&self) -> Vec<&str> {
        let mut noms: Vec<&str> = self.tables.keys().map(String::as_str).collect();
        noms.sort_unstable();
        noms
    }

    /// Définition d'une table, `None` si elle n'existe pas.
    pub fn table(&self, nom: &str) -> Result<Option<Table>, ErreurMoney> {
        match self.tables.get(nom) {
            Some(&(page, _)) => self.definition(page, nom).map(Some),
            None => Ok(None),
        }
    }

    fn page(&self, numero: u32) -> Result<&[u8], ErreurMoney> {
        let debut = numero as usize * TAILLE_PAGE;
        self.octets
            .get(debut..debut + TAILLE_PAGE)
            .ok_or_else(|| corrompu(format!("page {numero} hors du fichier")))
    }

    /// Définition d'une table : en-tête, colonnes et noms, sur une ou plusieurs pages chaînées.
    fn definition(&self, page: u32, nom: &str) -> Result<Table, ErreurMoney> {
        let premiere = self.page(page)?;
        if premiere[0] != PAGE_DEFINITION {
            return Err(corrompu(format!("la table {nom} n'a pas de définition")));
        }
        let mut d = premiere.to_vec();
        let mut suivante = u32_a(premiere, 4)?;
        let mut maillons = 0;
        // Une chaîne qui reboucle sur une page déjà lue est détectée tout de suite, au lieu
        // d'accumuler des centaines de Mo avant d'atteindre la limite de maillons.
        let mut vues = std::collections::HashSet::from([page]);
        while suivante != 0 {
            maillons += 1;
            if maillons > MAX_MAILLONS || !vues.insert(suivante) {
                return Err(corrompu("définition de table bouclée"));
            }
            let p = self.page(suivante)?;
            d.extend_from_slice(&p[8..]);
            suivante = u32_a(p, 4)?;
        }
        let nb_lignes = u32_a(&d, 16)?;
        let nb_colonnes = usize::from(u16_a(&d, 45)?);
        // Jet s'arrête à 255 colonnes ; un fichier fabriqué en annonce 65 535 pour faire
        // réserver des Gio, ligne après ligne.
        if nb_colonnes > MAX_COLONNES {
            return Err(corrompu(format!("la table {nom} a trop de colonnes")));
        }
        let nb_index_reels = u32_a(&d, 51)? as usize;
        let carte = pointeur(u32_a(&d, 55)?);
        let mut position = 63 + nb_index_reels * 12;
        let mut colonnes = Vec::with_capacity(nb_colonnes);
        for _ in 0..nb_colonnes {
            let e = tranche(&d, position, position + 25)?;
            colonnes.push(Colonne {
                nom: String::new(),
                type_jet: e[0],
                numero: u16_a(e, 5)?,
                indice_variable: u16_a(e, 7)?,
                fixe: e[15] & 0x01 != 0,
                decalage_fixe: u16_a(e, 21)?,
                taille: u16_a(e, 23)?,
            });
            position += 25;
        }
        for colonne in &mut colonnes {
            let longueur = usize::from(u16_a(&d, position)?);
            colonne.nom = utf16(tranche(&d, position + 2, position + 2 + longueur)?);
            position += 2 + longueur;
        }
        Ok(Table {
            nom: nom.to_string(),
            page,
            nb_lignes,
            colonnes,
            carte,
        })
    }

    /// Octets d'une ligne d'une page de données, avec ses drapeaux.
    fn ligne_brute(&self, page: u32, rang: usize) -> Result<(&[u8], u16), ErreurMoney> {
        let p = self.page(page)?;
        if p[0] != PAGE_DONNEES {
            return Err(corrompu(format!("page {page} : pas une page de données")));
        }
        let nb = usize::from(u16_a(p, 12)?);
        if rang >= nb {
            return Err(corrompu(format!("page {page} : ligne {rang} absente")));
        }
        let brut = u16_a(p, 14 + 2 * rang)?;
        let debut = usize::from(brut & MASQUE_POSITION);
        let fin = if rang == 0 {
            TAILLE_PAGE
        } else {
            usize::from(u16_a(p, 14 + 2 * (rang - 1))? & MASQUE_POSITION)
        };
        // Le masque laisse passer des positions jusqu'à 8191 : une page abîmée peut pointer
        // au-delà de ses 4096 octets.
        let ligne = p
            .get(debut..fin)
            .ok_or_else(|| corrompu(format!("page {page} : ligne {rang} incohérente")))?;
        Ok((ligne, brut & !MASQUE_POSITION))
    }

    /// Pages de données qui appartiennent à la table, d'après sa carte d'occupation.
    fn pages_de(&self, table: &Table) -> Result<Vec<u32>, ErreurMoney> {
        let (page_carte, rang) = table.carte;
        let (carte, _) = self.ligne_brute(page_carte, rang)?;
        let mut pages = Vec::new();
        match carte.first() {
            // Carte en ligne : première page couverte, puis un bit par page.
            Some(0) => {
                let depart = u32_a(carte, 1)?;
                for (i, octet) in carte.iter().skip(5).enumerate() {
                    for bit in 0..8 {
                        if octet & (1 << bit) != 0 {
                            pages.push(depart.saturating_add((i * 8 + bit) as u32));
                        }
                    }
                }
            }
            // Carte par renvoi : une liste de pages, chacune portant un bloc de bits.
            Some(1) => {
                let par_page = (TAILLE_PAGE - 4) * 8;
                for (i, morceau) in carte[1..].as_chunks::<4>().0.iter().enumerate() {
                    let page_bits = u32::from_le_bytes(*morceau);
                    if page_bits == 0 {
                        continue;
                    }
                    let bits = &self.page(page_bits)?[4..];
                    for (j, octet) in bits.iter().enumerate() {
                        for bit in 0..8 {
                            if octet & (1 << bit) != 0 {
                                pages.push((i * par_page + j * 8 + bit) as u32);
                            }
                        }
                    }
                }
            }
            _ => return Err(corrompu(format!("table {} : carte inconnue", table.nom))),
        }
        // Ne garder que les pages de données de cette table.
        let nb_pages = (self.octets.len() / TAILLE_PAGE) as u32;
        pages.retain(|&n| {
            n < nb_pages
                && self.page(n).is_ok_and(|p| {
                    p[0] == PAGE_DONNEES
                        && u32::from_le_bytes([p[4], p[5], p[6], p[7]]) == table.page
                })
        });
        Ok(pages)
    }

    /// Toutes les lignes d'une table (lignes supprimées exclues).
    pub fn lignes(&self, table: &Table) -> Result<Vec<Ligne>, ErreurMoney> {
        let pages = self.pages_de(table)?;
        // Une ligne agrandie après coup peut avoir été déplacée : sa place d'origine garde un
        // pointeur vers la nouvelle. On la lit par le pointeur, et pas une seconde fois.
        let mut cibles = HashSet::new();
        for &page in &pages {
            let nb = usize::from(u16_a(self.page(page)?, 12)?);
            for rang in 0..nb {
                let (octets, drapeaux) = self.ligne_brute(page, rang)?;
                if drapeaux & LIGNE_DEPLACEE != 0 && drapeaux & LIGNE_SUPPRIMEE == 0 {
                    cibles.insert(pointeur(u32_a(octets, 0)?));
                }
            }
        }
        let mut lignes = Vec::new();
        for &page in &pages {
            let nb = usize::from(u16_a(self.page(page)?, 12)?);
            for rang in 0..nb {
                let (octets, drapeaux) = self.ligne_brute(page, rang)?;
                if drapeaux & LIGNE_SUPPRIMEE != 0 || cibles.contains(&(page, rang)) {
                    continue;
                }
                // La ligne d'arrivée porte le drapeau « supprimée » (pour qu'un parcours direct
                // l'ignore) : on la lit quand même, en un seul saut.
                let octets = if drapeaux & LIGNE_DEPLACEE != 0 {
                    let (p, r) = pointeur(u32_a(octets, 0)?);
                    self.ligne_brute(p, r)?.0
                } else {
                    octets
                };
                lignes.push(self.decoder(table, octets)?);
            }
        }
        Ok(lignes)
    }

    /// Découpe une ligne Jet 4 : nombre de colonnes, colonnes fixes, colonnes variables (leurs
    /// positions sont rangées à l'envers en fin de ligne), puis le masque des valeurs non nulles.
    fn decoder(&self, table: &Table, o: &[u8]) -> Result<Ligne, ErreurMoney> {
        let n = o.len();
        let nb_colonnes = usize::from(u16_a(o, 0)?);
        let taille_masque = nb_colonnes.div_ceil(8);
        if n < 2 + taille_masque + 2 {
            return Err(corrompu(format!("table {} : ligne trop courte", table.nom)));
        }
        let masque = &o[n - taille_masque..];
        let nb_variables = usize::from(u16_a(o, n - taille_masque - 2)?);
        let mut positions = Vec::with_capacity(nb_variables + 1);
        for i in 0..=nb_variables {
            let p = (n - taille_masque)
                .checked_sub(4 + 2 * i)
                .ok_or_else(|| corrompu("ligne trop courte"))?;
            positions.push(usize::from(u16_a(o, p)?));
        }
        let mut valeurs = HashMap::with_capacity(table.colonnes.len());
        for c in &table.colonnes {
            let num = usize::from(c.numero);
            let present = num < nb_colonnes
                && masque
                    .get(num / 8)
                    .is_some_and(|m| m & (1 << (num % 8)) != 0);
            if c.type_jet == 0x01 {
                valeurs.insert(c.nom.clone(), Valeur::Booleen(present));
                continue;
            }
            if !present {
                continue;
            }
            let champ = if c.fixe {
                let debut = 2 + usize::from(c.decalage_fixe);
                tranche(o, debut, debut + usize::from(c.taille))?
            } else {
                let i = usize::from(c.indice_variable);
                if i >= nb_variables {
                    continue;
                }
                tranche(o, positions[i], positions[i + 1])?
            };
            let valeur = self.valeur(c, champ)?;
            valeurs.insert(c.nom.clone(), valeur);
        }
        Ok(Ligne(valeurs))
    }

    fn valeur(&self, c: &Colonne, o: &[u8]) -> Result<Valeur, ErreurMoney> {
        let fixe = |n: usize| -> Result<&[u8], ErreurMoney> {
            o.get(..n)
                .ok_or_else(|| corrompu(format!("colonne {} tronquée", c.nom)))
        };
        Ok(match c.type_jet {
            0x02 => Valeur::Entier(i64::from(fixe(1)?[0])),
            0x03 => {
                let b = fixe(2)?;
                Valeur::Entier(i64::from(i16::from_le_bytes([b[0], b[1]])))
            }
            0x04 => {
                let b = fixe(4)?;
                Valeur::Entier(i64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])))
            }
            0x05 => Valeur::Monnaie(i64::from_le_bytes(fixe(8)?.try_into().expect("8 octets"))),
            0x06 => {
                let b = fixe(4)?;
                Valeur::Reel(f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])))
            }
            0x07 => Valeur::Reel(f64::from_le_bytes(fixe(8)?.try_into().expect("8 octets"))),
            0x08 => Valeur::DateHeure(f64::from_le_bytes(fixe(8)?.try_into().expect("8 octets"))),
            0x0A => Valeur::Texte(texte(o)),
            0x0C => Valeur::Texte(texte(&self.valeur_longue(o)?)),
            _ => Valeur::Binaire(o.to_vec()),
        })
    }

    /// Mémo : en ligne, sur une autre page, ou sur une chaîne de pages.
    fn valeur_longue(&self, o: &[u8]) -> Result<Vec<u8>, ErreurMoney> {
        let entete = u32_a(o, 0)?;
        let longueur = (entete & 0x3FFF_FFFF) as usize;
        if entete & 0x8000_0000 != 0 {
            return Ok(tranche(o, 12, 12 + longueur)?.to_vec());
        }
        let (mut page, mut rang) = pointeur(u32_a(o, 4)?);
        if entete & 0x4000_0000 != 0 {
            let (octets, _) = self.ligne_brute(page, rang)?;
            return Ok(octets.get(..longueur).unwrap_or(octets).to_vec());
        }
        // La longueur vient du fichier (jusqu'à 1 Gio) : réserver au plus ce qu'il contient.
        let mut donnees = Vec::with_capacity(longueur.min(self.octets.len()));
        let mut maillons = 0;
        while donnees.len() < longueur && page != 0 {
            maillons += 1;
            if maillons > MAX_MAILLONS {
                return Err(corrompu("mémo bouclé"));
            }
            let (octets, _) = self.ligne_brute(page, rang)?;
            let suivant = u32_a(octets, 0)?;
            donnees.extend_from_slice(&octets[4..]);
            (page, rang) = pointeur(suivant);
        }
        donnees.truncate(longueur);
        Ok(donnees)
    }
}

fn utf16(o: &[u8]) -> String {
    let unites: Vec<u16> = o
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    String::from_utf16_lossy(&unites)
}

/// Texte Jet 4 : UTF-16, ou « compressé » (en-tête FF FE) : des segments d'un octet par
/// caractère alternent avec des segments UTF-16, séparés par un octet nul.
fn texte(o: &[u8]) -> String {
    let Some(reste) = o.strip_prefix(&[0xFF, 0xFE]) else {
        return utf16(o);
    };
    let mut sortie = String::with_capacity(reste.len());
    let mut compresse = true;
    for segment in reste.split(|&b| b == 0) {
        if compresse {
            sortie.extend(segment.iter().map(|&b| char::from(b)));
        } else {
            sortie.push_str(&utf16(segment));
        }
        compresse = !compresse;
    }
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texte_compresse_et_non_compresse() {
        assert_eq!(texte(&[b'A', 0, b'b', 0]), "Ab");
        assert_eq!(texte(&[0xFF, 0xFE, b'C', 0xE9, b'l']), "Cél");
        // « a€b » : « a » compressé, « € » en UTF-16, « b » compressé.
        assert_eq!(texte(&[0xFF, 0xFE, b'a', 0, 0xAC, 0x20, 0, b'b']), "a€b");
    }

    /// Fichier sans mot de passe : octets de contrôle vides, pages chiffrées avec le condensé
    /// d'un mot de passe vide. Fabriqué à partir de l'exemple protégé.
    #[test]
    fn fichier_sans_mot_de_passe() {
        let mut o = include_bytes!("../tests/donnees/exemple.mny").to_vec();
        let entete = chiffrement::entete_en_clair(&o[..TAILLE_PAGE]).unwrap();
        let avec = chiffrement::cle_de_base(&entete, Some("Exemple")).unwrap();
        let sel0 = usize::from(entete[0x72]);
        o[0x2e9 + sel0..0x2e9 + sel0 + 4].fill(0);
        let entete = chiffrement::entete_en_clair(&o[..TAILLE_PAGE]).unwrap();
        let sans = chiffrement::cle_de_base(&entete, None).unwrap();
        assert_ne!(avec, sans);
        for n in 1..=chiffrement::DERNIERE_PAGE_CHIFFREE {
            let page = &mut o[n as usize * TAILLE_PAGE..(n as usize + 1) * TAILLE_PAGE];
            chiffrement::dechiffrer_page(&avec, n, page);
            chiffrement::dechiffrer_page(&sans, n, page);
        }
        let base = Base::ouvrir(&o, None).unwrap();
        assert!(base.noms_tables().contains(&"TRN"));
        // Un mot de passe saisi pour rien est ignoré.
        assert!(Base::ouvrir(&o, Some("peu importe")).is_ok());
    }
}

//! Tiers (bénéficiaires, commerçants, employeurs) et saisie semi-automatique (F-14).

use serde::{Deserialize, Serialize};

use crate::ids::{CategorieId, TiersId};

/// Un tiers. Table `tiers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tiers {
    pub id: TiersId,
    pub nom: String,
    pub categorie_par_defaut: Option<CategorieId>,
    /// Libellés bancaires déjà rencontrés pour ce tiers (« CB CARREF MKT 2811 »).
    pub libelles_bancaires: Vec<String>,
    /// Bénéficiaire externe, proposé comme destination d'un virement.
    #[serde(default)]
    pub beneficiaire: bool,
}

/// Saisie semi-automatique : tiers dont le nom commence par `saisie` (insensible à la casse),
/// puis ceux qui le contiennent. F-14 : « Carr » propose « Carrefour ».
pub fn suggerer<'a>(tous: &'a [Tiers], saisie: &str) -> Vec<&'a Tiers> {
    let saisie = saisie.trim().to_lowercase();
    if saisie.is_empty() {
        return Vec::new();
    }
    let (mut debut, mut milieu): (Vec<&Tiers>, Vec<&Tiers>) = (Vec::new(), Vec::new());
    for t in tous {
        let nom = t.nom.to_lowercase();
        if nom.starts_with(&saisie) {
            debut.push(t);
        } else if nom.contains(&saisie) {
            milieu.push(t);
        }
    }
    debut.extend(milieu);
    debut
}

/// Clé de rapprochement de deux écritures d'un même tiers : seules comptent les lettres et
/// les chiffres, sans accents ni casse. « Société Générale », « SOCIETE GENERALE » et
/// « Société  Générale. » donnent « societegenerale » ; « E.D.F. » et « EDF » se rejoignent.
pub fn cle_tiers(nom: &str) -> String {
    let mut cle = String::with_capacity(nom.len());
    for c in nom.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            match sans_accent(c) {
                Some(base) => cle.push_str(base),
                None => cle.push(c),
            }
        }
    }
    cle
}

/// Lettre de base d'une lettre accentuée (alphabet latin, ce qu'on trouve sur un relevé).
fn sans_accent(c: char) -> Option<&'static str> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
        'æ' => "ae",
        'ç' => "c",
        'è' | 'é' | 'ê' | 'ë' => "e",
        'ì' | 'í' | 'î' | 'ï' => "i",
        'ñ' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => "o",
        'œ' => "oe",
        'ù' | 'ú' | 'û' | 'ü' => "u",
        'ý' | 'ÿ' => "y",
        'ß' => "ss",
        _ => return None,
    })
}

/// Un tiers tel qu'il apparaît dans les opérations d'un compte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmploiTiers<D> {
    pub tiers: Tiers,
    /// Opérations de ce compte avec ce tiers.
    pub usages: u32,
    /// Dont pointées ou rapprochées.
    pub pointees: u32,
    /// Dernière opération connue (ce compte d'abord), pour préremplir la saisie.
    pub derniere: Option<D>,
    /// Ordre de la dernière opération : plus grand = plus récente (ce compte d'abord).
    pub recence: (bool, String),
}

/// Tiers proposé à la saisie : une seule entrée pour toutes ses variantes d'écriture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TiersPropose<D> {
    /// Forme retenue (la mieux écrite, puis la plus employée).
    pub nom: String,
    pub usages: u32,
    pub pointees: u32,
    pub derniere: Option<D>,
    /// Les autres écritures fusionnées dans cette entrée (« SOCIETE GENERALE »).
    pub variantes: Vec<String>,
}

/// Qualité d'écriture d'un nom : des accents, puis des minuscules (pas tout en capitales),
/// puis pas d'espaces ni de ponctuation en trop.
fn qualite(nom: &str) -> (usize, bool, std::cmp::Reverse<usize>) {
    let accents = nom
        .chars()
        .filter(|c| !c.is_ascii() && c.is_alphabetic())
        .count();
    let minuscules = nom.chars().any(char::is_lowercase);
    (accents, minuscules, std::cmp::Reverse(nom.len()))
}

/// Regroupe les tiers dont l'écriture ne diffère que par les accents, la casse, les espaces
/// ou la ponctuation, et les classe : d'abord ceux des opérations pointées du compte, puis
/// ceux du compte, puis les autres (par ordre alphabétique).
pub fn regrouper_tiers<D: Clone>(emplois: Vec<EmploiTiers<D>>) -> Vec<TiersPropose<D>> {
    let mut groupes: Vec<(String, Vec<EmploiTiers<D>>)> = Vec::new();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for e in emplois {
        let cle = cle_tiers(&e.tiers.nom);
        if cle.is_empty() {
            continue;
        }
        match index.get(&cle) {
            Some(&i) => groupes[i].1.push(e),
            None => {
                index.insert(cle.clone(), groupes.len());
                groupes.push((cle, vec![e]));
            }
        }
    }
    let mut proposes: Vec<TiersPropose<D>> = groupes
        .into_iter()
        .map(|(_, mut membres)| {
            // La mieux écrite d'abord ; à égalité, la plus pointée puis la plus employée.
            membres.sort_by(|a, b| {
                qualite(&b.tiers.nom)
                    .cmp(&qualite(&a.tiers.nom))
                    .then(b.pointees.cmp(&a.pointees))
                    .then(b.usages.cmp(&a.usages))
                    .then(a.tiers.nom.cmp(&b.tiers.nom))
            });
            let recente = membres
                .iter()
                .filter(|m| m.derniere.is_some())
                .max_by(|a, b| a.recence.cmp(&b.recence))
                .and_then(|m| m.derniere.clone());
            TiersPropose {
                nom: membres[0].tiers.nom.trim().to_string(),
                usages: membres.iter().map(|m| m.usages).sum(),
                pointees: membres.iter().map(|m| m.pointees).sum(),
                derniere: recente,
                variantes: membres[1..]
                    .iter()
                    .map(|m| m.tiers.nom.trim().to_string())
                    .collect(),
            }
        })
        .collect();
    proposes.sort_by(|a, b| {
        b.pointees
            .cmp(&a.pointees)
            .then(b.usages.cmp(&a.usages))
            .then_with(|| cle_tiers(&a.nom).cmp(&cle_tiers(&b.nom)))
    });
    proposes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiers(id: i64, nom: &str) -> Tiers {
        Tiers {
            id: TiersId(id),
            nom: nom.into(),
            categorie_par_defaut: None,
            libelles_bancaires: vec![],
            beneficiaire: false,
        }
    }

    #[test]
    fn carr_propose_carrefour_en_premier() {
        let tous = vec![
            tiers(1, "Boulangerie"),
            tiers(2, "Le Carré"),
            tiers(3, "Carrefour"),
        ];
        let noms: Vec<_> = suggerer(&tous, "carr")
            .iter()
            .map(|t| t.nom.as_str())
            .collect();
        assert_eq!(noms, ["Carrefour", "Le Carré"]);
    }

    fn emploi(id: i64, nom: &str, usages: u32, pointees: u32) -> EmploiTiers<&'static str> {
        EmploiTiers {
            tiers: tiers(id, nom),
            usages,
            pointees,
            derniere: None,
            recence: (false, String::new()),
        }
    }

    #[test]
    fn la_cle_ignore_accents_casse_espaces_et_ponctuation() {
        assert_eq!(cle_tiers("Société Générale"), "societegenerale");
        assert_eq!(cle_tiers("SOCIETE  GENERALE."), "societegenerale");
        assert_eq!(cle_tiers(" societe generale "), "societegenerale");
        assert_eq!(cle_tiers("E.Leclerc"), cle_tiers("E. LECLERC"));
        assert_eq!(cle_tiers("Œuvre d'Orient"), "oeuvredorient");
        assert_ne!(cle_tiers("Carrefour"), cle_tiers("Carrefour Market"));
    }

    #[test]
    fn variantes_regroupees_en_une_seule_entree_bien_ecrite() {
        let proposes = regrouper_tiers(vec![
            emploi(1, "SOCIETE GENERALE", 5, 5),
            emploi(2, "Société Générale", 2, 1),
            emploi(3, "Societe generale", 1, 0),
            emploi(4, "Boulangerie", 1, 0),
        ]);
        assert_eq!(proposes.len(), 2);
        assert_eq!(proposes[0].nom, "Société Générale");
        assert_eq!(proposes[0].usages, 8);
        assert_eq!(proposes[0].pointees, 6);
        assert_eq!(
            proposes[0].variantes,
            ["Societe generale", "SOCIETE GENERALE"]
        );
    }

    #[test]
    fn a_ecriture_egale_la_plus_employee_l_emporte() {
        let proposes = regrouper_tiers(vec![
            emploi(1, "Carrefour", 1, 0),
            emploi(2, "carrefour", 1, 0),
            emploi(3, "Carrefour.", 4, 3),
        ]);
        assert_eq!(proposes.len(), 1);
        assert_eq!(proposes[0].nom, "Carrefour");
        let proposes =
            regrouper_tiers(vec![emploi(1, "Leclerc", 1, 0), emploi(2, "LecLerc", 5, 2)]);
        assert_eq!(proposes[0].nom, "LecLerc");
    }

    #[test]
    fn les_tiers_pointes_passent_devant() {
        let proposes = regrouper_tiers(vec![
            emploi(1, "Amazon", 9, 0),
            emploi(2, "EDF", 2, 2),
            emploi(3, "Zèbre", 0, 0),
            emploi(4, "Boucherie", 0, 0),
        ]);
        let noms: Vec<_> = proposes.iter().map(|p| p.nom.as_str()).collect();
        assert_eq!(noms, ["EDF", "Amazon", "Boucherie", "Zèbre"]);
    }

    #[test]
    fn la_derniere_operation_vient_de_la_variante_la_plus_recente() {
        let mut a = emploi(1, "EDF", 1, 1);
        a.derniere = Some("ancienne");
        a.recence = (true, "2026-01-01".into());
        let mut b = emploi(2, "E.D.F.", 1, 0);
        b.derniere = Some("recente");
        b.recence = (true, "2026-11-01".into());
        let proposes = regrouper_tiers(vec![a, b]);
        assert_eq!(proposes.len(), 1);
        assert_eq!(proposes[0].derniere, Some("recente"));
    }
}

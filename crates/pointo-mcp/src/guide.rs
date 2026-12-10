//! Guide de Pointo (F1) pour l'assistant : l'outil `consulter_guide` y cherche les rubriques
//! utiles pour répondre aux questions d'utilisation (« comment rapprocher un compte ? »).
//!
//! La source est celle de l'écran Guide (`app/src/lib/guide.js`), lue à la compilation : le
//! guide de l'assistant ne peut pas s'écarter de celui de l'écran.

use serde_json::{json, Value};

const SOURCE: &str = include_str!("../../../app/src/lib/guide.js");

/// Nombre de rubriques rendues au plus pour une recherche.
pub const RUBRIQUES_MAX: usize = 4;

/// Une rubrique du guide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rubrique {
    pub id: String,
    pub titre: String,
    pub texte: Vec<String>,
}

/// Lit le littéral JavaScript entre guillemets doubles qui commence à `debut` (le guillemet
/// ouvrant) ; renvoie le texte et la position qui suit le guillemet fermant.
fn litteral(s: &str, debut: usize) -> Option<(String, usize)> {
    let mut texte = String::new();
    let mut echappe = false;
    for (i, c) in s[debut + 1..].char_indices() {
        if echappe {
            texte.push(match c {
                'n' => '\n',
                autre => autre,
            });
            echappe = false;
        } else if c == '\\' {
            echappe = true;
        } else if c == '"' {
            return Some((texte, debut + 1 + i + 1));
        } else {
            texte.push(c);
        }
    }
    None
}

/// Valeur de la clé `cle: "…"` à partir de `depuis`.
fn champ(s: &str, depuis: usize, cle: &str) -> Option<(String, usize)> {
    let motif = format!("{cle}: \"");
    let i = s[depuis..].find(&motif)? + depuis + motif.len() - 1;
    litteral(s, i)
}

/// Les rubriques du guide, dans l'ordre de l'écran.
pub fn rubriques() -> Vec<Rubrique> {
    let s = SOURCE;
    let mut r = Vec::new();
    let mut pos = 0;
    while let Some((id, apres_id)) = champ(s, pos, "id") {
        let Some((titre, apres_titre)) = champ(s, apres_id, "titre") else {
            break;
        };
        let Some(debut) = s[apres_titre..]
            .find("texte: [")
            .map(|i| i + apres_titre + 8)
        else {
            break;
        };
        let fin = s[debut..].find("\n    ],").map_or(s.len(), |i| i + debut);
        let mut texte = Vec::new();
        let mut i = debut;
        while let Some(g) = s[i..fin].find('"') {
            match litteral(s, i + g) {
                Some((t, suite)) => {
                    texte.push(t);
                    i = suite;
                }
                None => break,
            }
        }
        r.push(Rubrique { id, titre, texte });
        pos = fin;
    }
    r
}

/// Sans accents ni majuscules, pour une recherche tolérante.
fn normaliser(t: &str) -> String {
    t.chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'À' | 'Â' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' => 'e',
            'î' | 'ï' | 'Î' => 'i',
            'ô' | 'ö' | 'Ô' => 'o',
            'ù' | 'û' | 'ü' | 'Û' => 'u',
            'ç' | 'Ç' => 'c',
            'œ' => 'o',
            c => c,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// Mots vides ignorés dans une recherche (« comment faire un virement » → « virement »).
const VIDES: &[&str] = &[
    "comment", "faire", "pour", "dans", "avec", "les", "des", "une", "est", "que", "qui", "quoi",
    "mon", "mes", "ses", "sur", "par", "pas", "peut", "peux", "puis", "on", "je", "il", "elle",
    "le", "la", "un", "de", "du", "et", "ou", "a", "en", "au", "aux", "ce", "how", "what", "the",
    "to", "do", "can", "i", "my",
];

/// Rubriques du guide les plus proches de `recherche` (mots du titre comptés double) ; sans
/// recherche, la liste des titres.
pub fn consulter(recherche: Option<&str>) -> Value {
    let toutes = rubriques();
    let mots: Vec<String> = recherche
        .map(normaliser)
        .unwrap_or_default()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|m| m.chars().count() >= 3 && !VIDES.contains(m))
        .map(|m| {
            // « rapprocher », « rapprochement » : on garde la racine.
            m.chars().take(7).collect()
        })
        .collect();
    if mots.is_empty() {
        return json!({
            "rubriques": toutes.iter().map(|r| json!({"id": r.id, "titre": r.titre}))
                .collect::<Vec<_>>(),
            "conseil": "Appelle consulter_guide avec quelques mots de la question pour lire \
                        les rubriques utiles.",
        });
    }
    let mut notees: Vec<(usize, &Rubrique)> = toutes
        .iter()
        .map(|r| {
            let titre = normaliser(&r.titre);
            let corps = normaliser(&r.texte.join(" "));
            let note = mots
                .iter()
                .map(|m| {
                    2 * usize::from(titre.contains(m.as_str()))
                        + corps.matches(m.as_str()).count().min(3)
                })
                .sum();
            (note, r)
        })
        .filter(|(n, _)| *n > 0)
        .collect();
    notees.sort_by_key(|n| std::cmp::Reverse(n.0));
    json!({
        "rubriques": notees
            .into_iter()
            .take(RUBRIQUES_MAX)
            .map(|(_, r)| json!({"id": r.id, "titre": r.titre, "texte": r.texte}))
            .collect::<Vec<_>>(),
        "autres_titres": toutes.iter().map(|r| r.titre.clone()).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rubriques_lues_depuis_le_guide_de_l_ecran() {
        let r = rubriques();
        assert!(r.len() > 20, "{} rubriques", r.len());
        assert_eq!(r[0].id, "demarrer");
        assert_eq!(r[0].titre, "Bien démarrer");
        assert!(r[0].texte[0].starts_with("Pointo range tous vos comptes"));
        assert!(r.iter().all(|x| !x.titre.is_empty() && !x.texte.is_empty()));
        assert_eq!(r.last().unwrap().id, "format");
    }

    #[test]
    fn recherche_tolerante() {
        let v = consulter(Some("Comment je fais un rapprochement bancaire ?"));
        let titres: Vec<&str> = v["rubriques"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["titre"].as_str().unwrap())
            .collect();
        assert!(!titres.is_empty());
        assert!(titres[0].to_lowercase().contains("rappro"), "{titres:?}");
        // Sans recherche : la table des matières.
        let v = consulter(None);
        assert!(v["rubriques"].as_array().unwrap().len() > 20);
        assert!(v["rubriques"][0].get("texte").is_none());
    }
}

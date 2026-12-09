//! Appels d'outils écrits en texte par le modèle au lieu d'appels structurés.
//!
//! Il arrive qu'un modèle écrive ses appels d'outils dans sa réponse, sous forme de balises
//! (`<invoke name="chercher_tiers"><parameter name="texte">Bip&Go</parameter></invoke>`, format
//! natif de Claude, souvent mal formé) ou de blocs `<tool_call>{…}</tool_call>` (modèles
//! locaux), au lieu de passer par le mécanisme d'outils. C'est surtout le cas de l'agent ACP,
//! dont les outils sont décrits dans la consigne : le modèle retombe parfois sur son format
//! habituel. Ce module retire ce balisage du texte (l'utilisateur ne doit jamais le voir) et
//! en tire les appels, que Pointo exécute comme les autres.

use serde_json::{json, Map, Value};

use crate::assistant::{AppelOutil, DefinitionOutil};

/// Balises d'appel d'outil reconnues (nom local, sans préfixe d'espace de noms).
const BALISES: &[&str] = &[
    "function_calls",
    "invoke",
    "parameter",
    "tool_call",
    "tool_calls",
];

/// Texte nettoyé et appels trouvés.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Extraction {
    /// Le texte sans le balisage d'appel d'outil.
    pub texte: String,
    /// Les appels écrits dans le texte, dans l'ordre (identifiants `texte-1`, `texte-2`…).
    pub appels: Vec<AppelOutil>,
    /// Vrai si du balisage a été trouvé (et retiré), même sans appel exploitable.
    pub balisage: bool,
}

#[derive(Debug)]
enum Morceau<'a> {
    Texte(&'a str),
    Balise {
        nom: &'static str,
        fermante: bool,
        attr_nom: Option<String>,
    },
}

/// Lit une balise reconnue au début de `s` (qui commence par `<`) : la balise et sa longueur.
fn lire_balise(s: &str) -> Option<(Morceau<'static>, usize)> {
    let fin = s.find('>')?;
    let interieur = &s[1..fin];
    if interieur.contains('<') || interieur.len() > 200 {
        return None;
    }
    let (fermante, interieur) = match interieur.strip_prefix('/') {
        Some(r) => (true, r),
        None => (false, interieur),
    };
    let interieur = interieur.trim_end_matches('/').trim();
    let nom_complet = interieur
        .split(|c: char| c.is_whitespace())
        .next()
        .unwrap_or_default();
    let local = nom_complet.rsplit(':').next().unwrap_or_default();
    let nom = *BALISES.iter().find(|b| **b == local)?;
    let attr_nom = attribut_nom(&interieur[nom_complet.len()..]);
    Some((
        Morceau::Balise {
            nom,
            fermante,
            attr_nom,
        },
        fin + 1,
    ))
}

/// Valeur de l'attribut `name="…"` (guillemets doubles ou simples).
fn attribut_nom(attrs: &str) -> Option<String> {
    let i = attrs.find("name")?;
    let reste = attrs[i + 4..].trim_start().strip_prefix('=')?.trim_start();
    let guillemet = reste.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let reste = &reste[1..];
    let fin = reste.find(guillemet)?;
    let v = reste[..fin].trim();
    (!v.is_empty()).then(|| v.to_owned())
}

fn decouper(texte: &str) -> Vec<Morceau<'_>> {
    let mut morceaux = Vec::new();
    let mut debut = 0;
    let mut i = 0;
    while let Some(p) = texte[i..].find('<') {
        let pos = i + p;
        match lire_balise(&texte[pos..]) {
            Some((balise, longueur)) => {
                if pos > debut {
                    morceaux.push(Morceau::Texte(&texte[debut..pos]));
                }
                morceaux.push(balise);
                i = pos + longueur;
                debut = i;
            }
            None => i = pos + 1,
        }
    }
    if debut < texte.len() {
        morceaux.push(Morceau::Texte(&texte[debut..]));
    }
    morceaux
}

fn decoder_entites(t: &str) -> String {
    t.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Appel en cours de lecture.
#[derive(Default)]
struct Appel {
    nom: Option<String>,
    arguments: Map<String, Value>,
}

/// Appels d'outils écrits dans `texte`, et le texte sans ce balisage. Tolérant : balises non
/// fermées, `<invoke>` manquant (le premier `<parameter>` vide porte alors le nom de l'outil),
/// préfixe d'espace de noms, entités HTML.
pub fn extraire_appels(texte: &str) -> Extraction {
    let morceaux = decouper(texte);
    if !morceaux.iter().any(|m| matches!(m, Morceau::Balise { .. })) {
        return Extraction {
            texte: texte.to_owned(),
            ..Extraction::default()
        };
    }
    let mut propre = String::new();
    let mut appels: Vec<Appel> = Vec::new();
    let mut appel: Option<Appel> = None;
    // Paramètre ouvert : nom et valeur lue jusqu'ici.
    let mut parametre: Option<(String, String)> = None;
    // Bloc `<tool_call>` ouvert : son contenu (JSON).
    let mut bloc_json: Option<String> = None;

    fn fermer_parametre(appel: &mut Option<Appel>, parametre: &mut Option<(String, String)>) {
        if let Some((nom, valeur)) = parametre.take() {
            let a = appel.get_or_insert_with(Appel::default);
            a.arguments
                .insert(nom, Value::String(decoder_entites(valeur.trim())));
        }
    }
    fn fermer_appel(appels: &mut Vec<Appel>, appel: &mut Option<Appel>) {
        if let Some(a) = appel.take() {
            appels.push(a);
        }
    }

    for m in morceaux {
        match m {
            Morceau::Texte(t) => {
                if let Some(b) = bloc_json.as_mut() {
                    b.push_str(t);
                } else if let Some((_, v)) = parametre.as_mut() {
                    v.push_str(t);
                } else if appel.is_none() {
                    propre.push_str(t);
                }
            }
            Morceau::Balise {
                nom,
                fermante,
                attr_nom,
            } => match (nom, fermante) {
                ("tool_call", false) => bloc_json = Some(String::new()),
                ("tool_call", true) => {
                    if let Some(b) = bloc_json.take() {
                        if let Some(a) = appel_json(&b) {
                            appels.push(a);
                        }
                    }
                }
                ("invoke", false) => {
                    fermer_parametre(&mut appel, &mut parametre);
                    fermer_appel(&mut appels, &mut appel);
                    appel = Some(Appel {
                        nom: attr_nom,
                        ..Appel::default()
                    });
                }
                ("invoke", true) => {
                    fermer_parametre(&mut appel, &mut parametre);
                    fermer_appel(&mut appels, &mut appel);
                }
                ("parameter", false) => {
                    if let Some((n, v)) = parametre.take() {
                        let sans_nom = appel.as_ref().is_none_or(|a| a.nom.is_none());
                        if v.trim().is_empty() && sans_nom {
                            // `<parameter name="outil">` vide et jamais fermé, hors de tout
                            // appel nommé : le modèle voulait écrire `<invoke name="outil">`.
                            fermer_appel(&mut appels, &mut appel);
                            appel = Some(Appel {
                                nom: Some(n),
                                ..Appel::default()
                            });
                        } else {
                            parametre = Some((n, v));
                            fermer_parametre(&mut appel, &mut parametre);
                        }
                    }
                    if let Some(n) = attr_nom {
                        appel.get_or_insert_with(Appel::default);
                        parametre = Some((n, String::new()));
                    }
                }
                ("parameter", true) => fermer_parametre(&mut appel, &mut parametre),
                _ => {}
            },
        }
    }
    if let Some(b) = bloc_json.take() {
        if let Some(a) = appel_json(&b) {
            appels.push(a);
        }
    }
    fermer_parametre(&mut appel, &mut parametre);
    fermer_appel(&mut appels, &mut appel);

    let appels = appels
        .into_iter()
        .filter_map(|a| Some((a.nom?, a.arguments)))
        .enumerate()
        .map(|(i, (nom, arguments))| AppelOutil {
            id: format!("texte-{}", i + 1),
            nom,
            arguments: Value::Object(arguments),
        })
        .collect();
    Extraction {
        texte: nettoyer_lignes(&propre),
        appels,
        balisage: true,
    }
}

/// `{"name": …, "arguments": {…}}` (ou `parameters`) d'un bloc `<tool_call>`.
fn appel_json(t: &str) -> Option<Appel> {
    let v: Value = serde_json::from_str(t.trim()).ok()?;
    let nom = v
        .get("name")
        .or_else(|| v.get("nom"))
        .and_then(Value::as_str)?
        .trim()
        .to_owned();
    let arguments = match v.get("arguments").or_else(|| v.get("parameters")) {
        Some(Value::Object(o)) => o.clone(),
        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or_default(),
        _ => Map::new(),
    };
    (!nom.is_empty()).then_some(Appel {
        nom: Some(nom),
        arguments,
    })
}

/// Retire les lignes vides laissées par le balisage (au plus une ligne vide d'affilée).
fn nettoyer_lignes(t: &str) -> String {
    let mut sortie = String::new();
    let mut vides = 0;
    for ligne in t.lines() {
        if ligne.trim().is_empty() {
            vides += 1;
            continue;
        }
        if !sortie.is_empty() {
            sortie.push_str(if vides > 0 { "\n\n" } else { "\n" });
        }
        vides = 0;
        sortie.push_str(ligne.trim_end());
    }
    sortie.trim().to_owned()
}

/// Donne aux arguments écrits en texte le type attendu par le schéma de l'outil (`"50"` →
/// `50` pour un entier…). Les arguments déjà typés ne changent pas.
pub fn typer_arguments(arguments: &Value, outil: Option<&DefinitionOutil>) -> Value {
    let (Some(o), Value::Object(args)) = (outil, arguments) else {
        return arguments.clone();
    };
    let Some(proprietes) = o.schema.get("properties").and_then(Value::as_object) else {
        return arguments.clone();
    };
    let mut sortie = Map::new();
    for (cle, valeur) in args {
        let attendu = proprietes.get(cle).map(types_du_schema).unwrap_or_default();
        sortie.insert(cle.clone(), typer(valeur, &attendu));
    }
    Value::Object(sortie)
}

fn types_du_schema(s: &Value) -> Vec<String> {
    match s.get("type") {
        Some(Value::String(t)) => vec![t.clone()],
        Some(Value::Array(l)) => l
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

fn typer(valeur: &Value, attendus: &[String]) -> Value {
    let Value::String(t) = valeur else {
        return valeur.clone();
    };
    if attendus.is_empty() || attendus.iter().any(|a| a == "string") {
        return valeur.clone();
    }
    let t = t.trim();
    for a in attendus {
        let v = match a.as_str() {
            "integer" => t.parse::<i64>().ok().map(Value::from),
            "number" => t
                .parse::<i64>()
                .map(Value::from)
                .ok()
                .or_else(|| t.replace(',', ".").parse::<f64>().ok().map(|f| json!(f))),
            "boolean" => match t {
                "true" | "vrai" => Some(Value::Bool(true)),
                "false" | "faux" => Some(Value::Bool(false)),
                _ => None,
            },
            "object" | "array" => serde_json::from_str::<Value>(t)
                .ok()
                .filter(|v| v.is_object() == (a == "object") && (v.is_array() == (a == "array"))),
            "null" if t == "null" => Some(Value::Null),
            _ => None,
        };
        if let Some(v) = v {
            return v;
        }
    }
    valeur.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La réponse affichée par Pointo 0.1.98 après l'envoi d'une facture PDF (agent ACP).
    const CAPTURE: &str = "<parameter name=\"chercher_tiers\">\n\
<parameter name=\"texte\">Bip&Go</parameter>\n\
</invoke>\n\
<invoke name=\"chercher_operations\">\n\
<parameter name=\"texte\">Bip</parameter>\n\
<parameter name=\"du\">2026-10-01</parameter>\n\
<parameter name=\"limite\">50</parameter>\n\
</invoke>";

    #[test]
    fn appels_mal_formes_de_la_capture() {
        let e = extraire_appels(CAPTURE);
        assert!(e.balisage);
        assert_eq!(e.texte, "");
        assert_eq!(e.appels.len(), 2);
        assert_eq!(e.appels[0].nom, "chercher_tiers");
        assert_eq!(e.appels[0].id, "texte-1");
        assert_eq!(e.appels[0].arguments, json!({"texte": "Bip&Go"}));
        assert_eq!(e.appels[1].nom, "chercher_operations");
        assert_eq!(
            e.appels[1].arguments,
            json!({"texte": "Bip", "du": "2026-10-01", "limite": "50"})
        );
    }

    #[test]
    fn format_complet_avec_texte_autour_et_prefixe() {
        // Préfixe d'espace de noms quelconque (`ns:invoke`…).
        let t =
            "Je cherche d'abord.\n\n<ns:function_calls>\n<ns:invoke name=\"total_operations\">\n\
<ns:parameter name=\"texte\">EDF &amp; GDF</ns:parameter>\n</ns:invoke>\n</ns:function_calls>";
        let e = extraire_appels(t);
        assert_eq!(e.texte, "Je cherche d'abord.");
        assert_eq!(e.appels.len(), 1);
        assert_eq!(e.appels[0].nom, "total_operations");
        assert_eq!(e.appels[0].arguments, json!({"texte": "EDF & GDF"}));
    }

    #[test]
    fn bloc_tool_call_des_modeles_locaux() {
        let t = "<tool_call>\n{\"name\": \"solde_comptes\", \"arguments\": {\"date\": \"2026-12-01\"}}\n</tool_call>";
        let e = extraire_appels(t);
        assert_eq!(e.texte, "");
        assert_eq!(e.appels[0].nom, "solde_comptes");
        assert_eq!(e.appels[0].arguments, json!({"date": "2026-12-01"}));
    }

    #[test]
    fn texte_normal_intact() {
        let t = "Le solde est de **1 032,76 €**.\n\n- a < b et c > d\n- <b>gras</b>";
        let e = extraire_appels(t);
        assert!(!e.balisage);
        assert!(e.appels.is_empty());
        assert_eq!(e.texte, t);
    }

    #[test]
    fn balisage_tronque_retire_meme_sans_appel() {
        let e = extraire_appels("Voici.\n</invoke>\n<parameter name=\"texte\">");
        assert!(e.balisage);
        assert_eq!(e.texte, "Voici.");
        assert!(e.appels.is_empty());
    }

    #[test]
    fn arguments_types_selon_le_schema() {
        let outil = DefinitionOutil {
            nom: "chercher_operations".into(),
            description: String::new(),
            schema: json!({"type": "object", "properties": {
                "texte": {"type": "string"}, "du": {"type": "string"},
                "limite": {"type": "integer"}, "montant": {"type": ["number", "null"]},
                "rapprochee": {"type": "boolean"}
            }}),
        };
        let args = json!({"texte": "933", "du": "2026-10-01", "limite": "50",
            "montant": "104,20", "rapprochee": "false", "inconnu": "7"});
        assert_eq!(
            typer_arguments(&args, Some(&outil)),
            json!({"texte": "933", "du": "2026-10-01", "limite": 50, "montant": 104.2,
                "rapprochee": false, "inconnu": "7"})
        );
        // Déjà typés : inchangés.
        let deja = json!({"limite": 5});
        assert_eq!(typer_arguments(&deja, Some(&outil)), deja);
    }
}

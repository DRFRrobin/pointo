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

/// Appels d'outils écrits dans `texte`, et le texte à montrer à l'utilisateur, sans rien de
/// technique. Trois passes, indépendantes du format exact choisi par le modèle :
///
/// 1. les objets JSON qui ressemblent à un appel d'outil (`{"appels": […]}` de l'agent ACP,
///    `{"name": …, "arguments": …}`, `{"tool_calls": […]}`…), où qu'ils soient dans le texte,
///    entourés ou non de ```` ```json ````, même tronqués ;
/// 2. le balisage d'appel (`<invoke>`, `<parameter>`, `<tool_call>`…), voir
///    [`extraire_balises`] ;
/// 3. les restes de balises inconnues : `<stringify>`, `</xxx>`, fragments coupés (`er>`,
///    `<invo`). Le rendu Markdown de Pointo échappe tout HTML : une balise n'est jamais
///    utile à l'utilisateur, seulement du bruit.
pub fn extraire_appels(texte: &str) -> Extraction {
    let (sans_json, appels_json, json) = extraire_json(texte);
    let balises = extraire_balises(&sans_json);
    let (propre, residus) = retirer_residus(&balises.texte);
    if !(json || balises.balisage || residus) {
        return Extraction {
            texte: texte.to_owned(),
            ..Extraction::default()
        };
    }
    let appels = appels_json
        .into_iter()
        .chain(balises.appels.into_iter().map(|a| Appel {
            nom: Some(a.nom),
            arguments: match a.arguments {
                Value::Object(o) => o,
                _ => Map::new(),
            },
        }))
        .filter_map(|a| Some((a.nom?, a.arguments)))
        .enumerate()
        .map(|(i, (nom, arguments))| AppelOutil {
            id: format!("texte-{}", i + 1),
            nom,
            arguments: Value::Object(arguments),
        })
        .collect();
    Extraction {
        texte: nettoyer_lignes(&retirer_blocs_vides(&propre)),
        appels,
        balisage: true,
    }
}

/// Le texte à montrer, sans appel d'outil ni balise (pour les discussions déjà enregistrées).
pub fn nettoyer_texte(texte: &str) -> String {
    extraire_appels(texte).texte
}

/// Clés qui portent la liste d'appels d'un objet « protocole ».
const CLES_LISTE: &[&str] = &[
    "appels",
    "tool_calls",
    "calls",
    "function_calls",
    "tool_uses",
];
/// Clés du nom d'un appel, puis de ses arguments.
const CLES_NOM: &[&str] = &["nom", "name", "outil", "tool"];
const CLES_ARGUMENTS: &[&str] = &["arguments", "parameters", "parametres", "input", "args"];

fn premiere<'a>(v: &'a Value, cles: &[&str]) -> Option<&'a Value> {
    cles.iter().find_map(|c| v.get(*c))
}

/// Un appel `{"nom": …, "arguments": {…}}` (ou `{"function": {"name": …, "arguments": "…"}}`,
/// format OpenAI). Les arguments sont exigés : un objet qui n'a qu'un nom n'est pas un appel.
fn appel_de(v: &Value) -> Option<Appel> {
    let v = v.get("function").filter(|f| f.is_object()).unwrap_or(v);
    let nom = premiere(v, CLES_NOM)?.as_str()?.trim();
    let arguments = match premiere(v, CLES_ARGUMENTS)? {
        Value::Object(o) => o.clone(),
        Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
        Value::Null => Map::new(),
        _ => return None,
    };
    (!nom.is_empty()).then(|| Appel {
        nom: Some(nom.to_owned()),
        arguments,
    })
}

/// Les appels d'une valeur JSON qui ressemble au protocole d'appel d'outils, ou `None`.
fn appels_de(v: &Value) -> Option<Vec<Appel>> {
    match v {
        Value::Object(o) => {
            if let Some(liste) = CLES_LISTE.iter().find_map(|c| o.get(*c)) {
                return match liste {
                    Value::Array(l) => Some(l.iter().filter_map(appel_de).collect()),
                    autre => appel_de(autre).map(|a| vec![a]),
                };
            }
            appel_de(v).map(|a| vec![a])
        }
        Value::Array(l) if !l.is_empty() => {
            let appels: Vec<Appel> = l.iter().filter_map(appel_de).collect();
            (appels.len() == l.len()).then_some(appels)
        }
        _ => None,
    }
}

/// Début d'un objet protocole tronqué (JSON illisible) : `{"appels"`, `{"tool_calls"`…
fn debut_de_protocole(s: &str) -> bool {
    let Some(r) = s.strip_prefix('{') else {
        return false;
    };
    let r = r.trim_start();
    CLES_LISTE
        .iter()
        .any(|c| r.starts_with(&format!("\"{c}\"")))
}

/// Passe 1 : retire les objets JSON d'appel d'outil et les lit.
fn extraire_json(texte: &str) -> (String, Vec<Appel>, bool) {
    let mut sortie = String::new();
    let mut appels = Vec::new();
    let mut trouve = false;
    let mut debut = 0;
    let mut i = 0;
    while let Some(p) = texte[i..].find(['{', '[']) {
        let pos = i + p;
        let reste = &texte[pos..];
        let mut flux = serde_json::Deserializer::from_str(reste).into_iter::<Value>();
        match flux.next() {
            Some(Ok(v)) => {
                let fin = pos + flux.byte_offset();
                if let Some(a) = appels_de(&v) {
                    sortie.push_str(&texte[debut..pos]);
                    appels.extend(a);
                    trouve = true;
                    debut = fin;
                    i = fin;
                } else {
                    // Un objet ordinaire : on ne cherche pas d'appel à l'intérieur.
                    i = fin.max(pos + 1);
                }
            }
            _ if debut_de_protocole(reste) => {
                // Coupé en plein milieu : retiré jusqu'à la fin du paragraphe.
                let fin = reste.find("\n\n").map_or(texte.len(), |f| pos + f);
                sortie.push_str(&texte[debut..pos]);
                trouve = true;
                debut = fin;
                i = fin;
            }
            _ => i = pos + 1,
        }
        if i >= texte.len() {
            break;
        }
    }
    sortie.push_str(&texte[debut.min(texte.len())..]);
    (sortie, appels, trouve)
}

/// Balises HTML courantes, laissées en place au milieu d'une phrase (« <b>gras</b> ») : seules
/// les autres (`<stringify>`, `<thinking>`…) y sont retirées.
const HTML: &[&str] = &[
    "a", "b", "i", "u", "s", "em", "strong", "br", "p", "span", "div", "sup", "sub", "small",
    "mark", "del", "ins", "kbd", "code", "pre", "ul", "ol", "li", "hr", "h1", "h2", "h3", "h4",
    "table", "tr", "td", "th", "img",
];

fn car_de_nom(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')
}

/// Une balise `<nom …>`, `</nom>` ou `<nom/>` au début de `s` : son nom et sa longueur.
fn balise_quelconque(s: &str) -> Option<(&str, usize)> {
    let r = s.strip_prefix('<')?;
    let r = r.strip_prefix('/').unwrap_or(r);
    let decal = s.len() - r.len();
    if !r.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        return None;
    }
    let n = r.find(|c: char| !car_de_nom(c)).unwrap_or(r.len());
    let nom = &r[..n];
    let apres = &r[n..];
    let fin = apres.find('>')?;
    let attributs = &apres[..fin];
    if attributs.contains('<')
        || fin > 200
        || !(attributs.is_empty() || attributs.starts_with(char::is_whitespace) || attributs == "/")
    {
        return None;
    }
    Some((nom, decal + n + fin + 1))
}

/// Une ligne faite uniquement de balises (`<stringify></stringify>`), ou d'un fragment de
/// balise coupée (`er>`, `<invo`, `</function_ca`).
fn ligne_technique(ligne: &str) -> bool {
    let t = ligne.trim();
    if t.is_empty() {
        return false;
    }
    // Fragment : un mot collé à « > », ou « < » suivi d'un mot, rien d'autre.
    let mot = |m: &str| {
        !m.is_empty()
            && m.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && m.chars().all(car_de_nom)
    };
    if let Some(m) = t.strip_suffix("/>").or_else(|| t.strip_suffix('>')) {
        if mot(m.strip_prefix('/').unwrap_or(m)) {
            return true;
        }
    }
    if let Some(m) = t.strip_prefix("</").or_else(|| t.strip_prefix('<')) {
        if mot(m) {
            return true;
        }
    }
    // Suite de balises séparées d'espaces.
    let mut r = t;
    while !r.is_empty() {
        match balise_quelconque(r) {
            Some((_, n)) => r = r[n..].trim_start(),
            None => return false,
        }
    }
    true
}

/// Retire les balises inconnues d'une ligne de texte (hors code en ligne).
fn retirer_balises_inconnues(ligne: &str) -> (String, bool) {
    let mut sortie = String::new();
    let mut retire = false;
    let mut dans_code = false;
    let mut i = 0;
    while i < ligne.len() {
        let r = &ligne[i..];
        let c = r.chars().next().expect("caractère");
        if c == '`' {
            dans_code = !dans_code;
        }
        if c == '<' && !dans_code {
            if let Some((nom, n)) = balise_quelconque(r) {
                let local = nom.rsplit(':').next().unwrap_or(nom).to_ascii_lowercase();
                if nom.len() >= 3 && !HTML.contains(&local.as_str()) {
                    retire = true;
                    i += n;
                    continue;
                }
            }
        }
        sortie.push(c);
        i += c.len_utf8();
    }
    (sortie, retire)
}

/// Passe 3 : retire les restes de balises (hors blocs de code).
fn retirer_residus(texte: &str) -> (String, bool) {
    let mut sortie = Vec::new();
    let mut retire = false;
    let mut dans_bloc = false;
    for (n, ligne) in texte.split('\n').enumerate() {
        if ligne.trim_start().starts_with("```") {
            dans_bloc = !dans_bloc;
            sortie.push(ligne.to_owned());
            continue;
        }
        if dans_bloc {
            sortie.push(ligne.to_owned());
            continue;
        }
        if ligne_technique(ligne) {
            retire = true;
            continue;
        }
        let (mut l, r) = retirer_balises_inconnues(ligne);
        retire |= r;
        // Fragment collé au début du message : « er>Pour identifier… ».
        if n == 0 || sortie.iter().all(|s: &String| s.trim().is_empty()) {
            let t = l.trim_start();
            if let Some(p) = t.find('>') {
                let m = &t[..p];
                if !m.is_empty()
                    && m.len() <= 30
                    && m.starts_with(|c: char| c.is_ascii_alphabetic())
                    && m.chars().all(car_de_nom)
                {
                    l = t[p + 1..].to_owned();
                    retire = true;
                }
            }
        }
        sortie.push(l);
    }
    (sortie.join("\n"), retire)
}

/// Retire les blocs de code devenus vides (```` ```json ```` dont l'appel a été retiré).
fn retirer_blocs_vides(texte: &str) -> String {
    let lignes: Vec<&str> = texte.split('\n').collect();
    let mut garder = vec![true; lignes.len()];
    let mut i = 0;
    while i < lignes.len() {
        if lignes[i].trim_start().starts_with("```") {
            let mut j = i + 1;
            while j < lignes.len() && lignes[j].trim().is_empty() {
                j += 1;
            }
            if j < lignes.len() && lignes[j].trim() == "```" {
                for g in &mut garder[i..=j] {
                    *g = false;
                }
                i = j + 1;
                continue;
            }
            // Bloc non vide : sauté en entier.
            j = i + 1;
            while j < lignes.len() && lignes[j].trim() != "```" {
                j += 1;
            }
            i = j + 1;
            continue;
        }
        i += 1;
    }
    lignes
        .iter()
        .zip(garder)
        .filter(|(_, g)| *g)
        .map(|(l, _)| *l)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Passe 2 : appels écrits en balises, et le texte sans ce balisage. Tolérant : balises non
/// fermées, `<invoke>` manquant (le premier `<parameter>` vide porte alors le nom de l'outil),
/// préfixe d'espace de noms, entités HTML.
fn extraire_balises(texte: &str) -> Extraction {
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
    appels_de(&v)?.into_iter().next()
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

    /// La réponse affichée par Pointo 0.2.6 à « Quelles sont mes plus grosses dépenses du mois
    /// dernier ? » (agent ACP) : restes de balises, une phrase, puis l'appel en JSON.
    const CAPTURE_JSON: &str = "<stringify>\n</stringify>\ner>\n\
Pour identifier vos plus grosses dépenses individuelles, je cherche les opérations de novembre 2026 supérieures à 100 €.\n\n\
{\"appels\": [{\"nom\": \"chercher_operations\", \"arguments\": {\"du\": \"2026-11-01\", \"au\": \"2026-11-30\", \"montant_min_centimes\": 10000, \"limite\": 500}}]}";

    fn arguments_capture() -> Value {
        json!({"du": "2026-11-01", "au": "2026-11-30", "montant_min_centimes": 10000, "limite": 500})
    }

    #[test]
    fn appel_json_de_la_capture_0_2_6() {
        let e = extraire_appels(CAPTURE_JSON);
        assert!(e.balisage);
        assert_eq!(
            e.texte,
            "Pour identifier vos plus grosses dépenses individuelles, je cherche les opérations \
de novembre 2026 supérieures à 100 €."
        );
        assert_eq!(e.appels.len(), 1);
        assert_eq!(e.appels[0].id, "texte-1");
        assert_eq!(e.appels[0].nom, "chercher_operations");
        assert_eq!(e.appels[0].arguments, arguments_capture());
    }

    #[test]
    fn appel_json_seul_ou_entoure() {
        let json = "{\"appels\": [{\"nom\": \"chercher_operations\", \"arguments\": {\"du\": \
\"2026-11-01\", \"au\": \"2026-11-30\", \"montant_min_centimes\": 10000, \"limite\": 500}}]}";
        for t in [
            json.to_owned(),
            format!("<stringify>{json}</stringify>"),
            format!("<stringify>\n{json}\n</stringify>\ner>"),
            format!("er>\n```json\n{json}\n```"),
            format!("Je cherche.\n```json\n{json}\n```\n</xxx>"),
            format!("Je cherche. {json}"),
        ] {
            let e = extraire_appels(&t);
            assert_eq!(e.appels.len(), 1, "{t}");
            assert_eq!(e.appels[0].arguments, arguments_capture(), "{t}");
            assert!(
                e.texte.is_empty() || e.texte == "Je cherche.",
                "{t} → {}",
                e.texte
            );
        }
    }

    #[test]
    fn autres_formes_json_d_appel() {
        // Plusieurs appels, nom anglais, arguments en chaîne (OpenAI), liste nue.
        let t = "{\"tool_calls\": [{\"function\": {\"name\": \"solde_comptes\", \"arguments\": \
\"{\\\"date\\\": \\\"2026-12-01\\\"}\"}}, {\"name\": \"lister_categories\", \"arguments\": {}}]}";
        let e = extraire_appels(t);
        assert_eq!(e.appels.len(), 2);
        assert_eq!(e.appels[0].nom, "solde_comptes");
        assert_eq!(e.appels[0].arguments, json!({"date": "2026-12-01"}));
        assert_eq!(e.appels[1].id, "texte-2");
        let e = extraire_appels("[{\"nom\": \"lister_categories\", \"arguments\": {}}]");
        assert_eq!((e.texte.as_str(), e.appels.len()), ("", 1));
    }

    #[test]
    fn json_tronque_ou_fragments_coupes() {
        // Coupé en plein JSON : retiré, sans appel.
        let e = extraire_appels("Je regarde.\n\n{\"appels\": [{\"nom\": \"chercher_op");
        assert!(e.balisage);
        assert_eq!(e.texte, "Je regarde.");
        assert!(e.appels.is_empty());
        // Fragments de balises seuls sur leur ligne, ou collés au début.
        let e = extraire_appels("er>\n<invo\n</function_ca\n<stringify/>\nBonjour.");
        assert_eq!(e.texte, "Bonjour.");
        let e = extraire_appels("ify>Voici le total : **12 €**.");
        assert_eq!(e.texte, "Voici le total : **12 €**.");
        let e = extraire_appels("<thinking>Voici</thinking> le total.");
        assert_eq!(e.texte, "Voici le total.");
    }

    #[test]
    fn json_et_texte_ordinaires_intacts() {
        for t in [
            "Voici un exemple : `{\"a\": 1}` et [ce lien](https://exemple.fr).",
            "Total : {\"montant\": 12} et [1, 2, 3].",
            "Ecrivez à <jean@exemple.fr> ou <https://exemple.fr>.",
            "> Citation\n\n1 < 2 et 3 > 2.",
            "```json\n{\"nom\": \"x\"}\n```",
        ] {
            let e = extraire_appels(t);
            assert!(!e.balisage, "{t}");
            assert_eq!(e.texte, t);
            assert!(e.appels.is_empty());
        }
    }

    #[test]
    fn nettoyer_un_historique_enregistre() {
        assert_eq!(
            nettoyer_texte(CAPTURE_JSON),
            "Pour identifier vos plus grosses dépenses individuelles, je cherche les opérations \
de novembre 2026 supérieures à 100 €."
        );
        assert_eq!(
            nettoyer_texte("Le solde est de 3 €."),
            "Le solde est de 3 €."
        );
    }
}

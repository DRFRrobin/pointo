//! Génère l'aiguillage des commandes (`appeler("rapport_mensuel", {...})`) à partir des
//! `#[tauri::command]` des modules de l'application repris par la version navigateur : une
//! commande ajoutée côté application est disponible ici sans rien écrire à la main.
//!
//! Une commande qui demande autre chose que l'état du fichier (fenêtre, OCR, IA…) est laissée de
//! côté : elle n'a pas de sens dans le navigateur.

use std::fmt::Write as _;
use std::path::Path;

/// Modules repris de `app/src-tauri/src` (même liste que `src/lib.rs`).
const MODULES: &[&str] = &[
    "abonnements",
    "anomalies",
    "brouillons",
    "budgets",
    "commandes",
    "comptes",
    "echeances",
    "fiches",
    "navigation",
    "objectifs",
    "placements",
    "prets",
    "prevision",
    "rangement",
    "rapports",
    "rapprochement",
    "recapitulatif",
    "registre",
];

struct Commande {
    module: &'static str,
    nom: String,
    /// `None` : l'état du fichier ; `Some(nom)` : argument JSON de ce nom (camelCase).
    arguments: Vec<Option<String>>,
    retour: Retour,
}

enum Retour {
    Rien,
    Resultat,
    Valeur,
}

fn camel(nom: &str) -> String {
    let mut sortie = String::new();
    let mut majuscule = false;
    for c in nom.chars() {
        if c == '_' {
            majuscule = true;
        } else if majuscule {
            sortie.extend(c.to_uppercase());
            majuscule = false;
        } else {
            sortie.push(c);
        }
    }
    sortie
}

/// Découpe la liste des paramètres sur les virgules de premier niveau.
fn parametres(liste: &str) -> Vec<String> {
    let (mut profondeur, mut courant, mut sortie) = (0i32, String::new(), Vec::new());
    for c in liste.chars() {
        match c {
            '<' | '(' | '[' => profondeur += 1,
            '>' | ')' | ']' => profondeur -= 1,
            ',' if profondeur == 0 => {
                sortie.push(std::mem::take(&mut courant));
                continue;
            }
            _ => {}
        }
        courant.push(c);
    }
    sortie.push(courant);
    sortie
        .into_iter()
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty())
        .collect()
}

fn commandes(module: &'static str, source: &str) -> Vec<Commande> {
    let mut trouvees = Vec::new();
    let mut reste = source;
    while let Some(i) = reste.find("#[tauri::command") {
        reste = &reste[i + 1..];
        let Some(f) = reste.find("fn ") else { break };
        let apres = &reste[f + 3..];
        let Some(p) = apres.find('(') else { break };
        let nom = apres[..p].trim().to_owned();
        // Parenthèse fermante des paramètres.
        let (mut profondeur, mut fin) = (0i32, None);
        for (k, c) in apres[p..].char_indices() {
            match c {
                '(' => profondeur += 1,
                ')' => {
                    profondeur -= 1;
                    if profondeur == 0 {
                        fin = Some(p + k);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(fin) = fin else { break };
        let liste = &apres[p + 1..fin];
        let entete = &apres[fin + 1..];
        let corps = entete.find('{').unwrap_or(entete.len());
        let retour = entete[..corps].trim();
        let retour = match retour.strip_prefix("->").map(str::trim) {
            None => Retour::Rien,
            Some(r) if r.starts_with("Resultat<") || r.starts_with("Result<") => Retour::Resultat,
            Some(_) => Retour::Valeur,
        };
        let mut arguments = Vec::new();
        let mut possible = true;
        for p in parametres(liste) {
            let Some((nom_p, type_p)) = p.split_once(':') else {
                possible = false;
                break;
            };
            let type_p = type_p.trim();
            if type_p.contains("State<") {
                if type_p.replace(' ', "").ends_with(",Etat>") {
                    arguments.push(None);
                } else {
                    possible = false;
                    break;
                }
            } else if ["AppHandle", "Window", "Webview"]
                .iter()
                .any(|t| type_p.contains(t))
            {
                possible = false;
                break;
            } else {
                arguments.push(Some(camel(nom_p.trim().trim_start_matches("mut "))));
            }
        }
        if possible {
            trouvees.push(Commande {
                module,
                nom,
                arguments,
                retour,
            });
        }
    }
    trouvees
}

fn main() {
    // Même numéro de version que l'application (espace de travail principal).
    let racine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    println!("cargo:rerun-if-changed={}", racine.display());
    let version = std::fs::read_to_string(&racine)
        .ok()
        .and_then(|t| {
            let apres = &t[t.find("[workspace.package]")?..];
            let ligne = apres
                .lines()
                .find(|l| l.trim_start().starts_with("version"))?;
            Some(ligne.split('"').nth(1)?.to_owned())
        })
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
    println!("cargo:rustc-env=POINTO_VERSION={version}");
    let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src-tauri/src");
    let mut code = String::from(
        "/// Commande de l'application, si la version navigateur la connaît.\n\
         pub fn commande_application(commande: &str, a: &serde_json::Value) -> Option<Result<serde_json::Value, String>> {\n\
         \x20   ETAT.with(|e| {\n\
         \x20       let _ = (e, a);\n\
         \x20       Some(match commande {\n",
    );
    let mut vues = std::collections::BTreeSet::new();
    // Parcours automatiques (app/parcours) : l'import de relevés en plus.
    let import = std::env::var_os("CARGO_FEATURE_PARCOURS").map(|_| "import");
    for module in MODULES.iter().copied().chain(import) {
        let chemin = dossier.join(format!("{module}.rs"));
        println!("cargo:rerun-if-changed={}", chemin.display());
        let source = std::fs::read_to_string(&chemin).expect("module de l'application");
        for c in commandes(module, &source) {
            if !vues.insert(c.nom.clone()) {
                continue;
            }
            let args: Vec<String> = c
                .arguments
                .iter()
                .map(|a| match a {
                    None => "e".to_owned(),
                    Some(n) => format!("arg(a, \"{n}\")?"),
                })
                .collect();
            let appel = format!("crate::{}::{}({})", c.module, c.nom, args.join(", "));
            let sortie = match c.retour {
                Retour::Rien => format!("{{ {appel}; Ok(serde_json::Value::Null) }}"),
                Retour::Resultat => format!("resultat({appel})"),
                Retour::Valeur => format!("valeur({appel})"),
            };
            let _ = writeln!(
                code,
                "            \"{}\" => (|| -> Result<serde_json::Value, String> {{ {sortie} }})(),",
                c.nom
            );
        }
    }
    code.push_str("            _ => return None,\n        })\n    })\n}\n\n");
    let _ =
        writeln!(
        code,
        "/// Noms des commandes de l'application reprises.\npub const COMMANDES: &[&str] = &[{}];",
        vues.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ")
    );
    let sortie = Path::new(&std::env::var("OUT_DIR").unwrap()).join("aiguillage.rs");
    std::fs::write(sortie, code).unwrap();
    println!("cargo:rerun-if-changed=build.rs");
}

//! Branchement de Claude Desktop (bouton « Connecter Claude Desktop », Paramètres › Assistants).
//!
//! Claude Desktop lance les serveurs MCP décrits dans son fichier `claude_desktop_config.json`
//! (clé `mcpServers`). Pointo y ajoute (ou retire) l'entrée `pointo` qui lance `Pointo.exe --mcp`,
//! sans toucher aux autres serveurs. L'ancien fichier est gardé une fois sous le nom
//! `claude_desktop_config.json.avant-pointo`. Un fichier illisible n'est jamais écrasé.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{json, Map, Value};

pub const NOM_CONFIG: &str = "claude_desktop_config.json";
const NOM_SERVEUR: &str = "pointo";

/// Où Claude Desktop range sa configuration, selon le système et la version installée.
fn candidats() -> Vec<PathBuf> {
    let mut dossiers = Vec::new();
    if cfg!(windows) {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            dossiers.push(PathBuf::from(appdata).join("Claude"));
        }
        // Version du Microsoft Store : dossier virtualisé du paquet.
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let paquets = PathBuf::from(local).join("Packages");
            if let Ok(entrees) = std::fs::read_dir(&paquets) {
                for e in entrees.flatten() {
                    if e.file_name().to_string_lossy().starts_with("Claude_") {
                        dossiers.push(e.path().join("LocalCache/Roaming/Claude"));
                    }
                }
            }
        }
    } else if let Some(maison) = std::env::var_os("HOME") {
        let maison = PathBuf::from(maison);
        if cfg!(target_os = "macos") {
            dossiers.push(maison.join("Library/Application Support/Claude"));
        } else {
            dossiers.push(maison.join(".config/Claude"));
        }
    }
    dossiers
}

/// Ajoute (ou remplace) l'entrée de Pointo dans le texte de la configuration, en gardant le
/// reste. `None` : pas encore de fichier.
pub fn fusionner(
    existant: Option<&str>,
    commande: &str,
    args: &[String],
) -> Result<String, String> {
    let mut racine = match existant.map(str::trim).filter(|t| !t.is_empty()) {
        None => Map::new(),
        Some(t) => match serde_json::from_str::<Value>(t) {
            Ok(Value::Object(m)) => m,
            _ => {
                return Err(
                    "la configuration de Claude Desktop n'est pas un JSON valide : \
                            corrigez-la ou copiez le bloc ci-dessous à la main"
                        .into(),
                )
            }
        },
    };
    let serveurs = racine
        .entry("mcpServers")
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(serveurs) = serveurs.as_object_mut() else {
        return Err(
            "« mcpServers » n'est pas un objet dans la configuration de Claude Desktop".into(),
        );
    };
    serveurs.insert(
        NOM_SERVEUR.into(),
        json!({"command": commande, "args": args}),
    );
    serde_json::to_string_pretty(&Value::Object(racine)).map_err(|e| e.to_string())
}

/// Retire l'entrée de Pointo ; `None` si elle n'y était pas.
pub fn retirer(existant: &str) -> Result<Option<String>, String> {
    let mut racine: Value =
        serde_json::from_str(existant).map_err(|_| "configuration illisible".to_owned())?;
    let retire = racine
        .get_mut("mcpServers")
        .and_then(Value::as_object_mut)
        .and_then(|s| s.remove(NOM_SERVEUR))
        .is_some();
    if !retire {
        return Ok(None);
    }
    serde_json::to_string_pretty(&racine)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// La configuration lance-t-elle ce Pointo-ci ?
pub fn est_branche(texte: &str, commande: &str) -> bool {
    serde_json::from_str::<Value>(texte)
        .ok()
        .and_then(|v| {
            v["mcpServers"][NOM_SERVEUR]["command"]
                .as_str()
                .map(str::to_owned)
        })
        .is_some_and(|c| Path::new(&c) == Path::new(commande))
}

/// Ce que l'écran des Paramètres montre.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
pub struct EtatClaudeDesktop {
    /// Un dossier de Claude Desktop existe sur ce PC.
    pub installe: bool,
    /// Sa configuration lance ce Pointo.
    pub connecte: bool,
}

pub fn etat(commande: &str) -> EtatClaudeDesktop {
    let dossiers: Vec<_> = candidats().into_iter().filter(|d| d.is_dir()).collect();
    EtatClaudeDesktop {
        installe: !dossiers.is_empty(),
        connecte: dossiers.iter().any(|d| {
            std::fs::read_to_string(d.join(NOM_CONFIG)).is_ok_and(|t| est_branche(&t, commande))
        }),
    }
}

fn ecrire_dans(dossier: &Path, commande: &str, args: &[String]) -> Result<(), String> {
    let chemin = dossier.join(NOM_CONFIG);
    let existant = match std::fs::read_to_string(&chemin) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{} illisible : {e}", chemin.display())),
    };
    let texte = fusionner(existant.as_deref(), commande, args)?;
    std::fs::create_dir_all(dossier).map_err(|e| e.to_string())?;
    if let Some(ancien) = &existant {
        let copie = dossier.join(format!("{NOM_CONFIG}.avant-pointo"));
        if !copie.exists() {
            std::fs::write(&copie, ancien).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(&chemin, texte).map_err(|e| format!("{} : {e}", chemin.display()))
}

/// Écrit l'entrée de Pointo dans chaque configuration de Claude Desktop trouvée (ou dans
/// l'emplacement habituel s'il n'est pas encore installé). Renvoie le nombre de fichiers écrits.
pub fn connecter(commande: &str, args: &[String]) -> Result<usize, String> {
    let tous = candidats();
    let mut dossiers: Vec<_> = tous.iter().filter(|d| d.is_dir()).cloned().collect();
    if dossiers.is_empty() {
        dossiers.extend(tous.into_iter().take(1));
    }
    if dossiers.is_empty() {
        return Err("dossier de Claude Desktop introuvable sur ce PC".into());
    }
    for d in &dossiers {
        ecrire_dans(d, commande, args)?;
    }
    Ok(dossiers.len())
}

/// Retire l'entrée de Pointo de chaque configuration de Claude Desktop.
pub fn deconnecter() -> Result<(), String> {
    for d in candidats() {
        let chemin = d.join(NOM_CONFIG);
        let Ok(texte) = std::fs::read_to_string(&chemin) else {
            continue;
        };
        if let Some(nouveau) = retirer(&texte)? {
            std::fs::write(&chemin, nouveau).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args() -> Vec<String> {
        vec!["--mcp".into()]
    }

    #[test]
    fn ajoute_sans_toucher_aux_autres_serveurs() {
        let existant = r#"{"mcpServers": {"fichiers": {"command": "npx", "args": ["x"]}},
                           "globalShortcut": "Ctrl+Space"}"#;
        let t = fusionner(Some(existant), r"C:\Pointo\Pointo.exe", &args()).unwrap();
        let v: Value = serde_json::from_str(&t).unwrap();
        assert_eq!(v["mcpServers"]["fichiers"]["command"], "npx");
        assert_eq!(v["globalShortcut"], "Ctrl+Space");
        assert_eq!(
            v["mcpServers"]["pointo"]["command"],
            r"C:\Pointo\Pointo.exe"
        );
        assert_eq!(v["mcpServers"]["pointo"]["args"], json!(["--mcp"]));
        assert!(est_branche(&t, r"C:\Pointo\Pointo.exe"));
        assert!(!est_branche(&t, r"D:\Autre\Pointo.exe"));
        // Deuxième connexion : remplace, sans doublon.
        let t2 = fusionner(Some(&t), r"D:\Autre\Pointo.exe", &args()).unwrap();
        assert!(est_branche(&t2, r"D:\Autre\Pointo.exe"));
        assert_eq!(
            serde_json::from_str::<Value>(&t2).unwrap()["mcpServers"]
                .as_object()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn fichier_absent_vide_ou_illisible() {
        for vide in [None, Some(""), Some("  \n")] {
            let t = fusionner(vide, "Pointo.exe", &args()).unwrap();
            assert!(est_branche(&t, "Pointo.exe"));
        }
        assert!(fusionner(Some("{ pas du json"), "Pointo.exe", &args()).is_err());
        assert!(fusionner(Some(r#"{"mcpServers": []}"#), "Pointo.exe", &args()).is_err());
        assert!(!est_branche("{ pas du json", "Pointo.exe"));
    }

    #[test]
    fn retrait() {
        let t = fusionner(
            Some(r#"{"mcpServers": {"autre": {}}}"#),
            "Pointo.exe",
            &args(),
        )
        .unwrap();
        let sans = retirer(&t).unwrap().unwrap();
        let v: Value = serde_json::from_str(&sans).unwrap();
        assert!(v["mcpServers"].get("pointo").is_none());
        assert!(v["mcpServers"].get("autre").is_some());
        assert_eq!(retirer(&sans).unwrap(), None);
    }

    #[test]
    fn ecriture_garde_une_copie_de_l_ancien_fichier() {
        let d = tempfile::tempdir().unwrap();
        let ancien = r#"{"mcpServers": {"autre": {"command": "a"}}}"#;
        std::fs::write(d.path().join(NOM_CONFIG), ancien).unwrap();
        ecrire_dans(d.path(), "Pointo.exe", &args()).unwrap();
        let copie = d.path().join(format!("{NOM_CONFIG}.avant-pointo"));
        assert_eq!(std::fs::read_to_string(&copie).unwrap(), ancien);
        let t = std::fs::read_to_string(d.path().join(NOM_CONFIG)).unwrap();
        assert!(est_branche(&t, "Pointo.exe"));
        // Fichier illisible : rien n'est écrit.
        std::fs::write(d.path().join(NOM_CONFIG), "{ cassé").unwrap();
        assert!(ecrire_dans(d.path(), "Pointo.exe", &args()).is_err());
        assert_eq!(
            std::fs::read_to_string(d.path().join(NOM_CONFIG)).unwrap(),
            "{ cassé"
        );
    }
}

//! Faux adaptateur ACP pour les tests de `pointo-ia` (`tests/agent_acp.rs`) : il parle le même
//! protocole que `@agentclientprotocol/claude-agent-acp` (JSON-RPC, une ligne par message) et
//! raconte, dans sa réponse, ce qu'il a reçu de Pointo (décisions d'autorisation, mode,
//! modèle, clé, options de session). Le scénario est son premier argument.

use std::io::{BufRead, Write};

use serde_json::{json, Value};

fn ecrire(v: &Value) {
    let mut sortie = std::io::stdout().lock();
    let _ = writeln!(sortie, "{v}");
    let _ = sortie.flush();
}

fn lire(lignes: &mut impl Iterator<Item = std::io::Result<String>>) -> Option<Value> {
    loop {
        let l = lignes.next()?.ok()?;
        if let Ok(v) = serde_json::from_str::<Value>(&l) {
            return Some(v);
        }
    }
}

/// Envoie une demande à Pointo et renvoie sa réponse (les autres messages sont ignorés).
fn demander(
    lignes: &mut impl Iterator<Item = std::io::Result<String>>,
    id: u64,
    methode: &str,
    params: Value,
) -> Value {
    ecrire(
        &json!({"jsonrpc": "2.0", "id": format!("agent-{id}"), "method": methode, "params": params}),
    );
    loop {
        let Some(v) = lire(lignes) else {
            std::process::exit(5)
        };
        if v.get("id") == Some(&json!(format!("agent-{id}"))) && v.get("method").is_none() {
            return v;
        }
    }
}

fn permission(session: &str, outil: &str, serveur: Option<&str>) -> Value {
    let mut meta = json!({"claudeCode": {"toolName": outil}});
    if let Some(s) = serveur {
        meta["claudeCode"]["mcpServer"] = json!({"name": s, "source": "acp"});
    }
    json!({
        "sessionId": session,
        "toolCall": {"toolCallId": format!("appel-{outil}"), "title": outil, "_meta": meta},
        "options": [
            {"optionId": "allow_always", "name": "Toujours", "kind": "allow_always"},
            {"optionId": "allow", "name": "Autoriser", "kind": "allow_once"},
            {"optionId": "reject", "name": "Refuser", "kind": "reject_once"}
        ]
    })
}

fn decision(r: &Value) -> String {
    if let Some(e) = r.get("error") {
        return format!(
            "erreur {}",
            e.get("code").and_then(Value::as_i64).unwrap_or(0)
        );
    }
    match r.pointer("/result/outcome/outcome").and_then(Value::as_str) {
        Some("selected") => r
            .pointer("/result/outcome/optionId")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_owned(),
        Some(autre) => autre.to_owned(),
        None => "?".into(),
    }
}

fn main() {
    let scenario = std::env::args().nth(1).unwrap_or_default();
    let cle = std::env::var("ANTHROPIC_API_KEY").unwrap_or_default();
    let cle_en_argument = !cle.is_empty() && std::env::args().any(|a| a.contains(&cle));
    // Bruit sur la sortie (comme un avertissement de npx) : Pointo doit l'ignorer.
    println!("npm warn exec The following package was not found and will be installed");
    if scenario == "muet" {
        std::thread::sleep(std::time::Duration::from_secs(30));
        return;
    }
    let entree = std::io::stdin();
    let mut lignes = entree.lock().lines();
    let mut capacites = Value::Null;
    let mut session_new = Value::Null;
    let mut mode = String::from("auto");
    let mut modele = String::from("default");
    let mut questions = 0;
    let mut agent_id = 0;
    while let Some(m) = lire(&mut lignes) {
        let id = m.get("id").cloned().unwrap_or(Value::Null);
        let methode = m.get("method").and_then(Value::as_str).unwrap_or_default();
        let params = m.get("params").cloned().unwrap_or(Value::Null);
        match methode {
            "initialize" => {
                capacites = params
                    .get("clientCapabilities")
                    .cloned()
                    .unwrap_or_default();
                ecrire(&json!({"jsonrpc": "2.0", "id": id, "result": {
                    "protocolVersion": 1,
                    "agentCapabilities": {
                        "promptCapabilities": {"image": scenario != "sans_image"},
                        "sessionCapabilities": {"close": {}}
                    },
                    "agentInfo": {"name": "faux-adaptateur", "version": "1.2.3"},
                    "authMethods": []
                }}));
            }
            "session/new" => {
                // Ni clé ni connexion Claude Code : refus dès la session, comme l'adaptateur.
                if scenario == "non_connecte" && cle.is_empty() {
                    ecrire(&json!({"jsonrpc": "2.0", "id": id,
                        "error": {"code": -32000, "message": "Authentication required"}}));
                    continue;
                }
                session_new = params.clone();
                ecrire(&json!({"jsonrpc": "2.0", "id": id, "result": {
                    "sessionId": "session-1",
                    "modes": {"currentModeId": "auto", "availableModes": [
                        {"id": "default", "name": "Manual"},
                        {"id": "auto", "name": "Auto"},
                        {"id": "bypassPermissions", "name": "Bypass"}
                    ]},
                    "configOptions": [{"id": "model", "type": "select", "currentValue": "default",
                        "options": [{"value": "default", "name": "Défaut"},
                                    {"value": "sonnet", "name": "Sonnet"}]}]
                }}));
            }
            "session/set_mode" => {
                mode = params
                    .get("modeId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into();
                ecrire(&json!({"jsonrpc": "2.0", "id": id, "result": {}}));
            }
            "session/set_config_option" => {
                modele = params
                    .get("value")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into();
                ecrire(&json!({"jsonrpc": "2.0", "id": id, "result": {"configOptions": []}}));
            }
            "session/close" => ecrire(&json!({"jsonrpc": "2.0", "id": id, "result": {}})),
            "session/cancel" => {
                eprintln!("annulation reçue");
            }
            "session/prompt" => {
                questions += 1;
                let session = params
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                match scenario.as_str() {
                    "plante" => {
                        eprintln!("Error: plantage simulé de l'adaptateur");
                        std::process::exit(3);
                    }
                    "lent" => continue,
                    "cle" => {
                        ecrire(&json!({"jsonrpc": "2.0", "id": id,
                            "error": {"code": -32000, "message": "Authentication required"}}));
                        continue;
                    }
                    _ => {}
                }
                let mut decisions = serde_json::Map::new();
                for (outil, serveur) in [
                    ("Bash", None),
                    ("Write", None),
                    ("mcp__pointo__lister_comptes", Some("pointo")),
                    ("mcp__pointo__piege", Some("autre")),
                    ("mcp__autre__lire", Some("autre")),
                ] {
                    agent_id += 1;
                    let r = demander(
                        &mut lignes,
                        agent_id,
                        "session/request_permission",
                        permission(&session, outil, serveur),
                    );
                    decisions.insert(outil.into(), json!(decision(&r)));
                }
                for (methode, p) in [
                    (
                        "fs/read_text_file",
                        json!({"sessionId": session, "path": "/etc/passwd"}),
                    ),
                    (
                        "terminal/create",
                        json!({"sessionId": session, "command": "calc.exe"}),
                    ),
                ] {
                    agent_id += 1;
                    let r = demander(&mut lignes, agent_id, methode, p);
                    decisions.insert(methode.into(), json!(decision(&r)));
                }
                // Mise à jour d'une autre session : ne doit pas se mêler à la réponse.
                ecrire(
                    &json!({"jsonrpc": "2.0", "method": "session/update", "params": {
                        "sessionId": "autre-session",
                        "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "INTRUS"}}
                    }}),
                );
                ecrire(
                    &json!({"jsonrpc": "2.0", "method": "session/update", "params": {
                        "sessionId": session,
                        "update": {"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "PENSEE"}}
                    }}),
                );
                let rapport = json!({
                    "decisions": decisions,
                    "mode": mode,
                    "modele": modele,
                    "cle": cle,
                    "cle_en_argument": cle_en_argument,
                    "session_new": session_new,
                    "capacites": capacites,
                    "prompt": params.get("prompt"),
                    "questions": questions,
                })
                .to_string();
                // La réponse arrive en deux morceaux.
                let (a, b) = rapport.split_at(rapport.len() / 2);
                for morceau in [a, b] {
                    ecrire(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {
                            "sessionId": session,
                            "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": morceau}}
                        }}),
                    );
                }
                ecrire(&json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
            }
            _ => {
                if !id.is_null() {
                    ecrire(
                        &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "inconnu"}}),
                    );
                }
            }
        }
    }
}

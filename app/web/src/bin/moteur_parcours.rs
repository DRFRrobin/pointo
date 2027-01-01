//! Moteur des parcours automatiques (`app/parcours`) : les vraies commandes de Pointo, sur un
//! fichier de comptes en mémoire. Une ligne JSON reçue (`{ "commande", "args" }`), une ligne JSON
//! rendue (`{ "ok" }` ou `{ "erreur" }`).

use std::io::{BufRead, Write};

use serde_json::{json, Value};

fn repondre(ligne: &str) -> Result<Value, String> {
    let demande: Value = serde_json::from_str(ligne).map_err(|e| e.to_string())?;
    let commande = demande["commande"].as_str().unwrap_or_default();
    let reponse = pointo_web::appeler(commande, &demande["args"].to_string())?;
    serde_json::from_str(&reponse).map_err(|e| e.to_string())
}

fn main() -> std::io::Result<()> {
    let mut sortie = std::io::stdout().lock();
    for ligne in std::io::stdin().lock().lines() {
        let reponse = match repondre(&ligne?) {
            Ok(v) => json!({ "ok": v }),
            Err(e) => json!({ "erreur": e }),
        };
        writeln!(sortie, "{reponse}")?;
        sortie.flush()?;
    }
    Ok(())
}

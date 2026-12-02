//! Assistant de questions (étape 3, tâche 3.8) : la question part vers le modèle choisi dans
//! les Paramètres (LM Studio sur le PC, ou Claude), qui appelle les outils de calcul locaux
//! (`pointo_mcp::appeler`) ; Pointo les fait tourner sur le fichier ouvert et renvoie au
//! modèle les résultats, jusqu'à sa réponse. Les opérations trouvées par les outils sont
//! renvoyées à l'écran pour être citées et ouvertes.

use std::future::Future;

use pointo_core::date::{self, Date};
use pointo_ia::assistant::{
    lire_reponse_assistant, requete_assistant, DefinitionOutil, ResultatAppel, Tour, TOURS_MAX,
};
use pointo_ia::client::RequeteHttp;
use pointo_ia::ReglagesIa;
use serde::Serialize;
use serde_json::Value;
use tauri::Emitter;

use crate::ia::{coffre, envoyer, lire_reglages, EtatIa};
use crate::session::{Etat, Resultat};

/// Une opération citée par la réponse (trouvée par un outil).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OperationCitee {
    pub id: i64,
    pub compte_id: i64,
    pub compte: String,
    pub date: String,
    pub tiers: String,
    pub memo: String,
    pub montant: String,
}

#[derive(Debug, Serialize)]
pub struct ReponseAssistant {
    /// Conversation à renvoyer avec la question suivante.
    pub historique: Vec<Tour>,
    pub reponse: String,
    pub operations: Vec<OperationCitee>,
    /// Outils appelés, dans l'ordre (« total_operations », …).
    pub outils: Vec<String>,
    pub brouillon_ajoute: bool,
}

/// Opérations citées : celles que renvoient les outils, sans doublon, 30 au plus.
fn citer(resultat: &Value, cites: &mut Vec<OperationCitee>) {
    let Some(ops) = resultat.get("operations").and_then(Value::as_array) else {
        return;
    };
    for o in ops {
        let Some(id) = o.get("id").and_then(Value::as_i64) else {
            continue;
        };
        if cites.len() >= 30 || cites.iter().any(|c| c.id == id) {
            continue;
        }
        let t = |k: &str| {
            o.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        cites.push(OperationCitee {
            id,
            compte_id: o
                .get("compte_id")
                .and_then(Value::as_i64)
                .unwrap_or_default(),
            compte: t("compte"),
            date: t("date"),
            tiers: t("tiers"),
            memo: t("memo"),
            montant: o
                .pointer("/montant/texte")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        });
    }
}

pub fn definitions() -> Vec<DefinitionOutil> {
    pointo_mcp::definitions_outils()
        .into_iter()
        .map(|(nom, description, schema)| DefinitionOutil {
            nom: nom.into(),
            description: description.into(),
            schema,
        })
        .collect()
}

/// La conversation : le modèle (`envoyer`) et les outils (`outil`) sont passés en paramètre,
/// pour que les tests jouent un modèle factice.
pub async fn dialoguer<E, F>(
    reglages: &ReglagesIa,
    cle: Option<&str>,
    mut historique: Vec<Tour>,
    question: &str,
    aujourd_hui: Date,
    mut envoyer: E,
    mut outil: impl FnMut(&str, &Value) -> Result<Value, String>,
) -> Resultat<ReponseAssistant>
where
    E: FnMut(RequeteHttp) -> F,
    F: Future<Output = Resultat<(u16, String)>>,
{
    let question = question.trim();
    if question.is_empty() {
        return Err("Posez une question.".into());
    }
    historique.push(Tour::Question {
        texte: question.to_owned(),
    });
    let outils_def = definitions();
    let mut operations = Vec::new();
    let mut outils = Vec::new();
    let mut brouillon_ajoute = false;
    for _ in 0..=TOURS_MAX {
        let requete = requete_assistant(reglages, cle, &historique, &outils_def, aujourd_hui)
            .map_err(|e| e.to_string())?;
        let (statut, corps) = envoyer(requete).await?;
        let tour = lire_reponse_assistant(reglages, statut, &corps).map_err(|e| e.to_string())?;
        let Tour::Reponse { texte, appels, .. } = &tour else {
            return Err("réponse inattendue du modèle".into());
        };
        let (texte, appels) = (texte.clone(), appels.clone());
        historique.push(tour);
        if appels.is_empty() {
            return Ok(ReponseAssistant {
                historique,
                reponse: if texte.is_empty() {
                    "Le modèle n'a rien répondu.".into()
                } else {
                    texte
                },
                operations,
                outils,
                brouillon_ajoute,
            });
        }
        let mut resultats = Vec::new();
        for a in appels {
            outils.push(a.nom.clone());
            let r = outil(&a.nom, &a.arguments);
            if r.is_ok() && a.nom == "proposer_operation" {
                brouillon_ajoute = true;
            }
            if let Ok(v) = &r {
                citer(v, &mut operations);
            }
            resultats.push(match r {
                Ok(v) => ResultatAppel {
                    id: a.id,
                    contenu: v.to_string(),
                    erreur: false,
                },
                Err(m) => ResultatAppel {
                    id: a.id,
                    contenu: m,
                    erreur: true,
                },
            });
        }
        historique.push(Tour::Resultats { resultats });
    }
    Err("Le modèle a enchaîné trop d'appels sans conclure ; reformulez la question.".into())
}

#[tauri::command]
pub async fn poser_question(
    app: tauri::AppHandle,
    etat_ia: tauri::State<'_, EtatIa>,
    comptes: tauri::State<'_, Etat>,
    historique: Vec<Tour>,
    question: String,
) -> Resultat<ReponseAssistant> {
    let reglages = lire_reglages(etat_ia.chemin.as_deref());
    if reglages == ReglagesIa::Desactivee {
        return Err(
            "L'IA est désactivée : choisissez LM Studio ou Claude dans les Paramètres.".into(),
        );
    }
    comptes.avec(|s| s.fichier().map(|_| ()))?;
    let cle = coffre::lire();
    let aujourd_hui = date::aujourd_hui();
    let r = dialoguer(
        &reglages,
        cle.as_deref(),
        historique,
        &question,
        aujourd_hui,
        |requete| envoyer(requete, 180),
        |nom, args| {
            comptes.avec(|s| {
                pointo_mcp::appeler(s.fichier_mut()?, nom, args, aujourd_hui, "Assistant")
            })
        },
    )
    .await?;
    if r.brouillon_ajoute {
        let _ = app.emit("brouillons-modifies", ());
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_store::Fichier;
    use serde_json::json;

    /// Modèle factice : demande `total_operations` sur « Boulangerie », puis répond avec le total.
    #[test]
    fn question_outil_reponse_et_operations_citees() {
        let jour = date::nouvelle(2026, 11, 30).unwrap();
        let mut f = Fichier::demonstration(jour).unwrap();
        let reglages = ReglagesIa::LmStudio {
            adresse: "http://localhost:1234".into(),
            modele: "m".into(),
        };
        let mut envois = 0;
        let r = tauri::async_runtime::block_on(dialoguer(
            &reglages,
            None,
            Vec::new(),
            "Combien à la boulangerie ?",
            jour,
            |req: RequeteHttp| {
                envois += 1;
                let n = envois;
                let corps = req.corps.unwrap();
                async move {
                    let reponse = if n == 1 {
                        assert!(corps["tools"].as_array().unwrap().len() >= 5);
                        json!({"choices": [{"message": {"role": "assistant", "content": "",
                            "tool_calls": [{"id": "a", "type": "function", "function": {
                                "name": "total_operations", "arguments": "{\"texte\":\"Boulangerie\"}"}}]}}]})
                    } else {
                        let m = corps["messages"].as_array().unwrap();
                        let resultat: Value =
                            serde_json::from_str(m.last().unwrap()["content"].as_str().unwrap())
                                .unwrap();
                        let total = resultat["depenses"]["texte"].as_str().unwrap().to_owned();
                        json!({"choices": [{"message": {"role": "assistant",
                            "content": format!("Vous avez payé {total} à la boulangerie.")}}]})
                    };
                    Ok((200, reponse.to_string()))
                }
            },
            |nom, args| pointo_mcp::appeler(&mut f, nom, args, jour, "test"),
        ))
        .unwrap();
        assert_eq!(r.outils, vec!["total_operations"]);
        assert!(r.reponse.starts_with("Vous avez payé"));
        assert!(!r.operations.is_empty());
        assert!(r.operations.iter().all(|o| o.tiers.contains("Boulangerie")));
        // Question, réponse avec appel, résultat, réponse finale.
        assert_eq!(r.historique.len(), 4);
        assert!(!r.brouillon_ajoute);
    }

    #[test]
    fn question_vide_refusee() {
        let reglages = ReglagesIa::LmStudio {
            adresse: "x".into(),
            modele: "m".into(),
        };
        let r = tauri::async_runtime::block_on(dialoguer(
            &reglages,
            None,
            Vec::new(),
            "  ",
            date::nouvelle(2026, 1, 1).unwrap(),
            |_req: RequeteHttp| async { Ok((200, String::new())) },
            |_, _| Ok(Value::Null),
        ));
        assert!(r.is_err());
    }
}

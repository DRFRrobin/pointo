//! # pointo-mcp — étape 2.5
//!
//! Serveur MCP intégré (§ 7.3) : Claude Desktop, LM Studio ou un autre assistant interrogent
//! Pointo. Ce crate traite les messages JSON-RPC du protocole MCP (`initialize`, `tools/list`,
//! `tools/call`…) sur un fichier de comptes ; le transport (HTTP local, pont stdio) est dans
//! l'application.
//!
//! Règle de sécurité (F-64) : **lecture seule, plus création de brouillons**. Aucun outil ne
//! modifie ni ne supprime une opération existante ; `proposer_operation` dépose une proposition
//! dans la boîte « À valider », que l'utilisateur valide ou rejette dans Pointo.

use std::collections::HashMap;

use pointo_core::date::Date;
use pointo_core::{solde, CategorieId, CompteId, Montant};
use pointo_store::brouillons::{Brouillon, PartBrouillon};
use pointo_store::operations::{ColonneTri, Filtre};
use pointo_store::Fichier;
use serde_json::{json, Map, Value};

/// Version du protocole MCP annoncée.
pub const VERSION_PROTOCOLE: &str = "2025-06-18";
/// Nombre maximal d'opérations renvoyées par une recherche.
pub const LIMITE_RECHERCHE: usize = 500;

/// Droit d'écriture d'un outil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ecriture {
    Aucune,
    BrouillonSeulement,
}

/// Description d'un outil exposé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outil {
    pub nom: &'static str,
    pub description: &'static str,
    pub ecriture: Ecriture,
}

/// Les outils du § 7.3.
pub const OUTILS: &[Outil] = &[
    Outil {
        nom: "lister_comptes",
        description: "Liste les comptes ouverts avec leur type, leur devise et leurs soldes \
                      (actuel, pointé, à venir).",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "lister_categories",
        description: "Liste les catégories (« Parent : Enfant ») avec leur numéro.",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "chercher_operations",
        description: "Cherche des opérations par compte, période (AAAA-MM-JJ), texte (tiers, \
                      mémo, libellé), catégorie ou montant en centimes (valeur absolue). Les \
                      dépenses sont négatives.",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "total_operations",
        description: "Compte et additionne les opérations qui répondent aux mêmes critères \
                      que chercher_operations (virements entre comptes exclus) : nombre, \
                      total, dépenses, recettes, et les 20 plus récentes en exemple.",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "recapitulatif",
        description: "Totaux par catégorie sur une période (virements exclus), tous comptes \
                      ou un seul.",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "proposer_operation",
        description: "Propose une opération : elle arrive dans la boîte « À valider » de \
                      Pointo, où l'utilisateur la valide ou la rejette. Rien n'est inscrit au \
                      registre sans son accord. Montant en centimes, négatif pour une dépense.",
        ecriture: Ecriture::BrouillonSeulement,
    },
];

fn schema(nom: &str) -> Value {
    let date = json!({"type": "string", "description": "AAAA-MM-JJ"});
    match nom {
        "chercher_operations" | "total_operations" => json!({
            "type": "object",
            "properties": {
                "compte_id": {"type": "integer", "description": "Un seul compte (sinon tous)"},
                "du": date, "au": date,
                "texte": {"type": "string"},
                "categorie_id": {"type": "integer"},
                "montant_min_centimes": {"type": "integer"},
                "montant_max_centimes": {"type": "integer"},
                "limite": {"type": "integer", "description": "100 par défaut, 500 au plus"}
            }
        }),
        "recapitulatif" => json!({
            "type": "object",
            "properties": {"du": date, "au": date, "compte_id": {"type": "integer"}},
            "required": ["du", "au"]
        }),
        "proposer_operation" => json!({
            "type": "object",
            "properties": {
                "compte_id": {"type": "integer"},
                "date": date,
                "montant_centimes": {"type": "integer",
                                     "description": "Négatif pour une dépense (-1250 = -12,50 €)"},
                "tiers": {"type": "string"},
                "categorie_id": {"type": "integer"},
                "memo": {"type": "string"},
                "ventilation": {
                    "type": "array",
                    "description": "Répartition sur plusieurs catégories ; la somme doit \
                                    faire le montant",
                    "items": {
                        "type": "object",
                        "properties": {
                            "categorie_id": {"type": "integer"},
                            "montant_centimes": {"type": "integer"},
                            "memo": {"type": "string"}
                        },
                        "required": ["categorie_id", "montant_centimes"]
                    }
                }
            },
            "required": ["compte_id", "date", "montant_centimes"]
        }),
        _ => json!({"type": "object", "properties": {}}),
    }
}

/// Erreur d'un outil : renvoyée au modèle comme résultat en erreur (`isError`), pas comme une
/// erreur de protocole, pour qu'il puisse corriger sa demande.
struct ErreurOutil(String);

impl<E: std::fmt::Display> From<E> for ErreurOutil {
    fn from(e: E) -> Self {
        ErreurOutil(e.to_string())
    }
}

type ResultatOutil = Result<Value, ErreurOutil>;

fn entier(args: &Map<String, Value>, cle: &str) -> Result<Option<i64>, ErreurOutil> {
    match args.get(cle) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| ErreurOutil(format!("« {cle} » doit être un entier"))),
    }
}

fn texte(args: &Map<String, Value>, cle: &str) -> Option<String> {
    args.get(cle)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

fn date(args: &Map<String, Value>, cle: &str) -> Result<Option<Date>, ErreurOutil> {
    texte(args, cle)
        .map(|t| {
            t.parse()
                .map_err(|_| ErreurOutil(format!("« {cle} » : date AAAA-MM-JJ attendue, reçu {t}")))
        })
        .transpose()
}

fn montant(m: Montant, devise: pointo_core::Devise) -> Value {
    json!({"centimes": m.en_centimes(), "texte": m.formater(devise)})
}

fn lister_comptes(f: &Fichier, aujourd_hui: Date) -> ResultatOutil {
    let mut comptes = Vec::new();
    for c in f.lister_comptes()?.into_iter().filter(|c| !c.ferme) {
        let s = solde::calculer(&c, &f.operations_du_compte(c.id)?, aujourd_hui);
        comptes.push(json!({
            "id": c.id.0,
            "nom": c.nom,
            "type": c.type_compte.libelle(),
            "devise": c.devise.code(),
            "solde_actuel": montant(s.actuel, c.devise),
            "solde_pointe": montant(s.pointe, c.devise),
            "solde_a_venir": montant(s.a_venir, c.devise),
        }));
    }
    Ok(json!({"comptes": comptes, "aujourd_hui": aujourd_hui.to_string()}))
}

fn lister_categories(f: &Fichier) -> ResultatOutil {
    let mut libelles: Vec<(i64, String)> = f.libelles_categories()?.into_iter().collect();
    libelles.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(json!({
        "categories": libelles
            .into_iter()
            .map(|(id, libelle)| json!({"id": id, "libelle": libelle}))
            .collect::<Vec<_>>()
    }))
}

fn chercher_operations(f: &Fichier, args: &Map<String, Value>) -> ResultatOutil {
    let filtre = Filtre {
        texte: texte(args, "texte"),
        montant_min: entier(args, "montant_min_centimes")?.map(i64::abs),
        montant_max: entier(args, "montant_max_centimes")?.map(i64::abs),
        du: date(args, "du")?,
        au: date(args, "au")?,
        categorie: entier(args, "categorie_id")?.map(CategorieId),
        ..Filtre::default()
    };
    let limite =
        entier(args, "limite")?.map_or(100, |l| l.clamp(1, LIMITE_RECHERCHE as i64) as usize);
    let comptes: Vec<_> = match entier(args, "compte_id")? {
        Some(id) => vec![f.obtenir_compte(CompteId(id))?],
        None => f.lister_comptes()?,
    };
    let mut trouvees = Vec::new();
    for c in &comptes {
        for l in f.registre(c.id, &filtre, ColonneTri::Date, true)? {
            let o = &l.operation;
            trouvees.push((
                o.date,
                json!({
                    "id": o.id.0,
                    "compte": c.nom,
                    "compte_id": c.id.0,
                    "date": o.date.to_string(),
                    "tiers": l.tiers,
                    "categorie": l.categorie,
                    "memo": o.memo,
                    "montant": montant(o.montant, c.devise),
                    "etat": o.etat,
                    "virement": o.est_virement(),
                }),
            ));
        }
    }
    trouvees.sort_by_key(|t| std::cmp::Reverse(t.0));
    let total = trouvees.len();
    trouvees.truncate(limite);
    Ok(json!({
        "operations": trouvees.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "nombre_trouve": total,
        "tronque": total > limite,
    }))
}

fn total_operations(f: &Fichier, args: &Map<String, Value>) -> ResultatOutil {
    let mut sans_limite = args.clone();
    sans_limite.insert("limite".into(), json!(LIMITE_RECHERCHE));
    // Toutes les opérations : la recherche est refaite sans plafond d'affichage.
    let filtre = Filtre {
        texte: texte(args, "texte"),
        montant_min: entier(args, "montant_min_centimes")?.map(i64::abs),
        montant_max: entier(args, "montant_max_centimes")?.map(i64::abs),
        du: date(args, "du")?,
        au: date(args, "au")?,
        categorie: entier(args, "categorie_id")?.map(CategorieId),
        ..Filtre::default()
    };
    let comptes: Vec<_> = match entier(args, "compte_id")? {
        Some(id) => vec![f.obtenir_compte(CompteId(id))?],
        None => f.lister_comptes()?,
    };
    let devises: std::collections::BTreeSet<_> =
        comptes.iter().map(|c| c.devise.code().to_owned()).collect();
    let devise = comptes
        .first()
        .map_or(pointo_core::Devise::EUR, |c| c.devise);
    let (mut nombre, mut depenses, mut recettes) = (0usize, Montant::ZERO, Montant::ZERO);
    for c in &comptes {
        for l in f.registre(c.id, &filtre, ColonneTri::Date, true)? {
            let o = &l.operation;
            if o.est_virement() {
                continue;
            }
            nombre += 1;
            if o.montant.est_debit() {
                depenses += o.montant;
            } else {
                recettes += o.montant;
            }
        }
    }
    let mut exemples = chercher_operations(f, &sans_limite)?;
    let ops: Vec<Value> = exemples["operations"]
        .as_array_mut()
        .map(std::mem::take)
        .unwrap_or_default()
        .into_iter()
        .filter(|o| o["virement"] != json!(true))
        .take(20)
        .collect();
    Ok(json!({
        "nombre": nombre,
        "total": montant(depenses + recettes, devise),
        "depenses": montant(depenses, devise),
        "recettes": montant(recettes, devise),
        "devises": devises,
        "operations": ops,
    }))
}

fn recapitulatif(f: &Fichier, args: &Map<String, Value>) -> ResultatOutil {
    let du = date(args, "du")?.ok_or_else(|| ErreurOutil("« du » est obligatoire".into()))?;
    let au = date(args, "au")?.ok_or_else(|| ErreurOutil("« au » est obligatoire".into()))?;
    let comptes: Vec<_> = match entier(args, "compte_id")? {
        Some(id) => vec![f.obtenir_compte(CompteId(id))?],
        None => f.lister_comptes()?,
    };
    // Le total mélange les devises seulement si les comptes en ont plusieurs : on le signale.
    let devises: std::collections::BTreeSet<_> =
        comptes.iter().map(|c| c.devise.code().to_owned()).collect();
    let mut operations = Vec::new();
    for c in &comptes {
        operations.extend(f.operations_du_compte(c.id)?);
    }
    let libelles: HashMap<i64, String> = f.libelles_categories()?;
    let devise = comptes
        .first()
        .map_or(pointo_core::Devise::EUR, |c| c.devise);
    let lignes: Vec<Value> = pointo_core::recapitulatif::recapitulatif_periode(&operations, du, au)
        .into_iter()
        .map(|l| {
            json!({
                "categorie_id": l.categorie.map(|c| c.0),
                "categorie": l.categorie
                    .and_then(|c| libelles.get(&c.0).cloned())
                    .unwrap_or_else(|| "Sans catégorie".into()),
                "total": montant(l.total, devise),
            })
        })
        .collect();
    Ok(json!({
        "du": du.to_string(),
        "au": au.to_string(),
        "lignes": lignes,
        "devises": devises,
    }))
}

fn proposer_operation(f: &mut Fichier, args: &Map<String, Value>, source: &str) -> ResultatOutil {
    let compte_id = entier(args, "compte_id")?
        .ok_or_else(|| ErreurOutil("« compte_id » est obligatoire".into()))?;
    let compte = f.obtenir_compte(CompteId(compte_id))?;
    if compte.ferme {
        return Err(ErreurOutil(format!(
            "le compte « {} » est fermé",
            compte.nom
        )));
    }
    let jour = date(args, "date")?.ok_or_else(|| ErreurOutil("« date » est obligatoire".into()))?;
    let centimes = entier(args, "montant_centimes")?
        .ok_or_else(|| ErreurOutil("« montant_centimes » est obligatoire".into()))?;
    if centimes == 0 {
        return Err(ErreurOutil("le montant ne peut pas être nul".into()));
    }
    let categories: HashMap<i64, String> = f.libelles_categories()?;
    let verifier = |id: i64| {
        categories
            .contains_key(&id)
            .then_some(id)
            .ok_or_else(|| ErreurOutil(format!("catégorie {id} inconnue (voir lister_categories)")))
    };
    let categorie_id = entier(args, "categorie_id")?.map(verifier).transpose()?;
    let mut ventilation = Vec::new();
    if let Some(parts) = args.get("ventilation").and_then(Value::as_array) {
        for p in parts {
            let p = p
                .as_object()
                .ok_or_else(|| ErreurOutil("ventilation : objets attendus".into()))?;
            ventilation.push(PartBrouillon {
                categorie_id: verifier(entier(p, "categorie_id")?.ok_or_else(|| {
                    ErreurOutil("ventilation : « categorie_id » manquant".into())
                })?)?,
                centimes: entier(p, "montant_centimes")?.ok_or_else(|| {
                    ErreurOutil("ventilation : « montant_centimes » manquant".into())
                })?,
                memo: texte(p, "memo").unwrap_or_default(),
            });
        }
    }
    let brouillon = Brouillon {
        id: 0,
        cree_le: String::new(),
        source: source.to_owned(),
        compte_id: compte.id,
        date: jour,
        montant: Montant::centimes(centimes),
        tiers: texte(args, "tiers"),
        categorie_id: categorie_id
            .filter(|_| ventilation.is_empty())
            .map(CategorieId),
        memo: texte(args, "memo").unwrap_or_default(),
        ventilation,
    };
    let id = f.ajouter_brouillon(&brouillon)?;
    Ok(json!({
        "brouillon_id": id,
        "message": "Proposition déposée dans la boîte « À valider » de Pointo : \
                    l'utilisateur doit la valider pour qu'elle entre au registre.",
    }))
}

fn appeler_outil(
    fichier: Option<&mut Fichier>,
    nom: &str,
    args: &Map<String, Value>,
    aujourd_hui: Date,
    source: &str,
) -> ResultatOutil {
    let f = fichier
        .ok_or_else(|| ErreurOutil("aucun fichier de comptes n'est ouvert dans Pointo".into()))?;
    match nom {
        "lister_comptes" => lister_comptes(f, aujourd_hui),
        "lister_categories" => lister_categories(f),
        "chercher_operations" => chercher_operations(f, args),
        "total_operations" => total_operations(f, args),
        "recapitulatif" => recapitulatif(f, args),
        "proposer_operation" => proposer_operation(f, args, source),
        _ => Err(ErreurOutil(format!("outil inconnu : {nom}"))),
    }
}

/// Un outil décrit pour un modèle : nom, description, schéma JSON des arguments.
pub fn definitions_outils() -> Vec<(&'static str, &'static str, Value)> {
    OUTILS
        .iter()
        .map(|o| (o.nom, o.description, schema(o.nom)))
        .collect()
}

/// Appelle un outil directement (assistant de questions intégré, 3.8). Même règle qu'en MCP :
/// lecture seule, plus le dépôt de brouillons à valider. L'erreur est un message à renvoyer
/// au modèle pour qu'il corrige sa demande.
pub fn appeler(
    fichier: &mut Fichier,
    nom: &str,
    args: &Value,
    aujourd_hui: Date,
    source: &str,
) -> Result<Value, String> {
    let vide = Map::new();
    let args = args.as_object().unwrap_or(&vide);
    appeler_outil(Some(fichier), nom, args, aujourd_hui, source).map_err(|ErreurOutil(m)| m)
}

fn erreur(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// Ce qu'un appel a changé, pour que l'application rafraîchisse l'affichage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Effets {
    pub brouillon_ajoute: bool,
}

/// Traite un message JSON-RPC du client MCP. Renvoie la réponse, ou `None` pour une
/// notification (qui n'en attend pas).
pub fn traiter(
    fichier: Option<&mut Fichier>,
    message: &Value,
    aujourd_hui: Date,
    source: &str,
) -> (Option<Value>, Effets) {
    let mut effets = Effets::default();
    let Some(methode) = message.get("method").and_then(Value::as_str) else {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        return (Some(erreur(&id, -32600, "requête invalide")), effets);
    };
    let Some(id) = message.get("id").cloned() else {
        return (None, effets); // notification (initialized, cancelled…)
    };
    let resultat = match methode {
        "initialize" => json!({
            "protocolVersion": VERSION_PROTOCOLE,
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "pointo", "title": "Pointo", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "Pointo tient les comptes personnels de l'utilisateur. Les outils \
                             lisent les comptes ; proposer_operation ne fait que déposer une \
                             proposition à valider dans Pointo. Montants en centimes.",
        }),
        "ping" => json!({}),
        "tools/list" => json!({
            "tools": OUTILS.iter().map(|o| json!({
                "name": o.nom,
                "description": o.description,
                "inputSchema": schema(o.nom),
                "annotations": {
                    "readOnlyHint": o.ecriture == Ecriture::Aucune,
                    "destructiveHint": false,
                    "openWorldHint": false,
                },
            })).collect::<Vec<_>>()
        }),
        "tools/call" => {
            let params = message.get("params").and_then(Value::as_object);
            let Some(nom) = params.and_then(|p| p.get("name")).and_then(Value::as_str) else {
                return (Some(erreur(&id, -32602, "« name » manquant")), effets);
            };
            if !OUTILS.iter().any(|o| o.nom == nom) {
                return (
                    Some(erreur(&id, -32602, &format!("outil inconnu : {nom}"))),
                    effets,
                );
            }
            let vide = Map::new();
            let args = params
                .and_then(|p| p.get("arguments"))
                .and_then(Value::as_object)
                .unwrap_or(&vide);
            match appeler_outil(fichier, nom, args, aujourd_hui, source) {
                Ok(v) => {
                    effets.brouillon_ajoute = nom == "proposer_operation";
                    json!({
                        "content": [{"type": "text", "text": v.to_string()}],
                        "structuredContent": v,
                        "isError": false,
                    })
                }
                Err(ErreurOutil(m)) => json!({
                    "content": [{"type": "text", "text": m}],
                    "isError": true,
                }),
            }
        }
        _ => {
            return (
                Some(erreur(
                    &id,
                    -32601,
                    &format!("méthode inconnue : {methode}"),
                )),
                effets,
            )
        }
    };
    (
        Some(json!({"jsonrpc": "2.0", "id": id, "result": resultat})),
        effets,
    )
}

#[cfg(test)]
mod tests;

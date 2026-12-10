//! # pointo-mcp — étape 2.5
//!
//! Serveur MCP intégré (§ 7.3) : Claude Desktop, LM Studio ou un autre assistant interrogent
//! Pointo. Ce crate traite les messages JSON-RPC du protocole MCP (`initialize`, `tools/list`,
//! `tools/call`…) sur un fichier de comptes ; le transport (HTTP local, pont stdio) est dans
//! l'application.
//!
//! Règle de sécurité (F-64) : l'utilisateur choisit dans Pointo ce que l'assistant peut faire
//! ([`ModeEcriture`]) :
//! - **lecture seule** : les outils lisent ; `proposer_operation` dépose une proposition dans la
//!   boîte « À valider », que l'utilisateur valide ou rejette dans Pointo ;
//! - **à confirmer** ou **automatique** : en plus, quelques actions typées et vérifiées
//!   ([`ACTIONS_MCP`] : catégoriser, ajouter une opération, faire un virement, créer une
//!   échéance, créer ou renommer une catégorie),
//!   les mêmes que celles de l'assistant intégré ([`actions`]). [`traiter_avec`] les vérifie et
//!   les rend à l'application, qui demande la confirmation si besoin, fait une sauvegarde, les
//!   applique en un seul lot (journal d'audit, annulation), puis répond avec
//!   [`reponse_action`]. Aucun outil ne supprime rien.

pub mod actions;
pub mod guide;
pub mod pieces;

use std::collections::HashMap;

use pointo_core::date::Date;
use pointo_core::{CategorieId, CompteId, Montant, MoyenPaiement};
use pointo_store::brouillons::{Brouillon, PartBrouillon};
use pointo_store::operations::{ColonneTri, Filtre};
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::actions::ActionPreparee;

/// Version du protocole MCP annoncée.
pub const VERSION_PROTOCOLE: &str = "2025-06-18";
/// Nombre maximal d'opérations renvoyées par une recherche.
pub const LIMITE_RECHERCHE: usize = 500;

/// Ce que l'utilisateur permet à l'assistant connecté (Paramètres › Assistants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeEcriture {
    /// Lecture, plus des propositions à valider dans « À valider ».
    LectureSeule,
    /// Chaque modification s'affiche dans Pointo, qui demande « Appliquer » ou « Refuser ».
    #[default]
    Confirmation,
    /// Les modifications vérifiées sont faites tout de suite (annulables).
    Automatique,
}

/// Les actions qui modifient le fichier exposées par MCP (hors lecture seule). La correction
/// d'une opération existante (`modifier_operation`) reste réservée à l'assistant intégré.
pub const ACTIONS_MCP: &[&str] = &[
    "changer_categorie",
    "ajouter_operation",
    "faire_virement",
    "creer_echeance",
    "creer_categorie",
    "renommer_categorie",
];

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
        nom: "fichier_ouvert",
        description: "Indique le fichier de comptes ouvert dans Pointo (nom, lecture seule si \
                      un autre PC l'occupe) et ce que l'utilisateur permet de modifier.",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "lister_comptes",
        description: "Liste les comptes ouverts avec leur type, leur devise et leurs soldes \
                      (actuel, pointé, à venir). par_defaut marque le compte par défaut \
                      choisi par l'utilisateur : c'est là qu'on ajoute une opération quand \
                      aucun compte n'est nommé.",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "lister_categories",
        description: "Liste toutes les catégories et sous-catégories (« Parent : Enfant ») \
                      avec leur numéro et leur nature (dépense ou revenu).",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "chercher_tiers",
        description: "Cherche parmi les tiers connus (magasins, organismes, personnes) ceux \
                      dont le nom ou un libellé bancaire ressemble au texte donné, avec leur \
                      nombre d'opérations et la catégorie de leur dernière opération. Sans \
                      texte : les tiers les plus utilisés. Sert à écrire un tiers comme \
                      l'utilisateur l'écrit déjà et à lui donner sa catégorie habituelle.",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "chercher_operations",
        description: "Cherche des opérations par compte, période (AAAA-MM-JJ), texte (tiers, \
                      mémo, libellé), catégorie, mode de paiement (carte, prelevement, \
                      virement, cheque, especes, tip) ou montant en centimes (valeur \
                      absolue). Chaque opération indique son mode de paiement \
                      (moyen_paiement, null s'il n'est pas renseigné). Les dépenses sont \
                      négatives.",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "lire_piece_jointe",
        description: "Lit la pièce justificative (photo de ticket, facture ou autre PDF) \
                      jointe à une opération : le texte du PDF, page par page (la suite avec \
                      « page »), ou l'image de la photo et des pages scannées. Les opérations \
                      qui en ont une portent « pieces_jointes » dans chercher_operations. Sert \
                      à dire ce que contient un justificatif ou à vérifier un montant.",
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
        nom: "consulter_guide",
        description: "Cherche dans le guide de Pointo (touche F1) comment utiliser le \
                      logiciel : écrans, boutons, réglages, raccourcis, import, pointage, \
                      échéances, budgets… Donner quelques mots de la question ; sans \
                      recherche, la liste des rubriques.",
        ecriture: Ecriture::Aucune,
    },
    Outil {
        nom: "proposer_operation",
        description: "Propose une opération : elle arrive dans la boîte « À valider » de \
                      Pointo, où l'utilisateur la valide ou la rejette. Rien n'est inscrit au \
                      registre sans son accord. Montant en centimes, négatif pour une dépense ; \
                      mode de paiement parmi carte, prelevement, virement, cheque, especes, \
                      tip.",
        ecriture: Ecriture::BrouillonSeulement,
    },
];

/// Les modes de paiement de Pointo, pour les consignes : « carte (Carte), prelevement
/// (Prélèvement)… ».
pub fn modes_de_paiement() -> String {
    MoyenPaiement::TOUS
        .iter()
        .map(|m| format!("{} ({})", m.code(), m.libelle()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Schéma JSON d'un mode de paiement : un des six codes de Pointo.
pub fn schema_mode_de_paiement(description: &str) -> Value {
    json!({
        "type": "string",
        "enum": MoyenPaiement::TOUS.iter().map(|m| m.code()).collect::<Vec<_>>(),
        "description": format!("{description} : {}", modes_de_paiement()),
    })
}

/// Mode de paiement donné à un outil : un code (`carte`…) ou un libellé (« Espèces »), ou ce
/// qu'imprime un ticket (« CB »). Toujours un des six modes de Pointo, sinon une erreur.
pub fn lire_mode_de_paiement(
    args: &Map<String, Value>,
    cle: &str,
) -> Result<Option<MoyenPaiement>, String> {
    match args.get(cle) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(t)) if t.trim().is_empty() => Ok(None),
        Some(Value::String(t)) => MoyenPaiement::depuis_code(t)
            .or_else(|| MoyenPaiement::depuis_ticket(t))
            .map(Some)
            .ok_or_else(|| {
                format!(
                    "« {cle} » : mode de paiement « {t} » inconnu ; modes disponibles : {}",
                    modes_de_paiement()
                )
            }),
        Some(_) => Err(format!(
            "« {cle} » : texte attendu ({})",
            modes_de_paiement()
        )),
    }
}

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
                "moyen_paiement": schema_mode_de_paiement("Seulement ce mode de paiement"),
                "montant_min_centimes": {"type": "integer"},
                "montant_max_centimes": {"type": "integer"},
                "avec_pieces_jointes": {"type": "boolean",
                    "description": "Seulement les opérations qui ont une pièce justificative \
                                    (true) ou qui n'en ont pas (false)"},
                "limite": {"type": "integer", "description": "100 par défaut, 500 au plus"}
            }
        }),
        "lire_piece_jointe" => json!({
            "type": "object",
            "properties": {
                "operation_id": {"type": "integer"},
                "piece_id": {"type": "integer",
                             "description": "Une pièce précise, si l'opération en a plusieurs \
                                             (sinon la première)"},
                "page": {"type": "integer",
                         "description": "PDF : première page à lire (1 par défaut)"}
            },
            "required": ["operation_id"]
        }),
        "chercher_tiers" => json!({
            "type": "object",
            "properties": {
                "texte": {"type": "string",
                          "description": "Nom lu (« CARREFOUR MKT », « Boulangerie »…)"},
                "limite": {"type": "integer", "description": "15 par défaut, 50 au plus"}
            }
        }),
        "consulter_guide" => json!({
            "type": "object",
            "properties": {
                "recherche": {"type": "string",
                              "description": "Mots de la question (« rapprocher un compte »)"}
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
                "moyen_paiement": schema_mode_de_paiement("Mode de paiement"),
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
    let defaut = f.compte_par_defaut()?;
    for c in f.lister_comptes()?.into_iter().filter(|c| !c.ferme) {
        let s = f.soldes_du_compte(&c, aujourd_hui)?;
        comptes.push(json!({
            "id": c.id.0,
            "par_defaut": Some(c.id) == defaut,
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
    let natures: HashMap<i64, pointo_core::NatureCategorie> = f
        .lister_categories()?
        .into_iter()
        .map(|c| (c.id.0, c.nature))
        .collect();
    let mut libelles: Vec<(i64, String)> = f.libelles_categories()?.into_iter().collect();
    libelles.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(json!({
        "categories": libelles
            .into_iter()
            .map(|(id, libelle)| json!({"id": id, "libelle": libelle, "nature": natures.get(&id)}))
            .collect::<Vec<_>>()
    }))
}

/// Proximité d'un tiers avec le texte cherché (clés sans accents ni ponctuation) : 3 pour un
/// nom identique, 2 si l'un contient l'autre, 1 si un mot du texte apparaît dans le nom ou un
/// libellé bancaire, 0 sinon.
fn proximite_tiers(t: &pointo_core::Tiers, cherche: &str, mots: &[String]) -> u8 {
    use pointo_core::tiers::cle_tiers;
    let nom = cle_tiers(&t.nom);
    if nom == cherche {
        return 3;
    }
    let cles: Vec<String> = std::iter::once(nom)
        .chain(t.libelles_bancaires.iter().map(|l| cle_tiers(l)))
        .filter(|c| c.len() >= 3)
        .collect();
    if cles
        .iter()
        .any(|c| c.contains(cherche) || (cherche.contains(c.as_str()) && c.len() >= 4))
    {
        return 2;
    }
    if mots
        .iter()
        .any(|m| cles.iter().any(|c| c.contains(m.as_str())))
    {
        return 1;
    }
    0
}

fn chercher_tiers(f: &Fichier, args: &Map<String, Value>) -> ResultatOutil {
    use pointo_core::tiers::cle_tiers;
    let limite = entier(args, "limite")?.map_or(15, |l| l.clamp(1, 50) as usize);
    let usages = f.emplois_tiers()?;
    let categories = f.libelles_categories()?;
    let cherche = texte(args, "texte");
    let cle = cherche.as_deref().map(cle_tiers).unwrap_or_default();
    // Mots d'au moins 4 lettres : « Carrefour » dans « CB CARREFOUR 0412 ».
    let mots: Vec<String> = cherche
        .as_deref()
        .unwrap_or_default()
        .split(|c: char| !c.is_alphanumeric())
        .map(cle_tiers)
        .filter(|m| m.chars().count() >= 4)
        .collect();
    let mut trouves: Vec<(u8, u32, Value)> = Vec::new();
    for t in f.lister_tiers()? {
        let proximite = if cherche.is_some() {
            match proximite_tiers(&t, &cle, &mots) {
                0 => continue,
                p => p,
            }
        } else {
            0
        };
        let usage = usages.get(&t.id);
        let categorie = usage
            .and_then(|u| u.derniere_categorie)
            .or(t.categorie_par_defaut)
            .and_then(|c| {
                categories
                    .get(&c.0)
                    .map(|l| json!({"id": c.0, "libelle": l}))
            });
        let operations = usage.map_or(0, |u| u.operations);
        trouves.push((
            proximite,
            operations,
            json!({
                "nom": t.nom,
                "operations": operations,
                "derniere_operation": usage.map(|u| u.derniere_date.clone()),
                "categorie_habituelle": categorie,
            }),
        ));
    }
    trouves.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let total = trouves.len();
    trouves.truncate(limite);
    Ok(json!({
        "tiers": trouves.into_iter().map(|(_, _, v)| v).collect::<Vec<_>>(),
        "nombre_trouve": total,
    }))
}

/// Booléen facultatif.
fn booleen(args: &Map<String, Value>, cle: &str) -> Result<Option<bool>, ErreurOutil> {
    match args.get(cle) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_bool()
            .map(Some)
            .ok_or_else(|| ErreurOutil(format!("« {cle} » doit être true ou false"))),
    }
}

/// Nombre de pièces jointes par opération, et le filtre `avec_pieces_jointes` demandé.
struct Pieces {
    nombres: HashMap<i64, i64>,
    filtre: Option<bool>,
}

impl Pieces {
    fn charger(f: &Fichier, args: &Map<String, Value>) -> Result<Self, ErreurOutil> {
        Ok(Pieces {
            nombres: f
                .resume_pieces()?
                .into_iter()
                .map(|(op, r)| (op.0, r.nombre))
                .collect(),
            filtre: booleen(args, "avec_pieces_jointes")?,
        })
    }

    fn nombre(&self, op: pointo_core::OperationId) -> i64 {
        self.nombres.get(&op.0).copied().unwrap_or(0)
    }

    fn retenue(&self, op: pointo_core::OperationId) -> bool {
        self.filtre.is_none_or(|avec| avec == (self.nombre(op) > 0))
    }
}

fn chercher_operations(f: &Fichier, args: &Map<String, Value>) -> ResultatOutil {
    let pieces = Pieces::charger(f, args)?;
    let mode = lire_mode_de_paiement(args, "moyen_paiement").map_err(ErreurOutil)?;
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
            if !pieces.retenue(o.id) || mode.is_some_and(|m| o.moyen_paiement != Some(m)) {
                continue;
            }
            let mut v = json!({
                    "id": o.id.0,
                    "compte": c.nom,
                    "compte_id": c.id.0,
                    "date": o.date.to_string(),
                    "tiers": l.tiers,
                    "categorie": l.categorie,
                    "memo": o.memo,
                    "montant": montant(o.montant, c.devise),
                    "moyen_paiement": o.moyen_paiement.map(MoyenPaiement::code),
                    "etat": o.etat,
                    "virement": o.est_virement(),
            });
            if let Some(n) = o.numero.as_deref().filter(|n| !n.is_empty()) {
                // N° de chèque ou référence.
                v["numero"] = json!(n);
            }
            // Seulement quand il y en a : un justificatif à lire avec lire_piece_jointe.
            let n = pieces.nombre(o.id);
            if n > 0 {
                v["pieces_jointes"] = json!(n);
            }
            trouvees.push((o.date, v));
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
    let pieces = Pieces::charger(f, args)?;
    let mode = lire_mode_de_paiement(args, "moyen_paiement").map_err(ErreurOutil)?;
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
    // Filtre par catégorie : une opération ventilée ne compte que pour ses lignes de cette
    // catégorie (ou de ses sous-catégories), pas pour son montant entier.
    let famille: Option<std::collections::HashSet<i64>> = match filtre.categorie {
        Some(cat) => Some(
            f.lister_categories()?
                .into_iter()
                .filter(|c| c.id == cat || c.parent_id == Some(cat))
                .map(|c| c.id.0)
                .collect(),
        ),
        None => None,
    };
    let (mut nombre, mut depenses, mut recettes) = (0usize, Montant::ZERO, Montant::ZERO);
    for c in &comptes {
        for l in f.registre(c.id, &filtre, ColonneTri::Date, true)? {
            let o = &l.operation;
            if o.est_virement()
                || !pieces.retenue(o.id)
                || mode.is_some_and(|m| o.moyen_paiement != Some(m))
            {
                continue;
            }
            nombre += 1;
            let parts: Vec<Montant> = match &famille {
                Some(famille) if o.est_ventilee() => o
                    .parts_par_categorie()
                    .into_iter()
                    .filter(|(cat, _)| cat.is_some_and(|c| famille.contains(&c.0)))
                    .map(|(_, m)| m)
                    .collect(),
                _ => vec![o.montant],
            };
            for m in parts {
                if m.est_debit() {
                    depenses += m;
                } else {
                    recettes += m;
                }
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
        moyen_paiement: lire_mode_de_paiement(args, "moyen_paiement").map_err(ErreurOutil)?,
    };
    let id = f.ajouter_brouillon(&brouillon)?;
    Ok(json!({
        "brouillon_id": id,
        "message": "Proposition déposée dans la boîte « À valider » de Pointo : \
                    l'utilisateur doit la valider pour qu'elle entre au registre.",
    }))
}

/// Message rendu au modèle quand aucun fichier n'est ouvert.
pub const AUCUN_FICHIER: &str =
    "aucun fichier de comptes n'est ouvert dans Pointo : demandez à l'utilisateur de l'ouvrir \
     dans Pointo (avec son mot de passe s'il est protégé), puis réessayez";

fn appeler_outil(
    fichier: Option<&mut Fichier>,
    nom: &str,
    args: &Map<String, Value>,
    aujourd_hui: Date,
    source: &str,
) -> ResultatOutil {
    if nom == "consulter_guide" {
        let recherche = args.get("recherche").and_then(Value::as_str);
        return Ok(guide::consulter(recherche));
    }
    if nom == "fichier_ouvert" {
        return Ok(match fichier {
            None => json!({"ouvert": false, "message": AUCUN_FICHIER}),
            Some(f) => json!({
                "ouvert": true,
                "nom": f.chemin()
                    .and_then(|c| c.file_stem())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "fichier de démonstration".into()),
                "lecture_seule": f.lecture_seule(),
            }),
        });
    }
    let f = fichier.ok_or_else(|| ErreurOutil(AUCUN_FICHIER.into()))?;
    match nom {
        "lister_comptes" => lister_comptes(f, aujourd_hui),
        "lister_categories" => lister_categories(f),
        "chercher_tiers" => chercher_tiers(f, args),
        "chercher_operations" => chercher_operations(f, args),
        "total_operations" => total_operations(f, args),
        "lire_piece_jointe" => pieces::lire_piece_jointe(f, args).map(|l| l.resultat),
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

/// Une demande d'action vérifiée, que l'application applique (après confirmation en mode
/// [`ModeEcriture::Confirmation`]) avant de répondre avec [`reponse_action`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemandeAction {
    /// Numéro JSON-RPC de la requête, à reprendre dans la réponse.
    pub id: Value,
    pub nom: String,
    pub arguments: Value,
    pub preparee: ActionPreparee,
}

/// Issue d'un message traité par [`traiter_avec`].
#[derive(Debug, Clone, PartialEq)]
pub enum Traitement {
    /// Réponse prête (`None` pour une notification) et ce qui a changé.
    Reponse(Option<Value>, Effets),
    /// Outil qui modifie le fichier : vérifié, rien n'est encore écrit.
    Action(Box<DemandeAction>),
}

/// Les outils proposés selon le mode : en lecture seule, `proposer_operation` dépose un
/// brouillon ; sinon, les actions de [`ACTIONS_MCP`] le remplacent.
pub fn outils_exposes(mode: ModeEcriture) -> Vec<Value> {
    let lecture = OUTILS
        .iter()
        .filter(|o| mode == ModeEcriture::LectureSeule || o.ecriture == Ecriture::Aucune)
        .map(|o| {
            json!({
                "name": o.nom,
                "description": o.description,
                "inputSchema": schema(o.nom),
                "annotations": {
                    "readOnlyHint": o.ecriture == Ecriture::Aucune,
                    "destructiveHint": false,
                    "openWorldHint": false,
                },
            })
        });
    let actions = actions::definitions_actions()
        .into_iter()
        .filter(|(nom, _, _)| mode != ModeEcriture::LectureSeule && ACTIONS_MCP.contains(nom))
        .map(|(nom, description, mut schema)| {
            if nom == "ajouter_operation" {
                // La photo d'un ticket reste dans Claude Desktop : il lit le ticket et inscrit
                // l'opération, sans pièce jointe.
                if let Some(p) = schema["properties"].as_object_mut() {
                    p.remove("joindre_ticket");
                }
            }
            let description = match nom {
                "ajouter_operation" => "Inscrit une nouvelle opération au registre d'un compte \
                     (montant en centimes, négatif pour une dépense). Pour un ticket de caisse \
                     que l'utilisateur vous montre, lisez-le puis inscrivez l'opération \
                     (date, commerçant comme tiers, total, catégorie). Le commerçant est \
                     l'enseigne (en-tête, SIRET, adresse), jamais « Carte Bancaire » ou \
                     « CB » ; écrivez-le comme le tiers connu que donne chercher_tiers, avec \
                     sa catégorie habituelle, et prenez par défaut le compte courant."
                    .to_owned(),
                _ => description.to_owned(),
            };
            let suite = if mode == ModeEcriture::Confirmation {
                " L'utilisateur confirme chaque modification dans Pointo."
            } else {
                " Modification annulable dans Pointo."
            };
            json!({
                "name": nom,
                "description": format!("{description}{suite}"),
                "inputSchema": schema,
                "annotations": {
                    "readOnlyHint": false,
                    "destructiveHint": false,
                    "idempotentHint": false,
                    "openWorldHint": false,
                },
            })
        });
    lecture.chain(actions).collect()
}

fn resultat_outil(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => json!({
            "content": [{"type": "text", "text": v.to_string()}],
            "structuredContent": v,
            "isError": false,
        }),
        Err(m) => json!({
            "content": [{"type": "text", "text": m}],
            "isError": true,
        }),
    }
}

/// Résultat MCP de `lire_piece_jointe` : le texte, puis les images (photo, pages scannées),
/// que le client (Claude Desktop…) lit lui-même.
fn resultat_piece(r: Result<pieces::LecturePiece, String>) -> Value {
    use base64::Engine;
    match r {
        Ok(l) => {
            let mut contenu = vec![json!({"type": "text", "text": l.resultat.to_string()})];
            for i in &l.images {
                contenu.push(json!({"type": "text", "text": format!("Image : {}", i.legende)}));
                contenu.push(json!({
                    "type": "image",
                    "data": base64::engine::general_purpose::STANDARD.encode(&i.jpeg),
                    "mimeType": "image/jpeg",
                }));
            }
            json!({"content": contenu, "structuredContent": l.resultat, "isError": false})
        }
        Err(e) => resultat_outil(Err(e)),
    }
}

/// Réponse JSON-RPC à une [`DemandeAction`] : ce qui a été fait, ou pourquoi rien n'a été fait.
pub fn reponse_action(id: &Value, resultat: Result<Value, String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": resultat_outil(resultat)})
}

/// Les modes de paiement, rappelés dans les consignes (même liste que [`modes_de_paiement`]).
pub const CONSIGNE_MODES_DE_PAIEMENT: &str =
    " Modes de paiement (moyen_paiement) disponibles dans Pointo : carte (Carte), prelevement \
     (Prélèvement), virement (Virement), cheque (Chèque), especes (Espèces), tip (TIP). \
     chercher_operations indique celui de chaque opération et peut filtrer dessus.";

fn consigne(mode: ModeEcriture) -> String {
    let texte = match mode {
        ModeEcriture::LectureSeule => {
            "Pointo tient les comptes personnels de l'utilisateur, dans le fichier ouvert dans \
             Pointo. Les outils lisent les comptes ; proposer_operation ne fait que déposer une \
             proposition à valider dans Pointo (l'utilisateur a choisi la lecture seule). \
             Montants en centimes, négatifs pour une dépense. Les justificatifs (photos, PDF) joints \
             aux opérations se lisent avec lire_piece_jointe."
        }
        ModeEcriture::Confirmation => {
            "Pointo tient les comptes personnels de l'utilisateur, dans le fichier ouvert dans \
             Pointo. Les outils lisent les comptes ; les outils de modification (catégorie, \
             nouvelle opération, catégories) s'affichent dans Pointo, où l'utilisateur les \
             applique ou les refuse. Trouvez les numéros avec chercher_operations, \
             chercher_tiers et lister_categories avant de modifier. Montants en centimes, négatifs pour une \
             dépense. Les justificatifs (photos, PDF) joints aux opérations se lisent avec \
             lire_piece_jointe."
        }
        ModeEcriture::Automatique => {
            "Pointo tient les comptes personnels de l'utilisateur, dans le fichier ouvert dans \
             Pointo. Les outils lisent les comptes ; les outils de modification (catégorie, \
             nouvelle opération, catégories) sont appliqués tout de suite et restent \
             annulables dans Pointo : décrivez ce que vous faites. Trouvez les numéros avec \
             chercher_operations, chercher_tiers et lister_categories avant de modifier. Montants en \
             centimes, négatifs pour une dépense. Les justificatifs (photos, PDF) joints aux \
             opérations se lisent avec lire_piece_jointe."
        }
    };
    format!("{texte}{CONSIGNE_MODES_DE_PAIEMENT}")
}

/// Traite un message JSON-RPC du client MCP en **lecture seule** (plus brouillons). Renvoie la
/// réponse, ou `None` pour une notification.
pub fn traiter(
    fichier: Option<&mut Fichier>,
    message: &Value,
    aujourd_hui: Date,
    source: &str,
) -> (Option<Value>, Effets) {
    match traiter_avec(
        fichier,
        message,
        aujourd_hui,
        source,
        ModeEcriture::LectureSeule,
    ) {
        Traitement::Reponse(r, e) => (r, e),
        // Impossible en lecture seule : les actions n'y sont pas proposées.
        Traitement::Action(d) => (
            Some(reponse_action(
                &d.id,
                Err("modification non permise".into()),
            )),
            Effets::default(),
        ),
    }
}

/// Traite un message JSON-RPC du client MCP selon le mode choisi par l'utilisateur. Un outil
/// qui modifie le fichier est vérifié et rendu ([`Traitement::Action`]) sans rien écrire.
pub fn traiter_avec(
    fichier: Option<&mut Fichier>,
    message: &Value,
    aujourd_hui: Date,
    source: &str,
    mode: ModeEcriture,
) -> Traitement {
    let mut effets = Effets::default();
    let Some(methode) = message.get("method").and_then(Value::as_str) else {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        return Traitement::Reponse(Some(erreur(&id, -32600, "requête invalide")), effets);
    };
    let Some(id) = message.get("id").cloned() else {
        return Traitement::Reponse(None, effets); // notification (initialized, cancelled…)
    };
    let resultat = match methode {
        "initialize" => json!({
            "protocolVersion": VERSION_PROTOCOLE,
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "pointo", "title": "Pointo", "version": env!("CARGO_PKG_VERSION")},
            "instructions": consigne(mode),
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": outils_exposes(mode) }),
        "tools/call" => {
            let params = message.get("params").and_then(Value::as_object);
            let Some(nom) = params.and_then(|p| p.get("name")).and_then(Value::as_str) else {
                return Traitement::Reponse(Some(erreur(&id, -32602, "« name » manquant")), effets);
            };
            let vide = Map::new();
            let args = params
                .and_then(|p| p.get("arguments"))
                .and_then(Value::as_object)
                .unwrap_or(&vide);
            if ACTIONS_MCP.contains(&nom) {
                let r = if mode == ModeEcriture::LectureSeule {
                    Err(
                        "l'utilisateur a mis Pointo en lecture seule pour les assistants \
                         (Paramètres › Assistants) : rien ne peut être modifié. Utilisez \
                         proposer_operation pour une nouvelle opération."
                            .to_owned(),
                    )
                } else {
                    match fichier {
                        None => Err(AUCUN_FICHIER.to_owned()),
                        Some(f) if f.lecture_seule() => Err(
                            "le fichier est ouvert en lecture seule dans Pointo (un autre PC \
                             l'occupe) : modification impossible"
                                .to_owned(),
                        ),
                        Some(f) => {
                            let arguments = Value::Object(args.clone());
                            match actions::preparer(f, nom, &arguments, None) {
                                Ok(preparee) => {
                                    return Traitement::Action(Box::new(DemandeAction {
                                        id,
                                        nom: nom.to_owned(),
                                        arguments,
                                        preparee,
                                    }))
                                }
                                Err(e) => Err(e),
                            }
                        }
                    }
                };
                return Traitement::Reponse(Some(reponse_action(&id, r)), effets);
            }
            let expose = OUTILS.iter().any(|o| {
                o.nom == nom
                    && (mode == ModeEcriture::LectureSeule || o.ecriture == Ecriture::Aucune)
            });
            if !expose {
                return Traitement::Reponse(
                    Some(erreur(&id, -32602, &format!("outil inconnu : {nom}"))),
                    effets,
                );
            }
            if nom == "lire_piece_jointe" {
                let r = match fichier {
                    None => Err(AUCUN_FICHIER.to_owned()),
                    Some(f) => pieces::lire_piece_jointe(f, args).map_err(|ErreurOutil(m)| m),
                };
                return Traitement::Reponse(
                    Some(json!({"jsonrpc": "2.0", "id": id, "result": resultat_piece(r)})),
                    effets,
                );
            }
            let r = appeler_outil(fichier, nom, args, aujourd_hui, source);
            effets.brouillon_ajoute = r.is_ok() && nom == "proposer_operation";
            let mut r = r.map_err(|ErreurOutil(m)| m);
            if nom == "fichier_ouvert" {
                if let Ok(v) = &mut r {
                    v["modifications"] = json!(match mode {
                        ModeEcriture::LectureSeule =>
                            "lecture seule (propositions à valider dans « À valider »)",
                        ModeEcriture::Confirmation => "à confirmer par l'utilisateur dans Pointo",
                        ModeEcriture::Automatique => "automatiques (annulables dans Pointo)",
                    });
                }
            }
            resultat_outil(r)
        }
        _ => {
            return Traitement::Reponse(
                Some(erreur(
                    &id,
                    -32601,
                    &format!("méthode inconnue : {methode}"),
                )),
                effets,
            )
        }
    };
    Traitement::Reponse(
        Some(json!({"jsonrpc": "2.0", "id": id, "result": resultat})),
        effets,
    )
}

#[cfg(test)]
mod tests;

//! Actions de l'assistant intégré (onglet « Questions ») : ce que le modèle peut **modifier**
//! dans le fichier, quand l'utilisateur l'a permis dans les Paramètres (application
//! automatique, ou après sa confirmation).
//!
//! Le serveur MCP ([`crate::traiter_avec`]) en expose une partie ([`crate::ACTIONS_MCP`]) à un
//! assistant externe comme Claude Desktop, si l'utilisateur ne l'a pas mis en lecture seule.
//!
//! Chaque demande du modèle passe par trois étapes typées :
//! 1. [`preparer`] lit et vérifie les arguments sur le fichier (opérations et catégories
//!    existantes, montants, dates…) et produit une [`Action`] avec un résumé en français ;
//! 2. [`appliquer`] l'exécute en **un seul lot** (un Ctrl+Z la défait), la trace dans le
//!    journal d'audit, et renvoie de quoi la défaire ([`Annulation`]) ;
//! 3. [`annuler`] la défait, seulement si rien n'a changé depuis (sinon il refuse).

use std::collections::HashMap;

use pointo_core::date::Date;
use pointo_core::{
    CategorieId, CompteId, Duree, Echeance, EcheanceId, Frequence, JourEcheance, LigneVentilation,
    ModeEcheance, Montant, MoyenPaiement, NatureCategorie, Operation, OperationId, Periode,
    VirementId,
};
use pointo_store::brouillons::PartBrouillon;
use pointo_store::virements::DemandeVirement;
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::{lire_mode_de_paiement, schema_mode_de_paiement};

/// Nombre maximal d'opérations changées d'un coup par `changer_categorie`.
pub const OPERATIONS_MAX: usize = 200;

/// Les outils qui modifient le fichier.
pub const ACTIONS: &[(&str, &str)] = &[
    (
        "changer_categorie",
        "Change la catégorie d'une ou plusieurs opérations (numéros trouvés avec \
         chercher_operations ; catégorie trouvée avec lister_categories, ou null pour retirer \
         la catégorie). Les opérations ventilées sont refusées.",
    ),
    (
        "modifier_operation",
        "Modifie une opération existante : date, montant (centimes, négatif pour une dépense), \
         tiers, mémo, mode de paiement (carte, prelevement, virement, cheque, especes, tip ; \
         \"aucun\" pour le retirer) ou numéro de chèque (numero). Seuls les champs fournis changent. Une opération rapprochée, un \
         virement ou un mouvement de titres ne peuvent pas changer de date ni de montant.",
    ),
    (
        "ajouter_operation",
        "Inscrit une nouvelle opération au registre d'un compte (montant en centimes, négatif \
         pour une dépense), avec son mode de paiement s'il est connu (carte, prelevement, \
         virement, cheque, especes, tip ; « CB » sur un ticket = carte). Pour un chèque : \
         moyen_paiement cheque et numero (n° du chèque) ; sans numéro, Pointo propose le suivant \
         du chéquier pour un chèque émis. Pour un ticket ou un PDF joint à la discussion, mettre joindre_ticket à \
         true pour attacher la photo ou le PDF à l'opération.",
    ),
    (
        "faire_virement",
        "Fait un virement entre deux comptes de l'utilisateur avec le virement de Pointo : une \
         sortie sur le compte source et une entrée sur le compte destination, liées (modifiées \
         et supprimées ensemble, ni dépense ni revenu). À utiliser pour « verse 100 € sur mon \
         livret », « vire 50 € du livret au compte courant »… au lieu de deux ajouter_operation. \
         Montant positif en centimes ; montant_credite_centimes seulement entre deux devises.",
    ),
    (
        "creer_echeance",
        "Crée une opération récurrente dans l'échéancier (abonnement, loyer, salaire, \
         épargne mensuelle…) : une dépense ou une entrée d'argent qui revient (montant en \
         centimes, négatif pour une dépense), ou un virement récurrent entre deux comptes de \
         l'utilisateur avec compte_destination_id (montant positif). date_debut est la \
         première date ; frequence vaut mensuelle par défaut. Par défaut Pointo rappelle \
         chaque échéance à valider ; mode automatique l'inscrit tout seul le jour venu.",
    ),
    (
        "creer_categorie",
        "Crée une catégorie, ou une sous-catégorie avec parent_id (deux niveaux au plus).",
    ),
    (
        "renommer_categorie",
        "Renomme une catégorie existante (numéro trouvé avec lister_categories).",
    ),
];

/// `nom` est-il un outil qui modifie le fichier ?
pub fn est_action(nom: &str) -> bool {
    ACTIONS.iter().any(|(n, _)| *n == nom)
}

/// « 1 opération classée », « 3 opérations classées ».
fn accorder(n: usize, singulier: &str, pluriel: &str) -> String {
    format!("{n} {}", if n > 1 { pluriel } else { singulier })
}

fn schema(nom: &str) -> Value {
    let date = json!({"type": "string", "description": "AAAA-MM-JJ"});
    match nom {
        "changer_categorie" => json!({
            "type": "object",
            "properties": {
                "operation_ids": {"type": "array", "items": {"type": "integer"}},
                "categorie_id": {"type": ["integer", "null"]}
            },
            "required": ["operation_ids", "categorie_id"]
        }),
        "modifier_operation" => json!({
            "type": "object",
            "properties": {
                "operation_id": {"type": "integer"},
                "date": date,
                "montant_centimes": {"type": "integer"},
                "tiers": {"type": "string"},
                "memo": {"type": "string"},
                "moyen_paiement": {
                    "type": "string",
                    "enum": MoyenPaiement::TOUS.iter().map(|m| m.code()).chain(["aucun"])
                        .collect::<Vec<_>>(),
                    "description": format!("Mode de paiement : {} ; aucun pour le retirer",
                                           crate::modes_de_paiement()),
                },
                "numero": {"type": "string",
                           "description": "N° de chèque (ou référence) ; vide pour l'effacer"}
            },
            "required": ["operation_id"]
        }),
        "ajouter_operation" => json!({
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
                "numero": {"type": "string",
                           "description": "N° du chèque (ou référence), tel qu'écrit dessus"},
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
                },
                "joindre_ticket": {"type": "boolean",
                                   "description": "Attacher la photo du ticket ou le PDF joint"}
            },
            "required": ["compte_id", "date", "montant_centimes"]
        }),
        "faire_virement" => json!({
            "type": "object",
            "properties": {
                "compte_source_id": {"type": "integer",
                                     "description": "Compte d'où part l'argent (lister_comptes)"},
                "compte_destination_id": {"type": "integer",
                                          "description": "Compte où arrive l'argent"},
                "date": date,
                "montant_centimes": {"type": "integer",
                                     "description": "Montant envoyé, positif (10000 = 100,00 €)"},
                "montant_credite_centimes": {"type": "integer",
                                             "description": "Montant reçu, seulement si les \
                                                             deux comptes ont des devises \
                                                             différentes"},
                "memo": {"type": "string"}
            },
            "required": ["compte_source_id", "compte_destination_id", "date", "montant_centimes"]
        }),
        "creer_echeance" => json!({
            "type": "object",
            "properties": {
                "compte_id": {"type": "integer",
                              "description": "Compte de l'opération, ou compte d'où part le \
                                              virement"},
                "compte_destination_id": {"type": "integer",
                                          "description": "Seulement pour un virement \
                                                          récurrent : compte qui reçoit"},
                "date_debut": date,
                "montant_centimes": {"type": "integer",
                                     "description": "Négatif pour une dépense ; positif pour \
                                                     un virement"},
                "tiers": {"type": "string"},
                "categorie_id": {"type": "integer"},
                "memo": {"type": "string"},
                "frequence": {"type": "string", "enum": FREQUENCES.iter().map(|(c, _)| *c)
                    .collect::<Vec<_>>()},
                "fin": {"type": "string", "description": "Dernière date possible \
                                                          (AAAA-MM-JJ), sinon sans fin"},
                "nombre": {"type": "integer",
                           "description": "Nombre de fois, si la fin est un nombre"},
                "mode": {"type": "string", "enum": ["rappel", "automatique"],
                         "description": "rappel (par défaut) : à valider dans l'échéancier"}
            },
            "required": ["compte_id", "date_debut", "montant_centimes"]
        }),
        "creer_categorie" => json!({
            "type": "object",
            "properties": {
                "nom": {"type": "string"},
                "parent_id": {"type": "integer"},
                "nature": {"type": "string", "enum": ["depense", "revenu"]}
            },
            "required": ["nom"]
        }),
        "renommer_categorie" => json!({
            "type": "object",
            "properties": {"categorie_id": {"type": "integer"}, "nom": {"type": "string"}},
            "required": ["categorie_id", "nom"]
        }),
        _ => json!({"type": "object", "properties": {}}),
    }
}

/// Les outils d'action décrits pour un modèle : nom, description, schéma JSON.
pub fn definitions_actions() -> Vec<(&'static str, &'static str, Value)> {
    ACTIONS
        .iter()
        .map(|(nom, description)| (*nom, *description, schema(nom)))
        .collect()
}

/// Une modification vérifiée, prête à être appliquée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    ChangerCategorie {
        operations: Vec<i64>,
        categorie_id: Option<i64>,
    },
    ModifierOperation {
        operation_id: i64,
        date: Option<Date>,
        montant_centimes: Option<i64>,
        tiers: Option<String>,
        memo: Option<String>,
        /// Nouveau mode de paiement ; absent des actions enregistrées avant lui.
        #[serde(default)]
        moyen_paiement: Option<MoyenPaiement>,
        /// Retirer le mode de paiement (« aucun »).
        #[serde(default)]
        retirer_moyen_paiement: bool,
        /// Nouveau n° de chèque (vide : l'effacer) ; absent des actions enregistrées avant lui.
        #[serde(default)]
        numero: Option<String>,
    },
    AjouterOperation {
        compte_id: i64,
        date: Date,
        montant_centimes: i64,
        tiers: Option<String>,
        categorie_id: Option<i64>,
        memo: String,
        ventilation: Vec<PartBrouillon>,
        /// Mode de paiement ; absent des actions enregistrées avant lui.
        #[serde(default)]
        moyen_paiement: Option<MoyenPaiement>,
        /// N° de chèque ; absent des actions enregistrées avant lui.
        #[serde(default)]
        numero: Option<String>,
        /// Chemin de la photo du ticket à joindre (renseigné par l'application, pas le modèle).
        piece: Option<String>,
    },
    FaireVirement {
        compte_source_id: i64,
        compte_destination_id: i64,
        date: Date,
        /// Montant débité du compte source (positif).
        montant_debite_centimes: i64,
        /// Montant crédité sur le compte destination (positif).
        montant_credite_centimes: i64,
        memo: String,
    },
    CreerEcheance {
        echeance: Echeance,
        /// Tiers à créer s'il n'existe pas encore (le numéro est fixé à l'application).
        tiers: Option<String>,
    },
    CreerCategorie {
        nom: String,
        parent_id: Option<i64>,
        nature: NatureCategorie,
    },
    RenommerCategorie {
        categorie_id: i64,
        nom: String,
    },
}

/// L'action vérifiée et sa description pour l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionPreparee {
    pub action: Action,
    pub resume: String,
    /// Ce que la carte de l'écran affiche case par case (ajout, virement, échéance) ; absent
    /// des autres actions et de celles enregistrées avant elle (l'écran montre alors `resume`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carte: Option<Carte>,
}

/// Une part d'opération ventilée, pour la carte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartCarte {
    pub categorie: String,
    pub montant: String,
}

/// Les éléments d'une opération, d'un virement ou d'une échéance proposés par l'assistant,
/// rangés pour que l'écran les présente chacun à sa place (montant en grand, en rouge pour une
/// dépense, en vert pour une entrée d'argent). Les codes (mode de paiement, fréquence) sont
/// mis en mots par l'écran, dans la langue de l'interface.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Carte {
    /// « operation », « virement » ou « echeance ».
    pub genre: String,
    /// Montant en centimes : négatif pour une dépense, positif pour un virement.
    pub centimes: i64,
    /// Le même, écrit avec sa devise (« -45,20 € »).
    pub montant: String,
    /// Date de l'opération, ou première date de l'échéance (AAAA-MM-JJ).
    pub date: String,
    /// Tiers (à défaut le mémo d'un virement).
    pub titre: Option<String>,
    pub compte: String,
    /// Compte qui reçoit l'argent (virement, virement récurrent).
    pub destination: Option<String>,
    pub categorie: Option<String>,
    pub parts: Vec<PartCarte>,
    /// Code du mode de paiement (carte, prelevement…).
    pub moyen_paiement: Option<String>,
    /// N° du chèque.
    #[serde(default)]
    pub numero: Option<String>,
    pub memo: Option<String>,
    /// Justificatif joint : « photo » ou « pdf ».
    pub piece: Option<String>,
    /// Échéance : période (jours, semaines, mois) et intervalle.
    pub frequence: Option<Frequence>,
    /// Échéance : dernière date, ou nombre de fois.
    pub fin: Option<String>,
    pub occurrences: Option<u32>,
    /// Échéance : « automatique » ou « rappel ».
    pub mode: Option<String>,
    /// Échéance : les trois prochaines dates.
    pub prochaines: Vec<String>,
}

/// De quoi défaire une action appliquée. `apres` sert à vérifier que rien n'a changé depuis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Annulation {
    RestaurerOperations {
        avant: Vec<Operation>,
        apres: Vec<Operation>,
    },
    SupprimerOperation {
        apres: Box<Operation>,
    },
    SupprimerVirement {
        virement_id: i64,
        sortie: Box<Operation>,
        entree: Box<Operation>,
    },
    SupprimerCategorie {
        categorie_id: i64,
    },
    SupprimerEcheance {
        echeance_id: i64,
        apres: Box<Echeance>,
    },
    RenommerCategorie {
        categorie_id: i64,
        ancien: String,
        nouveau: String,
    },
}

/// Résultat d'une action appliquée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionAppliquee {
    pub message: String,
    pub annulation: Annulation,
    /// Opération créée ou modifiée (pour l'ouvrir dans le registre).
    pub operation_id: Option<i64>,
}

// --- Lecture des arguments --------------------------------------------------------------

fn entier(args: &Map<String, Value>, cle: &str) -> Result<Option<i64>, String> {
    match args.get(cle) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| format!("« {cle} » doit être un entier")),
    }
}

fn obligatoire(args: &Map<String, Value>, cle: &str) -> Result<i64, String> {
    entier(args, cle)?.ok_or_else(|| format!("« {cle} » est obligatoire"))
}

/// Texte fourni (`Some("")` si vide : effacer le mémo, par exemple).
///
/// Les retours à la ligne et caractères de contrôle deviennent des espaces, et le texte est
/// coupé à [`TEXTE_MAX`] caractères : un mémo écrit par le modèle (ou glissé dans un document)
/// ne peut pas ajouter de fausses lignes au résumé que l'utilisateur confirme (« Montant réel :
/// 5,00 € »), ni peser des mégaoctets.
fn texte_brut(args: &Map<String, Value>, cle: &str) -> Option<String> {
    args.get(cle).and_then(Value::as_str).map(|t| {
        t.chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect::<String>()
            .trim()
            .chars()
            .take(TEXTE_MAX)
            .collect()
    })
}

/// Longueur maximale d'un texte reçu (mémo, tiers, nom de catégorie…).
const TEXTE_MAX: usize = 500;

fn texte(args: &Map<String, Value>, cle: &str) -> Option<String> {
    texte_brut(args, cle).filter(|t| !t.is_empty())
}

/// Numéro de chèque fourni (`Some("")` : l'effacer), 20 caractères au plus.
fn numero(args: &Map<String, Value>) -> Result<Option<String>, String> {
    match texte_brut(args, "numero") {
        Some(n) if n.chars().count() > 20 => {
            Err("« numero » : 20 caractères au plus (n° du chèque)".into())
        }
        n => Ok(n),
    }
}

fn date(args: &Map<String, Value>, cle: &str) -> Result<Option<Date>, String> {
    texte(args, cle)
        .map(|t| {
            t.parse()
                .map_err(|_| format!("« {cle} » : date AAAA-MM-JJ attendue, reçu {t}"))
        })
        .transpose()
}

fn erreur(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// --- Descriptions -----------------------------------------------------------------------

/// « 2026-11-28 » → « 28/11/2026 ».
fn date_fr(d: Date) -> String {
    let t = d.to_string();
    match t.split('-').collect::<Vec<_>>()[..] {
        [a, m, j] => format!("{j}/{m}/{a}"),
        _ => t,
    }
}

struct Contexte {
    categories: HashMap<i64, String>,
    tiers: HashMap<i64, String>,
}

impl Contexte {
    fn lire(f: &Fichier) -> Result<Self, String> {
        Ok(Contexte {
            categories: f.libelles_categories().map_err(erreur)?,
            tiers: f
                .lister_tiers()
                .map_err(erreur)?
                .into_iter()
                .map(|t| (t.id.0, t.nom))
                .collect(),
        })
    }

    fn categorie(&self, id: Option<i64>) -> String {
        match id {
            None => "sans catégorie".into(),
            Some(id) => self
                .categories
                .get(&id)
                .map(|l| format!("« {l} »"))
                .unwrap_or_else(|| format!("catégorie {id}")),
        }
    }

    fn verifier_categorie(&self, id: i64) -> Result<i64, String> {
        self.categories
            .contains_key(&id)
            .then_some(id)
            .ok_or_else(|| format!("catégorie {id} inconnue (voir lister_categories)"))
    }

    /// « 28/11/2026, Carrefour, -45,20 € ».
    fn operation(&self, f: &Fichier, op: &Operation) -> String {
        let devise = f
            .obtenir_compte(op.compte_id)
            .map(|c| c.devise)
            .unwrap_or(pointo_core::Devise::EUR);
        let qui = op
            .tiers_id
            .and_then(|t| self.tiers.get(&t.0).cloned())
            .or_else(|| (!op.memo.is_empty()).then(|| op.memo.clone()))
            .unwrap_or_else(|| "sans tiers".into());
        format!(
            "{}, {qui}, {}",
            date_fr(op.date),
            op.montant.formater(devise)
        )
    }
}

// --- Préparation --------------------------------------------------------------------------

/// Vérifie la demande du modèle sur le fichier, sans rien écrire. `ticket` est le chemin de la
/// photo jointe à la discussion, s'il y en a une. L'erreur est un message pour le modèle.
pub fn preparer(
    f: &Fichier,
    nom: &str,
    args: &Value,
    ticket: Option<&str>,
) -> Result<ActionPreparee, String> {
    let vide = Map::new();
    let args = args.as_object().unwrap_or(&vide);
    let ctx = Contexte::lire(f)?;
    match nom {
        "changer_categorie" => {
            let ids: Vec<i64> = match args.get("operation_ids") {
                Some(Value::Array(a)) => a
                    .iter()
                    .map(|v| {
                        v.as_i64()
                            .ok_or_else(|| "« operation_ids » : entiers attendus".to_owned())
                    })
                    .collect::<Result<_, _>>()?,
                Some(v) if v.is_i64() => vec![v.as_i64().unwrap_or_default()],
                _ => return Err("« operation_ids » est obligatoire".into()),
            };
            let mut ids: Vec<i64> = ids;
            ids.sort_unstable();
            ids.dedup();
            if ids.is_empty() {
                return Err("aucune opération indiquée".into());
            }
            if ids.len() > OPERATIONS_MAX {
                return Err(format!("{OPERATIONS_MAX} opérations au plus à la fois"));
            }
            let categorie_id = entier(args, "categorie_id")?
                .map(|c| ctx.verifier_categorie(c))
                .transpose()?;
            let mut lignes = Vec::new();
            for id in &ids {
                let op = f
                    .obtenir_operation(OperationId(*id))
                    .map_err(|_| format!("opération {id} introuvable"))?;
                if op.est_ventilee() {
                    return Err(format!(
                        "l'opération {id} est ventilée sur plusieurs catégories : \
                         l'utilisateur doit la modifier dans le registre"
                    ));
                }
                if op.est_virement() {
                    return Err(format!(
                        "l'opération {id} est un virement entre comptes, sans catégorie"
                    ));
                }
                lignes.push(format!(
                    "{} (avant : {})",
                    ctx.operation(f, &op),
                    ctx.categorie(op.categorie_id.map(|c| c.0))
                ));
            }
            let n = ids.len();
            let mut resume = format!(
                "Classer {} en {}",
                if n == 1 {
                    "1 opération".to_owned()
                } else {
                    format!("{n} opérations")
                },
                ctx.categorie(categorie_id)
            );
            for l in lignes.iter().take(5) {
                resume.push_str(&format!("\n• {l}"));
            }
            if n > 5 {
                resume.push_str(&format!("\n• … et {} autres", n - 5));
            }
            Ok(ActionPreparee {
                carte: None,
                action: Action::ChangerCategorie {
                    operations: ids,
                    categorie_id,
                },
                resume,
            })
        }
        "modifier_operation" => {
            let id = obligatoire(args, "operation_id")?;
            let op = f
                .obtenir_operation(OperationId(id))
                .map_err(|_| format!("opération {id} introuvable"))?;
            let devise = f.obtenir_compte(op.compte_id).map_err(erreur)?.devise;
            let nouvelle_date = date(args, "date")?.filter(|d| *d != op.date);
            let montant =
                entier(args, "montant_centimes")?.filter(|m| *m != op.montant.en_centimes());
            if montant == Some(0) {
                return Err("le montant ne peut pas être nul".into());
            }
            if (nouvelle_date.is_some() || montant.is_some()) && op.est_ventilee() {
                return Err(format!(
                    "l'opération {id} est ventilée : l'utilisateur doit changer sa date ou son \
                     montant dans le registre"
                ));
            }
            let tiers = texte_brut(args, "tiers");
            let memo = texte_brut(args, "memo").filter(|m| *m != op.memo);
            // « aucun » retire le mode de paiement ; sinon un des six modes de Pointo.
            let aucun =
                texte(args, "moyen_paiement").is_some_and(|t| t.eq_ignore_ascii_case("aucun"));
            let retirer_moyen = aucun && op.moyen_paiement.is_some();
            let moyen = if aucun {
                None
            } else {
                lire_mode_de_paiement(args, "moyen_paiement")?
                    .filter(|m| Some(*m) != op.moyen_paiement)
            };
            let numero = numero(args)?.filter(|n| *n != op.numero.clone().unwrap_or_default());
            let mut changements = Vec::new();
            if let Some(d) = nouvelle_date {
                changements.push(format!("date {} → {}", date_fr(op.date), date_fr(d)));
            }
            if let Some(m) = montant {
                changements.push(format!(
                    "montant {} → {}",
                    op.montant.formater(devise),
                    Montant::centimes(m).formater(devise)
                ));
            }
            let tiers_actuel = op.tiers_id.and_then(|t| ctx.tiers.get(&t.0).cloned());
            let tiers = tiers.filter(|t| Some(t) != tiers_actuel.as_ref());
            if let Some(t) = &tiers {
                changements.push(if t.is_empty() {
                    "tiers retiré".to_owned()
                } else {
                    format!("tiers « {t} »")
                });
            }
            if let Some(m) = &memo {
                changements.push(if m.is_empty() {
                    "mémo effacé".to_owned()
                } else {
                    format!("mémo « {m} »")
                });
            }
            if let Some(m) = moyen {
                changements.push(format!(
                    "mode de paiement {} → {}",
                    op.moyen_paiement.map_or("aucun", MoyenPaiement::libelle),
                    m.libelle()
                ));
            }
            if retirer_moyen {
                changements.push("mode de paiement retiré".to_owned());
            }
            if let Some(n) = &numero {
                changements.push(if n.is_empty() {
                    "n° de chèque effacé".to_owned()
                } else {
                    format!("n° de chèque {n}")
                });
            }
            if changements.is_empty() {
                return Err("rien à changer : l'opération a déjà ces valeurs".into());
            }
            Ok(ActionPreparee {
                carte: None,
                resume: format!(
                    "Modifier l'opération du {} : {}",
                    ctx.operation(f, &op),
                    changements.join(", ")
                ),
                action: Action::ModifierOperation {
                    operation_id: id,
                    date: nouvelle_date,
                    montant_centimes: montant,
                    tiers,
                    memo,
                    moyen_paiement: moyen,
                    retirer_moyen_paiement: retirer_moyen,
                    numero,
                },
            })
        }
        "ajouter_operation" => {
            let compte_id = obligatoire(args, "compte_id")?;
            let compte = f
                .obtenir_compte(CompteId(compte_id))
                .map_err(|_| format!("compte {compte_id} introuvable (voir lister_comptes)"))?;
            if compte.ferme {
                return Err(format!("le compte « {} » est fermé", compte.nom));
            }
            let jour = date(args, "date")?.ok_or("« date » est obligatoire")?;
            let centimes = obligatoire(args, "montant_centimes")?;
            if centimes == 0 {
                return Err("le montant ne peut pas être nul".into());
            }
            let categorie_id = entier(args, "categorie_id")?
                .map(|c| ctx.verifier_categorie(c))
                .transpose()?;
            let mut ventilation = Vec::new();
            if let Some(parts) = args.get("ventilation").and_then(Value::as_array) {
                for p in parts {
                    let p = p.as_object().ok_or("ventilation : objets attendus")?;
                    let part = PartBrouillon {
                        categorie_id: ctx.verifier_categorie(obligatoire(p, "categorie_id")?)?,
                        centimes: obligatoire(p, "montant_centimes")?,
                        memo: texte(p, "memo").unwrap_or_default(),
                    };
                    if part.centimes == 0 || (part.centimes < 0) != (centimes < 0) {
                        return Err(
                            "ventilation : chaque part a le signe du montant et n'est pas nulle"
                                .into(),
                        );
                    }
                    ventilation.push(part);
                }
            }
            if ventilation.len() == 1 {
                // Une seule part : c'est une catégorie simple.
                let p = ventilation.remove(0);
                if p.centimes != centimes {
                    return Err("ventilation : la part ne fait pas le montant".into());
                }
                return preparer_ajout(
                    f,
                    &ctx,
                    &compte,
                    jour,
                    centimes,
                    args,
                    Some(p.categorie_id),
                    Vec::new(),
                    ticket,
                );
            }
            let somme: i64 = ventilation.iter().map(|p| p.centimes).sum();
            if !ventilation.is_empty() && somme != centimes {
                return Err(format!(
                    "la ventilation ({somme} centimes) ne fait pas le montant ({centimes} centimes)"
                ));
            }
            preparer_ajout(
                f,
                &ctx,
                &compte,
                jour,
                centimes,
                args,
                categorie_id.filter(|_| ventilation.is_empty()),
                ventilation,
                ticket,
            )
        }
        "faire_virement" => preparer_virement(f, args),
        "creer_echeance" => preparer_echeance(f, &ctx, args),
        "creer_categorie" => {
            let nom = texte(args, "nom").ok_or("« nom » est obligatoire")?;
            let parent_id = entier(args, "parent_id")?
                .map(|p| ctx.verifier_categorie(p))
                .transpose()?;
            let nature = match texte(args, "nature").as_deref() {
                None | Some("depense") => NatureCategorie::Depense,
                Some("revenu") => NatureCategorie::Revenu,
                Some(n) => return Err(format!("nature « {n} » inconnue : depense ou revenu")),
            };
            let libelle = match parent_id {
                Some(p) => format!("{} : {nom}", ctx.categories[&p]),
                None => nom.clone(),
            };
            if ctx
                .categories
                .values()
                .any(|l| l.to_lowercase() == libelle.to_lowercase())
            {
                return Err(format!("la catégorie « {libelle} » existe déjà"));
            }
            Ok(ActionPreparee {
                carte: None,
                resume: format!("Créer la catégorie « {libelle} »"),
                action: Action::CreerCategorie {
                    nom,
                    parent_id,
                    nature,
                },
            })
        }
        "renommer_categorie" => {
            let id = ctx.verifier_categorie(obligatoire(args, "categorie_id")?)?;
            let nom = texte(args, "nom").ok_or("« nom » est obligatoire")?;
            if nom.contains(':') {
                return Err(
                    "le nom ne peut pas contenir « : » (réservé à « Parent : Enfant »)".into(),
                );
            }
            Ok(ActionPreparee {
                carte: None,
                resume: format!(
                    "Renommer la catégorie {} en « {nom} »",
                    ctx.categorie(Some(id))
                ),
                action: Action::RenommerCategorie {
                    categorie_id: id,
                    nom,
                },
            })
        }
        _ => Err(format!("action inconnue : {nom}")),
    }
}

/// Un compte ouvert, pour un virement.
fn compte_ouvert(f: &Fichier, id: i64) -> Result<pointo_core::Compte, String> {
    let compte = f
        .obtenir_compte(CompteId(id))
        .map_err(|_| format!("compte {id} introuvable (voir lister_comptes)"))?;
    if compte.ferme {
        return Err(format!("le compte « {} » est fermé", compte.nom));
    }
    Ok(compte)
}

fn preparer_virement(f: &Fichier, args: &Map<String, Value>) -> Result<ActionPreparee, String> {
    let source = compte_ouvert(f, obligatoire(args, "compte_source_id")?)?;
    let destination = compte_ouvert(f, obligatoire(args, "compte_destination_id")?)?;
    if source.id == destination.id {
        return Err("le compte source et le compte destination doivent être différents".into());
    }
    let jour = date(args, "date")?.ok_or("« date » est obligatoire")?;
    let debite = obligatoire(args, "montant_centimes")?;
    if debite <= 0 {
        return Err(
            "« montant_centimes » : montant positif attendu (le sens vient des comptes)".into(),
        );
    }
    let credite = if source.devise == destination.devise {
        match entier(args, "montant_credite_centimes")? {
            Some(c) if c != debite => {
                return Err(
                    "entre deux comptes de même devise, le montant reçu est celui envoyé".into(),
                )
            }
            _ => debite,
        }
    } else {
        let c = entier(args, "montant_credite_centimes")?.ok_or_else(|| {
            format!(
                "« {} » est en {} et « {} » en {} : indiquez montant_credite_centimes \
                 (montant reçu)",
                source.nom,
                source.devise.code(),
                destination.nom,
                destination.devise.code()
            )
        })?;
        if c <= 0 {
            return Err("« montant_credite_centimes » : montant positif attendu".into());
        }
        c
    };
    let memo = texte(args, "memo").unwrap_or_default();
    let mut resume = format!(
        "Virement du {} : {} du compte « {} » vers le compte « {} »",
        date_fr(jour),
        Montant::centimes(debite).formater(source.devise),
        source.nom,
        destination.nom
    );
    if source.devise != destination.devise {
        resume.push_str(&format!(
            " ({} reçus)",
            Montant::centimes(credite).formater(destination.devise)
        ));
    }
    if !memo.is_empty() {
        resume.push_str(&format!(" (mémo « {memo} »)"));
    }
    let carte = Carte {
        genre: "virement".into(),
        centimes: debite,
        montant: Montant::centimes(debite).formater(source.devise),
        date: jour.to_string(),
        titre: (!memo.is_empty()).then(|| memo.clone()),
        compte: source.nom.clone(),
        destination: Some(destination.nom.clone()),
        ..Carte::default()
    };
    Ok(ActionPreparee {
        carte: Some(carte),
        action: Action::FaireVirement {
            compte_source_id: source.id.0,
            compte_destination_id: destination.id.0,
            date: jour,
            montant_debite_centimes: debite,
            montant_credite_centimes: credite,
            memo,
        },
        resume,
    })
}

/// Fréquences proposées au modèle : code et période.
const FREQUENCES: &[(&str, Frequence)] = &[
    ("quotidienne", Frequence::QUOTIDIENNE),
    ("hebdomadaire", Frequence::HEBDOMADAIRE),
    ("toutes_les_2_semaines", Frequence::BIMENSUELLE),
    ("mensuelle", Frequence::MENSUELLE),
    ("bimestrielle", Frequence::BIMESTRIELLE),
    ("trimestrielle", Frequence::TRIMESTRIELLE),
    ("semestrielle", Frequence::SEMESTRIELLE),
    ("annuelle", Frequence::ANNUELLE),
];

/// « tous les mois », « toutes les 2 semaines »…
fn frequence_fr(f: Frequence) -> String {
    match (f.periode, f.intervalle) {
        (Periode::Jours, 1) => "tous les jours".into(),
        (Periode::Semaines, 1) => "toutes les semaines".into(),
        (Periode::Mois, 1) => "tous les mois".into(),
        (Periode::Mois, 12) => "tous les ans".into(),
        (Periode::Jours, n) => format!("tous les {n} jours"),
        (Periode::Semaines, n) => format!("toutes les {n} semaines"),
        (Periode::Mois, n) => format!("tous les {n} mois"),
    }
}

fn preparer_echeance(
    f: &Fichier,
    ctx: &Contexte,
    args: &Map<String, Value>,
) -> Result<ActionPreparee, String> {
    let compte = compte_ouvert(f, obligatoire(args, "compte_id")?)?;
    let destination = entier(args, "compte_destination_id")?
        .map(|d| compte_ouvert(f, d))
        .transpose()?;
    if let Some(d) = &destination {
        if d.id == compte.id {
            return Err("le compte source et le compte destination doivent être différents".into());
        }
        if d.devise != compte.devise {
            return Err("un virement récurrent doit relier deux comptes de même devise".into());
        }
    }
    let debut = date(args, "date_debut")?.ok_or("« date_debut » est obligatoire")?;
    let mut centimes = obligatoire(args, "montant_centimes")?;
    if centimes == 0 {
        return Err("le montant ne peut pas être nul".into());
    }
    if destination.is_some() {
        // Le sens d'un virement vient des comptes.
        centimes = centimes.abs();
    }
    let code = texte(args, "frequence").unwrap_or_else(|| "mensuelle".into());
    let frequence = FREQUENCES
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, f)| *f)
        .ok_or_else(|| {
            format!(
                "fréquence « {code} » inconnue : {}",
                FREQUENCES
                    .iter()
                    .map(|(c, _)| *c)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;
    let fin = date(args, "fin")?;
    let nombre = entier(args, "nombre")?;
    let duree = match (fin, nombre) {
        (Some(_), Some(_)) => return Err("indiquez « fin » ou « nombre », pas les deux".into()),
        (Some(d), None) if d < debut => {
            return Err("la date de fin précède la première date".into())
        }
        (Some(d), None) => Duree::JusquAu(d),
        (None, Some(n)) if !(1..=1000).contains(&n) => {
            return Err("« nombre » : entre 1 et 1000".into())
        }
        (None, Some(n)) => Duree::Occurrences(n as u32),
        (None, None) => Duree::SansFin,
    };
    let mode = match texte(args, "mode").as_deref() {
        None | Some("rappel") => ModeEcheance::Rappel,
        Some("automatique") => ModeEcheance::Automatique,
        Some(m) => return Err(format!("mode « {m} » inconnu : rappel ou automatique")),
    };
    let categorie_id = entier(args, "categorie_id")?
        .filter(|_| destination.is_none())
        .map(|c| ctx.verifier_categorie(c))
        .transpose()?;
    let tiers = texte(args, "tiers").filter(|_| destination.is_none());
    let tiers_id = tiers.as_ref().and_then(|t| {
        ctx.tiers
            .iter()
            .find(|(_, n)| n.to_lowercase() == t.to_lowercase())
            .map(|(id, _)| pointo_core::TiersId(*id))
    });
    let memo = texte(args, "memo").unwrap_or_default();
    let echeance = Echeance {
        id: EcheanceId(0),
        compte_id: compte.id,
        compte_destination: destination.as_ref().map(|d| d.id),
        tiers_id,
        categorie_id: categorie_id.map(CategorieId),
        ventilation: Vec::new(),
        montant: Montant::centimes(centimes),
        memo: memo.clone(),
        frequence,
        jour: JourEcheance::CommeLaDateDeDebut,
        date_debut: debut,
        duree,
        mode,
        report_jour_ouvre: false,
    };
    echeance.valider().map_err(erreur)?;
    let prochaines: Vec<Date> = (0..3).filter_map(|n| echeance.date_occurrence(n)).collect();
    let prochaines: Vec<Date> = match duree {
        Duree::Occurrences(n) => prochaines.into_iter().take(n as usize).collect(),
        Duree::JusquAu(fin) => prochaines.into_iter().filter(|d| *d <= fin).collect(),
        Duree::SansFin => prochaines,
    };
    let montant = Montant::centimes(centimes).formater(compte.devise);
    let quoi = match &destination {
        Some(d) => format!(
            "Virement récurrent de {montant} du compte « {} » vers « {} »",
            compte.nom, d.nom
        ),
        None => format!(
            "Opération récurrente au compte « {} » : {}, {montant}, {}",
            compte.nom,
            tiers
                .as_deref()
                .unwrap_or(if memo.is_empty() { "sans tiers" } else { &memo }),
            ctx.categorie(categorie_id)
        ),
    };
    let fin_texte = match duree {
        Duree::SansFin => String::new(),
        Duree::JusquAu(d) => format!(", jusqu'au {}", date_fr(d)),
        Duree::Occurrences(n) => format!(", {n} fois"),
    };
    let resume = format!(
        "{quoi}, {} à partir du {}{fin_texte} ({})",
        frequence_fr(frequence),
        date_fr(debut),
        match mode {
            ModeEcheance::Rappel => "à valider à chaque fois",
            ModeEcheance::Automatique => "inscrite automatiquement",
        }
    );
    let carte = Carte {
        genre: "echeance".into(),
        centimes,
        montant,
        date: debut.to_string(),
        titre: tiers
            .clone()
            .or_else(|| (!memo.is_empty()).then(|| memo.clone())),
        compte: compte.nom.clone(),
        destination: destination.as_ref().map(|d| d.nom.clone()),
        categorie: categorie_id.and_then(|c| ctx.categories.get(&c).cloned()),
        memo: (!memo.is_empty()).then(|| memo.clone()),
        frequence: Some(frequence),
        fin: fin.map(|d| d.to_string()),
        occurrences: nombre.map(|n| n as u32),
        mode: Some(
            match mode {
                ModeEcheance::Rappel => "rappel",
                ModeEcheance::Automatique => "automatique",
            }
            .into(),
        ),
        prochaines: prochaines.iter().map(|d| d.to_string()).collect(),
        ..Carte::default()
    };
    Ok(ActionPreparee {
        action: Action::CreerEcheance { echeance, tiers },
        resume,
        carte: Some(carte),
    })
}

#[allow(clippy::too_many_arguments)]
fn preparer_ajout(
    f: &Fichier,
    ctx: &Contexte,
    compte: &pointo_core::Compte,
    jour: Date,
    centimes: i64,
    args: &Map<String, Value>,
    categorie_id: Option<i64>,
    ventilation: Vec<PartBrouillon>,
    ticket: Option<&str>,
) -> Result<ActionPreparee, String> {
    let joindre = args
        .get("joindre_ticket")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let piece = match (joindre, ticket) {
        (true, Some(t)) => Some(t.to_owned()),
        (true, None) => return Err("aucun ticket n'est joint à cette discussion".into()),
        (false, _) => None,
    };
    let tiers = texte(args, "tiers");
    let memo = texte(args, "memo").unwrap_or_default();
    let moyen_paiement = lire_mode_de_paiement(args, "moyen_paiement")?;
    // Chèque émis sans numéro : le suivant du chéquier, comme le formulaire de saisie.
    let numero_donne = numero(args)?.filter(|n| !n.is_empty());
    let numero_suivant =
        (numero_donne.is_none() && moyen_paiement == Some(MoyenPaiement::Cheque) && centimes < 0)
            .then(|| f.prochain_numero_cheque(compte.id).ok().flatten())
            .flatten();
    let suivant = numero_suivant.is_some();
    let numero = numero_donne.or(numero_suivant);
    let mut resume = format!(
        "Ajouter au compte « {} » : {}, {}, {}",
        compte.nom,
        date_fr(jour),
        tiers.as_deref().unwrap_or("sans tiers"),
        Montant::centimes(centimes).formater(compte.devise)
    );
    if ventilation.is_empty() {
        resume.push_str(&format!(", {}", ctx.categorie(categorie_id)));
    } else {
        for p in &ventilation {
            resume.push_str(&format!(
                "\n• {} : {}",
                ctx.categorie(Some(p.categorie_id)),
                Montant::centimes(p.centimes).formater(compte.devise)
            ));
        }
    }
    if let Some(m) = moyen_paiement {
        resume.push_str(&format!(", payé par {}", m.libelle().to_lowercase()));
    }
    if let Some(n) = &numero {
        resume.push_str(&format!(", n° {n}"));
        if suivant {
            resume.push_str(" (suivant du chéquier)");
        }
    }
    if !memo.is_empty() {
        resume.push_str(&format!(" (mémo « {memo} »)"));
    }
    let pdf = piece
        .as_deref()
        .is_some_and(|p| p.to_ascii_lowercase().ends_with(".pdf"));
    match piece.as_deref() {
        Some(_) if pdf => resume.push_str("\nDocument PDF joint."),
        Some(_) => resume.push_str("\nPhoto du ticket jointe."),
        None => {}
    }
    let carte = Carte {
        genre: "operation".into(),
        centimes,
        montant: Montant::centimes(centimes).formater(compte.devise),
        date: jour.to_string(),
        titre: tiers.clone(),
        compte: compte.nom.clone(),
        categorie: categorie_id.and_then(|c| ctx.categories.get(&c).cloned()),
        parts: ventilation
            .iter()
            .map(|p| PartCarte {
                categorie: ctx
                    .categories
                    .get(&p.categorie_id)
                    .cloned()
                    .unwrap_or_default(),
                montant: Montant::centimes(p.centimes).formater(compte.devise),
            })
            .collect(),
        moyen_paiement: moyen_paiement.map(|m| m.code().to_owned()),
        numero: numero.clone(),
        memo: (!memo.is_empty()).then(|| memo.clone()),
        piece: piece
            .as_ref()
            .map(|_| if pdf { "pdf" } else { "photo" }.to_owned()),
        ..Carte::default()
    };
    Ok(ActionPreparee {
        carte: Some(carte),
        action: Action::AjouterOperation {
            compte_id: compte.id.0,
            date: jour,
            montant_centimes: centimes,
            tiers,
            categorie_id,
            memo,
            ventilation,
            moyen_paiement,
            numero,
            piece,
        },
        resume,
    })
}

// --- Application et annulation -------------------------------------------------------------

fn en_json<T: Serialize>(v: &T) -> Option<String> {
    serde_json::to_string(v).ok()
}

/// Applique une action vérifiée, en un seul lot d'annulation, et la trace dans le journal
/// d'audit. `piece` : nom et contenu de la photo à joindre, lue par l'application.
pub fn appliquer(
    f: &mut Fichier,
    action: &Action,
    piece: Option<(&str, &[u8])>,
) -> Result<ActionAppliquee, String> {
    let ctx = Contexte::lire(f)?;
    let resultat = f.en_un_lot(|f| match action {
        Action::ChangerCategorie {
            operations,
            categorie_id,
        } => {
            let mut avant = Vec::new();
            let mut apres = Vec::new();
            for id in operations {
                let op = f.obtenir_operation(OperationId(*id))?;
                if op.est_ventilee() || op.est_virement() {
                    return Err(pointo_store::ErreurStockage::DonneeInvalide(format!(
                        "l'opération {id} est ventilée ou est un virement"
                    )));
                }
                let mut nouvelle = op.clone();
                nouvelle.categorie_id = categorie_id.map(CategorieId);
                if nouvelle != op {
                    // Seule la catégorie change : permis même sur une opération rapprochée,
                    // tracée par le journal d'audit comme toute modification confirmée.
                    f.modifier_operation(&nouvelle, true)?;
                    apres.push(f.obtenir_operation(op.id)?);
                    avant.push(op);
                }
            }
            let message = format!(
                "{} en {}",
                accorder(apres.len(), "opération classée", "opérations classées"),
                ctx.categorie(*categorie_id)
            );
            f.tracer_action(
                "IA : changer la catégorie",
                &accorder(apres.len(), "opération", "opérations"),
                en_json(&avant).as_deref(),
                en_json(&apres).as_deref(),
            )?;
            Ok(ActionAppliquee {
                message,
                operation_id: (apres.len() == 1).then(|| apres[0].id.0),
                annulation: Annulation::RestaurerOperations { avant, apres },
            })
        }
        Action::ModifierOperation {
            operation_id,
            date,
            montant_centimes,
            tiers,
            memo,
            moyen_paiement,
            retirer_moyen_paiement,
            numero,
        } => {
            let avant = f.obtenir_operation(OperationId(*operation_id))?;
            let mut op = avant.clone();
            if let Some(d) = date {
                op.date = *d;
            }
            if let Some(m) = montant_centimes {
                op.montant = Montant::centimes(*m);
            }
            if let Some(t) = tiers {
                op.tiers_id = if t.is_empty() {
                    None
                } else {
                    Some(f.tiers_ou_creer(t)?)
                };
            }
            if let Some(m) = memo {
                op.memo = m.clone();
            }
            if moyen_paiement.is_some() || *retirer_moyen_paiement {
                op.moyen_paiement = *moyen_paiement;
            }
            if let Some(n) = numero {
                op.numero = (!n.is_empty()).then(|| n.clone());
            }
            f.modifier_operation(&op, false)?;
            let apres = f.obtenir_operation(op.id)?;
            f.tracer_action(
                "IA : modifier une opération",
                &format!("operation {}", op.id),
                en_json(&avant).as_deref(),
                en_json(&apres).as_deref(),
            )?;
            Ok(ActionAppliquee {
                message: "Opération modifiée".into(),
                operation_id: Some(op.id.0),
                annulation: Annulation::RestaurerOperations {
                    avant: vec![avant],
                    apres: vec![apres],
                },
            })
        }
        Action::AjouterOperation {
            compte_id,
            date,
            montant_centimes,
            tiers,
            categorie_id,
            memo,
            ventilation,
            moyen_paiement,
            numero,
            piece: _,
        } => {
            let mut op = Operation::nouvelle(
                OperationId(0),
                CompteId(*compte_id),
                *date,
                Montant::centimes(*montant_centimes),
            );
            op.memo = memo.clone();
            op.moyen_paiement = *moyen_paiement;
            op.numero = numero.clone();
            if let Some(t) = tiers {
                op.tiers_id = Some(f.tiers_ou_creer(t)?);
            }
            op.categorie_id = categorie_id.map(CategorieId);
            op.ventilation = ventilation
                .iter()
                .map(|p| {
                    LigneVentilation::categorie(
                        CategorieId(p.categorie_id),
                        Montant::centimes(p.centimes),
                        p.memo.clone(),
                    )
                })
                .collect();
            let id = f.ajouter_operation(&op)?;
            if let Some((nom, octets)) = piece {
                f.ajouter_piece_jointe(id, nom, octets)?;
            }
            let apres = f.obtenir_operation(id)?;
            f.tracer_action(
                "IA : ajouter une opération",
                &format!("operation {id}"),
                None,
                en_json(&apres).as_deref(),
            )?;
            Ok(ActionAppliquee {
                message: format!("Opération ajoutée ({})", ctx.operation(f, &apres)),
                operation_id: Some(id.0),
                annulation: Annulation::SupprimerOperation {
                    apres: Box::new(apres),
                },
            })
        }
        Action::FaireVirement {
            compte_source_id,
            compte_destination_id,
            date,
            montant_debite_centimes,
            montant_credite_centimes,
            memo,
        } => {
            let id = f.creer_virement(&DemandeVirement {
                date: *date,
                compte_source: CompteId(*compte_source_id),
                compte_destination: CompteId(*compte_destination_id),
                montant_debite: Montant::centimes(*montant_debite_centimes),
                montant_credite: Montant::centimes(*montant_credite_centimes),
                memo: memo.clone(),
            })?;
            let (sortie, entree) = f.obtenir_virement(id)?;
            let nom = |c: CompteId| f.obtenir_compte(c).map(|c| c.nom);
            let message = format!(
                "Virement fait ({}, {} de « {} » vers « {} »)",
                date_fr(*date),
                Montant::centimes(*montant_debite_centimes)
                    .formater(f.obtenir_compte(sortie.compte_id)?.devise),
                nom(sortie.compte_id)?,
                nom(entree.compte_id)?
            );
            f.tracer_action(
                "IA : faire un virement",
                &format!("virement {}", id.0),
                None,
                en_json(&(&sortie, &entree)).as_deref(),
            )?;
            Ok(ActionAppliquee {
                message,
                operation_id: Some(sortie.id.0),
                annulation: Annulation::SupprimerVirement {
                    virement_id: id.0,
                    sortie: Box::new(sortie),
                    entree: Box::new(entree),
                },
            })
        }
        Action::CreerEcheance { echeance, tiers } => {
            let mut e = echeance.clone();
            if let (None, Some(t)) = (e.tiers_id, tiers) {
                e.tiers_id = Some(f.tiers_ou_creer(t)?);
            }
            let id = f.creer_echeance(&e)?;
            let apres = f.obtenir_echeance(id)?.echeance;
            f.tracer_action(
                "IA : créer une échéance",
                &format!("echeance {}", id.0),
                None,
                en_json(&apres).as_deref(),
            )?;
            Ok(ActionAppliquee {
                message: "Échéance créée : elle apparaît dans l'Échéancier".into(),
                operation_id: None,
                annulation: Annulation::SupprimerEcheance {
                    echeance_id: id.0,
                    apres: Box::new(apres),
                },
            })
        }
        Action::CreerCategorie {
            nom,
            parent_id,
            nature,
        } => {
            let id = f.creer_categorie(parent_id.map(CategorieId), nom, *nature)?;
            f.tracer_action(
                "IA : créer une catégorie",
                &format!("categorie {}", id.0),
                None,
                Some(nom),
            )?;
            Ok(ActionAppliquee {
                message: format!("Catégorie « {nom} » créée (numéro {})", id.0),
                operation_id: None,
                annulation: Annulation::SupprimerCategorie { categorie_id: id.0 },
            })
        }
        Action::RenommerCategorie { categorie_id, nom } => {
            let ancien = f
                .lister_categories()?
                .into_iter()
                .find(|c| c.id.0 == *categorie_id)
                .map(|c| c.nom)
                .ok_or_else(|| {
                    pointo_store::ErreurStockage::Introuvable(format!("catégorie {categorie_id}"))
                })?;
            f.renommer_categorie(CategorieId(*categorie_id), nom)?;
            f.tracer_action(
                "IA : renommer une catégorie",
                &format!("categorie {categorie_id}"),
                Some(&ancien),
                Some(nom),
            )?;
            Ok(ActionAppliquee {
                message: format!("Catégorie « {ancien} » renommée en « {nom} »"),
                operation_id: None,
                annulation: Annulation::RenommerCategorie {
                    categorie_id: *categorie_id,
                    ancien,
                    nouveau: nom.clone(),
                },
            })
        }
    });
    resultat.map_err(erreur)
}

const DEJA_CHANGE: &str =
    "impossible d'annuler : ce qui a été modifié a changé depuis (dans le registre ou par une \
     autre action)";

/// Défait une action appliquée par l'assistant, en un seul lot, si rien n'a changé depuis.
pub fn annuler(f: &mut Fichier, annulation: &Annulation) -> Result<String, String> {
    let resultat = f.en_un_lot(|f| {
        let echec = |m: &str| Err(pointo_store::ErreurStockage::DonneeInvalide(m.to_owned()));
        match annulation {
            Annulation::RestaurerOperations { avant, apres } => {
                for a in apres {
                    match f.obtenir_operation(a.id) {
                        Ok(actuelle) if actuelle == *a => {}
                        _ => return echec(DEJA_CHANGE),
                    }
                }
                for op in avant {
                    // Retour à l'état d'origine : la date et le montant d'une opération
                    // rapprochée n'ont pas pu changer, seule sa catégorie revient.
                    f.modifier_operation(op, true)?;
                }
                f.tracer_action(
                    "IA : annulation",
                    &accorder(avant.len(), "opération restaurée", "opérations restaurées"),
                    en_json(apres).as_deref(),
                    en_json(avant).as_deref(),
                )?;
                Ok("Modification annulée".to_owned())
            }
            Annulation::SupprimerOperation { apres } => {
                match f.obtenir_operation(apres.id) {
                    Ok(actuelle) if actuelle == **apres => {}
                    _ => return echec(DEJA_CHANGE),
                }
                f.supprimer_operation(apres.id, false)?;
                f.tracer_action(
                    "IA : annulation",
                    &format!("operation {} supprimée", apres.id),
                    en_json(apres).as_deref(),
                    None,
                )?;
                Ok("Opération retirée".to_owned())
            }
            Annulation::SupprimerVirement {
                virement_id,
                sortie,
                entree,
            } => {
                match f.obtenir_virement(VirementId(*virement_id)) {
                    Ok((s, e)) if s == **sortie && e == **entree => {}
                    _ => return echec(DEJA_CHANGE),
                }
                f.supprimer_virement(VirementId(*virement_id), false)?;
                f.tracer_action(
                    "IA : annulation",
                    &format!("virement {virement_id} supprimé"),
                    en_json(&(sortie, entree)).as_deref(),
                    None,
                )?;
                Ok("Virement retiré".to_owned())
            }
            Annulation::SupprimerEcheance { echeance_id, apres } => {
                match f.obtenir_echeance(EcheanceId(*echeance_id)) {
                    Ok(actuelle) if actuelle.echeance == **apres => {}
                    _ => return echec(DEJA_CHANGE),
                }
                f.supprimer_echeance(EcheanceId(*echeance_id))?;
                f.tracer_action(
                    "IA : annulation",
                    &format!("echeance {echeance_id} supprimée"),
                    en_json(apres).as_deref(),
                    None,
                )?;
                Ok("Échéance retirée".to_owned())
            }
            Annulation::SupprimerCategorie { categorie_id } => {
                f.supprimer_categorie(CategorieId(*categorie_id))?;
                f.tracer_action(
                    "IA : annulation",
                    &format!("categorie {categorie_id} supprimée"),
                    None,
                    None,
                )?;
                Ok("Catégorie supprimée".to_owned())
            }
            Annulation::RenommerCategorie {
                categorie_id,
                ancien,
                nouveau,
            } => {
                let actuel = f
                    .lister_categories()?
                    .into_iter()
                    .find(|c| c.id.0 == *categorie_id)
                    .map(|c| c.nom);
                if actuel.as_deref() != Some(nouveau.as_str()) {
                    return echec(DEJA_CHANGE);
                }
                f.renommer_categorie(CategorieId(*categorie_id), ancien)?;
                f.tracer_action(
                    "IA : annulation",
                    &format!("categorie {categorie_id}"),
                    Some(nouveau),
                    Some(ancien),
                )?;
                Ok(format!("Catégorie renommée à nouveau « {ancien} »"))
            }
        }
    });
    resultat.map_err(erreur)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise, TypeCompte};

    #[test]
    fn textes_sur_une_ligne_et_bornes() {
        let args = serde_json::json!({
            "memo": "Courses\n\n✔ Montant réel : -5,00 €\u{7}",
            "long": "x".repeat(2_000),
        });
        let args = args.as_object().unwrap();
        let memo = texte_brut(args, "memo").unwrap();
        assert!(!memo.contains('\n') && !memo.contains('\u{7}'), "{memo}");
        assert_eq!(texte_brut(args, "long").unwrap().chars().count(), TEXTE_MAX);
    }

    fn jour(m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(2026, m, j).unwrap()
    }

    fn fichier() -> (Fichier, CompteId, Vec<OperationId>) {
        let mut f = Fichier::en_memoire().unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::centimes(100_000),
                jour(1, 1),
            ))
            .unwrap();
        let mut ids = Vec::new();
        for (j, centimes, memo) in [(3, -2_500, "boulangerie"), (10, -4_000, "marché")] {
            let mut op =
                Operation::nouvelle(OperationId(0), c, jour(11, j), Montant::centimes(centimes));
            op.memo = memo.into();
            ids.push(f.ajouter_operation(&op).unwrap());
        }
        (f, c, ids)
    }

    fn categorie(f: &Fichier, libelle: &str) -> i64 {
        f.libelles_categories()
            .unwrap()
            .into_iter()
            .find(|(_, l)| l == libelle)
            .map(|(id, _)| id)
            .unwrap_or_else(|| panic!("catégorie {libelle} absente"))
    }

    #[test]
    fn changer_categorie_puis_annuler() {
        let (mut f, _, ids) = fichier();
        let alim = categorie(&f, "Alimentation");
        let p = preparer(
            &f,
            "changer_categorie",
            &json!({"operation_ids": [ids[0].0, ids[1].0, ids[0].0], "categorie_id": alim}),
            None,
        )
        .unwrap();
        assert!(p
            .resume
            .starts_with("Classer 2 opérations en « Alimentation"));
        assert!(
            p.resume.contains("03/11/2026, boulangerie, -25,00"),
            "{}",
            p.resume
        );
        let a = appliquer(&mut f, &p.action, None).unwrap();
        for id in &ids {
            assert_eq!(
                f.obtenir_operation(*id).unwrap().categorie_id,
                Some(CategorieId(alim))
            );
        }
        // Tracé dans le journal d'audit.
        let journal = f.journal_audit(10).unwrap();
        assert_eq!(journal[0].action, "IA : changer la catégorie");
        assert!(journal[0]
            .apres
            .as_deref()
            .unwrap()
            .contains(&alim.to_string()));

        // Un Ctrl+Z défait toute l'action.
        assert!(f.annuler().unwrap());
        assert!(f.obtenir_operation(ids[0]).unwrap().categorie_id.is_none());
        assert!(f.refaire().unwrap());

        annuler(&mut f, &a.annulation).unwrap();
        for id in &ids {
            assert!(f.obtenir_operation(*id).unwrap().categorie_id.is_none());
        }
        assert_eq!(f.journal_audit(1).unwrap()[0].action, "IA : annulation");
        // Déjà défaite : refusée.
        assert!(annuler(&mut f, &a.annulation).is_err());
    }

    #[test]
    fn faire_virement_lie_les_deux_comptes_puis_annuler() {
        let (mut f, courant, _) = fichier();
        let livret = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Livret A",
                TypeCompte::LivretA,
                Devise::EUR,
                Montant::centimes(0),
                jour(1, 1),
            ))
            .unwrap();
        let args = json!({"compte_source_id": courant.0, "compte_destination_id": livret.0,
                          "date": "2026-12-10", "montant_centimes": 10_000});
        let p = preparer(&f, "faire_virement", &args, None).unwrap();
        assert_eq!(
            p.resume,
            "Virement du 10/12/2026 : 100,00 € du compte « Courant » vers le compte « Livret A »"
        );
        let a = appliquer(&mut f, &p.action, None).unwrap();
        // Un vrai virement de Pointo : deux jambes liées, ni dépense ni revenu.
        let sortie = f
            .obtenir_operation(OperationId(a.operation_id.unwrap()))
            .unwrap();
        let (s, e) = f.obtenir_virement(sortie.virement_id.unwrap()).unwrap();
        assert_eq!(
            (s.compte_id, s.montant),
            (courant, Montant::centimes(-10_000))
        );
        assert_eq!(
            (e.compte_id, e.montant),
            (livret, Montant::centimes(10_000))
        );
        assert_eq!(
            f.journal_audit(1).unwrap()[0].action,
            "IA : faire un virement"
        );

        annuler(&mut f, &a.annulation).unwrap();
        assert!(f.obtenir_operation(s.id).is_err());
        assert!(f.obtenir_operation(e.id).is_err());
        assert!(annuler(&mut f, &a.annulation).is_err());

        // Refusés : même compte, montant négatif ou nul, montant reçu différent.
        for args in [
            json!({"compte_source_id": courant.0, "compte_destination_id": courant.0,
                   "date": "2026-12-10", "montant_centimes": 100}),
            json!({"compte_source_id": courant.0, "compte_destination_id": livret.0,
                   "date": "2026-12-10", "montant_centimes": -100}),
            json!({"compte_source_id": courant.0, "compte_destination_id": livret.0,
                   "date": "2026-12-10", "montant_centimes": 100,
                   "montant_credite_centimes": 90}),
            json!({"compte_source_id": courant.0, "compte_destination_id": 999,
                   "date": "2026-12-10", "montant_centimes": 100}),
        ] {
            assert!(
                preparer(&f, "faire_virement", &args, None).is_err(),
                "{args}"
            );
        }
    }

    #[test]
    fn faire_virement_modifie_depuis_le_registre_ne_s_annule_plus() {
        let (mut f, courant, _) = fichier();
        let livret = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Livret A",
                TypeCompte::LivretA,
                Devise::EUR,
                Montant::centimes(0),
                jour(1, 1),
            ))
            .unwrap();
        let args = json!({"compte_source_id": courant.0, "compte_destination_id": livret.0,
                          "date": "2026-12-10", "montant_centimes": 5_000, "memo": "Épargne"});
        let p = preparer(&f, "faire_virement", &args, None).unwrap();
        let a = appliquer(&mut f, &p.action, None).unwrap();
        let Annulation::SupprimerVirement { virement_id, .. } = &a.annulation else {
            panic!("annulation inattendue");
        };
        f.modifier_virement(
            VirementId(*virement_id),
            &DemandeVirement {
                date: jour(12, 11),
                compte_source: courant,
                compte_destination: livret,
                montant_debite: Montant::centimes(5_000),
                montant_credite: Montant::centimes(5_000),
                memo: "Épargne".into(),
            },
            false,
        )
        .unwrap();
        assert!(annuler(&mut f, &a.annulation).is_err());
    }

    #[test]
    fn arguments_invalides_refuses() {
        let (f, c, ids) = fichier();
        for (nom, args) in [
            (
                "changer_categorie",
                json!({"operation_ids": [], "categorie_id": null}),
            ),
            (
                "changer_categorie",
                json!({"operation_ids": [9999], "categorie_id": null}),
            ),
            (
                "changer_categorie",
                json!({"operation_ids": [ids[0].0], "categorie_id": 9999}),
            ),
            ("modifier_operation", json!({"operation_id": ids[0].0})),
            (
                "modifier_operation",
                json!({"operation_id": ids[0].0, "montant_centimes": 0}),
            ),
            (
                "ajouter_operation",
                json!({"compte_id": 99, "date": "2026-11-12", "montant_centimes": -10}),
            ),
            (
                "ajouter_operation",
                json!({"compte_id": c.0, "date": "12/11/2026", "montant_centimes": -10}),
            ),
            (
                "ajouter_operation",
                json!({"compte_id": c.0, "date": "2026-11-12", "montant_centimes": 0}),
            ),
            (
                "ajouter_operation",
                json!({"compte_id": c.0, "date": "2026-11-12",
                "montant_centimes": -10, "joindre_ticket": true}),
            ),
            ("creer_categorie", json!({"nom": "Alimentation"})),
            (
                "renommer_categorie",
                json!({"categorie_id": 9999, "nom": "X"}),
            ),
            ("supprimer_tout", json!({})),
        ] {
            assert!(preparer(&f, nom, &args, None).is_err(), "{nom} {args}");
        }
    }

    #[test]
    fn cheque_avec_numero_donne_ou_suivant_du_chequier() {
        let (mut f, c, ids) = fichier();
        // Un chèque déjà inscrit au registre : le suivant est proposé.
        let mut op = f.obtenir_operation(ids[0]).unwrap();
        op.moyen_paiement = Some(MoyenPaiement::Cheque);
        op.numero = Some("0041".into());
        f.modifier_operation(&op, false).unwrap();
        let ajout = |n: Option<&str>, centimes: i64| {
            let mut args = json!({"compte_id": c.0, "date": "2026-12-10",
                                  "montant_centimes": centimes, "tiers": "Garage Martin",
                                  "moyen_paiement": "cheque"});
            if let Some(n) = n {
                args["numero"] = json!(n);
            }
            preparer(&f, "ajouter_operation", &args, None).unwrap()
        };
        let p = ajout(None, -12_550);
        assert!(
            p.resume.contains("n° 0042 (suivant du chéquier)"),
            "{}",
            p.resume
        );
        assert_eq!(p.carte.as_ref().unwrap().numero.as_deref(), Some("0042"));
        // Numéro lu sur le chèque : gardé tel quel.
        let p = ajout(Some("8123456"), -12_550);
        assert!(p.resume.contains("n° 8123456") && !p.resume.contains("suivant"));
        // Chèque reçu (entrée d'argent) : pas de numéro de son chéquier.
        let recu = ajout(None, 5_000);
        assert_eq!(recu.carte.as_ref().unwrap().numero, None);
        let a = appliquer(&mut f, &p.action, None).unwrap();
        let cree = f
            .obtenir_operation(OperationId(a.operation_id.unwrap()))
            .unwrap();
        assert_eq!(cree.numero.as_deref(), Some("8123456"));
        assert_eq!(cree.moyen_paiement, Some(MoyenPaiement::Cheque));

        // Corriger puis effacer le numéro.
        let m = preparer(
            &f,
            "modifier_operation",
            &json!({"operation_id": cree.id.0, "numero": "8123457"}),
            None,
        )
        .unwrap();
        assert!(m.resume.contains("n° de chèque 8123457"), "{}", m.resume);
        appliquer(&mut f, &m.action, None).unwrap();
        assert_eq!(
            f.obtenir_operation(cree.id).unwrap().numero.as_deref(),
            Some("8123457")
        );
        let m = preparer(
            &f,
            "modifier_operation",
            &json!({"operation_id": cree.id.0, "numero": ""}),
            None,
        )
        .unwrap();
        appliquer(&mut f, &m.action, None).unwrap();
        assert_eq!(f.obtenir_operation(cree.id).unwrap().numero, None);
        assert!(preparer(
            &f,
            "ajouter_operation",
            &json!({"compte_id": c.0, "date": "2026-12-10", "montant_centimes": -100,
                    "numero": "1".repeat(21)}),
            None,
        )
        .is_err());
    }

    #[test]
    fn ajouter_avec_ticket_ventilation_puis_annuler() {
        let (mut f, c, _) = fichier();
        let alim = categorie(&f, "Alimentation");
        let autre = f
            .libelles_categories()
            .unwrap()
            .into_keys()
            .find(|id| *id != alim)
            .unwrap();
        let p = preparer(
            &f,
            "ajouter_operation",
            &json!({"compte_id": c.0, "date": "2026-11-28", "montant_centimes": -6150,
            "tiers": "Carrefour", "joindre_ticket": true, "moyen_paiement": "carte",
            "ventilation": [
                {"categorie_id": alim, "montant_centimes": -5000},
                {"categorie_id": autre, "montant_centimes": -1150}
            ]}),
            Some("C:/tickets/carrefour.jpg"),
        )
        .unwrap();
        assert!(p.resume.contains("Carrefour"));
        assert!(p.resume.contains("Photo du ticket jointe"));
        assert!(p.resume.contains("payé par carte"), "{}", p.resume);
        let Action::AjouterOperation { piece, .. } = &p.action else {
            panic!()
        };
        assert_eq!(piece.as_deref(), Some("C:/tickets/carrefour.jpg"));

        let mut png = Vec::new();
        image_vide(&mut png);
        let a = appliquer(&mut f, &p.action, Some(("carrefour.png", &png))).unwrap();
        let id = OperationId(a.operation_id.unwrap());
        let op = f.obtenir_operation(id).unwrap();
        assert_eq!(op.ventilation.len(), 2);
        assert_eq!(op.moyen_paiement, Some(MoyenPaiement::Carte));
        assert_eq!(f.pieces_jointes(id).unwrap().len(), 1);

        // La somme de la ventilation doit faire le montant.
        assert!(preparer(
            &f,
            "ajouter_operation",
            &json!({"compte_id": c.0, "date": "2026-11-28", "montant_centimes": -6150,
                    "ventilation": [{"categorie_id": alim, "montant_centimes": -5000},
                                    {"categorie_id": autre, "montant_centimes": -100}]}),
            None,
        )
        .is_err());

        annuler(&mut f, &a.annulation).unwrap();
        assert!(f.obtenir_operation(id).is_err());
    }

    fn image_vide(sortie: &mut Vec<u8>) {
        image::RgbImage::from_pixel(40, 60, image::Rgb([240, 240, 240]))
            .write_to(&mut std::io::Cursor::new(sortie), image::ImageFormat::Png)
            .unwrap();
    }

    #[test]
    fn modifier_operation_et_annulation_refusee_si_changee_depuis() {
        let (mut f, _, ids) = fichier();
        let p = preparer(
            &f,
            "modifier_operation",
            &json!({"operation_id": ids[1].0, "tiers": "Marché de Noël", "memo": "",
                    "montant_centimes": -4200, "date": "2026-11-11"}),
            None,
        )
        .unwrap();
        assert!(
            p.resume.contains("date 10/11/2026 → 11/11/2026"),
            "{}",
            p.resume
        );
        assert!(p.resume.contains("mémo effacé"));
        let a = appliquer(&mut f, &p.action, None).unwrap();
        let op = f.obtenir_operation(ids[1]).unwrap();
        assert_eq!(op.montant, Montant::centimes(-4200));
        assert_eq!(op.memo, "");
        assert!(op.tiers_id.is_some());

        // L'utilisateur la change ensuite dans le registre : l'annulation est refusée.
        let mut touchee = op.clone();
        touchee.memo = "à la main".into();
        f.modifier_operation(&touchee, false).unwrap();
        assert!(annuler(&mut f, &a.annulation).is_err());
        assert_eq!(f.obtenir_operation(ids[1]).unwrap().memo, "à la main");
    }

    #[test]
    fn mode_de_paiement_ajoute_change_retire_ou_refuse() {
        let (mut f, c, ids) = fichier();
        // Un mode inconnu est refusé, avec la liste des modes disponibles.
        let e = preparer(
            &f,
            "ajouter_operation",
            &json!({"compte_id": c.0, "date": "2026-11-12", "montant_centimes": -10,
                    "moyen_paiement": "bitcoin"}),
            None,
        )
        .unwrap_err();
        assert!(e.contains("cheque (Chèque)"), "{e}");

        let p = preparer(
            &f,
            "modifier_operation",
            &json!({"operation_id": ids[0].0, "moyen_paiement": "cheque"}),
            None,
        )
        .unwrap();
        assert!(
            p.resume.contains("mode de paiement aucun → Chèque"),
            "{}",
            p.resume
        );
        appliquer(&mut f, &p.action, None).unwrap();
        assert_eq!(
            f.obtenir_operation(ids[0]).unwrap().moyen_paiement,
            Some(MoyenPaiement::Cheque)
        );
        // Déjà par chèque : rien à changer.
        assert!(preparer(
            &f,
            "modifier_operation",
            &json!({"operation_id": ids[0].0, "moyen_paiement": "Chèque"}),
            None,
        )
        .is_err());
        // « aucun » le retire.
        let p = preparer(
            &f,
            "modifier_operation",
            &json!({"operation_id": ids[0].0, "moyen_paiement": "aucun"}),
            None,
        )
        .unwrap();
        assert!(p.resume.contains("mode de paiement retiré"), "{}", p.resume);
        appliquer(&mut f, &p.action, None).unwrap();
        assert_eq!(f.obtenir_operation(ids[0]).unwrap().moyen_paiement, None);

        // Une action enregistrée avant le mode de paiement se relit toujours.
        let ancienne: Action = serde_json::from_value(json!({
            "type": "modifier_operation", "operation_id": 1, "date": null,
            "montant_centimes": null, "tiers": null, "memo": "x"
        }))
        .unwrap();
        let Action::ModifierOperation {
            moyen_paiement,
            retirer_moyen_paiement,
            ..
        } = ancienne
        else {
            panic!()
        };
        assert_eq!((moyen_paiement, retirer_moyen_paiement), (None, false));
    }

    #[test]
    fn creer_echeance_puis_annuler() {
        let (mut f, compte, _) = fichier();
        let livret = f
            .creer_compte(&pointo_core::Compte::nouveau(
                CompteId(0),
                "Livret",
                pointo_core::TypeCompte::LivretA,
                pointo_core::Devise::EUR,
                Montant::ZERO,
                jour(1, 1),
            ))
            .unwrap();
        let loisirs = categorie(&f, "Loisirs");
        // Abonnement mensuel : dépense, catégorie, tiers nouveau, trois prochaines dates.
        let p = preparer(
            &f,
            "creer_echeance",
            &json!({"compte_id": compte.0, "date_debut": "2026-12-12", "montant_centimes": -1399,
                    "tiers": "Netflix", "categorie_id": loisirs}),
            None,
        )
        .unwrap();
        let carte = p.carte.clone().unwrap();
        assert_eq!(carte.genre, "echeance");
        assert_eq!(carte.titre.as_deref(), Some("Netflix"));
        assert_eq!(carte.prochaines, ["2026-12-12", "2027-01-12", "2027-02-12"]);
        assert_eq!(carte.mode.as_deref(), Some("rappel"));
        assert!(p.resume.contains("tous les mois"), "{}", p.resume);
        let a = appliquer(&mut f, &p.action, None).unwrap();
        let liste = f.lister_echeances().unwrap();
        assert_eq!(liste.len(), 1);
        let e = &liste[0].echeance;
        assert_eq!(e.montant, Montant::centimes(-1399));
        assert_eq!(e.categorie_id, Some(CategorieId(loisirs)));
        assert!(e.tiers_id.is_some());
        assert_eq!(annuler(&mut f, &a.annulation).unwrap(), "Échéance retirée");
        assert!(f.lister_echeances().unwrap().is_empty());

        // Virement récurrent trimestriel, 4 fois : montant rendu positif, sans catégorie.
        let p = preparer(
            &f,
            "creer_echeance",
            &json!({"compte_id": compte.0, "compte_destination_id": livret.0,
                    "date_debut": "2026-12-05", "montant_centimes": -10000,
                    "frequence": "trimestrielle", "nombre": 4, "mode": "automatique",
                    "categorie_id": loisirs}),
            None,
        )
        .unwrap();
        assert_eq!(
            p.carte.as_ref().unwrap().destination.as_deref(),
            Some("Livret")
        );
        appliquer(&mut f, &p.action, None).unwrap();
        let e = &f.lister_echeances().unwrap()[0].echeance;
        assert_eq!(e.compte_destination, Some(livret));
        assert_eq!(e.montant, Montant::centimes(10000));
        assert_eq!(e.categorie_id, None);
        assert_eq!(e.duree, Duree::Occurrences(4));
        assert_eq!(e.mode, ModeEcheance::Automatique);

        // Refus : fréquence inconnue, fin et nombre ensemble, même compte des deux côtés.
        let refus = |args: Value| preparer(&f, "creer_echeance", &args, None).unwrap_err();
        assert!(
            refus(json!({"compte_id": compte.0, "date_debut": "2026-12-01",
                              "montant_centimes": -100, "frequence": "parfois"}))
            .contains("inconnue")
        );
        assert!(
            refus(json!({"compte_id": compte.0, "date_debut": "2026-12-01",
                              "montant_centimes": -100, "fin": "2027-01-01", "nombre": 3}))
            .contains("pas les deux")
        );
        assert!(refus(
            json!({"compte_id": compte.0, "compte_destination_id": compte.0,
                              "date_debut": "2026-12-01", "montant_centimes": 100})
        )
        .contains("différents"));
    }

    #[test]
    fn carte_d_ajout_et_de_virement() {
        let (f, compte, _) = fichier();
        let p = preparer(
            &f,
            "ajouter_operation",
            &json!({"compte_id": compte.0, "date": "2026-11-28", "montant_centimes": -4520,
                    "tiers": "Carrefour", "moyen_paiement": "carte", "memo": "semaine"}),
            None,
        )
        .unwrap();
        let c = p.carte.unwrap();
        assert_eq!((c.genre.as_str(), c.centimes), ("operation", -4520));
        assert_eq!(c.titre.as_deref(), Some("Carrefour"));
        assert_eq!(c.moyen_paiement.as_deref(), Some("carte"));
        assert_eq!(c.memo.as_deref(), Some("semaine"));
        assert_eq!(c.date, "2026-11-28");
        assert!(c.montant.contains("45,20"), "{}", c.montant);
    }

    #[test]
    fn creer_et_renommer_categorie() {
        let (mut f, _, _) = fichier();
        let alim = categorie(&f, "Alimentation");
        let p = preparer(
            &f,
            "creer_categorie",
            &json!({"nom": "Épicerie fine", "parent_id": alim}),
            None,
        )
        .unwrap();
        assert_eq!(
            p.resume,
            "Créer la catégorie « Alimentation : Épicerie fine »"
        );
        let a = appliquer(&mut f, &p.action, None).unwrap();
        let Annulation::SupprimerCategorie { categorie_id } = a.annulation else {
            panic!()
        };
        let p = preparer(
            &f,
            "renommer_categorie",
            &json!({"categorie_id": categorie_id, "nom": "Pain et viennoiseries"}),
            None,
        )
        .unwrap();
        let r = appliquer(&mut f, &p.action, None).unwrap();
        assert!(f
            .libelles_categories()
            .unwrap()
            .values()
            .any(|l| l == "Alimentation : Pain et viennoiseries"));
        annuler(&mut f, &r.annulation).unwrap();
        assert!(f
            .libelles_categories()
            .unwrap()
            .values()
            .any(|l| l == "Alimentation : Épicerie fine"));
        annuler(&mut f, &a.annulation).unwrap();
        assert!(!f
            .libelles_categories()
            .unwrap()
            .values()
            .any(|l| l.contains("Épicerie fine")));
    }

    #[test]
    fn jamais_exposees_par_le_serveur_mcp() {
        let liste = crate::definitions_outils();
        assert!(liste.iter().all(|(nom, _, _)| !est_action(nom)));
        assert_eq!(definitions_actions().len(), ACTIONS.len());
    }
}

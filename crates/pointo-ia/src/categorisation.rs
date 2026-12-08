//! Catégorisation des opérations importées (2.6) : à partir du libellé brut de la banque
//! (« CB CARREF MKT 2811 LYON »), le modèle propose un **tiers lisible** (« Carrefour Market »)
//! et une catégorie **choisie dans la liste de l'utilisateur**. Il ne fait que proposer :
//! l'écran d'import montre chaque proposition, que l'on garde ou corrige avant de valider.
//!
//! Comme pour les tickets, ce module construit la requête et lit la réponse, sans réseau. Les
//! lignes sont envoyées par lots ([`TAILLE_LOT`]) ; seuls le libellé et le montant partent,
//! jamais le nom du compte ni son numéro.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::client::{
    cible_openai, entetes_anthropic, non_vide, objet_json, texte_de_reponse, RequeteHttp,
    API_ANTHROPIC, BETA_REPLI,
};
use crate::{ErreurIa, ReglagesIa};

/// Lignes envoyées par requête : assez pour être rapide, assez peu pour un petit modèle local.
pub const TAILLE_LOT: usize = 40;
/// Classements déjà faits par l'utilisateur donnés en exemple au modèle.
pub const NB_EXEMPLES: usize = 30;

/// Une ligne de relevé à classer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LigneACategoriser {
    /// Numéro de la ligne dans l'import, renvoyé tel quel.
    pub index: usize,
    pub libelle: String,
    /// Négatif = dépense.
    pub centimes: i64,
}

/// Un classement déjà fait par l'utilisateur (libellé de la banque → tiers et catégorie).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExempleClassement {
    pub libelle: String,
    pub tiers: Option<String>,
    pub categorie: String,
}

/// Proposition du modèle pour une ligne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PropositionIa {
    pub index: usize,
    /// Nom lisible du commerçant ou de l'organisme.
    pub tiers: Option<String>,
    /// Une catégorie de la liste fournie, écrite exactement comme elle (sinon `None`).
    pub categorie: Option<String>,
    /// 0 à 100.
    pub confiance: u8,
}

const CONSIGNE: &str = "Tu classes les opérations d'un relevé bancaire pour un logiciel de \
comptes personnels français. Pour chaque ligne, à partir du libellé brut de la banque : \
1) donne le nom lisible du commerçant ou de l'organisme (« CB CARREF MKT 2811 LYON » donne \
« Carrefour Market », « PRLV SEPA EDF CLIENTS » donne « EDF »), sans date, ville ni numéro de \
carte, ou null si le libellé n'en contient pas ; 2) choisis la catégorie la plus probable \
UNIQUEMENT dans la liste fournie, recopiée exactement, ou null si aucune ne convient. Un \
montant négatif est une dépense, positif une rentrée d'argent. N'invente rien ; la confiance \
va de 0 à 100. Réponds pour chaque ligne, avec son index.";

/// Schéma de la réponse attendue.
pub fn schema_categorisation() -> Value {
    let texte_ou_nul = json!({"anyOf": [{"type": "string"}, {"type": "null"}]});
    json!({
        "type": "object",
        "properties": {
            "lignes": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "index": {"type": "integer"},
                        "tiers": texte_ou_nul,
                        "categorie": texte_ou_nul,
                        "confiance": {"type": "integer"}
                    },
                    "required": ["index", "tiers", "categorie", "confiance"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["lignes"],
        "additionalProperties": false
    })
}

fn consigne(categories: &[String], exemples: &[ExempleClassement]) -> String {
    let mut texte = CONSIGNE.to_owned();
    texte.push_str("\n\nCatégories de l'utilisateur (« Parent : Sous-catégorie ») :");
    for c in categories {
        texte.push_str("\n- ");
        texte.push_str(c);
    }
    if !exemples.is_empty() {
        texte.push_str("\n\nClassements déjà faits par l'utilisateur, à suivre en priorité :");
        for e in exemples.iter().take(NB_EXEMPLES) {
            texte.push('\n');
            texte.push_str(
                &json!({"libelle": e.libelle, "tiers": e.tiers, "categorie": e.categorie})
                    .to_string(),
            );
        }
    }
    texte
}

fn contenu(lignes: &[LigneACategoriser]) -> String {
    let lignes: Vec<Value> = lignes
        .iter()
        .map(|l| json!({"index": l.index, "libelle": l.libelle, "montant_centimes": l.centimes}))
        .collect();
    json!({ "lignes": lignes }).to_string()
}

/// Requête pour un lot de lignes (au plus [`TAILLE_LOT`]).
pub fn requete_categorisation(
    reglages: &ReglagesIa,
    cle: Option<&str>,
    lignes: &[LigneACategoriser],
    categories: &[String],
    exemples: &[ExempleClassement],
) -> Result<RequeteHttp, ErreurIa> {
    let systeme = consigne(categories, exemples);
    let utilisateur = contenu(lignes);
    match reglages {
        ReglagesIa::Desactivee => Err(ErreurIa::Desactivee),
        ReglagesIa::LmStudio { .. } | ReglagesIa::Compatible { .. } => {
            let c = cible_openai(reglages, cle)?;
            Ok(RequeteHttp {
                methode: "POST",
                url: format!("{}/chat/completions", c.racine),
                entetes: c.entetes,
                corps: Some(json!({
                    "model": c.modele,
                    "temperature": 0,
                    "messages": [
                        {"role": "system", "content": systeme},
                        {"role": "user", "content": utilisateur}
                    ],
                    "response_format": {
                        "type": "json_schema",
                        "json_schema": {
                            "name": "classement",
                            "strict": true,
                            "schema": schema_categorisation()
                        }
                    }
                })),
            })
        }
        ReglagesIa::Claude { modele } => {
            let mut entetes = entetes_anthropic(cle)?;
            entetes.push(("anthropic-beta".into(), BETA_REPLI.into()));
            Ok(RequeteHttp {
                methode: "POST",
                url: format!("{API_ANTHROPIC}/v1/messages"),
                entetes,
                corps: Some(json!({
                    "model": modele,
                    "max_tokens": 16000,
                    "fallbacks": "default",
                    "system": systeme,
                    "output_config": {
                        "effort": "low",
                        "format": {"type": "json_schema", "schema": schema_categorisation()}
                    },
                    "messages": [{"role": "user", "content": utilisateur}]
                })),
            })
        }
        ReglagesIa::AgentAcp { modele } => crate::acp::requete(
            cle,
            modele,
            &crate::client::consigne_json(&systeme, &schema_categorisation()),
            vec![crate::acp::bloc_texte(&utilisateur)],
        ),
    }
}

#[derive(Deserialize)]
struct LigneBrute {
    index: i64,
    tiers: Option<String>,
    categorie: Option<String>,
    confiance: Option<i64>,
}

#[derive(Deserialize)]
struct ReponseBrute {
    lignes: Vec<LigneBrute>,
}

/// Retrouve une catégorie de la liste, sans tenir compte de la casse ni des espaces autour
/// des deux-points ; une catégorie inventée par le modèle est écartée.
fn categorie_connue(proposee: &str, categories: &[String]) -> Option<String> {
    let cle = |t: &str| {
        t.split(':')
            .map(|m| m.trim().to_lowercase())
            .collect::<Vec<_>>()
            .join(":")
    };
    let voulue = cle(proposee);
    categories.iter().find(|c| cle(c) == voulue).cloned()
}

/// Lit la réponse à [`requete_categorisation`] : une proposition par ligne demandée, au
/// plus ; les index inconnus et les catégories hors liste sont écartés.
pub fn lire_reponse_categorisation(
    reglages: &ReglagesIa,
    statut: u16,
    corps: &str,
    lignes: &[LigneACategoriser],
    categories: &[String],
) -> Result<Vec<PropositionIa>, ErreurIa> {
    let texte = texte_de_reponse(reglages, statut, corps)?;
    let brut: ReponseBrute = serde_json::from_str(objet_json(&texte))
        .map_err(|e| ErreurIa::ReponseInvalide(e.to_string()))?;
    let mut propositions: Vec<PropositionIa> = Vec::new();
    for l in brut.lignes {
        let Ok(index) = usize::try_from(l.index) else {
            continue;
        };
        if !lignes.iter().any(|x| x.index == index) || propositions.iter().any(|p| p.index == index)
        {
            continue;
        }
        let categorie = non_vide(l.categorie).and_then(|c| categorie_connue(&c, categories));
        let tiers = non_vide(l.tiers);
        if categorie.is_none() && tiers.is_none() {
            continue;
        }
        propositions.push(PropositionIa {
            index,
            tiers,
            categorie,
            confiance: u8::try_from(l.confiance.unwrap_or(50).clamp(0, 100)).unwrap_or(0),
        });
    }
    propositions.sort_by_key(|p| p.index);
    Ok(propositions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::ADRESSE_LM_STUDIO;

    fn lm() -> ReglagesIa {
        ReglagesIa::LmStudio {
            adresse: ADRESSE_LM_STUDIO.into(),
            modele: "qwen".into(),
        }
    }

    fn lignes() -> Vec<LigneACategoriser> {
        vec![
            LigneACategoriser {
                index: 3,
                libelle: "CB CARREF MKT 2811 LYON".into(),
                centimes: -4_210,
            },
            LigneACategoriser {
                index: 7,
                libelle: "PRLV SEPA EDF CLIENTS".into(),
                centimes: -8_900,
            },
        ]
    }

    fn categories() -> Vec<String> {
        vec![
            "Alimentation : Courses".into(),
            "Logement : Électricité".into(),
            "Revenus : Salaire".into(),
        ]
    }

    #[test]
    fn requete_avec_categories_exemples_et_sans_donnees_du_compte() {
        let exemples = [ExempleClassement {
            libelle: "CB LIDL 1211".into(),
            tiers: Some("Lidl".into()),
            categorie: "Alimentation : Courses".into(),
        }];
        let r = requete_categorisation(&lm(), None, &lignes(), &categories(), &exemples).unwrap();
        assert_eq!(r.url, "http://localhost:1234/v1/chat/completions");
        let corps = r.corps.unwrap();
        let systeme = corps
            .pointer("/messages/0/content")
            .unwrap()
            .as_str()
            .unwrap();
        assert!(systeme.contains("- Logement : Électricité"));
        assert!(systeme.contains("CB LIDL 1211"));
        let utilisateur = corps
            .pointer("/messages/1/content")
            .unwrap()
            .as_str()
            .unwrap();
        assert!(utilisateur.contains("CB CARREF MKT") && utilisateur.contains("-8900"));
        assert_eq!(
            corps.pointer("/response_format/json_schema/strict"),
            Some(&json!(true))
        );

        let claude = ReglagesIa::Claude {
            modele: "claude-opus-5-5".into(),
        };
        assert!(matches!(
            requete_categorisation(&claude, None, &lignes(), &categories(), &[]),
            Err(ErreurIa::Configuration(_))
        ));
        let r = requete_categorisation(&claude, Some("sk"), &lignes(), &categories(), &[]).unwrap();
        let corps = r.corps.unwrap();
        assert_eq!(corps["output_config"]["format"]["type"], "json_schema");
        assert!(corps["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("PRLV SEPA EDF"));
    }

    #[test]
    fn reponse_lue_et_filtree() {
        let contenu = json!({"lignes": [
            {"index": 3, "tiers": "Carrefour Market", "categorie": "alimentation:courses", "confiance": 90},
            {"index": 7, "tiers": "EDF", "categorie": "Énergie", "confiance": 120},
            {"index": 99, "tiers": "Inconnue", "categorie": null, "confiance": 10},
            {"index": 3, "tiers": "Doublon", "categorie": null, "confiance": 10}
        ]})
        .to_string();
        let corps = json!({"choices": [{"message": {"content": format!("Voici : {contenu}")}}]})
            .to_string();
        let p = lire_reponse_categorisation(&lm(), 200, &corps, &lignes(), &categories()).unwrap();
        assert_eq!(
            p,
            vec![
                PropositionIa {
                    index: 3,
                    tiers: Some("Carrefour Market".into()),
                    categorie: Some("Alimentation : Courses".into()),
                    confiance: 90,
                },
                // Catégorie hors liste écartée, tiers gardé ; confiance bornée.
                PropositionIa {
                    index: 7,
                    tiers: Some("EDF".into()),
                    categorie: None,
                    confiance: 100,
                },
            ]
        );
        assert!(matches!(
            lire_reponse_categorisation(&lm(), 500, "{}", &lignes(), &categories()),
            Err(ErreurIa::Injoignable(_)
                | ErreurIa::Configuration(_)
                | ErreurIa::ReponseInvalide(_))
        ));
    }

    #[test]
    fn agent_acp_schema_dans_la_consigne() {
        let r = ReglagesIa::AgentAcp {
            modele: "haiku".into(),
        };
        let req =
            requete_categorisation(&r, Some("sk-ant-x"), &lignes(), &categories(), &[]).unwrap();
        assert_eq!(req.methode, crate::acp::METHODE);
        let corps = req.corps.unwrap();
        assert_eq!(corps["modele"], "haiku");
        assert!(corps["consigne"]
            .as_str()
            .unwrap()
            .contains("Réponds uniquement par un objet JSON"));
        assert!(corps["prompt"][0]["text"]
            .as_str()
            .unwrap()
            .contains("montant_centimes"));
        // Sans clé : la demande part quand même (abonnement Claude par Claude Code).
        assert!(
            requete_categorisation(&r, None, &lignes(), &categories(), &[])
                .unwrap()
                .entetes
                .is_empty()
        );
    }
}

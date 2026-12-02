//! Requêtes vers les fournisseurs d'IA (2.1, F-57 à F-59), sans réseau : ce module construit
//! la requête HTTP (adresse, en-têtes, corps JSON) et lit la réponse. L'application l'envoie
//! avec son propre client HTTP ; tout est donc testable sans serveur.
//!
//! - **LM Studio** : API compatible OpenAI sur le PC (`/v1/chat/completions`, `/v1/models`).
//!   Rien ne quitte l'ordinateur.
//! - **Claude** : API Messages d'Anthropic (`/v1/messages`, `/v1/models/{modele}`). La photo
//!   est envoyée à Anthropic ; la clé vient du gestionnaire d'identifiants de Windows.
//!
//! Les montants transitent en **centimes entiers** (pas de nombres à virgule), et la réponse
//! est contrainte par un schéma JSON des deux côtés.

use pointo_core::date::Date;
use pointo_core::{Devise, Montant};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{ArticleExtrait, ErreurIa, ReglagesIa, TicketExtrait};

/// Adresse par défaut de LM Studio.
pub const ADRESSE_LM_STUDIO: &str = "http://localhost:1234";
/// Modèle Claude proposé par défaut.
pub const MODELE_CLAUDE: &str = "claude-opus-5-5";
pub(crate) const API_ANTHROPIC: &str = "https://api.anthropic.com";
const VERSION_ANTHROPIC: &str = "2026-10-21";
/// Sur un refus de sécurité, l'API rejoue la requête sur un modèle de repli (côté serveur).
pub(crate) const BETA_REPLI: &str = "server-side-fallback-2026-07-01";

/// Une requête HTTP à envoyer telle quelle.
#[derive(Debug, Clone, PartialEq)]
pub struct RequeteHttp {
    pub methode: &'static str,
    pub url: String,
    pub entetes: Vec<(String, String)>,
    /// `None` pour une requête GET.
    pub corps: Option<Value>,
}

const CONSIGNE: &str = "Tu lis un ticket de caisse photographié pour un logiciel de comptes \
personnels français. Recopie fidèlement ce qui est imprimé, sans rien inventer : commerçant, \
date d'achat (AAAA-MM-JJ), total TTC payé et devise (code ISO, EUR par défaut), moyen de \
paiement s'il est indiqué, et chaque article avec son prix total de ligne. Tous les montants \
sont en centimes entiers et positifs (12,34 € donne 1234). Pour chaque article, propose une \
catégorie courte (par exemple « Alimentation », « Hygiène », « Maison ») ou null. Si un champ \
est illisible, mets null et une confiance basse. La confiance va de 0 à 100.";

/// Schéma de la réponse attendue (identique pour les deux fournisseurs).
pub fn schema_ticket() -> Value {
    let texte_ou_nul = json!({"anyOf": [{"type": "string"}, {"type": "null"}]});
    let entier_ou_nul = json!({"anyOf": [{"type": "integer"}, {"type": "null"}]});
    json!({
        "type": "object",
        "properties": {
            "commercant": texte_ou_nul,
            "date": {"anyOf": [{"type": "string", "format": "date"}, {"type": "null"}]},
            "total_centimes": {"type": "integer"},
            "devise": {"type": "string"},
            "moyen_paiement": texte_ou_nul,
            "articles": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "libelle": {"type": "string"},
                        "quantite": entier_ou_nul,
                        "prix_centimes": {"type": "integer"},
                        "categorie": texte_ou_nul
                    },
                    "required": ["libelle", "quantite", "prix_centimes", "categorie"],
                    "additionalProperties": false
                }
            },
            "confiance": {
                "type": "object",
                "properties": {
                    "commercant": {"type": "integer"},
                    "date": {"type": "integer"},
                    "total": {"type": "integer"}
                },
                "required": ["commercant", "date", "total"],
                "additionalProperties": false
            }
        },
        "required": ["commercant", "date", "total_centimes", "devise", "moyen_paiement",
                     "articles", "confiance"],
        "additionalProperties": false
    })
}

/// Consigne, complétée des corrections passées de l'utilisateur (F-61) comme exemples.
fn consigne(exemples: &[TicketExtrait]) -> String {
    let mut texte = CONSIGNE.to_owned();
    if !exemples.is_empty() {
        texte.push_str(
            "\n\nTickets déjà corrigés par l'utilisateur, à prendre comme modèles \
             (noms de commerçants et catégories) :",
        );
        for e in exemples.iter().take(5) {
            texte.push('\n');
            texte.push_str(&vers_brut(e).to_string());
        }
    }
    texte
}

fn vers_brut(t: &TicketExtrait) -> Value {
    json!({
        "commercant": t.commercant,
        "date": t.date.map(|d| d.to_string()),
        "total_centimes": t.total_ttc.en_centimes(),
        "devise": t.devise.code(),
        "moyen_paiement": t.moyen_paiement,
        "articles": t.articles.iter().map(|a| json!({
            "libelle": a.libelle,
            "quantite": a.quantite,
            "prix_centimes": a.prix.en_centimes(),
            "categorie": a.categorie_proposee,
        })).collect::<Vec<_>>(),
    })
}

pub(crate) fn sans_barre_finale(adresse: &str) -> &str {
    let a = adresse.trim().trim_end_matches('/');
    a.strip_suffix("/v1").unwrap_or(a)
}

pub(crate) fn entetes_anthropic(cle: Option<&str>) -> Result<Vec<(String, String)>, ErreurIa> {
    let cle = cle.filter(|c| !c.trim().is_empty()).ok_or_else(|| {
        ErreurIa::Configuration("aucune clé d'API Claude n'est enregistrée".into())
    })?;
    Ok(vec![
        ("x-api-key".into(), cle.trim().into()),
        ("anthropic-version".into(), VERSION_ANTHROPIC.into()),
        ("content-type".into(), "application/json".into()),
    ])
}

/// Requête de lecture d'un ticket (photo JPEG déjà réduite).
pub fn requete_ticket(
    reglages: &ReglagesIa,
    cle: Option<&str>,
    image_jpeg: &[u8],
    exemples: &[TicketExtrait],
) -> Result<RequeteHttp, ErreurIa> {
    let image = base64(image_jpeg);
    match reglages {
        ReglagesIa::Desactivee => Err(ErreurIa::Desactivee),
        ReglagesIa::LmStudio { adresse, modele } => Ok(RequeteHttp {
            methode: "POST",
            url: format!("{}/v1/chat/completions", sans_barre_finale(adresse)),
            entetes: vec![("content-type".into(), "application/json".into())],
            corps: Some(json!({
                "model": modele,
                "temperature": 0,
                "messages": [
                    {"role": "system", "content": consigne(exemples)},
                    {"role": "user", "content": [
                        {"type": "text", "text": "Voici le ticket."},
                        {"type": "image_url",
                         "image_url": {"url": format!("data:image/jpeg;base64,{image}")}}
                    ]}
                ],
                "response_format": {
                    "type": "json_schema",
                    "json_schema": {"name": "ticket", "strict": true, "schema": schema_ticket()}
                }
            })),
        }),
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
                    "system": consigne(exemples),
                    "output_config": {
                        "effort": "medium",
                        "format": {"type": "json_schema", "schema": schema_ticket()}
                    },
                    "messages": [{"role": "user", "content": [
                        {"type": "image", "source": {
                            "type": "base64", "media_type": "image/jpeg", "data": image
                        }},
                        {"type": "text", "text": "Voici le ticket."}
                    ]}]
                })),
            })
        }
    }
}

/// Requête « Tester la connexion » : liste des modèles (LM Studio) ou fiche du modèle (Claude).
///
/// Pour LM Studio, l'API native (`/api/v0/models`) dit en plus quels modèles lisent les images
/// (`type: "vlm"`) et lesquels sont chargés ; si elle manque (ancienne version), l'application
/// se rabat sur [`requete_modeles_openai`].
pub fn requete_test(reglages: &ReglagesIa, cle: Option<&str>) -> Result<RequeteHttp, ErreurIa> {
    match reglages {
        ReglagesIa::Desactivee => Err(ErreurIa::Desactivee),
        ReglagesIa::LmStudio { adresse, .. } => Ok(RequeteHttp {
            methode: "GET",
            url: format!("{}/api/v0/models", sans_barre_finale(adresse)),
            entetes: Vec::new(),
            corps: None,
        }),
        ReglagesIa::Claude { modele } => Ok(RequeteHttp {
            methode: "GET",
            url: format!("{API_ANTHROPIC}/v1/models/{modele}"),
            entetes: entetes_anthropic(cle)?,
            corps: None,
        }),
    }
}

/// Liste des modèles par l'API compatible OpenAI de LM Studio (sans l'information « images »).
pub fn requete_modeles_openai(adresse: &str) -> RequeteHttp {
    RequeteHttp {
        methode: "GET",
        url: format!("{}/v1/models", sans_barre_finale(adresse)),
        entetes: Vec::new(),
        corps: None,
    }
}

/// Un modèle proposé par LM Studio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModeleDisponible {
    pub id: String,
    /// Lit les images (`None` : LM Studio ne le dit pas).
    pub vision: Option<bool>,
    /// Chargé en mémoire (`None` : inconnu).
    pub charge: Option<bool>,
}

/// Résultat de « Tester la connexion ».
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResultatTest {
    pub message: String,
    /// LM Studio : les modèles de conversation disponibles (les modèles d'« embeddings » sont
    /// écartés), ceux qui lisent les images d'abord.
    pub modeles: Vec<ModeleDisponible>,
    /// Modèle à présélectionner : celui des réglages s'il existe, sinon le plus adapté.
    pub modele_propose: Option<String>,
}

fn modeles_lm_studio(v: &Value) -> Vec<ModeleDisponible> {
    let mut modeles: Vec<ModeleDisponible> = v
        .get("data")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter(|m| m.get("type").and_then(Value::as_str) != Some("embeddings"))
                .filter_map(|m| {
                    let type_ = m.get("type").and_then(Value::as_str);
                    Some(ModeleDisponible {
                        id: m.get("id")?.as_str()?.to_owned(),
                        vision: type_.map(|t| t == "vlm"),
                        charge: m
                            .get("state")
                            .and_then(Value::as_str)
                            .map(|s| s == "loaded"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    // Ceux qui lisent les images, puis ceux déjà chargés ; l'ordre de LM Studio sinon.
    modeles.sort_by_key(|m| (m.vision != Some(true), m.charge != Some(true)));
    modeles
}

pub(crate) fn erreur_http(statut: u16, corps: &str) -> ErreurIa {
    let detail = serde_json::from_str::<Value>(corps)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| corps.chars().take(200).collect());
    match statut {
        401 | 403 => ErreurIa::Configuration(format!("clé d'API refusée ({detail})")),
        404 => ErreurIa::Configuration(format!("modèle introuvable ({detail})")),
        429 => ErreurIa::Injoignable(format!("trop de demandes, réessayez plus tard ({detail})")),
        _ => ErreurIa::Injoignable(format!("erreur {statut} : {detail}")),
    }
}

/// Lit la réponse de « Tester la connexion » (pour LM Studio : `/api/v0/models` ou
/// `/v1/models`, les deux formes sont comprises).
pub fn lire_reponse_test(
    reglages: &ReglagesIa,
    statut: u16,
    corps: &str,
) -> Result<ResultatTest, ErreurIa> {
    if !(200..300).contains(&statut) {
        return Err(erreur_http(statut, corps));
    }
    match reglages {
        ReglagesIa::Desactivee => Err(ErreurIa::Desactivee),
        ReglagesIa::LmStudio { modele, .. } => {
            let v: Value = serde_json::from_str(corps)
                .map_err(|e| ErreurIa::ReponseInvalide(e.to_string()))?;
            let modeles = modeles_lm_studio(&v);
            let modele = modele.trim();
            let connu = modeles.iter().any(|m| m.id == modele);
            let modele_propose = if connu {
                Some(modele.to_owned())
            } else {
                modeles.first().map(|m| m.id.clone())
            };
            let images = modeles.iter().filter(|m| m.vision == Some(true)).count();
            let mut message = match modeles.len() {
                0 => "LM Studio répond, mais aucun modèle n'est installé : téléchargez-en un qui \
                 lit les images (par exemple Qwen2.5-VL)."
                    .to_owned(),
                n => format!(
                    "LM Studio répond : {n} modèle{} disponible{}",
                    if n > 1 { "s" } else { "" },
                    if n > 1 { "s" } else { "" }
                ),
            };
            if !modeles.is_empty() {
                if modeles.iter().any(|m| m.vision.is_some()) {
                    message.push_str(&match images {
                        0 => ", mais aucun ne lit les images : il en faut un pour les tickets."
                            .into(),
                        1 => ", dont 1 qui lit les images.".into(),
                        n => format!(", dont {n} qui lisent les images."),
                    });
                } else {
                    message.push('.');
                }
                if !modele.is_empty() && !connu {
                    message.push_str(&format!(
                        " Le modèle « {modele} » n'y est pas : choisissez-en un dans la liste."
                    ));
                } else if modele.is_empty() {
                    message.push_str(" Choisissez le modèle dans la liste.");
                }
            }
            Ok(ResultatTest {
                message,
                modeles,
                modele_propose,
            })
        }
        ReglagesIa::Claude { modele } => Ok(ResultatTest {
            message: format!("Connexion à Claude réussie ({modele})."),
            modeles: Vec::new(),
            modele_propose: None,
        }),
    }
}

#[derive(Deserialize)]
struct ArticleBrut {
    libelle: String,
    quantite: Option<i64>,
    prix_centimes: i64,
    categorie: Option<String>,
}

#[derive(Deserialize)]
struct ConfianceBrute {
    commercant: i64,
    date: i64,
    total: i64,
}

#[derive(Deserialize)]
struct TicketBrut {
    commercant: Option<String>,
    date: Option<String>,
    total_centimes: i64,
    devise: String,
    moyen_paiement: Option<String>,
    articles: Vec<ArticleBrut>,
    confiance: Option<ConfianceBrute>,
}

pub(crate) fn non_vide(t: Option<String>) -> Option<String> {
    t.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn ticket_depuis_json(texte: &str) -> Result<TicketExtrait, ErreurIa> {
    let brut: TicketBrut = serde_json::from_str(objet_json(texte))
        .map_err(|e| ErreurIa::ReponseInvalide(e.to_string()))?;
    let date = brut
        .date
        .as_deref()
        .and_then(|d| d.trim().parse::<Date>().ok());
    let devise = Devise::nouvelle(brut.devise.trim()).unwrap_or(Devise::EUR);
    let borne = |c: i64| u8::try_from(c.clamp(0, 100)).unwrap_or(0);
    Ok(TicketExtrait {
        commercant: non_vide(brut.commercant),
        date,
        total_ttc: Montant::centimes(brut.total_centimes),
        devise,
        moyen_paiement: non_vide(brut.moyen_paiement),
        articles: brut
            .articles
            .into_iter()
            .map(|a| ArticleExtrait {
                libelle: a.libelle.trim().to_owned(),
                quantite: a.quantite.and_then(|q| u32::try_from(q).ok()),
                prix: Montant::centimes(a.prix_centimes),
                categorie_proposee: non_vide(a.categorie),
            })
            .collect(),
        confiance: brut
            .confiance
            .map(|c| {
                vec![
                    ("commercant".into(), borne(c.commercant)),
                    ("date".into(), borne(c.date)),
                    ("total".into(), borne(c.total)),
                ]
            })
            .unwrap_or_default(),
    })
}

/// Lit la réponse à [`requete_ticket`].
pub fn lire_reponse_ticket(
    reglages: &ReglagesIa,
    statut: u16,
    corps: &str,
) -> Result<TicketExtrait, ErreurIa> {
    ticket_depuis_json(&texte_de_reponse(reglages, statut, corps)?)
}

/// Texte produit par le modèle (le JSON demandé), quel que soit le fournisseur.
pub(crate) fn texte_de_reponse(
    reglages: &ReglagesIa,
    statut: u16,
    corps: &str,
) -> Result<String, ErreurIa> {
    if !(200..300).contains(&statut) {
        return Err(erreur_http(statut, corps));
    }
    let v: Value =
        serde_json::from_str(corps).map_err(|e| ErreurIa::ReponseInvalide(e.to_string()))?;
    match reglages {
        ReglagesIa::Desactivee => return Err(ErreurIa::Desactivee),
        ReglagesIa::LmStudio { .. } => v
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .map(str::to_owned),
        ReglagesIa::Claude { .. } => {
            match v.get("stop_reason").and_then(Value::as_str) {
                Some("refusal") => {
                    return Err(ErreurIa::ReponseInvalide(
                        "le modèle a refusé de répondre".into(),
                    ))
                }
                Some("max_tokens") => {
                    return Err(ErreurIa::ReponseInvalide("réponse tronquée".into()))
                }
                _ => {}
            }
            v.get("content")
                .and_then(Value::as_array)
                .and_then(|blocs| {
                    blocs
                        .iter()
                        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                        .find_map(|b| b.get("text")?.as_str().map(str::to_owned))
                })
        }
    }
    .ok_or_else(|| ErreurIa::ReponseInvalide("aucun texte dans la réponse".into()))
}

/// Garde l'objet JSON d'un texte : certains modèles locaux l'entourent de phrases.
pub(crate) fn objet_json(texte: &str) -> &str {
    let debut = texte.find('{').unwrap_or(0);
    let fin = texte.rfind('}').map_or(texte.len(), |i| i + 1);
    texte.get(debut..fin).unwrap_or(texte)
}

/// Encodage base64 standard (RFC 4648), pour joindre la photo.
pub fn base64(octets: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut sortie = String::with_capacity(octets.len().div_ceil(3) * 4);
    for bloc in octets.chunks(3) {
        let b = [
            bloc[0],
            bloc.get(1).copied().unwrap_or(0),
            bloc.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, decalage) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if i <= bloc.len() {
                sortie.push(char::from(ALPHABET[((n >> decalage) & 63) as usize]));
            } else {
                sortie.push('=');
            }
        }
    }
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lm() -> ReglagesIa {
        ReglagesIa::LmStudio {
            adresse: "http://localhost:1234/v1/".into(),
            modele: "qwen2.5-vl-7b".into(),
        }
    }

    fn claude() -> ReglagesIa {
        ReglagesIa::Claude {
            modele: MODELE_CLAUDE.into(),
        }
    }

    #[test]
    fn base64_conforme() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe]), "//4=");
    }

    #[test]
    fn requete_lm_studio_reste_sur_le_pc() {
        let r = requete_ticket(&lm(), None, b"jpeg", &[]).unwrap();
        assert_eq!(r.url, "http://localhost:1234/v1/chat/completions");
        let corps = r.corps.unwrap();
        assert_eq!(corps["model"], "qwen2.5-vl-7b");
        assert_eq!(
            corps["messages"][1]["content"][1]["image_url"]["url"],
            "data:image/jpeg;base64,anBlZw=="
        );
        assert_eq!(corps["response_format"]["type"], "json_schema");
        assert!(r.entetes.iter().all(|(n, _)| n != "x-api-key"));
    }

    #[test]
    fn requete_claude_avec_cle_schema_et_repli() {
        assert!(matches!(
            requete_ticket(&claude(), None, b"x", &[]),
            Err(ErreurIa::Configuration(_))
        ));
        let r = requete_ticket(&claude(), Some(" sk-test "), b"x", &[]).unwrap();
        assert_eq!(r.url, "https://api.anthropic.com/v1/messages");
        assert!(r.entetes.contains(&("x-api-key".into(), "sk-test".into())));
        assert!(r
            .entetes
            .contains(&("anthropic-version".into(), "2026-10-21".into())));
        let corps = r.corps.unwrap();
        assert_eq!(corps["model"], "claude-opus-5-5");
        assert_eq!(corps["fallbacks"], "default");
        assert_eq!(corps["output_config"]["format"]["type"], "json_schema");
        assert_eq!(
            corps["messages"][0]["content"][0]["source"]["media_type"],
            "image/jpeg"
        );
    }

    #[test]
    fn exemples_ajoutes_a_la_consigne() {
        let exemple = TicketExtrait {
            commercant: Some("Boulangerie du Coin".into()),
            date: None,
            total_ttc: Montant::centimes(780),
            devise: Devise::EUR,
            moyen_paiement: None,
            articles: vec![],
            confiance: vec![],
        };
        let r = requete_ticket(&claude(), Some("k"), b"x", &[exemple]).unwrap();
        let systeme = r.corps.unwrap()["system"].as_str().unwrap().to_owned();
        assert!(systeme.contains("Boulangerie du Coin"));
        assert!(systeme.contains("\"total_centimes\":780"));
    }

    const TICKET: &str = r#"{"commercant":"Supermarché Démo","date":"2026-11-28",
        "total_centimes":1534,"devise":"EUR","moyen_paiement":"CB",
        "articles":[{"libelle":"Pain","quantite":1,"prix_centimes":120,"categorie":"Alimentation"},
                    {"libelle":"Lessive","quantite":null,"prix_centimes":1414,"categorie":null}],
        "confiance":{"commercant":95,"date":140,"total":88}}"#;

    #[test]
    fn reponse_claude_lue() {
        let corps = json!({
            "stop_reason": "end_turn",
            "content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": TICKET}]
        })
        .to_string();
        let t = lire_reponse_ticket(&claude(), 200, &corps).unwrap();
        assert_eq!(t.commercant.as_deref(), Some("Supermarché Démo"));
        assert_eq!(t.date, pointo_core::date::nouvelle(2026, 11, 28));
        assert_eq!(t.total_ttc, Montant::centimes(1_534));
        assert_eq!(t.articles.len(), 2);
        assert_eq!(t.articles[1].quantite, None);
        assert_eq!(t.confiance[1], ("date".into(), 100));
        assert!(
            crate::verifier_coherence(&t, pointo_core::date::nouvelle(2026, 11, 30).unwrap())
                .is_empty()
        );

        let refus = json!({"stop_reason": "refusal", "content": []}).to_string();
        assert!(lire_reponse_ticket(&claude(), 200, &refus).is_err());
    }

    #[test]
    fn reponse_lm_studio_avec_texte_autour() {
        let corps =
            json!({"choices": [{"message": {"content": format!("Voici : {TICKET} Fin.")}}]})
                .to_string();
        let t = lire_reponse_ticket(&lm(), 200, &corps).unwrap();
        assert_eq!(t.total_ttc, Montant::centimes(1_534));
    }

    #[test]
    fn modeles_lm_studio_tries_et_modele_d_images_propose() {
        let natif = r#"{"object":"list","data":[
            {"id":"text-embedding-nomic","type":"embeddings","state":"not-loaded"},
            {"id":"llama-3.2-3b","type":"llm","state":"loaded"},
            {"id":"gemma-3-12b","type":"vlm","state":"not-loaded"},
            {"id":"qwen2.5-vl-7b","type":"vlm","state":"loaded"}]}"#;
        let vide = ReglagesIa::LmStudio {
            adresse: ADRESSE_LM_STUDIO.into(),
            modele: String::new(),
        };
        let t = lire_reponse_test(&vide, 200, natif).unwrap();
        let ids: Vec<_> = t.modeles.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["qwen2.5-vl-7b", "gemma-3-12b", "llama-3.2-3b"]);
        assert_eq!(t.modele_propose.as_deref(), Some("qwen2.5-vl-7b"));
        assert!(
            t.message.contains("3 modèles") && t.message.contains("dont 2 qui lisent"),
            "{}",
            t.message
        );
        // Le modèle déjà choisi reste proposé s'il existe.
        let choisi = ReglagesIa::LmStudio {
            adresse: ADRESSE_LM_STUDIO.into(),
            modele: "gemma-3-12b".into(),
        };
        let t = lire_reponse_test(&choisi, 200, natif).unwrap();
        assert_eq!(t.modele_propose.as_deref(), Some("gemma-3-12b"));
        let sans_images = r#"{"data":[{"id":"llama","type":"llm","state":"loaded"}]}"#;
        let t = lire_reponse_test(&vide, 200, sans_images).unwrap();
        assert!(
            t.message.contains("aucun ne lit les images"),
            "{}",
            t.message
        );
    }

    #[test]
    fn test_de_connexion() {
        let r = requete_test(&lm(), None).unwrap();
        assert_eq!(
            (r.methode, r.url.as_str()),
            ("GET", "http://localhost:1234/api/v0/models")
        );
        assert_eq!(
            requete_modeles_openai("http://localhost:1234/v1/").url,
            "http://localhost:1234/v1/models"
        );
        // Ancienne API : pas d'information « images ».
        let modeles = r#"{"data":[{"id":"qwen2.5-vl-7b"},{"id":"autre"}]}"#;
        let t = lire_reponse_test(&lm(), 200, modeles).unwrap();
        assert!(t.message.contains("2 modèles disponibles"), "{}", t.message);
        assert_eq!(t.modeles[0].vision, None);
        let absent = ReglagesIa::LmStudio {
            adresse: ADRESSE_LM_STUDIO.into(),
            modele: "introuvable".into(),
        };
        let t = lire_reponse_test(&absent, 200, modeles).unwrap();
        assert!(
            t.message.contains("« introuvable » n'y est pas"),
            "{}",
            t.message
        );
        assert_eq!(t.modele_propose.as_deref(), Some("qwen2.5-vl-7b"));

        let r = requete_test(&claude(), Some("k")).unwrap();
        assert_eq!(r.url, "https://api.anthropic.com/v1/models/claude-opus-5-5");
        let refus = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        let e = lire_reponse_test(&claude(), 401, refus)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("clé d'API refusée") && e.contains("invalid x-api-key"),
            "{e}"
        );
    }
}

//! Requêtes vers les fournisseurs d'IA (2.1, F-57 à F-59), sans réseau : ce module construit
//! la requête HTTP (adresse, en-têtes, corps JSON) et lit la réponse. L'application l'envoie
//! avec son propre client HTTP ; tout est donc testable sans serveur.
//!
//! - **LM Studio** : API compatible OpenAI sur le PC (`/v1/chat/completions`, `/v1/models`).
//!   Rien ne quitte l'ordinateur.
//! - **Services compatibles OpenAI** ([`Service`]) : Ollama sur le PC, ou Gemini, Groq,
//!   OpenRouter… en ligne (`{racine}/chat/completions`, `{racine}/models`), avec une clé
//!   envoyée en `Authorization: Bearer`. Si le service refuse le schéma JSON strict, la
//!   requête est rejouée sans lui ([`sans_schema_strict`]).
//! - **Claude** : API Messages d'Anthropic (`/v1/messages`, `/v1/models`). La photo
//!   est envoyée à Anthropic ; la clé vient du gestionnaire d'identifiants de Windows.
//!
//! Les montants transitent en **centimes entiers** (pas de nombres à virgule), et la réponse
//! est contrainte par un schéma JSON des deux côtés.

use pointo_core::date::Date;
use pointo_core::{Devise, Montant};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{ArticleExtrait, ErreurIa, ReglagesIa, Service, TicketExtrait};

/// Adresse par défaut de LM Studio.
pub const ADRESSE_LM_STUDIO: &str = "http://localhost:1234";
/// Modèle Claude utilisé tant qu'aucun n'est choisi. « Tester la connexion » propose le dernier
/// Opus de la liste d'Anthropic : un nouveau modèle ne demande pas de version de Pointo.
pub const MODELE_CLAUDE: &str = "claude-opus-5-6";
pub(crate) const API_ANTHROPIC: &str = "https://api.anthropic.com";
const VERSION_ANTHROPIC: &str = "2026-10-21";
/// Sur un refus de sécurité, l'API rejoue la requête sur un modèle de repli (côté serveur).
pub(crate) const BETA_REPLI: &str = "server-side-fallback-2026-07-01";

/// Une requête HTTP à envoyer telle quelle.
#[derive(Clone, PartialEq)]
pub struct RequeteHttp {
    pub methode: &'static str,
    pub url: String,
    pub entetes: Vec<(String, String)>,
    /// `None` pour une requête GET.
    pub corps: Option<Value>,
}

/// Affichage de débogage sans les secrets : une clé d'API ne doit apparaître ni dans un
/// journal ni dans le message d'un test qui échoue.
impl std::fmt::Debug for RequeteHttp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const SECRETS: [&str; 4] = [
            "authorization",
            "x-api-key",
            "x-goog-api-key",
            "anthropic_api_key",
        ];
        let entetes: Vec<(&str, &str)> = self
            .entetes
            .iter()
            .map(|(n, v)| {
                let secret = SECRETS.contains(&n.to_ascii_lowercase().as_str());
                (n.as_str(), if secret { "***" } else { v.as_str() })
            })
            .collect();
        f.debug_struct("RequeteHttp")
            .field("methode", &self.methode)
            .field("url", &self.url)
            .field("entetes", &entetes)
            .field("corps", &self.corps)
            .finish()
    }
}

const CONSIGNE: &str = "Tu lis un ticket de caisse photographié pour un logiciel de comptes \
personnels français. Recopie fidèlement ce qui est imprimé, sans rien inventer : commerçant, \
date d'achat (AAAA-MM-JJ), total TTC payé et devise (code ISO, EUR par défaut), moyen de \
paiement s'il est indiqué, et chaque article avec son prix total de ligne. Tous les montants \
sont en centimes entiers et positifs (12,34 € donne 1234). Pour chaque article, propose une \
catégorie courte (par exemple « Alimentation », « Hygiène », « Maison ») ou null. Si un champ \
est illisible, mets null et une confiance basse. La confiance va de 0 à 100.\n\
Le commerçant est le nom du magasin ou de l'enseigne : cherche-le dans l'en-tête ou le logo, \
puis sur la ligne du SIRET ou de la raison sociale, près de l'adresse, dans le site web ou le \
pied du ticket. Ce n'est jamais une mention de paiement ou de document (« Carte Bancaire », \
« CB », « Sans contact », « Visa », « Ticket client », « Débit », « Facturette »), ni le nom \
de la banque. Sur une facturette de carte bancaire, le nom du magasin est en général sur la \
ligne qui suit « CARTE BANCAIRE » ou au-dessus de la ville. Si aucun nom de magasin n'est \
imprimé, mets null plutôt qu'une de ces mentions.\n\
Le total est le montant final réellement payé ou à payer, tel qu'il est imprimé : « Total TTC », \
« Net à payer », « Montant payé », « À payer », « Total CB » ou le montant débité de la carte, \
après remises, bons de réduction, avantages fidélité et acomptes déjà versés. N'additionne \
jamais toi-même les lignes d'articles pour le trouver, et ne prends ni un sous-total, ni le total \
HT, ni la TVA, ni le rendu monnaie. Sur une facture de plusieurs pages, prends le total final \
(en général sur la dernière page). Recopie dans ligne_total la ligne imprimée d'où vient ce total, \
telle quelle (par exemple « NET A PAYER 42,17 »), ou null si aucun total n'est imprimé.\n\
Sur une commande en ligne, une confirmation de commande ou une facture de site marchand, le \
« Sous-total » ne compte que les articles : le total payé est la ligne « Total » (ou « Total \
EUR », « Payé », « Montant débité », « Total de la commande ») qui vient après lui et ajoute \
l'expédition, la livraison, les frais de service ou d'emballage et retire les réductions et \
offres. Les taxes « incluses » sont déjà dans ce total : ne les ajoute pas. Si le sous-total et \
le total diffèrent, c'est toujours le total qu'il faut, jamais le sous-total ; en cas de doute, \
c'est le montant indiqué comme payé ou débité de la carte. Les frais d'expédition, de livraison \
ou de service s'ajoutent aux articles comme une ligne de plus (par exemple « Expédition », \
catégorie null), pour que la somme des lignes retombe sur le total.\n\
Si l'image est un chèque bancaire (« Payez contre ce chèque », « à l'ordre de », « non \
endossable », bande de chiffres en bas) et non un ticket : commercant est le bénéficiaire, écrit \
après « à » ou « à l'ordre de » ; total_centimes est le montant écrit en chiffres dans la case, \
vérifié avec le montant écrit en lettres (en cas de désaccord, c'est le montant en lettres qui \
fait foi) ; date est la date d'émission écrite après « le » (« À Lyon, le 12/12/2026 ») ; \
moyen_paiement vaut « Chèque » ; numero_cheque est le numéro du chèque, imprimé en haut (« N° \
de chèque », « Chèque n° ») ou premier groupe de 7 chiffres de la bande du bas ; \
emetteur_cheque est le titulaire du compte imprimé sur le chèque (nom et adresse sous la \
banque), et articles est une liste vide. Ne recopie jamais les numéros de compte ni la ligne \
de chiffres du bas en entier. Pour un ticket, numero_cheque et emetteur_cheque valent null.";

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
            "ligne_total": texte_ou_nul,
            "devise": {"type": "string"},
            "moyen_paiement": texte_ou_nul,
            "numero_cheque": texte_ou_nul,
            "emetteur_cheque": texte_ou_nul,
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
        "required": ["commercant", "date", "total_centimes", "ligne_total", "devise", "moyen_paiement",
                     "numero_cheque", "emetteur_cheque", "articles", "confiance"],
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
        "numero_cheque": t.numero_cheque,
        "emetteur_cheque": t.emetteur_cheque,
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

/// Racine de l'API compatible OpenAI d'une adresse saisie : sans barre finale, et avec `/v1`
/// si l'adresse s'arrête au nom de la machine (« http://localhost:8080 »).
pub(crate) fn racine_api(adresse: &str) -> String {
    let a = adresse.trim().trim_end_matches('/');
    let a = a.strip_suffix("/chat/completions").unwrap_or(a);
    let apres_schema = a.split_once("://").map_or(a, |(_, r)| r);
    if apres_schema.contains('/') {
        a.to_owned()
    } else {
        format!("{a}/v1")
    }
}

/// L'adresse désigne ce PC (`localhost`, `127.x.x.x`, `::1`) : rien ne part sur Internet.
pub fn adresse_locale(adresse: &str) -> bool {
    let Some(hote) = hote_de(adresse) else {
        return false;
    };
    // Adresse IP analysée, pas un début de texte : « 127.0.0.1.nip.io » est un nom Internet
    // (tout y part en ligne), alors que l'écran annoncerait « rien ne quitte le PC ».
    hote == "localhost"
        || hote
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// Nom ou adresse IP de la machine d'une adresse, en minuscules. `None` si elle porte un
/// identifiant (« http://localhost@exemple.com » joint exemple.com, pas ce PC) ou un caractère
/// que les programmes ne lisent pas tous pareil.
fn hote_de(adresse: &str) -> Option<String> {
    let a = adresse.trim();
    let a = a.split_once("://").map_or(a, |(_, r)| r);
    let autorite = a.split(['/', '?', '#']).next().unwrap_or_default();
    if autorite.contains(|c: char| c == '@' || c == '\\' || c.is_whitespace() || c.is_control()) {
        return None;
    }
    let hote = if let Some(v6) = autorite.strip_prefix('[') {
        v6.split(']').next().unwrap_or_default()
    } else {
        autorite.split(':').next().unwrap_or_default()
    };
    (!hote.is_empty()).then(|| hote.to_ascii_lowercase())
}

/// Refuse une adresse qui enverrait la clé d'API et les données des comptes en clair sur
/// Internet. `http://` reste permis vers ce PC et le réseau de la maison (Ollama sur un autre
/// PC, NAS) : adresse IP privée, nom sans point ou nom en `.local`, `.lan`, `.home`…
fn adresse_sure(adresse: &str) -> Result<(), ErreurIa> {
    let invalide = || {
        ErreurIa::Configuration(
            "adresse du service invalide (exemple : https://api.exemple.com/v1)".into(),
        )
    };
    let (schema, _) = adresse.trim().split_once("://").ok_or_else(invalide)?;
    let hote = hote_de(adresse).ok_or_else(invalide)?;
    match schema.to_ascii_lowercase().as_str() {
        "https" => Ok(()),
        "http" if reseau_prive(&hote) => Ok(()),
        "http" => Err(ErreurIa::Configuration(
            "cette adresse commence par http:// : votre clé d'API et vos données partiraient en \
             clair sur Internet. Utilisez une adresse https://"
                .into(),
        )),
        _ => Err(invalide()),
    }
}

fn reseau_prive(hote: &str) -> bool {
    match hote.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => {
            let [a, b, ..] = ip.octets();
            // 100.64.0.0/10 : réseaux privés comme Tailscale, déjà chiffrés.
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || (a == 100 && b & 0xC0 == 64)
        }
        Ok(std::net::IpAddr::V6(ip)) => {
            ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
        }
        Err(_) => {
            !hote.contains('.')
                || [
                    ".local",
                    ".lan",
                    ".home",
                    ".internal",
                    ".home.arpa",
                    ".localhost",
                ]
                .iter()
                .any(|s| hote.ends_with(s))
        }
    }
}

/// Où et comment appeler un service compatible OpenAI (LM Studio compris).
pub(crate) struct CibleOpenAi {
    /// Racine de l'API, sans barre finale (`http://localhost:1234/v1`).
    pub racine: String,
    pub modele: String,
    pub entetes: Vec<(String, String)>,
}

pub(crate) fn cible_openai(
    reglages: &ReglagesIa,
    cle: Option<&str>,
) -> Result<CibleOpenAi, ErreurIa> {
    let json = ("content-type".to_owned(), "application/json".to_owned());
    match reglages {
        ReglagesIa::LmStudio { adresse, modele } => {
            adresse_sure(adresse)?;
            Ok(CibleOpenAi {
                racine: format!("{}/v1", sans_barre_finale(adresse)),
                modele: modele.clone(),
                entetes: vec![json],
            })
        }
        ReglagesIa::Compatible {
            service,
            adresse,
            modele,
        } => {
            let adresse = Some(adresse.trim())
                .filter(|a| !a.is_empty())
                .unwrap_or(service.adresse_par_defaut());
            if adresse.is_empty() {
                return Err(ErreurIa::Configuration(
                    "indiquez l'adresse du service (par exemple http://localhost:8080/v1)".into(),
                ));
            }
            adresse_sure(adresse)?;
            let modele = Some(modele.trim())
                .filter(|m| !m.is_empty())
                .unwrap_or(service.modele_par_defaut());
            let mut entetes = vec![json];
            match cle.map(str::trim).filter(|c| !c.is_empty()) {
                Some(c) => entetes.push(("authorization".into(), format!("Bearer {c}"))),
                None if service.cle_requise() => {
                    return Err(ErreurIa::Configuration(format!(
                        "aucune clé d'API {} n'est enregistrée",
                        service.nom()
                    )))
                }
                None => {}
            }
            if *service == Service::OpenRouter {
                // Nom de l'application dans le tableau de bord OpenRouter.
                entetes.push(("x-title".into(), "Pointo".into()));
            }
            Ok(CibleOpenAi {
                racine: racine_api(adresse),
                modele: modele.to_owned(),
                entetes,
            })
        }
        ReglagesIa::Desactivee | ReglagesIa::Claude { .. } | ReglagesIa::AgentAcp { .. } => {
            Err(ErreurIa::Desactivee)
        }
    }
}

/// Le service a refusé la réponse au schéma JSON strict (`response_format`) : certains
/// modèles ou services ne le connaissent pas.
pub fn format_refuse(statut: u16, corps: &str) -> bool {
    let c = corps.to_lowercase();
    matches!(statut, 400 | 422)
        && (c.contains("response_format")
            || c.contains("json_schema")
            || c.contains("structured output"))
}

/// La même requête sans schéma strict : le schéma passe dans la consigne, et la réponse est
/// lue avec la même tolérance (l'objet JSON est extrait du texte). `None` si la requête n'en
/// avait pas.
pub fn sans_schema_strict(requete: &RequeteHttp) -> Option<RequeteHttp> {
    let mut corps = requete.corps.clone()?;
    let schema = corps
        .pointer("/response_format/json_schema/schema")?
        .clone();
    corps.as_object_mut()?.remove("response_format");
    let consigne = corps.pointer_mut("/messages/0/content")?;
    let texte = consigne.as_str()?.to_owned();
    *consigne = Value::String(format!(
        "{texte}\n\nRéponds uniquement par un objet JSON, sans texte autour, conforme à ce \
         schéma : {schema}"
    ));
    Some(RequeteHttp {
        corps: Some(corps),
        ..requete.clone()
    })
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
        ReglagesIa::AgentAcp { modele } => crate::acp::requete(
            cle,
            modele,
            &consigne_json(&consigne(exemples), &schema_ticket()),
            vec![
                crate::acp::bloc_image_jpeg(&image),
                crate::acp::bloc_texte("Voici le ticket."),
            ],
        ),
    }
}

/// Consigne de transcription d'un PDF scanné (pages sans texte sélectionnable).
const CONSIGNE_TRANSCRIPTION: &str = "Tu recopies le texte de pages de document scannées \
(facture, relevé de compte, avis d'imposition, contrat…) pour un logiciel de comptes personnels \
français. Recopie fidèlement tout ce qui est imprimé, dans l'ordre de lecture, page par page \
(« --- Page n --- » avant chaque page), sans rien résumer ni inventer. Garde les montants, les \
dates et les numéros exactement comme imprimés ; pour un tableau, une ligne par ligne du \
tableau, les colonnes séparées par « | ». Si un passage est illisible, écris [illisible]. \
Réponds uniquement par le texte recopié.";

/// Requête de transcription des pages scannées d'un PDF (images JPEG déjà réduites), pour
/// l'assistant : le texte obtenu lui est transmis comme celui d'un PDF ordinaire.
pub fn requete_transcription(
    reglages: &ReglagesIa,
    cle: Option<&str>,
    pages_jpeg: &[Vec<u8>],
) -> Result<RequeteHttp, ErreurIa> {
    let images: Vec<String> = pages_jpeg.iter().map(|p| base64(p)).collect();
    let consigne = format!(
        "{} {} page{} à recopier.",
        CONSIGNE_TRANSCRIPTION,
        images.len(),
        if images.len() > 1 { "s" } else { "" }
    );
    match reglages {
        ReglagesIa::Desactivee => Err(ErreurIa::Desactivee),
        ReglagesIa::LmStudio { .. } | ReglagesIa::Compatible { .. } => {
            let c = cible_openai(reglages, cle)?;
            let mut contenu = vec![json!({"type": "text", "text": "Voici les pages."})];
            contenu.extend(images.iter().map(|i| {
                json!({"type": "image_url",
                       "image_url": {"url": format!("data:image/jpeg;base64,{i}")}})
            }));
            Ok(RequeteHttp {
                methode: "POST",
                url: format!("{}/chat/completions", c.racine),
                entetes: c.entetes,
                corps: Some(json!({
                    "model": c.modele,
                    "temperature": 0,
                    "messages": [
                        {"role": "system", "content": consigne},
                        {"role": "user", "content": contenu}
                    ]
                })),
            })
        }
        ReglagesIa::Claude { modele } => {
            let mut entetes = entetes_anthropic(cle)?;
            entetes.push(("anthropic-beta".into(), BETA_REPLI.into()));
            let mut contenu: Vec<Value> = images
                .iter()
                .map(|i| {
                    json!({"type": "image", "source": {
                        "type": "base64", "media_type": "image/jpeg", "data": i
                    }})
                })
                .collect();
            contenu.push(json!({"type": "text", "text": "Voici les pages."}));
            Ok(RequeteHttp {
                methode: "POST",
                url: format!("{API_ANTHROPIC}/v1/messages"),
                entetes,
                corps: Some(json!({
                    "model": modele,
                    "max_tokens": 16000,
                    "fallbacks": "default",
                    "system": consigne,
                    "messages": [{"role": "user", "content": contenu}]
                })),
            })
        }
        ReglagesIa::AgentAcp { modele } => {
            let mut blocs: Vec<Value> = images
                .iter()
                .map(|i| crate::acp::bloc_image_jpeg(i))
                .collect();
            blocs.push(crate::acp::bloc_texte("Voici les pages."));
            crate::acp::requete(cle, modele, &consigne, blocs)
        }
    }
}

/// Lit la réponse à [`requete_transcription`] : le texte recopié.
pub fn lire_reponse_transcription(
    reglages: &ReglagesIa,
    statut: u16,
    corps: &str,
) -> Result<String, ErreurIa> {
    let texte = texte_de_reponse(reglages, statut, corps)?;
    let texte = texte.trim();
    if texte.is_empty() {
        return Err(ErreurIa::ReponseInvalide("aucun texte recopié".into()));
    }
    Ok(texte.to_owned())
}

/// Consigne du titre automatique d'une discussion avec l'assistant (dans la langue de Pointo).
fn consigne_titre() -> String {
    CONSIGNE_TITRE.replace("{langue}", crate::langue::nom_langue())
}

const CONSIGNE_TITRE: &str = "Tu donnes un titre à une discussion entre un utilisateur et \
l'assistant d'un logiciel de comptes personnels français. Le titre résume le sujet en 2 à 6 mots, \
en {langue}, comme un objet de message : précis (commerçant, mois, catégorie, montant si utile), \
sans guillemets, sans point final, sans emoji, sans « Discussion sur ». Réponds uniquement par le \
titre.";

/// Longueur maximale (en caractères) de la question et de la réponse transmises pour le titre.
const EXTRAIT_TITRE_MAX: usize = 1500;

fn extrait(texte: &str) -> String {
    let t = texte.trim();
    if t.chars().count() <= EXTRAIT_TITRE_MAX {
        return t.to_owned();
    }
    let coupe: String = t.chars().take(EXTRAIT_TITRE_MAX).collect();
    format!("{coupe}…")
}

/// Requête du titre d'une discussion, d'après sa première question et la réponse obtenue.
pub fn requete_titre(
    reglages: &ReglagesIa,
    cle: Option<&str>,
    question: &str,
    reponse: &str,
) -> Result<RequeteHttp, ErreurIa> {
    let texte = format!(
        "Question de l'utilisateur :\n{}\n\nRéponse de l'assistant :\n{}\n\nTitre :",
        extrait(question),
        extrait(reponse)
    );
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
                    "temperature": 0.2,
                    "messages": [
                        {"role": "system", "content": consigne_titre()},
                        {"role": "user", "content": texte}
                    ]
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
                    "max_tokens": 200,
                    "fallbacks": "default",
                    "system": consigne_titre(),
                    "messages": [{"role": "user", "content": texte}]
                })),
            })
        }
        ReglagesIa::AgentAcp { modele } => crate::acp::requete(
            cle,
            modele,
            &consigne_titre(),
            vec![crate::acp::bloc_texte(&texte)],
        ),
    }
}

/// Lit la réponse à [`requete_titre`] : le titre, sur une ligne, débarrassé des guillemets,
/// du préfixe « Titre : » et de la ponctuation finale. Vide ou trop long : refusé.
pub fn lire_reponse_titre(
    reglages: &ReglagesIa,
    statut: u16,
    corps: &str,
) -> Result<String, ErreurIa> {
    let texte = texte_de_reponse(reglages, statut, corps)?;
    titre_propre(&texte).ok_or_else(|| ErreurIa::ReponseInvalide("aucun titre utilisable".into()))
}

/// Nettoie le titre proposé par le modèle (voir [`lire_reponse_titre`]).
pub fn titre_propre(texte: &str) -> Option<String> {
    // Raisonnement visible de certains modèles locaux : on ne garde que ce qui suit.
    let texte = texte.rsplit("</think>").next().unwrap_or(texte);
    let ligne = texte.lines().map(str::trim).find(|l| !l.is_empty())?;
    let mut t = ligne.trim_start_matches(['#', '*', ' ']).trim();
    for prefixe in ["Titre :", "Titre:", "titre :", "titre:", "Title:"] {
        if let Some(reste) = t.strip_prefix(prefixe) {
            t = reste.trim();
        }
    }
    let t = t.trim_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | '«' | '»' | '“' | '”' | '*' | '`' | '.' | '!' | ';' | ':' | ','
        ) || c.is_whitespace()
    });
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = t.chars().count();
    if n == 0 || n > 70 {
        return None;
    }
    let mut c = t.chars();
    let premier = c.next()?;
    Some(premier.to_uppercase().chain(c).collect())
}

/// Consigne pour un modèle sans schéma imposé (agent ACP) : le schéma passe dans le texte, et
/// la réponse est lue avec la même tolérance que [`sans_schema_strict`].
pub(crate) fn consigne_json(consigne: &str, schema: &Value) -> String {
    format!(
        "{consigne}\n\nRéponds uniquement par un objet JSON, sans texte autour, conforme à ce \
         schéma : {schema}"
    )
}

/// Requête « Tester la connexion » : liste des modèles du fournisseur.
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
        ReglagesIa::Compatible { service, .. } => {
            let c = cible_openai(reglages, cle)?;
            // Gemini : l'API native dit quels modèles savent répondre (generateContent) ; la
            // liste compatible OpenAI mélange les modèles « live », de voix et d'images.
            if let (Service::Gemini, Some(native)) = (service, c.racine.strip_suffix("/openai")) {
                let cle = cle.map(str::trim).unwrap_or_default();
                return Ok(RequeteHttp {
                    methode: "GET",
                    url: format!("{native}/models?pageSize=1000"),
                    entetes: vec![("x-goog-api-key".into(), cle.into())],
                    corps: None,
                });
            }
            Ok(RequeteHttp {
                methode: "GET",
                url: format!("{}/models", c.racine),
                entetes: c
                    .entetes
                    .into_iter()
                    .filter(|(n, _)| n != "content-type")
                    .collect(),
                corps: None,
            })
        }
        ReglagesIa::Claude { .. } => Ok(RequeteHttp {
            methode: "GET",
            url: format!("{API_ANTHROPIC}/v1/models?limit=1000"),
            entetes: entetes_anthropic(cle)?,
            corps: None,
        }),
        ReglagesIa::AgentAcp { modele } => crate::acp::requete_test(cle, modele),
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

/// Un modèle proposé par LM Studio ou un service compatible.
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

/// Le modèle d'OpenRouter est gratuit (suffixe « :free », routeur gratuit ou prix nul).
fn gratuit_openrouter(m: &Value) -> bool {
    let id = m.get("id").and_then(Value::as_str).unwrap_or_default();
    let nul = |champ: &str| {
        m.pointer(&format!("/pricing/{champ}"))
            .and_then(Value::as_str)
            .and_then(|p| p.parse::<f64>().ok())
            == Some(0.0)
    };
    id.ends_with(":free") || id == "openrouter/free" || (nul("prompt") && nul("completion"))
}

/// Le modèle ne sait pas répondre à une conversation texte et image par `/chat/completions` :
/// conversation en direct (« live », WebSocket seulement), voix, transcription, génération
/// d'images ou de vidéos, embeddings, modèles de modération.
pub fn modele_incompatible(id: &str) -> bool {
    const MOTIFS: [&str; 16] = [
        "embed",
        "live",
        "audio",
        "tts",
        "whisper",
        "transcribe",
        "imagen",
        "veo",
        "image-generation",
        "image-preview",
        "guard",
        "lyria",
        "aqa",
        "computer-use",
        "robotics",
        "moderation",
    ];
    let id = id.to_lowercase();
    // `gemini-2.5-flash-image` dessine des images au lieu de répondre en texte.
    MOTIFS.iter().any(|m| id.contains(m)) || id.ends_with("-image")
}

/// Modèles de conversation d'une liste `/models` (LM Studio natif, API OpenAI, ou API native
/// de Gemini avec `supportedGenerationMethods`), ceux qui lisent les images d'abord. Pour
/// OpenRouter, seuls les gratuits (et `garder`) restent. Les modèles incompatibles
/// ([`modele_incompatible`]) sont écartés.
fn modeles_disponibles(v: &Value, service: Option<Service>, garder: &str) -> Vec<ModeleDisponible> {
    let liste = v
        .get("data")
        .or_else(|| v.get("models"))
        .and_then(Value::as_array);
    let mut modeles: Vec<ModeleDisponible> = liste
        .map(|l| {
            l.iter()
                .filter(|m| m.get("type").and_then(Value::as_str) != Some("embeddings"))
                .filter(|m| {
                    service != Some(Service::OpenRouter)
                        || gratuit_openrouter(m)
                        || m.get("id").and_then(Value::as_str) == Some(garder)
                })
                // Gemini (API native) dit ce que le modèle sait faire : il faut generateContent.
                .filter(|m| {
                    m.get("supportedGenerationMethods")
                        .and_then(Value::as_array)
                        .is_none_or(|g| g.iter().any(|x| x == "generateContent"))
                })
                // OpenRouter : le modèle doit répondre en texte.
                .filter(|m| {
                    m.pointer("/architecture/output_modalities")
                        .and_then(Value::as_array)
                        .is_none_or(|o| o.iter().any(|x| x == "text"))
                })
                // Groq : les modèles retirés sont marqués inactifs.
                .filter(|m| m.get("active").and_then(Value::as_bool) != Some(false))
                .filter_map(|m| {
                    let type_ = m.get("type").and_then(Value::as_str);
                    // OpenRouter dit ce que le modèle accepte en entrée.
                    let entrees = m
                        .pointer("/architecture/input_modalities")
                        .and_then(Value::as_array);
                    let vision = match (type_, entrees) {
                        (Some(t), _) => Some(t == "vlm"),
                        (None, Some(e)) => Some(e.iter().any(|x| x == "image")),
                        (None, None) => None,
                    };
                    let id = m.get("id").or_else(|| m.get("name"))?.as_str()?;
                    // Gemini préfixe ses identifiants de « models/ ».
                    let id = id.strip_prefix("models/").unwrap_or(id);
                    Some(ModeleDisponible {
                        id: id.to_owned(),
                        vision,
                        charge: m
                            .get("state")
                            .and_then(Value::as_str)
                            .map(|s| s == "loaded"),
                    })
                })
                .filter(|m| !modele_incompatible(&m.id))
                .collect()
        })
        .unwrap_or_default();
    // Le modèle conseillé du service en tête, puis ceux qui lisent les images, puis ceux déjà
    // chargés ; l'ordre du service sinon.
    let conseille = service.map(Service::modele_par_defaut).unwrap_or_default();
    modeles.sort_by_key(|m| {
        (
            conseille.is_empty() || m.id != conseille,
            m.vision != Some(true),
            m.charge != Some(true),
        )
    });
    modeles
}

/// « Tester la connexion » d'un service compatible OpenAI (LM Studio : `service` vaut `None`).
fn resultat_liste(service: Option<Service>, modele: &str, v: &Value) -> ResultatTest {
    let nom = match service {
        None => "LM Studio",
        Some(Service::Autre) => "Le service",
        Some(s) => s.nom(),
    };
    let modele = modele.trim();
    let modeles = modeles_disponibles(v, service, modele);
    let connu = modeles.iter().any(|m| m.id == modele);
    let par_defaut = service.map(Service::modele_par_defaut).unwrap_or_default();
    let modele_propose = if connu {
        Some(modele.to_owned())
    } else if !par_defaut.is_empty() && modeles.iter().any(|m| m.id == par_defaut) {
        Some(par_defaut.to_owned())
    } else {
        modeles.first().map(|m| m.id.clone())
    };
    let images = modeles.iter().filter(|m| m.vision == Some(true)).count();
    let gratuits = if service == Some(Service::OpenRouter) {
        " gratuit"
    } else {
        " disponible"
    };
    let mut message = match (modeles.len(), service) {
        (0, None) => "LM Studio répond, mais aucun modèle n'est installé : téléchargez-en un qui \
         lit les images (par exemple Qwen2.5-VL)."
            .to_owned(),
        (0, Some(Service::Ollama)) => "Ollama répond, mais aucun modèle n'est installé : dans \
         un terminal, tapez par exemple « ollama pull qwen2.5vl » (il lit les images)."
            .to_owned(),
        (0, Some(Service::OpenRouter)) => {
            "OpenRouter répond, mais ne propose aucun modèle gratuit en ce moment.".to_owned()
        }
        (0, _) => format!("{nom} répond, mais ne propose aucun modèle."),
        (n, _) => format!(
            "{nom} répond : {n} modèle{}{gratuits}{}",
            if n > 1 { "s" } else { "" },
            if n > 1 { "s" } else { "" }
        ),
    };
    if !modeles.is_empty() {
        if modeles.iter().any(|m| m.vision.is_some()) {
            message.push_str(&match images {
                0 => ", mais aucun ne lit les images : il en faut un pour les tickets.".into(),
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
    ResultatTest {
        message,
        modeles,
        modele_propose,
    }
}

pub(crate) fn erreur_http(statut: u16, corps: &str) -> ErreurIa {
    let detail = serde_json::from_str::<Value>(corps)
        .ok()
        .and_then(|v| {
            // Gemini renvoie parfois une liste : `[{"error": {...}}]`.
            let v = match v {
                Value::Array(l) => l.into_iter().next()?,
                v => v,
            };
            v.pointer("/error/message")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| corps.chars().take(200).collect());
    let d = detail.to_lowercase();
    let modele_inadapte = d.contains("bidigeneratecontent")
        || d.contains("live api")
        || d.contains("not supported for generatecontent")
        || d.contains("does not support chat")
        || d.contains("not a chat model")
        || d.contains("only supports")
        || (d.contains("model") && d.contains("not supported"));
    match statut {
        400 | 404 | 422 if modele_inadapte => ErreurIa::Configuration(format!(
            "ce modèle ne convient pas : c'est un modèle de conversation en direct, de voix, \
             d'images ou d'embeddings. Cliquez sur « Tester la connexion » et choisissez un autre \
             modèle dans la liste ({detail})"
        )),
        401 | 403 => ErreurIa::Configuration(format!("clé d'API refusée ({detail})")),
        404 => ErreurIa::Configuration(format!("modèle introuvable ({detail})")),
        429 => ErreurIa::Injoignable(format!("trop de demandes, réessayez plus tard ({detail})")),
        400 => ErreurIa::Configuration(format!("demande refusée par le service ({detail})")),
        _ => ErreurIa::Injoignable(format!("erreur {statut} : {detail}")),
    }
}

/// Lit la réponse de « Tester la connexion » (pour LM Studio : `/api/v0/models` ou
/// `/v1/models`, les deux formes sont comprises ; pour les services compatibles : `/models`).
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
        ReglagesIa::LmStudio { modele, .. } | ReglagesIa::Compatible { modele, .. } => {
            let v: Value = serde_json::from_str(corps)
                .map_err(|e| ErreurIa::ReponseInvalide(e.to_string()))?;
            let service = match reglages {
                ReglagesIa::Compatible { service, .. } => Some(*service),
                _ => None,
            };
            Ok(resultat_liste(service, modele, &v))
        }
        ReglagesIa::Claude { modele } => {
            let v: Value = serde_json::from_str(corps)
                .map_err(|e| ErreurIa::ReponseInvalide(e.to_string()))?;
            Ok(resultat_claude(modele, &v))
        }
        ReglagesIa::AgentAcp { modele } => resultat_test_acp(modele, corps),
    }
}

/// « Tester la connexion » de Claude : les modèles ouverts à cette clé, du plus récent au plus
/// ancien. Le modèle choisi est gardé ; sans choix, ou s'il a été retiré, le dernier Opus est
/// proposé.
fn resultat_claude(modele: &str, v: &Value) -> ResultatTest {
    let mut liste: Vec<&Value> = v
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect();
    // Dates ISO 8601 : l'ordre du texte est celui du temps.
    let date = |m: &Value| {
        m.get("created_at")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    liste.sort_by_key(|m| std::cmp::Reverse(date(m)));
    let modeles: Vec<ModeleDisponible> = liste
        .iter()
        .filter_map(|m| {
            Some(ModeleDisponible {
                id: m.get("id")?.as_str()?.to_owned(),
                vision: m
                    .pointer("/capabilities/image_input/supported")
                    .and_then(Value::as_bool),
                charge: None,
            })
        })
        .collect();
    let modele = modele.trim();
    // Un nom court (« claude-haiku-4-5 ») désigne le modèle daté de la liste.
    let connu = modeles.iter().any(|m| {
        m.id.strip_prefix(modele).is_some_and(|r| {
            r.is_empty() || (r.len() == 9 && r.starts_with('-') && r[1..].parse::<u32>().is_ok())
        })
    });
    let dernier = modeles
        .iter()
        .find(|m| m.id.starts_with("claude-opus-"))
        .or(modeles.first())
        .map(|m| m.id.clone());
    let (message, modele_propose) = match dernier {
        None => ("Connexion à Claude réussie.".to_owned(), None),
        Some(d) if modele.is_empty() => (
            format!("Connexion à Claude réussie. Modèle proposé : {d}."),
            Some(d),
        ),
        Some(d) if !connu => (
            format!(
                "Connexion à Claude réussie, mais le modèle « {modele} » n'est plus proposé. \
                 Modèle conseillé : {d}."
            ),
            Some(d),
        ),
        Some(d) if modele.starts_with("claude-opus-") && d != modele => (
            format!(
                "Connexion à Claude réussie ({modele}). Un modèle plus récent est dans la \
                 liste : {d}."
            ),
            Some(modele.to_owned()),
        ),
        Some(_) => (
            format!("Connexion à Claude réussie ({modele})."),
            Some(modele.to_owned()),
        ),
    };
    ResultatTest {
        message,
        modeles,
        modele_propose,
    }
}

/// « Tester la connexion » de l'agent ACP : l'adaptateur a démarré, ouvert une session et
/// répondu ; la liste des modèles vient de la session.
fn resultat_test_acp(modele: &str, corps: &str) -> Result<ResultatTest, ErreurIa> {
    crate::acp::texte_du_corps(corps)?;
    let v: Value =
        serde_json::from_str(corps).map_err(|e| ErreurIa::ReponseInvalide(e.to_string()))?;
    let champ = |c: &str| {
        v.get(c)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let (agent, version) = (champ("agent"), champ("version"));
    let qui = match (agent.is_empty(), version.is_empty()) {
        (true, _) => "l'adaptateur".to_owned(),
        (false, true) => agent,
        (false, false) => format!("{agent} {version}"),
    };
    let modeles: Vec<ModeleDisponible> = v
        .get("modeles")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|id| ModeleDisponible {
            id: id.to_owned(),
            vision: None,
            charge: None,
        })
        .collect();
    let modele = modele.trim();
    let modele_propose = if modele.is_empty() {
        modeles.first().map(|m| m.id.clone())
    } else {
        modeles
            .iter()
            .find(|m| m.id == modele)
            .map(|m| m.id.clone())
    };
    Ok(ResultatTest {
        message: format!(
            "L'agent ACP répond ({qui}) et Claude accepte la connexion (clé d'API ou abonnement)."
        ),
        modeles,
        modele_propose,
    })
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
    /// Ligne imprimée d'où vient le total (« NET A PAYER 42,17 »).
    #[serde(default)]
    ligne_total: Option<String>,
    devise: String,
    moyen_paiement: Option<String>,
    /// Chèque : numéro et titulaire du compte (absents d'un ticket).
    #[serde(default)]
    numero_cheque: Option<String>,
    #[serde(default)]
    emetteur_cheque: Option<String>,
    articles: Vec<ArticleBrut>,
    confiance: Option<ConfianceBrute>,
}

pub(crate) fn non_vide(t: Option<String>) -> Option<String> {
    t.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

/// Dernier montant d'une ligne imprimée, en centimes : « NET A PAYER 1 234,56 EUR » donne
/// 123456. Il faut des centimes (deux chiffres après la virgule ou le point).
pub(crate) fn dernier_montant(ligne: &str) -> Option<i64> {
    let c: Vec<char> = ligne.chars().collect();
    let mut i = c.len();
    while i > 0 {
        i -= 1;
        // Cherche « d,dd » ou « d.dd » en partant de la fin.
        if i >= 3
            && c[i].is_ascii_digit()
            && c[i - 1].is_ascii_digit()
            && matches!(c[i - 2], ',' | '.')
            && c[i - 3].is_ascii_digit()
            && c.get(i + 1).is_none_or(|n| !n.is_ascii_digit())
        {
            let centimes = (c[i - 1] as i64 - '0' as i64) * 10 + (c[i] as i64 - '0' as i64);
            // Partie entière, avec séparateurs de milliers (espace ou point) suivis de 3 chiffres :
            // « 3 12,50 » (quantité puis prix) donne 12,50, pas 312,50.
            let mut euros = 0i64;
            let mut puissance = 1i64;
            let mut groupe = 0; // chiffres lus depuis le dernier séparateur
            let mut j = i - 3;
            loop {
                let ch = c[j];
                if ch.is_ascii_digit() {
                    euros += (ch as i64 - '0' as i64) * puissance;
                    puissance = puissance.checked_mul(10)?;
                    groupe += 1;
                } else if matches!(ch, ' ' | '\u{a0}' | '\u{202f}' | '.')
                    && groupe == 3
                    && j > 0
                    && c[j - 1].is_ascii_digit()
                {
                    groupe = 0;
                } else {
                    break;
                }
                if j == 0 {
                    break;
                }
                j -= 1;
            }
            return euros.checked_mul(100)?.checked_add(centimes);
        }
    }
    None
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
    // Contrôle de cohérence : le montant imprimé sur la ligne du total l'emporte sur celui que le
    // modèle a mis à part (qui peut être une addition des articles). Une ligne de sous-total, de
    // frais ou de taxes recopiée par erreur n'est pas le total : elle est écartée.
    let ligne_douteuse = brut
        .ligne_total
        .as_deref()
        .filter(|l| pas_une_ligne_de_total(l));
    let total = brut
        .ligne_total
        .as_deref()
        .filter(|l| !pas_une_ligne_de_total(l))
        .and_then(dernier_montant)
        .filter(|&m| m > 0)
        .unwrap_or(brut.total_centimes);
    // Le modèle a pris le sous-total (même montant que la ligne écartée) : le total passe en
    // orange sur l'écran de validation pour être vérifié.
    let total_douteux = ligne_douteuse.and_then(dernier_montant) == Some(total);
    Ok(TicketExtrait {
        commercant: non_vide(brut.commercant),
        date,
        total_ttc: Montant::centimes(total),
        devise,
        moyen_paiement: non_vide(brut.moyen_paiement),
        numero_cheque: brut
            .numero_cheque
            .as_deref()
            .and_then(crate::numero_de_cheque),
        emetteur_cheque: non_vide(brut.emetteur_cheque),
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
                    (
                        "total".into(),
                        if total_douteux {
                            borne(c.total).min(30)
                        } else {
                            borne(c.total)
                        },
                    ),
                ]
            })
            .unwrap_or_default(),
    })
}

/// La ligne recopiée comme « ligne du total » est en fait un sous-total, des frais, une remise
/// ou une ligne de taxes (« Sous-total 31,92 € », « Expédition 3,90 € », « TVA 20 % 5,97 »).
pub(crate) fn pas_une_ligne_de_total(ligne: &str) -> bool {
    let l: String = ligne
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            '-' | '/' | '_' | '.' | ':' => ' ',
            c => c,
        })
        .collect();
    let mots: Vec<&str> = l.split_whitespace().collect();
    let debut = |m: &[&str]| mots.starts_with(m);
    debut(&["sous", "total"])
        || debut(&["s", "total"])
        || debut(&["subtotal"])
        || debut(&["sub", "total"])
        || [
            "expedition",
            "livraison",
            "port",
            "tva",
            "ht",
            "taxes",
            "taxe",
            "remise",
            "remises",
            "economies",
            "economie",
            "rendu",
            "reduction",
            "offre",
        ]
        .iter()
        .any(|m| mots.first() == Some(m))
        || debut(&["frais", "de", "port"])
        || debut(&["frais", "d", "expedition"])
        || debut(&["frais", "de", "livraison"])
        || debut(&["total", "ht"])
        || debut(&["montant", "ht"])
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
    if let ReglagesIa::AgentAcp { .. } = reglages {
        return crate::acp::texte_du_corps(corps);
    }
    let v: Value =
        serde_json::from_str(corps).map_err(|e| ErreurIa::ReponseInvalide(e.to_string()))?;
    match reglages {
        // L'agent ACP est lu plus haut.
        ReglagesIa::Desactivee | ReglagesIa::AgentAcp { .. } => return Err(ErreurIa::Desactivee),
        ReglagesIa::LmStudio { .. } | ReglagesIa::Compatible { .. } => v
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

    #[test]
    fn dernier_montant_de_la_ligne_du_total() {
        assert_eq!(dernier_montant("NET A PAYER 42,17"), Some(4217));
        assert_eq!(dernier_montant("Total TTC : 1 234,56 EUR"), Some(123456));
        assert_eq!(dernier_montant("TOTAL CB 1.234,50€"), Some(123450));
        assert_eq!(dernier_montant("Montant payé 89.00"), Some(8900));
        assert_eq!(dernier_montant("TOTAL"), None);
        assert_eq!(dernier_montant("TOTAL 3 12,50"), Some(1250));
    }

    #[test]
    fn le_total_imprime_l_emporte_sur_la_somme_des_articles() {
        // Le modèle a additionné les articles (52,17) au lieu du net à payer après remise.
        let t = ticket_depuis_json(
            r#"{"commercant": "Carrefour", "date": "2026-11-28", "total_centimes": 5217,
                "ligne_total": "NET A PAYER 42,17", "devise": "EUR", "moyen_paiement": "CB",
                "articles": [{"libelle": "Lessive", "quantite": 1, "prix_centimes": 5217,
                              "categorie": null}],
                "confiance": {"commercant": 90, "date": 90, "total": 90}}"#,
        )
        .unwrap();
        assert_eq!(t.total_ttc, Montant::centimes(4217));
        // Sans ligne du total (ancienne réponse), le total du modèle reste.
        let t = ticket_depuis_json(
            r#"{"commercant": null, "date": null, "total_centimes": 1250, "devise": "EUR",
                "moyen_paiement": null, "articles": [], "confiance": null}"#,
        )
        .unwrap();
        assert_eq!(t.total_ttc, Montant::centimes(1250));
    }

    #[test]
    fn commande_en_ligne_le_total_paye_pas_le_sous_total() {
        // Capture d'une commande en ligne : sous-total 31,92 €, expédition 3,90 €, total payé
        // 35,82 €. Le modèle a recopié la ligne du sous-total : elle est écartée.
        let reponse = |total: i64, ligne: &str| {
            ticket_depuis_json(&format!(
                r#"{{"commercant": "Hopoli", "date": "2026-12-10", "total_centimes": {total},
                    "ligne_total": "{ligne}", "devise": "EUR", "moyen_paiement": "MasterCard",
                    "articles": [{{"libelle": "Enfile-couette", "quantite": 1,
                                  "prix_centimes": 3192, "categorie": null}}],
                    "confiance": {{"commercant": 90, "date": 90, "total": 90}}}}"#
            ))
            .unwrap()
        };
        let total = |t: &TicketExtrait| t.confiance.iter().find(|c| c.0 == "total").unwrap().1;
        // Total juste mais mauvaise ligne recopiée : le total du modèle est gardé.
        let t = reponse(3582, "Sous-total 31,92 €");
        assert_eq!(t.total_ttc, Montant::centimes(3582));
        assert_eq!(total(&t), 90);
        // Le modèle a pris le sous-total : il reste, mais en orange (confiance basse).
        let t = reponse(3192, "Sous-total 31,92 €");
        assert_eq!(t.total_ttc, Montant::centimes(3192));
        assert!(total(&t) <= 30);
        // Ligne du total payé : elle l'emporte sur un sous-total mis à part.
        for ligne in ["Total EUR 35,82 €", "35,82 € EUR · Payé · 10 déc."] {
            let t = reponse(3192, ligne);
            assert_eq!(t.total_ttc, Montant::centimes(3582), "{ligne}");
            assert_eq!(total(&t), 90);
        }
        for ligne in [
            "Sous-total 31,92 €",
            "SOUS TOTAL 31,92",
            "S/TOTAL 31,92",
            "Subtotal 31.92",
            "Expédition 3,90 €",
            "Frais de port 3,90",
            "TVA 20% 5,97",
            "Total HT 29,85",
        ] {
            assert!(pas_une_ligne_de_total(ligne), "{ligne}");
        }
        for ligne in [
            "Total EUR 35,82 €",
            "NET A PAYER 42,17",
            "Montant payé 89.00",
            "TOTAL TTC 4,50",
            "Total de la commande 35,82 €",
        ] {
            assert!(!pas_une_ligne_de_total(ligne), "{ligne}");
        }
    }

    #[test]
    fn titre_propre_nettoie_la_reponse_du_modele() {
        assert_eq!(
            titre_propre("« Ticket Carrefour du 28 novembre ».").as_deref(),
            Some("Ticket Carrefour du 28 novembre")
        );
        assert_eq!(
            titre_propre("Titre : dépenses restaurants 2026\n\nExplication…").as_deref(),
            Some("Dépenses restaurants 2026")
        );
        assert_eq!(
            titre_propre("<think>je réfléchis</think>\n**Facture EDF novembre**").as_deref(),
            Some("Facture EDF novembre")
        );
        assert_eq!(titre_propre("   \n  "), None);
        assert_eq!(titre_propre(&"mot ".repeat(30)), None);
    }

    #[test]
    fn requete_titre_reprend_question_et_reponse() {
        let r = requete_titre(
            &ReglagesIa::LmStudio {
                adresse: "http://localhost:1234".into(),
                modele: "m".into(),
            },
            None,
            "Combien au restaurant ?",
            "186,40 €",
        )
        .unwrap();
        let corps = r.corps.unwrap().to_string();
        assert!(corps.contains("Combien au restaurant ?"));
        assert!(corps.contains("186,40 €"));
        assert!(corps.contains("titre"));
    }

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
    fn transcription_des_pages_scannees_pour_chaque_fournisseur() {
        let pages = vec![b"jpeg".to_vec(), b"foo".to_vec()];
        // LM Studio : deux images après le texte, sans schéma JSON imposé.
        let r = requete_transcription(&lm(), None, &pages).unwrap();
        assert_eq!(r.url, "http://localhost:1234/v1/chat/completions");
        let corps = r.corps.unwrap();
        let contenu = corps["messages"][1]["content"].as_array().unwrap();
        assert_eq!(contenu.len(), 3);
        assert_eq!(
            contenu[2]["image_url"]["url"],
            "data:image/jpeg;base64,Zm9v"
        );
        assert!(corps.get("response_format").is_none());
        assert!(corps["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("2 pages à recopier"));
        // Claude : images puis texte, avec la clé.
        let r = requete_transcription(&claude(), Some("sk-test"), &pages).unwrap();
        let corps = r.corps.unwrap();
        assert_eq!(corps["messages"][0]["content"][1]["type"], "image");
        assert_eq!(corps["messages"][0]["content"][2]["type"], "text");
        assert!(corps.get("output_config").is_none());
        // Agent ACP : images en blocs, clé hors du corps.
        let acp = ReglagesIa::AgentAcp {
            modele: String::new(),
        };
        let r = requete_transcription(&acp, Some("sk-ant-secret"), &pages[..1]).unwrap();
        let corps = r.corps.unwrap();
        assert!(!corps.to_string().contains("sk-ant-secret"));
        assert_eq!(corps["prompt"][0]["type"], "image");
        assert!(corps["consigne"]
            .as_str()
            .unwrap()
            .contains("1 page à recopier"));
        // Réponse : le texte recopié, refusé s'il est vide.
        let reponse = json!({"choices": [{"message": {"content": "  --- Page 1 ---\nEDF  "}}]});
        assert_eq!(
            lire_reponse_transcription(&lm(), 200, &reponse.to_string()).unwrap(),
            "--- Page 1 ---\nEDF"
        );
        let vide = json!({"choices": [{"message": {"content": " "}}]});
        assert!(lire_reponse_transcription(&lm(), 200, &vide.to_string()).is_err());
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
        assert_eq!(corps["model"], MODELE_CLAUDE);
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
            numero_cheque: None,
            emetteur_cheque: None,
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
    fn cheque_lu_par_l_ia() {
        let cheque = r#"{"commercant":"Garage Martin","date":"2026-12-10","total_centimes":12550,
            "ligne_total":null,"devise":"EUR","moyen_paiement":"Chèque",
            "numero_cheque":"N° 8 123 456","emetteur_cheque":" M. Jean Exemple ",
            "articles":[],"confiance":{"commercant":70,"date":90,"total":85}}"#;
        let corps =
            json!({"stop_reason": "end_turn", "content": [{"type": "text", "text": cheque}]})
                .to_string();
        let t = lire_reponse_ticket(&claude(), 200, &corps).unwrap();
        assert_eq!(t.numero_cheque.as_deref(), Some("8123456"));
        assert_eq!(t.emetteur_cheque.as_deref(), Some("M. Jean Exemple"));
        assert_eq!(t.total_ttc, Montant::centimes(12_550));
        assert!(t.est_un_cheque());
        // Un ticket lu sans ces champs (ancien modèle, schéma non strict) reste un ticket.
        let t = lire_reponse_ticket(
            &lm(),
            200,
            &json!({"choices": [{"message": {"content": TICKET}}]}).to_string(),
        )
        .unwrap();
        assert!(!t.est_un_cheque());
        // Le schéma strict demande les deux champs et la consigne explique le chèque.
        let schema = schema_ticket();
        assert!(schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("numero_cheque")));
        assert!(CONSIGNE.contains("chèque bancaire"));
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
        assert_eq!(r.url, "https://api.anthropic.com/v1/models?limit=1000");
        let liste = r#"{"data":[
            {"id":"claude-opus-5-5","created_at":"2026-08-01T00:00:00Z"},
            {"id":"claude-haiku-4-5-20251001","created_at":"2025-10-01T00:00:00Z"},
            {"id":"claude-sonnet-9","created_at":"2028-02-01T00:00:00Z"},
            {"id":"claude-opus-9","created_at":"2028-01-01T00:00:00Z",
             "capabilities":{"image_input":{"supported":true}}}]}"#;
        let test = |modele: &str| {
            let r = ReglagesIa::Claude {
                modele: modele.into(),
            };
            lire_reponse_test(&r, 200, liste).unwrap()
        };
        let t = test("");
        assert_eq!(t.modele_propose.as_deref(), Some("claude-opus-9"));
        assert_eq!(t.modeles[1].vision, Some(true));
        let t = test("claude-opus-5-5");
        assert_eq!(t.modele_propose.as_deref(), Some("claude-opus-5-5"));
        assert!(t.message.contains("plus récent") && t.message.contains("claude-opus-9"));
        let t = test("claude-haiku-4-5");
        assert_eq!(t.modele_propose.as_deref(), Some("claude-haiku-4-5"));
        let t = test("claude-opus-4");
        assert!(t.message.contains("n'est plus proposé"), "{}", t.message);
        assert_eq!(t.modele_propose.as_deref(), Some("claude-opus-9"));
        let refus = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        let e = lire_reponse_test(&claude(), 401, refus)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("clé d'API refusée") && e.contains("invalid x-api-key"),
            "{e}"
        );
    }

    fn compatible(service: Service) -> ReglagesIa {
        ReglagesIa::Compatible {
            service,
            adresse: service.adresse_par_defaut().into(),
            modele: String::new(),
        }
    }

    #[test]
    fn racine_et_adresse_locale() {
        assert_eq!(
            racine_api("http://localhost:8080"),
            "http://localhost:8080/v1"
        );
        assert_eq!(
            racine_api("http://localhost:11434/v1/"),
            "http://localhost:11434/v1"
        );
        assert_eq!(
            racine_api("https://api.groq.com/openai/v1/chat/completions"),
            "https://api.groq.com/openai/v1"
        );
        assert!(adresse_locale("http://localhost:11434/v1"));
        assert!(adresse_locale("http://127.0.0.1:8080"));
        assert!(adresse_locale("http://[::1]:8080/v1"));
        assert!(!adresse_locale("https://openrouter.ai/api/v1"));
        assert!(!adresse_locale("http://localhost.exemple.com/v1"));
        assert!(!adresse_locale("http://127.0.0.1.nip.io/v1"));
        assert!(adresse_locale("http://127.0.0.2:1234"));
        // Un identifiant devant l'arobase n'est pas la machine jointe.
        assert!(!adresse_locale("http://localhost:80@exemple.com/v1"));
        assert!(!adresse_locale("http://localhost\\@exemple.com/v1"));
        assert!(!adresse_locale("http://exemple.com?@localhost/v1"));
        assert!(!adresse_locale(""));
    }

    #[test]
    fn cle_et_donnees_jamais_en_clair_sur_internet() {
        for ok in [
            "https://api.groq.com/openai/v1",
            "http://localhost:1234",
            "http://192.168.1.20:8080",
            "http://10.0.0.4/v1",
            "http://100.100.1.2:11434",
            "http://[fd00::1]:11434",
            "http://nas:11434/v1",
            "http://pc-salon.local:11434",
        ] {
            assert!(adresse_sure(ok).is_ok(), "{ok}");
        }
        for refusee in [
            "http://api.exemple.com/v1",
            "HTTP://8.8.8.8/v1",
            "http://192.168.1.20.nip.io/v1",
            "http://192.168.1.20@exemple.com/v1",
            "ftp://exemple.com",
            "api.exemple.com/v1",
        ] {
            assert!(adresse_sure(refusee).is_err(), "{refusee}");
        }
        // La clé n'apparaît pas dans un affichage de débogage.
        let r = RequeteHttp {
            methode: "POST",
            url: "https://x".into(),
            entetes: vec![("x-api-key".into(), "sk-secret".into())],
            corps: None,
        };
        assert!(!format!("{r:?}").contains("sk-secret"));
    }

    #[test]
    fn services_en_ligne_avec_cle_bearer() {
        // Sans clé : refus clair, avant tout envoi.
        let e = requete_ticket(&compatible(Service::Gemini), None, b"x", &[])
            .unwrap_err()
            .to_string();
        assert!(e.contains("clé d'API Google Gemini"), "{e}");
        let r = requete_ticket(&compatible(Service::Gemini), Some(" AIza "), b"x", &[]).unwrap();
        assert_eq!(
            r.url,
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
        );
        assert!(r
            .entetes
            .contains(&("authorization".into(), "Bearer AIza".into())));
        let corps = r.corps.unwrap();
        assert_eq!(corps["model"], "gemini-flash-latest");
        assert_eq!(corps["response_format"]["type"], "json_schema");

        let r = requete_test(&compatible(Service::OpenRouter), Some("sk-or")).unwrap();
        assert_eq!(
            (r.methode, r.url.as_str()),
            ("GET", "https://openrouter.ai/api/v1/models")
        );
        assert!(r.entetes.contains(&("x-title".into(), "Pointo".into())));
        assert!(r.entetes.iter().all(|(n, _)| n != "content-type"));

        let r = requete_ticket(&compatible(Service::Groq), Some("gsk"), b"x", &[]).unwrap();
        assert_eq!(r.url, "https://api.groq.com/openai/v1/chat/completions");
    }

    #[test]
    fn ollama_et_autre_sans_cle() {
        let r = requete_ticket(&compatible(Service::Ollama), None, b"x", &[]).unwrap();
        assert_eq!(r.url, "http://localhost:11434/v1/chat/completions");
        assert!(r.entetes.iter().all(|(n, _)| n != "authorization"));
        let autre = ReglagesIa::Compatible {
            service: Service::Autre,
            adresse: "http://192.168.1.20:8080".into(),
            modele: "mistral".into(),
        };
        let r = requete_ticket(&autre, None, b"x", &[]).unwrap();
        assert_eq!(r.url, "http://192.168.1.20:8080/v1/chat/completions");
        assert!(!autre.local());
        let sans_adresse = ReglagesIa::Compatible {
            service: Service::Autre,
            adresse: " ".into(),
            modele: "m".into(),
        };
        assert!(matches!(
            requete_ticket(&sans_adresse, None, b"x", &[]),
            Err(ErreurIa::Configuration(_))
        ));
        // La réponse se lit comme celle de LM Studio.
        let corps = json!({"choices": [{"message": {"content": TICKET}}]}).to_string();
        let t = lire_reponse_ticket(&compatible(Service::Ollama), 200, &corps).unwrap();
        assert_eq!(t.total_ttc, Montant::centimes(1_534));
    }

    #[test]
    fn schema_strict_refuse_puis_rejoue_dans_la_consigne() {
        let refus =
            r#"{"error":{"message":"response_format json_schema is not supported by this model"}}"#;
        assert!(format_refuse(400, refus));
        assert!(!format_refuse(401, refus));
        assert!(!format_refuse(400, r#"{"error":{"message":"bad image"}}"#));
        let r = requete_ticket(&compatible(Service::Groq), Some("k"), b"x", &[]).unwrap();
        let rejouee = sans_schema_strict(&r).unwrap();
        let corps = rejouee.corps.unwrap();
        assert!(corps.get("response_format").is_none());
        let consigne = corps["messages"][0]["content"].as_str().unwrap();
        assert!(consigne.contains("objet JSON") && consigne.contains("total_centimes"));
        assert_eq!(rejouee.url, r.url);
        let test = requete_test(&compatible(Service::Groq), Some("k")).unwrap();
        assert!(sans_schema_strict(&test).is_none());
    }

    #[test]
    fn modeles_gratuits_d_openrouter_et_gemini() {
        let liste = r#"{"data":[
            {"id":"anthropic/claude-x","pricing":{"prompt":"0.000003","completion":"0.000015"},
             "architecture":{"input_modalities":["text","image"]}},
            {"id":"meta-llama/llama-3.3-70b-instruct:free","pricing":{"prompt":"0","completion":"0"},
             "architecture":{"input_modalities":["text"]}},
            {"id":"openrouter/free","pricing":{"prompt":"0","completion":"0"},
             "architecture":{"input_modalities":["text","image"]}}]}"#;
        let t = lire_reponse_test(&compatible(Service::OpenRouter), 200, liste).unwrap();
        let ids: Vec<_> = t.modeles.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            ["openrouter/free", "meta-llama/llama-3.3-70b-instruct:free"]
        );
        assert_eq!(t.modele_propose.as_deref(), Some("openrouter/free"));
        assert!(t.message.contains("2 modèles gratuits"), "{}", t.message);

        let gemini = r#"{"object":"list","data":[{"id":"models/gemini-flash-latest"},
            {"id":"models/text-embedding-004"},{"id":"models/gemini-pro-latest"}]}"#;
        let t = lire_reponse_test(&compatible(Service::Gemini), 200, gemini).unwrap();
        let ids: Vec<_> = t.modeles.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["gemini-flash-latest", "gemini-pro-latest"]);
        assert_eq!(t.modele_propose.as_deref(), Some("gemini-flash-latest"));
        assert!(
            t.message.starts_with("Google Gemini répond"),
            "{}",
            t.message
        );

        let vide = lire_reponse_test(&compatible(Service::Ollama), 200, r#"{"data":[]}"#).unwrap();
        assert!(vide.message.contains("ollama pull"), "{}", vide.message);
    }

    #[test]
    fn gemini_liste_native_sans_modeles_live_ni_voix() {
        let r = requete_test(&compatible(Service::Gemini), Some(" AIza ")).unwrap();
        assert_eq!(
            r.url,
            "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000"
        );
        assert_eq!(r.entetes, vec![("x-goog-api-key".into(), "AIza".into())]);
        let native = r#"{"models":[
            {"name":"models/gemini-4-live","supportedGenerationMethods":["bidiGenerateContent"]},
            {"name":"models/gemini-pro-latest","supportedGenerationMethods":["generateContent","countTokens"]},
            {"name":"models/gemini-2.5-flash-preview-tts","supportedGenerationMethods":["generateContent"]},
            {"name":"models/gemini-2.5-flash-image","supportedGenerationMethods":["generateContent"]},
            {"name":"models/gemini-embedding-001","supportedGenerationMethods":["embedContent"]},
            {"name":"models/gemini-flash-latest","supportedGenerationMethods":["generateContent"]}]}"#;
        let choisi = ReglagesIa::Compatible {
            service: Service::Gemini,
            adresse: Service::Gemini.adresse_par_defaut().into(),
            modele: "gemini-4-live".into(),
        };
        let t = lire_reponse_test(&choisi, 200, native).unwrap();
        let ids: Vec<_> = t.modeles.iter().map(|m| m.id.as_str()).collect();
        // Le modèle conseillé en tête ; le modèle « live » choisi est écarté et remplacé.
        assert_eq!(ids, ["gemini-flash-latest", "gemini-pro-latest"]);
        assert_eq!(t.modele_propose.as_deref(), Some("gemini-flash-latest"));
        assert!(
            t.message.contains("« gemini-4-live » n'y est pas"),
            "{}",
            t.message
        );
    }

    #[test]
    fn groq_et_openrouter_sans_modeles_incompatibles() {
        let groq = r#"{"data":[{"id":"whisper-large-v3","active":true},
            {"id":"playai-tts","active":true},{"id":"meta-llama/llama-guard-4-12b","active":true},
            {"id":"llama-3.3-70b-versatile","active":true},{"id":"ancien","active":false},
            {"id":"meta-llama/llama-4-scout-17b-16e-instruct","active":true}]}"#;
        let t = lire_reponse_test(&compatible(Service::Groq), 200, groq).unwrap();
        let ids: Vec<_> = t.modeles.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "meta-llama/llama-4-scout-17b-16e-instruct",
                "llama-3.3-70b-versatile"
            ]
        );
        let openrouter = r#"{"data":[
            {"id":"x/dessin:free","pricing":{"prompt":"0","completion":"0"},
             "architecture":{"input_modalities":["text"],"output_modalities":["image"]}},
            {"id":"y/texte:free","pricing":{"prompt":"0","completion":"0"},
             "architecture":{"input_modalities":["text"],"output_modalities":["text"]}}]}"#;
        let t = lire_reponse_test(&compatible(Service::OpenRouter), 200, openrouter).unwrap();
        let ids: Vec<_> = t.modeles.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["y/texte:free"]);
    }

    #[test]
    fn modele_inadapte_explique_en_francais() {
        let corps = r#"[{"error":{"code":400,"message":"models/gemini-4-live only supports real-time bidirectional streaming via WebSocket (bidiGenerateContent). Please use the Gemini Live API","status":"INVALID_ARGUMENT"}}]"#;
        let e = lire_reponse_ticket(&compatible(Service::Gemini), 400, corps).unwrap_err();
        assert!(matches!(e, ErreurIa::Configuration(_)));
        let e = e.to_string();
        assert!(
            e.contains("ce modèle ne convient pas") && e.contains("Tester la connexion"),
            "{e}"
        );
        assert!(
            e.contains("bidiGenerateContent") && !e.contains("[{"),
            "{e}"
        );
        assert!(modele_incompatible("gemini-2.5-flash-native-audio-dialog"));
        assert!(!modele_incompatible("gemini-flash-latest"));
        assert!(!modele_incompatible("qwen2.5-vl-7b"));
    }

    #[test]
    fn agent_acp_ticket_avec_image_et_cle_hors_du_corps() {
        let r = ReglagesIa::AgentAcp {
            modele: String::new(),
        };
        let req = requete_ticket(&r, Some("sk-ant-secret-1234"), &[0xFF, 0xD8, 0xFF], &[]).unwrap();
        assert_eq!(req.methode, crate::acp::METHODE);
        assert_eq!(req.entetes[0].0, "ANTHROPIC_API_KEY");
        let corps = req.corps.unwrap();
        assert!(!corps.to_string().contains("sk-ant-secret-1234"));
        assert_eq!(corps["prompt"][0]["type"], "image");
        assert_eq!(corps["prompt"][0]["mimeType"], "image/jpeg");
        assert_eq!(corps["prompt"][0]["data"], "/9j/");
        assert!(corps["consigne"]
            .as_str()
            .unwrap()
            .contains("total_centimes"));
        // Réponse de l'agent, entourée de texte : l'objet est retrouvé.
        let reponse = json!({"arret": "end_turn", "texte": "Voici : {\"commercant\": \"Lidl\", \"date\": \"2026-11-28\", \"total_centimes\": 1250, \"devise\": \"EUR\", \"moyen_paiement\": null, \"articles\": [], \"confiance\": {\"commercant\": 90, \"date\": 80, \"total\": 95}}"});
        let t = lire_reponse_ticket(&r, 200, &reponse.to_string()).unwrap();
        assert_eq!(t.commercant.as_deref(), Some("Lidl"));
        assert_eq!(t.total_ttc, Montant::centimes(1250));
        // Sans clé : la demande part quand même, l'agent utilise l'abonnement Claude.
        assert!(requete_ticket(&r, None, &[1], &[])
            .unwrap()
            .entetes
            .is_empty());
    }

    #[test]
    fn agent_acp_tester_la_connexion() {
        let r = ReglagesIa::AgentAcp {
            modele: "sonnet".into(),
        };
        let req = requete_test(&r, Some("sk-ant-x")).unwrap();
        assert_eq!(req.url, crate::acp::URL_TEST);
        let corps = json!({"texte": "OK", "arret": "end_turn", "agent": "@agentclientprotocol/claude-agent-acp",
                           "version": "0.115.1", "modeles": ["default", "sonnet", "haiku"]});
        let t = lire_reponse_test(&r, 200, &corps.to_string()).unwrap();
        assert_eq!(
            t.message,
            "L'agent ACP répond (@agentclientprotocol/claude-agent-acp 0.115.1) et Claude accepte la connexion (clé d'API ou abonnement)."
        );
        assert_eq!(t.modeles.len(), 3);
        assert_eq!(t.modele_propose.as_deref(), Some("sonnet"));
        let r = ReglagesIa::AgentAcp {
            modele: String::new(),
        };
        let t = lire_reponse_test(&r, 200, &corps.to_string()).unwrap();
        assert_eq!(t.modele_propose.as_deref(), Some("default"));
    }
}

//! Réglages de l'IA (2.1, F-57 à F-59) : fournisseur choisi (désactivée, LM Studio, Ollama,
//! Gemini, Groq, OpenRouter, autre service compatible OpenAI ou Claude), mémorisé sur ce PC ;
//! clés d'API (une par service) dans le fichier de comptes ouvert (table `cle_api`, chiffrée
//! avec lui s'il est protégé), jamais dans les réglages du PC ; bouton « Tester la connexion ».

use std::path::PathBuf;

use pointo_ia::categorisation::{
    self, lire_reponse_categorisation, requete_categorisation, ExempleClassement,
    LigneACategoriser, PropositionIa,
};
use pointo_ia::client::{
    format_refuse, lire_reponse_test, lire_reponse_ticket, requete_modeles_openai, requete_test,
    requete_ticket, sans_schema_strict, RequeteHttp, ResultatTest,
};
use pointo_ia::{
    photo, verifier_coherence, ReglagesIa, ReglagesSecours, Service, TicketExtrait, COFFRE_CLAUDE,
};
use serde::Serialize;

use crate::session::Resultat;

/// Emplacement des réglages (`ia.json` dans le dossier de données de l'application), et
/// lectures de tickets en cours (Échap ou « Annuler » les arrête).
#[derive(Default)]
pub struct EtatIa {
    pub chemin: Option<PathBuf>,
    lectures: std::sync::Mutex<
        std::collections::HashMap<String, std::sync::Arc<crate::assistant::Arret>>,
    >,
}

impl EtatIa {
    pub fn nouveau(chemin: Option<PathBuf>) -> Self {
        Self {
            chemin,
            ..Self::default()
        }
    }

    /// Signal d'arrêt de la lecture du ticket `chemin` (remplace une lecture précédente).
    fn nouvelle_lecture(&self, chemin: &str) -> std::sync::Arc<crate::assistant::Arret> {
        let a = std::sync::Arc::new(crate::assistant::Arret::default());
        if let Ok(mut l) = self.lectures.lock() {
            if let Some(ancienne) = l.insert(chemin.to_owned(), a.clone()) {
                ancienne.demander();
            }
        }
        a
    }

    fn fin_de_lecture(&self, chemin: &str, arret: &std::sync::Arc<crate::assistant::Arret>) {
        if let Ok(mut l) = self.lectures.lock() {
            if l.get(chemin)
                .is_some_and(|a| std::sync::Arc::ptr_eq(a, arret))
            {
                l.remove(chemin);
            }
        }
    }

    /// IA de secours (`ia-secours.json`, à côté de `ia.json`).
    pub fn chemin_secours(&self) -> Option<PathBuf> {
        self.chemin
            .as_ref()
            .map(|c| c.with_file_name("ia-secours.json"))
    }

    /// IA à essayer dans l'ordre : l'IA par défaut, puis les secours si la bascule est active.
    pub fn candidats(&self) -> Vec<ReglagesIa> {
        lire_secours(self.chemin_secours().as_deref())
            .candidats(&lire_reglages(self.chemin.as_deref()))
    }

    /// Arrête la lecture de `chemin`, ou toutes (lot de tickets) si `None`.
    pub fn arreter_lectures(&self, chemin: Option<&str>) {
        if let Ok(mut l) = self.lectures.lock() {
            match chemin {
                Some(c) => {
                    if let Some(a) = l.remove(c) {
                        a.demander();
                    }
                }
                None => l.drain().for_each(|(_, a)| a.demander()),
            }
        }
    }
}

/// Lecture d'un ticket arrêtée par Échap ou « Annuler ».
pub const LECTURE_ANNULEE: &str = "Lecture annulée.";

#[derive(Serialize)]
pub struct VueIa {
    reglages: ReglagesIa,
    /// Services dont la clé est enregistrée : « claude », « gemini », « groq », « openrouter »,
    /// « autre ».
    cles_enregistrees: Vec<&'static str>,
    /// Un vrai fichier de comptes est ouvert (pas la démonstration) : la clé peut y être rangée.
    fichier_ouvert: bool,
    /// Le fichier ouvert est protégé (chiffré) : la clé l'est avec lui.
    fichier_protege: bool,
    /// Le module de lecture locale est installé et activé : il lit les tickets à la place de l'IA.
    ocr_actif: bool,
    /// IA de secours et bascule automatique.
    secours: ReglagesSecours,
}

pub fn lire_reglages(chemin: Option<&std::path::Path>) -> ReglagesIa {
    chemin
        .and_then(|c| std::fs::read_to_string(c).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn lire_secours(chemin: Option<&std::path::Path>) -> ReglagesSecours {
    chemin
        .and_then(|c| std::fs::read_to_string(c).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn ecrire_json(chemin: Option<&std::path::Path>, valeur: &impl Serialize) -> Resultat<()> {
    let chemin = chemin.ok_or("dossier de données introuvable")?;
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let texte = serde_json::to_string_pretty(valeur).map_err(|e| e.to_string())?;
    crate::session::ecrire_sans_risque(chemin, texte.as_bytes()).map_err(|e| e.to_string())
}

fn ecrire_reglages(chemin: Option<&std::path::Path>, r: &ReglagesIa) -> Resultat<()> {
    let chemin = chemin.ok_or("dossier de données introuvable")?;
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let texte = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
    crate::session::ecrire_sans_risque(chemin, texte.as_bytes()).map_err(|e| e.to_string())
}

/// Clé d'API du fournisseur réglé, lue dans le fichier de comptes ouvert (aucune pour un
/// modèle local ou sans fichier ouvert).
pub fn cle_du_fichier(comptes: &crate::session::Etat, reglages: &ReglagesIa) -> Option<String> {
    let nom = reglages.nom_coffre()?;
    comptes
        .avec(|s| s.fichier()?.cle_api(nom).map_err(|e| e.to_string()))
        .ok()
        .flatten()
}

/// Reprise des clés d'API des versions précédentes, rangées dans le gestionnaire d'identifiants
/// de Windows : à l'ouverture d'un fichier modifiable, chacune est copiée dans le fichier (sauf
/// s'il en a déjà une pour ce service), puis effacée du PC une fois en sécurité dans le fichier.
/// Rien n'est effacé si l'écriture échoue. Renvoie le nombre de clés reprises.
pub fn reprendre_cles_du_pc(f: &mut pointo_store::Fichier) -> usize {
    reprendre_cles(f, coffre::lire_nom, |nom| coffre::ecrire_nom(nom, None))
}

fn reprendre_cles(
    f: &mut pointo_store::Fichier,
    lire: impl Fn(&str) -> Option<String>,
    effacer: impl Fn(&str) -> Result<(), String>,
) -> usize {
    if f.lecture_seule() {
        return 0;
    }
    let mut reprises = 0;
    for (_, nom) in cles_possibles() {
        let Some(cle) = lire(nom) else { continue };
        let dans_le_fichier = match f.cle_api(nom) {
            Ok(Some(_)) => true,
            Ok(None) => {
                let ok = f.ecrire_cle_api(nom, Some(&cle)).is_ok();
                reprises += usize::from(ok);
                ok
            }
            Err(_) => false,
        };
        if dans_le_fichier {
            let _ = effacer(nom);
        }
    }
    reprises
}

/// Gestionnaire d'identifiants de Windows : mot de passe mémorisé d'un fichier protégé, et
/// anciennes clés d'API à reprendre (voir [`reprendre_cles_du_pc`]).
pub(crate) mod coffre {
    #[cfg(windows)]
    fn entree(nom: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new("Pointo", nom).map_err(|e| e.to_string())
    }

    /// Secret rangé sous `nom` dans le gestionnaire d'identifiants de Windows.
    #[cfg(windows)]
    pub fn lire_nom(nom: &str) -> Option<String> {
        entree(nom).ok()?.get_password().ok()
    }

    #[cfg(windows)]
    pub fn ecrire_nom(nom: &str, valeur: Option<&str>) -> Result<(), String> {
        let e = entree(nom)?;
        match valeur {
            Some(c) => e.set_password(c).map_err(|e| e.to_string()),
            None => match e.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(e.to_string()),
            },
        }
    }

    pub const DISPONIBLE: bool = cfg!(windows);

    #[cfg(not(windows))]
    pub fn lire_nom(_nom: &str) -> Option<String> {
        None
    }

    #[cfg(not(windows))]
    pub fn ecrire_nom(_nom: &str, valeur: Option<&str>) -> Result<(), String> {
        match valeur {
            None => Ok(()),
            Some(_) => Err("le gestionnaire d'identifiants n'existe que sous Windows".into()),
        }
    }
}

/// Nom court de chaque clé possible (pour l'interface) et son nom dans le coffre.
fn cles_possibles() -> Vec<(&'static str, &'static str)> {
    let mut cles = vec![("claude", COFFRE_CLAUDE)];
    for s in Service::TOUS {
        if let Some(nom) = s.nom_coffre() {
            cles.push((nom_service(s), nom));
        }
    }
    cles
}

fn nom_service(s: Service) -> &'static str {
    match s {
        Service::Ollama => "ollama",
        Service::Gemini => "gemini",
        Service::Groq => "groq",
        Service::OpenRouter => "openrouter",
        Service::Autre => "autre",
    }
}

#[tauri::command(async)]
pub fn reglages_ia(
    etat: tauri::State<'_, EtatIa>,
    ocr: tauri::State<'_, crate::ocr::EtatOcr>,
    comptes: tauri::State<'_, crate::session::Etat>,
) -> VueIa {
    // Sans fichier ouvert : aucune clé, rien à enregistrer.
    let (noms, fichier) = comptes
        .avec(|s| {
            let noms = s.fichier()?.noms_cles_api().map_err(|e| e.to_string())?;
            Ok((noms, s.etat()))
        })
        .map_or((Vec::new(), None), |(n, e)| (n, Some(e)));
    VueIa {
        ocr_actif: ocr.actif(),
        reglages: lire_reglages(etat.chemin.as_deref()),
        cles_enregistrees: cles_possibles()
            .into_iter()
            .filter(|(_, nom)| noms.iter().any(|n| n == nom))
            .map(|(court, _)| court)
            .collect(),
        fichier_ouvert: fichier.as_ref().is_some_and(|e| !e.demo),
        fichier_protege: fichier.is_some_and(|e| e.chiffre),
        secours: lire_secours(etat.chemin_secours().as_deref()),
    }
}

/// Enregistre les IA de secours et la bascule automatique (l'IA par défaut reste dans
/// `ia.json`, comme avant).
#[tauri::command(async)]
pub fn enregistrer_secours_ia(
    etat: tauri::State<'_, EtatIa>,
    reglages: ReglagesSecours,
) -> Resultat<()> {
    // L'agent ACP n'est plus dans la liste : son adaptateur peut s'arrêter tout de suite.
    let principale = lire_reglages(etat.chemin.as_deref());
    if !std::iter::once(&principale)
        .chain(&reglages.secours)
        .any(|r| matches!(r, ReglagesIa::AgentAcp { .. }))
    {
        arreter_agent_acp();
    }
    ecrire_json(etat.chemin_secours().as_deref(), &reglages)
}

/// Résultat obtenu en essayant les IA dans l'ordre.
#[derive(Debug, PartialEq, Eq)]
pub struct Essai<T> {
    pub valeur: T,
    /// Rang de l'IA qui a répondu dans la liste essayée.
    pub rang: usize,
    /// Phrase à afficher quand une autre IA que la première a répondu.
    pub bascule: Option<String>,
}

/// Essaie chaque IA dans l'ordre jusqu'à ce que l'une réponde (bascule automatique). Toute
/// panne d'une IA (injoignable, délai dépassé, clé refusée, quota, modèle absent, réponse
/// illisible) fait passer à la suivante ; un arrêt demandé (Échap, « Annuler », « Stop ») arrête
/// tout. Avec une seule IA, son erreur est rendue telle quelle, comme avant.
pub async fn essayer_dans_l_ordre<T, F, Fut>(
    candidats: &[ReglagesIa],
    mut essayer: F,
) -> Resultat<Essai<T>>
where
    F: FnMut(&ReglagesIa) -> Fut,
    Fut: std::future::Future<Output = Resultat<T>>,
{
    if candidats.is_empty() {
        return Err(MESSAGE_DESACTIVEE.into());
    }
    let mut pannes: Vec<(String, String)> = Vec::new();
    for (rang, r) in candidats.iter().enumerate() {
        match essayer(r).await {
            Ok(valeur) => {
                let bascule = (!pannes.is_empty()).then(|| message_bascule(r.nom(), &pannes));
                return Ok(Essai {
                    valeur,
                    rang,
                    bascule,
                });
            }
            Err(e) if e == crate::assistant::REPONSE_ARRETEE || e == LECTURE_ANNULEE => {
                return Err(e)
            }
            Err(e) => pannes.push((r.nom().to_owned(), e)),
        }
    }
    if let [(_, seule)] = &pannes[..] {
        return Err(seule.clone());
    }
    Err(format!(
        "Aucune IA n'a répondu. {}",
        pannes
            .iter()
            .map(|(nom, e)| format!("{nom} : {e}."))
            .collect::<Vec<_>>()
            .join(" ")
    ))
}

fn message_bascule(qui: &str, pannes: &[(String, String)]) -> String {
    format!(
        "Réponse de {qui} : {}",
        pannes
            .iter()
            .map(|(nom, e)| format!("{nom} n'a pas répondu ({e})"))
            .collect::<Vec<_>>()
            .join(", ")
    ) + "."
}

#[tauri::command(async)]
pub fn enregistrer_reglages_ia(
    etat: tauri::State<'_, EtatIa>,
    reglages: ReglagesIa,
) -> Resultat<()> {
    let secours = lire_secours(etat.chemin_secours().as_deref());
    if !std::iter::once(&reglages)
        .chain(&secours.secours)
        .any(|r| matches!(r, ReglagesIa::AgentAcp { .. }))
    {
        arreter_agent_acp();
    }
    ecrire_reglages(etat.chemin.as_deref(), &reglages)
}

/// Message quand une clé est enregistrée sans fichier de comptes ouvert.
const SANS_FICHIER: &str = "Ouvrez votre fichier de comptes : la clé d'API y est enregistrée.";

/// Enregistre la clé d'API du fournisseur affiché dans le fichier de comptes ouvert, ou
/// l'efface si elle est vide. Chaque service a la sienne : passer de Gemini à Groq ne mélange
/// rien.
#[tauri::command(async)]
pub fn enregistrer_cle_ia(
    comptes: tauri::State<'_, crate::session::Etat>,
    reglages: ReglagesIa,
    cle: String,
) -> Resultat<()> {
    let nom = reglages
        .nom_coffre()
        .ok_or("ce fournisseur n'utilise pas de clé d'API")?;
    comptes.avec(|s| {
        if s.etat().demo {
            return Err(SANS_FICHIER.into());
        }
        let f = s.fichier().map_err(|_| SANS_FICHIER.to_owned())?;
        if f.lecture_seule() {
            return Err(
                "Le fichier est ouvert en lecture seule : la clé ne peut pas y être enregistrée."
                    .into(),
            );
        }
        s.fichier_mut()?
            .ecrire_cle_api(nom, Some(cle.trim()))
            .map_err(|e| e.to_string())
    })
}

/// Message quand une fonction d'IA est demandée alors qu'elle est désactivée.
pub const MESSAGE_DESACTIVEE: &str =
    "L'IA est désactivée : choisissez un fournisseur (gratuit sur ce \
     PC, gratuit en ligne ou Claude) dans Paramètres › Intelligence artificielle.";

/// Agent ACP partagé : l'adaptateur est lancé à la première demande, gardé pour les
/// suivantes, puis arrêté quand il reste inutilisé (délai selon le profil du PC, voir
/// `memoire.rs` et `ressources.rs`).
static AGENT_ACP: std::sync::OnceLock<pointo_ia::acp::Agent> = std::sync::OnceLock::new();

/// Arrête l'adaptateur s'il n'a pas servi depuis `delai`. Vrai s'il a été arrêté.
pub fn liberer_agent_acp_si_inactif(delai: std::time::Duration) -> bool {
    AGENT_ACP.get().is_some_and(|a| a.liberer_si_inactif(delai))
}

fn agent_acp() -> &'static pointo_ia::acp::Agent {
    AGENT_ACP.get_or_init(|| {
        // Dossier de travail vide, propre à l'agent : il n'y trouve aucun fichier de l'utilisateur.
        let dossier = std::env::temp_dir().join("pointo-agent-acp");
        pointo_ia::acp::Agent::nouveau(
            pointo_ia::acp::Lanceur::adaptateur_claude(dossier),
            pointo_ia::acp::Delais::default(),
        )
    })
}

/// Arrête l'adaptateur s'il tourne (autre fournisseur choisi).
pub fn arreter_agent_acp() {
    if let Some(a) = AGENT_ACP.get() {
        a.arreter();
    }
}

/// Envoie une demande à l'agent ACP hors du fil de l'interface. Si l'attente est abandonnée
/// (Stop, Échap), l'agent est prévenu et la question annulée. Aucun outil n'est autorisé
/// (`Politique::default()`) : les outils MCP de Pointo ne sont pas branchés sur l'agent.
async fn envoyer_acp(requete: RequeteHttp, delai_s: u64) -> Resultat<(u16, String)> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    struct Abandon(Arc<AtomicBool>);
    impl Drop for Abandon {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let arret = Arc::new(AtomicBool::new(false));
    let _abandon = Abandon(arret.clone());
    let corps = tauri::async_runtime::spawn_blocking(move || {
        agent_acp().executer(
            &requete,
            std::time::Duration::from_secs(delai_s),
            &arret,
            pointo_ia::acp::Politique::default(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    Ok((200, corps))
}

/// Envoie une requête préparée par `pointo-ia` ; renvoie le statut et le corps. Une demande à
/// l'agent ACP part vers l'adaptateur local, pas en HTTP.
pub async fn envoyer(requete: RequeteHttp, delai_s: u64) -> Resultat<(u16, String)> {
    if requete.methode == pointo_ia::acp::METHODE {
        return envoyer_acp(requete, delai_s).await;
    }
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(delai_s))
        .user_agent(concat!("Pointo/", env!("CARGO_PKG_VERSION")))
        // Aucun service d'IA ne redirige ses appels. Une redirection suivie enverrait la clé
        // (`x-api-key`, `x-goog-api-key`) et les données des comptes à une autre machine.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let mut r = match requete.methode {
        "GET" => client.get(&requete.url),
        _ => client.post(&requete.url),
    };
    for (nom, valeur) in &requete.entetes {
        r = r.header(nom, valeur);
    }
    if let Some(corps) = &requete.corps {
        r = r.body(corps.to_string());
    }
    let reponse = r.send().await.map_err(|e| {
        if e.is_connect() {
            "service injoignable : le logiciel local (LM Studio, Ollama) est-il lancé, ou la \
             connexion Internet active ?"
                .into()
        } else if e.is_timeout() {
            "le service n'a pas répondu à temps".into()
        } else {
            e.to_string()
        }
    })?;
    let statut = reponse.status().as_u16();
    if reponse.status().is_redirection() {
        return Err(
            "le service renvoie vers une autre adresse : vérifiez celle des Paramètres".into(),
        );
    }
    let corps = lire_corps(reponse, REPONSE_IA_MAX).await?;
    Ok((statut, String::from_utf8_lossy(&corps).into_owned()))
}

/// Plus grande réponse acceptée d'un service d'IA (une liste de modèles fait quelques Mio).
const REPONSE_IA_MAX: usize = 32 * 1024 * 1024;

/// Corps d'une réponse, arrêté à `max` octets : un serveur qui envoie sans fin ne sature pas
/// la mémoire.
pub async fn lire_corps(mut reponse: reqwest::Response, max: usize) -> Resultat<Vec<u8>> {
    let mut corps = Vec::new();
    while let Some(morceau) = reponse.chunk().await.map_err(|e| e.to_string())? {
        if corps.len() + morceau.len() > max {
            return Err("réponse trop longue du serveur".into());
        }
        corps.extend_from_slice(&morceau);
    }
    Ok(corps)
}

/// Envoie une requête de lecture (ticket, catégories) ; si le service refuse le schéma JSON
/// strict, elle est rejouée avec le schéma dans la consigne.
pub async fn envoyer_avec_repli(requete: RequeteHttp, delai_s: u64) -> Resultat<(u16, String)> {
    let repli = sans_schema_strict(&requete);
    let (statut, corps) = envoyer(requete, delai_s).await?;
    match repli {
        Some(r) if format_refuse(statut, &corps) => envoyer(r, delai_s).await,
        _ => Ok((statut, corps)),
    }
}

/// « Tester la connexion » avec les réglages affichés (pas forcément enregistrés).
#[tauri::command]
pub async fn tester_ia(
    comptes: tauri::State<'_, crate::session::Etat>,
    reglages: ReglagesIa,
) -> Resultat<ResultatTest> {
    let cle = cle_du_fichier(&comptes, &reglages);
    let requete = requete_test(&reglages, cle.as_deref()).map_err(|e| e.to_string())?;
    // L'agent ACP démarre, ouvre une session et répond « OK » : plus long qu'une liste de modèles.
    let delai = if let ReglagesIa::AgentAcp { .. } = reglages {
        60
    } else {
        15
    };
    let (mut statut, mut corps) = envoyer(requete, delai).await?;
    // Anciennes versions de LM Studio sans l'API native : on retombe sur /v1/models.
    if let (404, ReglagesIa::LmStudio { adresse, .. }) = (statut, &reglages) {
        (statut, corps) = envoyer(requete_modeles_openai(adresse), 15).await?;
    }
    lire_reponse_test(&reglages, statut, &corps).map_err(|e| e.to_string())
}

/// Node.js sur ce PC (pour l'agent ACP) : version trouvée et disponibilité de winget.
#[tauri::command]
pub async fn etat_node() -> Resultat<pointo_ia::node::EtatNode> {
    tauri::async_runtime::spawn_blocking(pointo_ia::node::etat)
        .await
        .map_err(|e| e.to_string())
}

/// Installe Node.js LTS par winget, après confirmation de l'utilisateur dans l'interface.
/// Renvoie la version installée.
#[tauri::command]
pub async fn installer_node() -> Resultat<String> {
    let r = tauri::async_runtime::spawn_blocking(pointo_ia::node::installer_par_winget)
        .await
        .map_err(|e| e.to_string())?;
    // Un adaptateur lancé avant l'installation (échec) ne doit pas rester en mémoire.
    arreter_agent_acp();
    r
}

/// Pages officielles que Pointo peut ouvrir dans le navigateur. Seuls ces identifiants sont
/// acceptés : aucune adresse ne vient de l'interface.
pub fn adresse_page_aide(page: &str) -> Option<&'static str> {
    match page {
        "node" => Some(pointo_ia::node::PAGE_TELECHARGEMENT),
        "cles_claude" => Some(PAGE_CLES_CLAUDE),
        "claude_code" => Some(PAGE_CLAUDE_CODE),
        "signaler_bug" => Some(PAGE_SIGNALER_BUG),
        _ => None,
    }
}

/// Page des clés d'API de la console Claude (Anthropic).
pub const PAGE_CLES_CLAUDE: &str = "https://platform.claude.com/keys/api-keys";

/// Installation de Claude Code et connexion au compte Claude (Agent ACP sans clé d'API).
pub const PAGE_CLAUDE_CODE: &str = "https://code.claude.com/docs/en/setup";

/// Signalement d'un bug sur GitHub (modèle `signaler-un-bug.md`).
pub const PAGE_SIGNALER_BUG: &str =
    "https://github.com/DRFRrobin/pointo/issues/new?template=signaler-un-bug.md";

/// Ouvre une page officielle (téléchargement de Node.js, clés d'API Claude, installation de
/// Claude Code) dans le navigateur.
#[tauri::command(async)]
pub fn ouvrir_page_aide(page: String) -> Resultat<()> {
    let adresse = adresse_page_aide(&page).ok_or("Page inconnue.")?;
    let programme = if cfg!(windows) {
        pointo_core::programmes::outil_windows("explorer.exe")
    } else if cfg!(target_os = "macos") {
        "open".into()
    } else {
        "xdg-open".into()
    };
    std::process::Command::new(programme)
        .arg(adresse)
        .spawn()
        .map(|_| ())
        .map_err(|_| format!("Impossible d'ouvrir le navigateur. Adresse : {adresse}"))
}

/// Un article lu, prêt à afficher.
#[derive(Debug, Serialize)]
pub struct ArticleDto {
    libelle: String,
    quantite: Option<u32>,
    prix: String,
    centimes: i64,
    categorie: Option<String>,
}

/// Résultat de la lecture d'un ticket (2.2) : champs extraits et alertes de cohérence.
#[derive(Debug, Serialize)]
pub struct LectureTicketDto {
    commercant: Option<String>,
    date: Option<String>,
    total: String,
    total_centimes: i64,
    devise: String,
    moyen_paiement: Option<String>,
    /// Chèque lu : son numéro, et le titulaire du compte imprimé dessus.
    numero_cheque: Option<String>,
    emetteur_cheque: Option<String>,
    /// Le document lu est un chèque (l'écran propose alors « émis » ou « reçu »).
    cheque: bool,
    articles: Vec<ArticleDto>,
    /// Confiance par champ (commerçant, date, total), de 0 à 100.
    confiance: Vec<(String, u8)>,
    pub(crate) alertes: Vec<String>,
    /// Dimensions de l'image réellement envoyée, pour information.
    image: (u32, u32),
    pub duree_ms: u64,
    /// « ia » ou « local » (module OCR sur le PC).
    pub source: &'static str,
    /// Catégorie proposée sans IA (règles, tiers, tickets corrigés), pour le module local.
    pub categorie_id: Option<i64>,
    /// Texte lu, ligne par ligne (module local seulement).
    pub texte: Vec<String>,
    /// L'IA par défaut n'a pas répondu et une IA de secours a lu le ticket : pourquoi.
    pub bascule: Option<String>,
}

pub(crate) fn vers_dto(
    t: &TicketExtrait,
    aujourd_hui: pointo_core::date::Date,
) -> LectureTicketDto {
    LectureTicketDto {
        commercant: t.commercant.clone(),
        date: t.date.map(|d| d.to_string()),
        total: t.total_ttc.formater(t.devise),
        total_centimes: t.total_ttc.en_centimes(),
        devise: t.devise.code().to_owned(),
        moyen_paiement: t.moyen_paiement.clone(),
        numero_cheque: t.numero_cheque.clone(),
        emetteur_cheque: t.emetteur_cheque.clone(),
        cheque: t.est_un_cheque(),
        articles: t
            .articles
            .iter()
            .map(|a| ArticleDto {
                libelle: a.libelle.clone(),
                quantite: a.quantite,
                prix: a.prix.formater(t.devise),
                centimes: a.prix.en_centimes(),
                categorie: a.categorie_proposee.clone(),
            })
            .collect(),
        confiance: t.confiance.clone(),
        alertes: verifier_coherence(t, aujourd_hui)
            .iter()
            .map(|a| a.message(t.devise))
            .collect(),
        image: (0, 0),
        duree_ms: 0,
        source: "ia",
        categorie_id: None,
        texte: Vec::new(),
        bascule: None,
    }
}

/// Lit un ticket de caisse photographié avec l'IA réglée (2.2) : la photo est redressée,
/// contrastée et réduite sur le PC, puis envoyée ; rien n'est enregistré, l'IA propose.
#[tauri::command]
pub async fn lire_ticket(
    etat: tauri::State<'_, EtatIa>,
    ocr: tauri::State<'_, crate::ocr::EtatOcr>,
    comptes: tauri::State<'_, crate::session::Etat>,
    chemin: String,
    image: Option<String>,
) -> Resultat<LectureTicketDto> {
    let octets = octets_du_ticket(&chemin, image.as_deref())?;
    let arret = etat.nouvelle_lecture(&chemin);
    // Arrêtée, la lecture est abandonnée : la requête vers le modèle est coupée (la connexion
    // se ferme) ; le module local, lui, finit sa page en arrière-plan et son résultat est jeté.
    let resultat = arret
        .ou_arret(lire_ticket_octets(&etat, &ocr, &comptes, octets))
        .await
        .map_err(|e| {
            if e == crate::assistant::REPONSE_ARRETEE {
                LECTURE_ANNULEE.to_owned()
            } else {
                e
            }
        });
    etat.fin_de_lecture(&chemin, &arret);
    resultat
}

/// Échap ou « Annuler » pendant la lecture d'un ticket : rien n'est enregistré.
#[tauri::command(async)]
pub fn arreter_lecture_ticket(etat: tauri::State<'_, EtatIa>, chemin: Option<String>) {
    etat.arreter_lectures(chemin.as_deref());
}

/// Image à lire pour un ticket. Pour un PDF, l'interface dessine la première page (pdf.js, sur
/// le PC) et la passe en PNG encodé en base64 : c'est elle qui est lue, le PDF reste joint tel
/// quel à l'opération.
pub fn octets_du_ticket(chemin: &str, image: Option<&str>) -> Resultat<Vec<u8>> {
    if let Some(image) = image {
        use base64::Engine;
        let brut = image.rsplit_once(',').map_or(image, |(_, b)| b);
        return base64::engine::general_purpose::STANDARD
            .decode(brut.trim())
            .map_err(|e| format!("Page du PDF illisible : {e}"));
    }
    let octets = crate::lecture::lire(chemin, crate::lecture::PIECE_MAX)?;
    if octets.starts_with(b"%PDF") {
        return Err("Ce PDF doit d'abord être affiché pour être lu.".into());
    }
    Ok(octets)
}

/// Lecture d'un ticket (module local s'il est activé, sinon l'IA réglée) : écran de validation
/// et ticket joint à une discussion de l'assistant.
pub async fn lire_ticket_octets(
    etat: &EtatIa,
    ocr: &crate::ocr::EtatOcr,
    comptes: &crate::session::Etat,
    octets: Vec<u8>,
) -> Resultat<LectureTicketDto> {
    // Module local activé : il lit le ticket sur le PC, sans IA (pointo-ocr).
    if let Some(dto) = crate::ocr::lire_si_actif(ocr, comptes, octets.clone()).await? {
        return Ok(dto);
    }
    let candidats = etat.candidats();
    if candidats.is_empty() {
        return Err(MESSAGE_DESACTIVEE.into());
    }
    // Les dernières corrections de l'utilisateur servent de modèles (F-61).
    let exemples = comptes
        .avec(|s| Ok(crate::ticket::exemples_dans(s.fichier()?, 5)))
        .unwrap_or_default();
    let debut = std::time::Instant::now();
    let photo = tauri::async_runtime::spawn_blocking(move || photo::preparer(&octets))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let essai = essayer_dans_l_ordre(&candidats, |reglages| {
        let cle = cle_du_fichier(comptes, reglages);
        let requete = requete_ticket(reglages, cle.as_deref(), &photo.jpeg, &exemples)
            .map_err(|e| e.to_string());
        let reglages = reglages.clone();
        async move {
            let (statut, corps) = envoyer_avec_repli(requete?, 120).await?;
            lire_reponse_ticket(&reglages, statut, &corps).map_err(|e| e.to_string())
        }
    })
    .await?;
    // Comme pour le module local : mention « Carte Bancaire » écartée, tiers connu, catégorie.
    let mut ticket = essai.valeur;
    let complement = comptes
        .avec(|s| {
            Ok(crate::ocr::completer_avec_le_fichier(
                s.fichier()?,
                &mut ticket,
                &[],
                None,
            ))
        })
        .unwrap_or_default();
    let mut dto = vers_dto(&ticket, pointo_core::date::aujourd_hui());
    complement.appliquer(&mut dto);
    dto.bascule = essai.bascule;
    dto.image = (photo.largeur, photo.hauteur);
    dto.duree_ms = u64::try_from(debut.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(dto)
}

/// Proposition de l'IA pour une ligne d'import (2.6), avec l'identifiant de la catégorie.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct PropositionDto {
    index: usize,
    tiers: Option<String>,
    categorie_id: Option<i64>,
    categorie: Option<String>,
    confiance: u8,
}

#[derive(Debug, Serialize)]
pub struct CategorisationDto {
    propositions: Vec<PropositionDto>,
    /// Lots en échec (les autres propositions restent utilisables).
    erreurs: Vec<String>,
    duree_ms: u64,
    /// L'IA par défaut n'a pas répondu et une IA de secours a classé les lignes : pourquoi.
    bascule: Option<String>,
}

/// Ce que l'IA reçoit du fichier : les catégories (« Parent : Enfant ») avec leur identifiant,
/// et les derniers classements faits à partir d'un relevé, comme exemples.
pub struct ContexteCategorisation {
    categories: Vec<(String, i64)>,
    exemples: Vec<ExempleClassement>,
}

pub fn contexte_dans(f: &pointo_store::Fichier) -> Resultat<ContexteCategorisation> {
    let libelles = f.libelles_categories().map_err(|e| e.to_string())?;
    let mut categories: Vec<(String, i64)> = f
        .lister_categories()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|c| c.nom != pointo_core::categorie::CATEGORIE_ECART_RAPPROCHEMENT)
        .map(|c| (libelles.get(&c.id.0).cloned().unwrap_or(c.nom), c.id.0))
        .collect();
    categories.sort_by_key(|(l, _)| l.to_lowercase());
    let exemples = f
        .exemples_classement(categorisation::NB_EXEMPLES)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter_map(|(libelle, tiers, c)| {
            Some(ExempleClassement {
                libelle,
                tiers,
                categorie: libelles.get(&c.0)?.clone(),
            })
        })
        .collect();
    Ok(ContexteCategorisation {
        categories,
        exemples,
    })
}

fn vers_proposition(p: PropositionIa, categories: &[(String, i64)]) -> PropositionDto {
    let categorie_id = p
        .categorie
        .as_ref()
        .and_then(|c| categories.iter().find(|(l, _)| l == c).map(|(_, id)| *id));
    PropositionDto {
        index: p.index,
        tiers: p.tiers,
        categorie_id,
        categorie: p.categorie,
        confiance: p.confiance,
    }
}

/// Propose un tiers lisible et une catégorie pour les lignes d'un import (2.6). Rien n'est
/// enregistré : l'écran d'import montre les propositions, que l'on garde ou corrige.
#[tauri::command]
pub async fn categoriser_import(
    etat: tauri::State<'_, EtatIa>,
    comptes: tauri::State<'_, crate::session::Etat>,
    lignes: Vec<LigneACategoriser>,
) -> Resultat<CategorisationDto> {
    let mut candidats = etat.candidats();
    if candidats.is_empty() {
        return Err(MESSAGE_DESACTIVEE.into());
    }
    let contexte = comptes.avec(|s| contexte_dans(s.fichier()?))?;
    let noms: Vec<String> = contexte.categories.iter().map(|(l, _)| l.clone()).collect();
    let debut = std::time::Instant::now();
    let mut propositions = Vec::new();
    let mut erreurs = Vec::new();
    let mut bascule = None;
    for lot in lignes.chunks(categorisation::TAILLE_LOT) {
        let lu = essayer_dans_l_ordre(&candidats, |reglages| {
            let cle = cle_du_fichier(&comptes, reglages);
            let requete =
                requete_categorisation(reglages, cle.as_deref(), lot, &noms, &contexte.exemples)
                    .map_err(|e| e.to_string());
            let reglages = reglages.clone();
            let noms = &noms;
            async move {
                let (statut, corps) = envoyer_avec_repli(requete?, 180).await?;
                lire_reponse_categorisation(&reglages, statut, &corps, lot, noms)
                    .map_err(|e| e.to_string())
            }
        })
        .await
        .map(|essai| {
            // Les IA en panne ne sont pas réessayées pour les lots suivants.
            candidats.drain(..essai.rang);
            bascule = bascule.take().or(essai.bascule);
            essai.valeur
        });
        match lu {
            Ok(p) => propositions.extend(
                p.into_iter()
                    .map(|p| vers_proposition(p, &contexte.categories)),
            ),
            Err(e) => erreurs.push(e),
        }
    }
    if propositions.is_empty() {
        if let Some(e) = erreurs.first() {
            return Err(e.clone());
        }
    }
    Ok(CategorisationDto {
        propositions,
        erreurs,
        duree_ms: u64::try_from(debut.elapsed().as_millis()).unwrap_or(u64::MAX),
        bascule,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_aide_officielles_seulement() {
        assert_eq!(
            adresse_page_aide("node"),
            Some("https://nodejs.org/fr/download")
        );
        assert_eq!(
            adresse_page_aide("cles_claude"),
            Some("https://platform.claude.com/keys/api-keys")
        );
        assert_eq!(
            adresse_page_aide("claude_code"),
            Some("https://code.claude.com/docs/en/setup")
        );
        assert_eq!(adresse_page_aide("signaler_bug"), Some(PAGE_SIGNALER_BUG));
        assert_eq!(adresse_page_aide("https://exemple.com"), None);
        assert_eq!(adresse_page_aide(""), None);
    }

    fn lm() -> ReglagesIa {
        ReglagesIa::LmStudio {
            adresse: "http://localhost:1234/v1".into(),
            modele: "m".into(),
        }
    }

    fn gemini() -> ReglagesIa {
        ReglagesIa::Compatible {
            service: Service::Gemini,
            adresse: Service::Gemini.adresse_par_defaut().into(),
            modele: "g".into(),
        }
    }

    #[test]
    fn bascule_sur_la_suivante_quand_une_ia_echoue() {
        let candidats = [lm(), gemini()];
        let mut essayees = Vec::new();
        let essai = tauri::async_runtime::block_on(essayer_dans_l_ordre(&candidats, |r| {
            essayees.push(r.nom());
            let ok = *r == gemini();
            async move {
                if ok {
                    Ok(42)
                } else {
                    Err("le service n'a pas répondu à temps".to_owned())
                }
            }
        }))
        .unwrap();
        assert_eq!(essayees, ["LM Studio", "Google Gemini"]);
        assert_eq!(essai.valeur, 42);
        assert_eq!(essai.rang, 1);
        assert_eq!(
            essai.bascule.as_deref(),
            Some(
                "Réponse de Google Gemini : LM Studio n'a pas répondu (le service n'a pas \
                 répondu à temps)."
            )
        );
    }

    #[test]
    fn premiere_ia_qui_repond_sans_message() {
        let essai =
            tauri::async_runtime::block_on(essayer_dans_l_ordre(&[lm(), gemini()], |_| async {
                Ok::<_, String>(1)
            }))
            .unwrap();
        assert_eq!((essai.rang, essai.bascule), (0, None));
    }

    #[test]
    fn arret_demande_ne_bascule_pas() {
        let mut appels = 0;
        let e = tauri::async_runtime::block_on(essayer_dans_l_ordre(&[lm(), gemini()], |_| {
            appels += 1;
            async { Err::<(), _>(crate::assistant::REPONSE_ARRETEE.to_owned()) }
        }))
        .unwrap_err();
        assert_eq!(e, crate::assistant::REPONSE_ARRETEE);
        assert_eq!(appels, 1);
    }

    #[test]
    fn toutes_en_panne_ou_aucune() {
        // Une seule IA : son message, inchangé.
        let e = tauri::async_runtime::block_on(essayer_dans_l_ordre(&[lm()], |_| async {
            Err::<(), _>("clé refusée".to_owned())
        }))
        .unwrap_err();
        assert_eq!(e, "clé refusée");
        // Plusieurs : chacune avec sa raison.
        let e = tauri::async_runtime::block_on(essayer_dans_l_ordre(&[lm(), gemini()], |r| {
            let nom = r.nom();
            async move { Err::<(), _>(format!("panne {nom}")) }
        }))
        .unwrap_err();
        assert_eq!(
            e,
            "Aucune IA n'a répondu. LM Studio : panne LM Studio. Google Gemini : panne Google \
             Gemini."
        );
        // Aucune IA réglée : le message habituel.
        let e = tauri::async_runtime::block_on(essayer_dans_l_ordre(&[], |_| async {
            Ok::<_, String>(())
        }))
        .unwrap_err();
        assert_eq!(e, MESSAGE_DESACTIVEE);
    }

    #[test]
    fn secours_ranges_a_part_et_candidats() {
        let dossier = tempfile::tempdir().unwrap();
        let etat = EtatIa::nouveau(Some(dossier.path().join("ia.json")));
        // Rien d'enregistré : aucune IA, comme avant.
        assert!(etat.candidats().is_empty());
        ecrire_reglages(etat.chemin.as_deref(), &lm()).unwrap();
        assert_eq!(etat.candidats(), vec![lm()]);
        let secours = ReglagesSecours {
            bascule: true,
            secours: vec![gemini()],
        };
        ecrire_json(etat.chemin_secours().as_deref(), &secours).unwrap();
        assert_eq!(etat.candidats(), vec![lm(), gemini()]);
        // ia.json n'a pas changé de forme : une ancienne version le lit toujours.
        let brut = std::fs::read_to_string(dossier.path().join("ia.json")).unwrap();
        assert!(brut.contains(r#""fournisseur": "lm_studio""#));
        assert!(dossier.path().join("ia-secours.json").exists());
    }

    #[test]
    fn annuler_arrete_la_lecture_en_cours() {
        let etat = EtatIa::default();
        let a = etat.nouvelle_lecture("a.jpg");
        let b = etat.nouvelle_lecture("b.jpg");
        etat.arreter_lectures(Some("a.jpg"));
        let attente: Resultat<i32> =
            tauri::async_runtime::block_on(a.ou_arret(std::future::pending()));
        assert_eq!(attente.unwrap_err(), crate::assistant::REPONSE_ARRETEE);
        // L'autre ticket du lot n'est pas touché, jusqu'à l'arrêt de tout le lot.
        assert_eq!(
            tauri::async_runtime::block_on(b.ou_arret(async { Ok(2) })).unwrap(),
            2
        );
        etat.arreter_lectures(None);
        let attente: Resultat<i32> =
            tauri::async_runtime::block_on(b.ou_arret(std::future::pending()));
        assert!(attente.is_err());
        // Relancer la lecture d'un ticket arrête l'ancienne.
        let c1 = etat.nouvelle_lecture("c.jpg");
        let _c2 = etat.nouvelle_lecture("c.jpg");
        let attente: Resultat<i32> =
            tauri::async_runtime::block_on(c1.ou_arret(std::future::pending()));
        assert!(attente.is_err());
    }

    #[test]
    fn ticket_pdf_lu_depuis_la_page_dessinee() {
        let d = tempfile::tempdir().unwrap();
        let pdf = d.path().join("facture.pdf");
        std::fs::write(&pdf, b"%PDF-1.7").unwrap();
        let chemin = pdf.to_str().unwrap();
        // Sans page dessinée, un PDF ne part pas tel quel vers l'OCR ou l'IA.
        assert!(octets_du_ticket(chemin, None).is_err());
        assert_eq!(
            octets_du_ticket(chemin, Some("data:image/png;base64,iVBORw==")).unwrap(),
            vec![0x89, b'P', b'N', b'G']
        );
        let photo = d.path().join("ticket.jpg");
        std::fs::write(&photo, [0xFF, 0xD8]).unwrap();
        assert_eq!(
            octets_du_ticket(photo.to_str().unwrap(), None).unwrap(),
            vec![0xFF, 0xD8]
        );
    }

    #[test]
    fn contexte_avec_categories_et_classements_passes() {
        use pointo_core::{Compte, CompteId, Devise, Montant, Operation, OperationId, TypeCompte};
        let mut f = pointo_store::Fichier::en_memoire().unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                pointo_core::date::nouvelle(2026, 1, 1).unwrap(),
            ))
            .unwrap();
        let ctx = contexte_dans(&f).unwrap();
        assert!(!ctx.categories.is_empty());
        assert!(ctx.exemples.is_empty());
        assert!(ctx
            .categories
            .iter()
            .all(|(l, _)| l != pointo_core::categorie::CATEGORIE_ECART_RAPPROCHEMENT));
        let (libelle, id) = ctx.categories[0].clone();

        let mut op = Operation::nouvelle(
            OperationId(0),
            c,
            pointo_core::date::nouvelle(2026, 11, 2).unwrap(),
            Montant::centimes(-1_000),
        );
        op.libelle_bancaire = Some("CB LIDL 0211".into());
        op.categorie_id = Some(pointo_core::CategorieId(id));
        f.ajouter_operation(&op).unwrap();
        let ctx = contexte_dans(&f).unwrap();
        assert_eq!(
            ctx.exemples,
            vec![ExempleClassement {
                libelle: "CB LIDL 0211".into(),
                tiers: None,
                categorie: libelle.clone(),
            }]
        );
        let p = vers_proposition(
            PropositionIa {
                index: 4,
                tiers: Some("Lidl".into()),
                categorie: Some(libelle),
                confiance: 80,
            },
            &ctx.categories,
        );
        assert_eq!(p.categorie_id, Some(id));
    }

    #[test]
    fn ticket_lu_mis_en_forme_avec_alertes() {
        use pointo_core::{Devise, Montant};
        let d = |j| pointo_core::date::nouvelle(2026, 11, j).unwrap();
        let t = TicketExtrait {
            commercant: Some("Primeur du coin".into()),
            date: Some(d(28)),
            total_ttc: Montant::centimes(1_250),
            devise: Devise::EUR,
            moyen_paiement: Some("CB".into()),
            articles: vec![pointo_ia::ArticleExtrait {
                libelle: "Pommes".into(),
                quantite: Some(2),
                prix: Montant::centimes(1_000),
                categorie_proposee: Some("Alimentation".into()),
            }],
            confiance: vec![("total".into(), 90)],
            numero_cheque: None,
            emetteur_cheque: None,
        };
        let dto = vers_dto(&t, d(29));
        assert_eq!(dto.total_centimes, 1_250);
        assert_eq!(dto.date.as_deref(), Some("2026-11-28"));
        assert_eq!(dto.articles[0].centimes, 1_000);
        assert_eq!(dto.alertes.len(), 1);
        assert!(
            dto.alertes[0].contains("de moins que le total payé"),
            "{:?}",
            dto.alertes
        );
    }

    #[test]
    fn reglages_memorises_sur_le_pc() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("donnees").join("ia.json");
        assert_eq!(lire_reglages(Some(&chemin)), ReglagesIa::Desactivee);
        let lm = ReglagesIa::LmStudio {
            adresse: "http://localhost:1234".into(),
            modele: "qwen".into(),
        };
        ecrire_reglages(Some(&chemin), &lm).unwrap();
        assert_eq!(lire_reglages(Some(&chemin)), lm);
        // Jamais de clé dans les réglages du PC.
        let texte = std::fs::read_to_string(&chemin).unwrap();
        assert!(!texte.contains("cle"));
        let gemini = ReglagesIa::Compatible {
            service: Service::Gemini,
            adresse: Service::Gemini.adresse_par_defaut().into(),
            modele: "gemini-flash-latest".into(),
        };
        ecrire_reglages(Some(&chemin), &gemini).unwrap();
        assert_eq!(lire_reglages(Some(&chemin)), gemini);
        let texte = std::fs::read_to_string(&chemin).unwrap();
        assert!(!texte.contains("cle") && !texte.contains("Bearer"));
        std::fs::write(&chemin, "illisible").unwrap();
        assert_eq!(lire_reglages(Some(&chemin)), ReglagesIa::Desactivee);
    }

    #[test]
    fn anciennes_cles_du_pc_reprises_dans_le_fichier_puis_effacees() {
        use std::cell::RefCell;
        use std::collections::HashMap;
        let pc = RefCell::new(HashMap::from([
            ("cle-api-claude".to_owned(), "sk-ant-ancienne".to_owned()),
            ("cle-api-groq".to_owned(), "gsk-ancienne".to_owned()),
        ]));
        let lire = |n: &str| pc.borrow().get(n).cloned();
        let effacer = |n: &str| {
            pc.borrow_mut().remove(n);
            Ok(())
        };
        let mut f = pointo_store::Fichier::en_memoire().unwrap();
        // Le fichier a déjà sa propre clé Groq : elle est gardée.
        f.ecrire_cle_api("cle-api-groq", Some("gsk-du-fichier"))
            .unwrap();
        assert_eq!(reprendre_cles(&mut f, lire, effacer), 1);
        assert_eq!(
            f.cle_api("cle-api-claude").unwrap().as_deref(),
            Some("sk-ant-ancienne")
        );
        assert_eq!(
            f.cle_api("cle-api-groq").unwrap().as_deref(),
            Some("gsk-du-fichier")
        );
        assert!(pc.borrow().is_empty(), "plus rien sur le PC");
        // Deuxième ouverture : rien à reprendre.
        assert_eq!(reprendre_cles(&mut f, lire, effacer), 0);
    }

    #[test]
    fn rien_n_est_efface_du_pc_si_le_fichier_est_en_lecture_seule() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Comptes.pointo");
        let _occupe = pointo_store::Fichier::creer(&chemin).unwrap();
        let mut lecture = pointo_store::Fichier::ouvrir(&chemin).unwrap();
        assert!(lecture.lecture_seule());
        let efface = std::cell::Cell::new(false);
        let n = reprendre_cles(
            &mut lecture,
            |_| Some("sk-ant-ancienne".to_owned()),
            |_| {
                efface.set(true);
                Ok(())
            },
        );
        assert_eq!(n, 0);
        assert!(!efface.get());
    }

    #[test]
    fn cle_lue_dans_le_fichier_ouvert() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Comptes.pointo");
        use std::sync::Mutex;
        let etat = crate::session::Etat {
            session: Mutex::new(crate::session::Session::nouvelle(None)),
            erreur_lancement: Mutex::new(None),
            ouverture: Mutex::new(None),
            protege_en_attente: Mutex::new(None),
        };
        let claude = ReglagesIa::Claude { modele: "m".into() };
        assert_eq!(cle_du_fichier(&etat, &claude), None);
        etat.avec(|s| s.creer(chemin.to_str().unwrap())).unwrap();
        etat.avec(|s| {
            s.fichier_mut()?
                .ecrire_cle_api(COFFRE_CLAUDE, Some("sk-ant-1"))
                .map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(cle_du_fichier(&etat, &claude).as_deref(), Some("sk-ant-1"));
        let lm = ReglagesIa::LmStudio {
            adresse: "http://localhost:1234".into(),
            modele: "m".into(),
        };
        assert_eq!(cle_du_fichier(&etat, &lm), None);
    }
}

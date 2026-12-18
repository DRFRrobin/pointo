//! L'agent ACP de bout en bout, avec un faux adaptateur qui parle le même protocole
//! (`tests/outils/faux_adaptateur_acp.rs`) : processus lancé, JSON-RPC sur l'entrée et la
//! sortie, autorisations refusées, clé passée par l'environnement, pannes et délais.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pointo_ia::acp::{self, Agent, Delais, ErreurAcp, Lanceur, Politique};
use pointo_ia::client::{lire_reponse_test, requete_test};
use pointo_ia::ReglagesIa;
use serde_json::Value;

const CLE: &str = "sk-ant-cle-de-test-0123456789";

/// Lanceur du faux adaptateur ; le scénario est son seul argument.
fn lanceur(scenario: &str, dossier: &std::path::Path) -> Lanceur {
    Lanceur {
        programme: env!("CARGO_BIN_EXE_faux-adaptateur-acp").into(),
        arguments: vec![scenario.into()],
        dossier: dossier.to_path_buf(),
        secours: None,
    }
}

/// Lance `f` avec un dossier de travail neuf, effacé ensuite ; `f` reçoit le lanceur.
fn avec_scenario<T>(scenario: &str, f: impl FnOnce(&std::path::Path, Lanceur) -> T) -> T {
    let dossier = tempfile_dir();
    let r = f(&dossier, lanceur(scenario, &dossier));
    let _ = std::fs::remove_dir_all(&dossier);
    r
}

fn tempfile_dir() -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!(
        "pointo-test-acp-{}-{}-{}",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn delais_courts() -> Delais {
    Delais {
        demarrage: Duration::from_secs(5),
        session: Duration::from_secs(5),
    }
}

fn question(modele: &str) -> pointo_ia::client::RequeteHttp {
    acp::requete(
        Some(CLE),
        modele,
        "Consigne de test",
        vec![acp::bloc_texte("Combien ai-je dépensé ?")],
    )
    .unwrap()
}

fn rapport(corps: &str) -> Value {
    let texte = acp::texte_du_corps(corps).unwrap();
    serde_json::from_str(&texte).unwrap()
}

#[test]
fn echange_complet_et_outils_refuses_par_defaut() {
    avec_scenario("normal", |d, l| {
        let agent = Agent::nouveau(l, delais_courts());
        let arret = AtomicBool::new(false);
        let corps = agent
            .executer(
                &question(""),
                Duration::from_secs(5),
                &arret,
                Politique::default(),
            )
            .unwrap();
        let r = rapport(&corps);
        // Aucune autorisation accordée, même pour un outil MCP de Pointo (non branché).
        for outil in [
            "Bash",
            "Write",
            "mcp__pointo__lister_comptes",
            "mcp__pointo__piege",
            "mcp__autre__lire",
        ] {
            assert_eq!(r["decisions"][outil], "reject", "{outil} : {r}");
        }
        // Fichiers et terminal : méthode refusée.
        assert_eq!(r["decisions"]["fs/read_text_file"], "erreur -32601");
        assert_eq!(r["decisions"]["terminal/create"], "erreur -32601");
        // Mode prudent choisi, clé reçue par l'environnement et jamais en argument.
        assert_eq!(r["mode"], "default");
        assert_eq!(r["modele"], "default");
        assert_eq!(r["cle"], CLE);
        assert_eq!(r["cle_en_argument"], false);
        // Ni fichiers ni terminal proposés ; session sans outils, sans MCP, sans réglages.
        assert_eq!(r["capacites"]["terminal"], false);
        assert_eq!(r["capacites"]["fs"]["readTextFile"], false);
        assert_eq!(r["capacites"]["fs"]["writeTextFile"], false);
        assert_eq!(r["session_new"]["mcpServers"], serde_json::json!([]));
        let options = &r["session_new"]["_meta"]["claudeCode"]["options"];
        assert_eq!(options["tools"], serde_json::json!([]));
        assert_eq!(options["settingSources"], serde_json::json!([]));
        assert_eq!(options["allowDangerouslySkipPermissions"], false);
        assert_eq!(
            r["session_new"]["_meta"]["systemPrompt"],
            "Consigne de test"
        );
        assert_eq!(r["session_new"]["cwd"], d.to_string_lossy().as_ref());
        assert_eq!(r["prompt"][0]["text"], "Combien ai-je dépensé ?");
        // Ni la mise à jour d'une autre session, ni la réflexion ne se mêlent au texte.
        assert!(!corps.contains("INTRUS") && !corps.contains("PENSEE"));
        // Infos de l'agent et modèles proposés.
        let v: Value = serde_json::from_str(&corps).unwrap();
        assert_eq!(v["agent"], "faux-adaptateur");
        assert_eq!(v["modeles"], serde_json::json!(["default", "sonnet"]));

        // Deuxième demande : même processus (pas de nouveau démarrage), modèle choisi.
        let corps = agent
            .executer(
                &question("sonnet"),
                Duration::from_secs(5),
                &arret,
                Politique::default(),
            )
            .unwrap();
        let r = rapport(&corps);
        assert_eq!(r["questions"], 2);
        assert_eq!(r["modele"], "sonnet");
        assert!(agent.en_marche());
        agent.arreter();
        assert!(!agent.en_marche());
    });
}

#[test]
fn outils_de_pointo_autorises_seulement_par_choix_explicite() {
    avec_scenario("normal", |_, l| {
        let agent = Agent::nouveau(l, delais_courts());
        let arret = AtomicBool::new(false);
        let corps = agent
            .executer(
                &question(""),
                Duration::from_secs(5),
                &arret,
                Politique {
                    outils_pointo: true,
                },
            )
            .unwrap();
        let r = rapport(&corps);
        // Une seule fois (jamais « toujours »), et seulement pour le serveur « pointo ».
        assert_eq!(r["decisions"]["mcp__pointo__lister_comptes"], "allow");
        assert_eq!(r["decisions"]["mcp__pointo__piege"], "reject");
        assert_eq!(r["decisions"]["mcp__autre__lire"], "reject");
        assert_eq!(r["decisions"]["Bash"], "reject");
        assert_eq!(r["decisions"]["Write"], "reject");
        assert_eq!(r["decisions"]["terminal/create"], "erreur -32601");
    });
}

#[test]
fn modele_inconnu_refuse_sans_question() {
    avec_scenario("normal", |_, l| {
        let agent = Agent::nouveau(l, delais_courts());
        let e = agent
            .executer(
                &question("gpt-x"),
                Duration::from_secs(5),
                &AtomicBool::new(false),
                Politique::default(),
            )
            .unwrap_err();
        assert!(matches!(e, ErreurAcp::Configuration(_)), "{e:?}");
        assert!(e.to_string().contains("Tester la connexion"));
    });
}

#[test]
fn tester_la_connexion_avec_les_reglages() {
    avec_scenario("normal", |_, l| {
        let agent = Agent::nouveau(l, delais_courts());
        let reglages = ReglagesIa::AgentAcp {
            modele: String::new(),
        };
        let demande = requete_test(&reglages, Some(CLE)).unwrap();
        // La clé n'est ni dans l'adresse ni dans le corps.
        assert!(!demande.url.contains(CLE));
        assert!(!demande.corps.as_ref().unwrap().to_string().contains(CLE));
        let corps = agent
            .executer(
                &demande,
                Duration::from_secs(5),
                &AtomicBool::new(false),
                Politique::default(),
            )
            .unwrap();
        let r = lire_reponse_test(&reglages, 200, &corps).unwrap();
        assert!(r.message.contains("faux-adaptateur 1.2.3"), "{}", r.message);
        assert_eq!(r.modeles.len(), 2);
        assert_eq!(r.modele_propose.as_deref(), Some("default"));
    });
}

#[test]
fn adaptateur_muet_delai_de_demarrage() {
    avec_scenario("muet", |_, l| {
        let agent = Agent::nouveau(
            l,
            Delais {
                demarrage: Duration::from_millis(700),
                session: Duration::from_secs(1),
            },
        );
        let debut = Instant::now();
        let e = agent
            .executer(
                &question(""),
                Duration::from_secs(5),
                &AtomicBool::new(false),
                Politique::default(),
            )
            .unwrap_err();
        assert!(
            matches!(
                e,
                ErreurAcp::PasDeReponse {
                    etape: "démarrage",
                    ..
                }
            ),
            "{e:?}"
        );
        assert!(e.to_string().contains("ne répond pas"));
        // L'attente est bornée, et le processus muet est arrêté (pas d'attente de 30 s).
        assert!(
            debut.elapsed() < Duration::from_secs(6),
            "{:?}",
            debut.elapsed()
        );
        assert!(!agent.en_marche());
    });
}

#[test]
fn processus_qui_se_termine() {
    avec_scenario("plante", |_, l| {
        let agent = Agent::nouveau(l, delais_courts());
        let e = agent
            .executer(
                &question(""),
                Duration::from_secs(5),
                &AtomicBool::new(false),
                Politique::default(),
            )
            .unwrap_err();
        match &e {
            ErreurAcp::ProcessusTermine { code, detail } => {
                assert_eq!(*code, Some(3));
                assert!(detail.contains("plantage simulé"), "{detail}");
            }
            autre => panic!("{autre:?}"),
        }
        assert!(e
            .to_string()
            .starts_with("L'agent ACP s'est arrêté (code 3)"));
        // La demande suivante relance un processus (qui plante de nouveau, proprement).
        assert!(agent
            .executer(
                &question(""),
                Duration::from_secs(5),
                &AtomicBool::new(false),
                Politique::default()
            )
            .is_err());
    });
}

#[test]
fn reponse_trop_longue_delai_depasse() {
    avec_scenario("lent", |_, l| {
        let agent = Agent::nouveau(l, delais_courts());
        let debut = Instant::now();
        let e = agent
            .executer(
                &question(""),
                Duration::from_millis(600),
                &AtomicBool::new(false),
                Politique::default(),
            )
            .unwrap_err();
        assert_eq!(e, ErreurAcp::DelaiDepasse { secondes: 0 });
        assert!(debut.elapsed() < Duration::from_secs(5));
        assert!(
            !agent.en_marche(),
            "processus arrêté après un délai dépassé"
        );
    });
}

#[test]
fn arret_demande_pendant_la_reponse() {
    avec_scenario("lent", |_, l| {
        let agent = Arc::new(Agent::nouveau(l, delais_courts()));
        let arret = Arc::new(AtomicBool::new(false));
        let (a, s) = (agent.clone(), arret.clone());
        let fil = std::thread::spawn(move || {
            a.executer(
                &question(""),
                Duration::from_secs(30),
                &s,
                Politique::default(),
            )
        });
        std::thread::sleep(Duration::from_millis(500));
        arret.store(true, std::sync::atomic::Ordering::Relaxed);
        let debut = Instant::now();
        let e = fil.join().unwrap().unwrap_err();
        assert_eq!(e, ErreurAcp::Annulee);
        assert!(debut.elapsed() < Duration::from_secs(3));
    });
}

#[test]
fn cle_refusee() {
    avec_scenario("cle", |_, l| {
        let agent = Agent::nouveau(l, delais_courts());
        let e = agent
            .executer(
                &question(""),
                Duration::from_secs(5),
                &AtomicBool::new(false),
                Politique::default(),
            )
            .unwrap_err();
        assert_eq!(e, ErreurAcp::CleRefusee);
        assert!(!e.to_string().contains(CLE));
    });
}

/// Sans clé enregistrée, la variable `ANTHROPIC_API_KEY` est absente de l'environnement de
/// l'adaptateur : il utilise la connexion Claude Code du PC (abonnement Claude).
#[test]
fn sans_cle_aucune_variable_transmise() {
    avec_scenario("normal", |_, l| {
        let agent = Agent::nouveau(l, delais_courts());
        let demande = acp::requete(None, "", "Consigne", vec![acp::bloc_texte("Q")]).unwrap();
        let corps = agent
            .executer(
                &demande,
                Duration::from_secs(5),
                &AtomicBool::new(false),
                Politique::default(),
            )
            .unwrap();
        let r = rapport(&corps);
        assert_eq!(r["cle"], "");
        assert_eq!(r["cle_en_argument"], false);
    });
}

/// Sans clé et sans connexion Claude Code, le message explique comment se connecter.
#[test]
fn sans_cle_ni_connexion_claude_code() {
    avec_scenario("non_connecte", |_, l| {
        let agent = Agent::nouveau(l, delais_courts());
        let demande = acp::requete_test(None, "").unwrap();
        let e = agent
            .executer(
                &demande,
                Duration::from_secs(5),
                &AtomicBool::new(false),
                Politique::default(),
            )
            .unwrap_err();
        assert_eq!(e, ErreurAcp::ConnexionRequise);
        // Avec une clé, la même étape passe.
        let ok = agent.executer(
            &question(""),
            Duration::from_secs(5),
            &AtomicBool::new(false),
            Politique::default(),
        );
        assert!(ok.is_ok(), "{ok:?}");
    });
}

#[test]
fn image_refusee_si_l_agent_ne_les_lit_pas() {
    avec_scenario("sans_image", |_, l| {
        let agent = Agent::nouveau(l, delais_courts());
        let demande = acp::requete(
            Some(CLE),
            "",
            "c",
            vec![
                acp::bloc_image_jpeg("AAAA"),
                acp::bloc_texte("Voici le ticket."),
            ],
        )
        .unwrap();
        let e = agent
            .executer(
                &demande,
                Duration::from_secs(5),
                &AtomicBool::new(false),
                Politique::default(),
            )
            .unwrap_err();
        assert!(matches!(e, ErreurAcp::Configuration(_)), "{e:?}");
    });
}

#[test]
fn node_absent() {
    let d = tempfile_dir();
    let agent = Agent::nouveau(
        Lanceur {
            programme: "pointo-programme-qui-n-existe-pas".into(),
            arguments: Vec::new(),
            dossier: d.clone(),
            secours: None,
        },
        delais_courts(),
    );
    let e = agent
        .executer(
            &question(""),
            Duration::from_secs(5),
            &AtomicBool::new(false),
            Politique::default(),
        )
        .unwrap_err();
    assert_eq!(e, ErreurAcp::NodeAbsent);
    assert!(e.to_string().contains("Node.js"));
    let _ = std::fs::remove_dir_all(d);
}

/// Essai avec le **vrai** adaptateur (`npx -y @agentclientprotocol/claude-agent-acp`), à
/// lancer à la main : `cargo test -p pointo-ia --test agent_acp -- --ignored --nocapture`.
/// Avec une vraie clé dans `POINTO_TEST_CLE_CLAUDE`, la question doit aboutir ; sans elle,
/// une fausse clé est passée et Anthropic doit la refuser (le protocole est quand même
/// vérifié : démarrage, session, mode, question).
#[test]
#[ignore = "lance npx et télécharge l'adaptateur ; demande Node.js et Internet"]
fn adaptateur_reel() {
    let dossier = tempfile_dir();
    let agent = Agent::nouveau(
        Lanceur::adaptateur_claude(dossier.clone()),
        Delais::default(),
    );
    let vraie = std::env::var("POINTO_TEST_CLE_CLAUDE")
        .ok()
        .filter(|c| !c.is_empty());
    let cle = vraie.clone().unwrap_or_else(|| CLE.to_owned());
    let reglages = ReglagesIa::AgentAcp {
        modele: String::new(),
    };
    let demande = requete_test(&reglages, Some(&cle)).unwrap();
    let r = agent.executer(
        &demande,
        Duration::from_secs(120),
        &AtomicBool::new(false),
        Politique::default(),
    );
    println!("{r:?}");
    match vraie {
        Some(_) => {
            let t = lire_reponse_test(&reglages, 200, &r.unwrap()).unwrap();
            println!("{}", t.message);
            assert!(!t.modeles.is_empty());
        }
        None => assert_eq!(r.unwrap_err(), ErreurAcp::CleRefusee),
    }
    agent.arreter();
    let _ = std::fs::remove_dir_all(dossier);
}

/// Vrai adaptateur **sans clé** : vérifie qu'il utilise la connexion Claude Code du PC
/// (abonnement). À lancer à la main, après s'être connecté une fois avec `claude` :
/// `cargo test -p pointo-ia --test agent_acp -- --ignored adaptateur_reel_abonnement --nocapture`.
/// Réussit si Claude répond, ou si l'erreur est « pas connecté » (jamais une autre panne).
#[test]
#[ignore = "lance npx et télécharge l'adaptateur ; demande Node.js, Internet et Claude Code connecté"]
fn adaptateur_reel_abonnement() {
    let dossier = tempfile_dir();
    let agent = Agent::nouveau(
        Lanceur::adaptateur_claude(dossier.clone()),
        Delais::default(),
    );
    let reglages = ReglagesIa::AgentAcp {
        modele: String::new(),
    };
    let demande = requete_test(&reglages, None).unwrap();
    let r = agent.executer(
        &demande,
        Duration::from_secs(120),
        &AtomicBool::new(false),
        Politique::default(),
    );
    println!("{r:?}");
    match r {
        Ok(corps) => println!(
            "{}",
            lire_reponse_test(&reglages, 200, &corps).unwrap().message
        ),
        Err(e) => assert_eq!(e, ErreurAcp::ConnexionRequise, "{e}"),
    }
    agent.arreter();
    let _ = std::fs::remove_dir_all(dossier);
}

#[test]
fn lancement_direct_en_panne_npx_en_secours() {
    avec_scenario("normal", |d, secours| {
        // Lancement direct impossible (programme absent) : la version de secours répond.
        let agent = Agent::nouveau(
            Lanceur {
                programme: "pointo-programme-qui-n-existe-pas".into(),
                arguments: Vec::new(),
                dossier: d.to_path_buf(),
                secours: Some(Box::new(secours)),
            },
            delais_courts(),
        );
        let corps = agent
            .executer(
                &question(""),
                Duration::from_secs(5),
                &AtomicBool::new(false),
                Politique::default(),
            )
            .unwrap();
        assert!(acp::texte_du_corps(&corps).is_ok());
        assert!(agent.en_marche());
        agent.arreter();
        assert!(!agent.en_marche());
    });
}

#[test]
fn adaptateur_trouve_dans_le_cache_de_npx() {
    let cache = tempfile_dir();
    assert_eq!(acp::adaptateur_en_cache(std::slice::from_ref(&cache)), None);
    // Une copie sans son programme est ignorée.
    let incomplet = cache.join("_npx/aaa/node_modules").join(acp::PAQUET);
    std::fs::create_dir_all(&incomplet).unwrap();
    std::fs::write(
        incomplet.join("package.json"),
        r#"{"bin":{"claude-agent-acp":"dist/index.js"}}"#,
    )
    .unwrap();
    assert_eq!(acp::adaptateur_en_cache(std::slice::from_ref(&cache)), None);
    let complet = cache.join("_npx/bbb/node_modules").join(acp::PAQUET);
    std::fs::create_dir_all(complet.join("dist")).unwrap();
    std::fs::write(complet.join("dist/index.js"), "").unwrap();
    // Une autre version que celle épinglée n'est pas lancée directement.
    std::fs::write(
        complet.join("package.json"),
        r#"{"version":"0.0.1","bin":{"claude-agent-acp":"dist/index.js"}}"#,
    )
    .unwrap();
    assert_eq!(acp::adaptateur_en_cache(std::slice::from_ref(&cache)), None);
    std::fs::write(
        complet.join("package.json"),
        format!(
            r#"{{"version":"{}","bin":{{"claude-agent-acp":"dist/index.js"}}}}"#,
            acp::VERSION_ADAPTATEUR
        ),
    )
    .unwrap();
    assert_eq!(
        acp::adaptateur_en_cache(&[cache.join("absent"), cache.clone()]),
        Some(complet.join("dist/index.js"))
    );
    let _ = std::fs::remove_dir_all(&cache);
}

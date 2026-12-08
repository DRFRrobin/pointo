use super::*;
use pointo_core::{Compte, Devise, Operation, OperationId, TypeCompte};

fn jour(m: i8, j: i8) -> Date {
    pointo_core::date::nouvelle(2026, m as u32, j as u32).unwrap()
}

fn fichier() -> (Fichier, CompteId) {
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
    let alim = f.lister_categories().unwrap()[0].id;
    for (j, centimes, memo) in [
        (3, -2_500, "boulangerie"),
        (10, -4_000, "marché"),
        (20, 150_000, "salaire"),
    ] {
        let mut op =
            Operation::nouvelle(OperationId(0), c, jour(11, j), Montant::centimes(centimes));
        op.memo = memo.into();
        if centimes < 0 {
            op.categorie_id = Some(alim);
        }
        f.ajouter_operation(&op).unwrap();
    }
    (f, c)
}

fn appel(f: &mut Fichier, nom: &str, args: Value) -> Value {
    let (r, _) = traiter(
        Some(f),
        &json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
                "params": {"name": nom, "arguments": args}}),
        jour(11, 30),
        "test",
    );
    r.unwrap()["result"].clone()
}

#[test]
fn aucun_outil_ne_modifie_l_existant() {
    // F-64 : seul `proposer_operation` écrit, et uniquement un brouillon.
    let ecrivains: Vec<_> = OUTILS
        .iter()
        .filter(|o| o.ecriture != Ecriture::Aucune)
        .collect();
    assert_eq!(ecrivains.len(), 1);
    assert_eq!(ecrivains[0].nom, "proposer_operation");
    assert_eq!(ecrivains[0].ecriture, Ecriture::BrouillonSeulement);
}

#[test]
fn initialisation_liste_des_outils_et_notifications() {
    let (mut f, _) = fichier();
    let (r, _) = traiter(
        Some(&mut f),
        &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocolVersion": VERSION_PROTOCOLE, "capabilities": {}}}),
        jour(11, 30),
        "test",
    );
    let r = r.unwrap();
    assert_eq!(r["id"], 1);
    assert_eq!(r["result"]["serverInfo"]["name"], "pointo");
    let (r, _) = traiter(
        Some(&mut f),
        &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        jour(11, 30),
        "test",
    );
    assert!(r.is_none());
    let (r, _) = traiter(
        Some(&mut f),
        &json!({"jsonrpc": "2.0", "id": "a", "method": "tools/list"}),
        jour(11, 30),
        "test",
    );
    let outils = r.unwrap()["result"]["tools"].as_array().unwrap().len();
    assert_eq!(outils, OUTILS.len());
    let (r, _) = traiter(
        Some(&mut f),
        &json!({"jsonrpc": "2.0", "id": 2, "method": "resources/list"}),
        jour(11, 30),
        "test",
    );
    assert_eq!(r.unwrap()["error"]["code"], -32601);
}

#[test]
fn comptes_recherche_et_recapitulatif() {
    let (mut f, _) = fichier();
    let r = appel(&mut f, "lister_comptes", json!({}));
    assert_eq!(
        r["structuredContent"]["comptes"][0]["solde_actuel"]["centimes"],
        100_000 - 6_500 + 150_000
    );
    let r = appel(&mut f, "chercher_operations", json!({"texte": "marché"}));
    assert_eq!(r["structuredContent"]["nombre_trouve"], 1);
    let r = appel(
        &mut f,
        "chercher_operations",
        json!({"du": "2026-11-05", "limite": 1}),
    );
    assert_eq!(r["structuredContent"]["nombre_trouve"], 2);
    assert_eq!(r["structuredContent"]["tronque"], true);
    // La plus récente d'abord.
    assert_eq!(r["structuredContent"]["operations"][0]["memo"], "salaire");
    let r = appel(
        &mut f,
        "recapitulatif",
        json!({"du": "2026-11-01", "au": "2026-11-30"}),
    );
    let lignes = r["structuredContent"]["lignes"].as_array().unwrap();
    assert_eq!(lignes[0]["total"]["centimes"], -6_500);
    let r = appel(&mut f, "recapitulatif", json!({"du": "novembre"}));
    assert_eq!(r["isError"], true);
}

#[test]
fn proposer_depose_un_brouillon_sans_toucher_au_registre() {
    let (mut f, c) = fichier();
    let avant = f.operations_du_compte(c).unwrap().len();
    let (r, effets) = traiter(
        Some(&mut f),
        &json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {
            "name": "proposer_operation",
            "arguments": {"compte_id": c.0, "date": "2026-11-29", "montant_centimes": -1890,
                          "tiers": "Pharmacie", "memo": "ordonnance"}}}),
        jour(11, 30),
        "Claude Desktop",
    );
    assert_eq!(r.unwrap()["result"]["isError"], false);
    assert!(effets.brouillon_ajoute);
    assert_eq!(f.operations_du_compte(c).unwrap().len(), avant);
    let b = &f.lister_brouillons().unwrap()[0];
    assert_eq!(
        (b.montant, b.source.as_str()),
        (Montant::centimes(-1_890), "Claude Desktop")
    );

    let r = appel(
        &mut f,
        "proposer_operation",
        json!({"compte_id": c.0, "date": "2026-11-29",
        "montant_centimes": -1000, "categorie_id": 99999}),
    );
    assert_eq!(r["isError"], true);
    let r = appel(
        &mut f,
        "proposer_operation",
        json!({"compte_id": c.0, "date": "2026-11-29",
        "montant_centimes": -1000, "ventilation": [{"categorie_id": 1, "montant_centimes": -400}]}),
    );
    assert_eq!(r["isError"], true);
}

#[test]
fn sans_fichier_ouvert_l_outil_le_dit() {
    let (r, _) = traiter(
        None,
        &json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
                "params": {"name": "lister_comptes", "arguments": {}}}),
        jour(11, 30),
        "test",
    );
    let r = r.unwrap();
    assert_eq!(r["result"]["isError"], true);
    assert!(r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("aucun fichier"));
}

#[test]
fn total_operations_hors_virements() {
    let mut f = Fichier::demonstration(pointo_core::date::nouvelle(2026, 11, 30).unwrap()).unwrap();
    let jour = pointo_core::date::nouvelle(2026, 11, 30).unwrap();
    let tout = appeler(&mut f, "total_operations", &json!({}), jour, "test").unwrap();
    let n = tout["nombre"].as_u64().unwrap();
    assert!(n > 0);
    let total = tout["total"]["centimes"].as_i64().unwrap();
    assert_eq!(
        total,
        tout["depenses"]["centimes"].as_i64().unwrap()
            + tout["recettes"]["centimes"].as_i64().unwrap()
    );
    assert!(tout["operations"].as_array().unwrap().len() <= 20);
    assert!(appeler(
        &mut f,
        "total_operations",
        &json!({"du": "hier"}),
        jour,
        "test"
    )
    .is_err());
    assert_eq!(definitions_outils().len(), OUTILS.len());
}

#[test]
fn total_par_categorie_ne_compte_que_la_part_ventilee() {
    let (mut f, c) = fichier();
    let categories = f.lister_categories().unwrap();
    let (alim, autre) = (categories[0].id, categories[1].id);
    let mut op = Operation::nouvelle(OperationId(0), c, jour(11, 25), Montant::centimes(-5_000));
    op.ventilation = vec![
        pointo_core::LigneVentilation::categorie(alim, Montant::centimes(-3_000), ""),
        pointo_core::LigneVentilation::categorie(autre, Montant::centimes(-2_000), ""),
    ];
    f.ajouter_operation(&op).unwrap();
    let r = appeler(
        &mut f,
        "total_operations",
        &json!({"categorie_id": alim.0}),
        jour(11, 30),
        "test",
    )
    .unwrap();
    // Boulangerie 25 € + marché 40 € + la part « alimentation » du ticket ventilé (30 €).
    assert_eq!(r["nombre"], 3);
    assert_eq!(r["depenses"]["centimes"], -9_500);
}

fn noms_outils(mode: ModeEcriture) -> Vec<String> {
    outils_exposes(mode)
        .into_iter()
        .map(|o| o["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn outils_selon_le_mode() {
    let lecture = noms_outils(ModeEcriture::LectureSeule);
    assert!(lecture.contains(&"proposer_operation".to_owned()));
    assert!(lecture.contains(&"fichier_ouvert".to_owned()));
    assert!(!lecture.iter().any(|n| ACTIONS_MCP.contains(&n.as_str())));
    for mode in [ModeEcriture::Confirmation, ModeEcriture::Automatique] {
        let noms = noms_outils(mode);
        for a in ACTIONS_MCP {
            assert!(noms.contains(&(*a).to_owned()), "{a} manque");
        }
        // Ni brouillon (remplacé par ajouter_operation), ni correction d'une opération.
        assert!(!noms.contains(&"proposer_operation".to_owned()));
        assert!(!noms.contains(&"modifier_operation".to_owned()));
    }
    // La photo du ticket reste dans Claude Desktop.
    let ajout = outils_exposes(ModeEcriture::Automatique)
        .into_iter()
        .find(|o| o["name"] == "ajouter_operation")
        .unwrap();
    assert!(ajout["inputSchema"]["properties"]
        .get("joindre_ticket")
        .is_none());
    assert_eq!(ajout["annotations"]["readOnlyHint"], false);
}

fn appel_mode(f: Option<&mut Fichier>, mode: ModeEcriture, nom: &str, args: Value) -> Traitement {
    traiter_avec(
        f,
        &json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call",
                "params": {"name": nom, "arguments": args}}),
        jour(11, 30),
        "test",
        mode,
    )
}

fn texte_erreur(t: Traitement) -> String {
    match t {
        Traitement::Reponse(Some(r), _) => {
            assert_eq!(r["result"]["isError"], true, "{r}");
            r["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .to_owned()
        }
        autre => panic!("réponse d'erreur attendue : {autre:?}"),
    }
}

#[test]
fn action_verifiee_puis_rendue_sans_rien_ecrire() {
    let (mut f, c) = fichier();
    let ops = f.operations_du_compte(c).unwrap();
    let cat = f.lister_categories().unwrap()[1].id;
    let args = json!({"operation_ids": [ops[0].id.0], "categorie_id": cat.0});
    let t = appel_mode(
        Some(&mut f),
        ModeEcriture::Confirmation,
        "changer_categorie",
        args.clone(),
    );
    let Traitement::Action(d) = t else {
        panic!("action attendue")
    };
    assert_eq!(
        (d.id.clone(), d.nom.as_str()),
        (json!(9), "changer_categorie")
    );
    assert!(!d.preparee.resume.is_empty());
    // Rien n'est encore écrit.
    assert_eq!(f.operations_du_compte(c).unwrap(), ops);
    // L'application l'applique, puis répond.
    let a = actions::appliquer(&mut f, &d.preparee.action, None).unwrap();
    assert_eq!(
        f.obtenir_operation(ops[0].id).unwrap().categorie_id,
        Some(cat)
    );
    let r = reponse_action(&d.id, Ok(json!({"message": a.message})));
    assert_eq!(
        (r["id"].clone(), r["result"]["isError"].clone()),
        (json!(9), json!(false))
    );

    // Lecture seule : refusé avec une explication, rien de rendu.
    let e = texte_erreur(appel_mode(
        Some(&mut f),
        ModeEcriture::LectureSeule,
        "changer_categorie",
        args.clone(),
    ));
    assert!(e.contains("lecture seule"));
    // Demande invalide : l'erreur revient au modèle.
    let e = texte_erreur(appel_mode(
        Some(&mut f),
        ModeEcriture::Automatique,
        "changer_categorie",
        json!({"operation_ids": [ops[0].id.0], "categorie_id": 99999}),
    ));
    assert!(e.contains("99999"));
    // Sans fichier ouvert.
    let e = texte_erreur(appel_mode(
        None,
        ModeEcriture::Automatique,
        "creer_categorie",
        json!({"nom": "Vacances"}),
    ));
    assert!(e.contains("aucun fichier"));
    // modifier_operation n'est pas exposé par MCP.
    match appel_mode(
        Some(&mut f),
        ModeEcriture::Automatique,
        "modifier_operation",
        json!({"operation_id": ops[0].id.0, "montant_centimes": 1}),
    ) {
        Traitement::Reponse(Some(r), _) => assert_eq!(r["error"]["code"], -32602),
        autre => panic!("{autre:?}"),
    }
    // proposer_operation n'est proposé qu'en lecture seule.
    match appel_mode(
        Some(&mut f),
        ModeEcriture::Automatique,
        "proposer_operation",
        json!({"compte_id": c.0, "date": "2026-11-29", "montant_centimes": -100}),
    ) {
        Traitement::Reponse(Some(r), _) => assert_eq!(r["error"]["code"], -32602),
        autre => panic!("{autre:?}"),
    }
}

#[test]
fn fichier_ouvert_et_consigne_selon_le_mode() {
    let (mut f, _) = fichier();
    let Traitement::Reponse(Some(r), _) = appel_mode(
        Some(&mut f),
        ModeEcriture::Confirmation,
        "fichier_ouvert",
        json!({}),
    ) else {
        panic!()
    };
    let v = &r["result"]["structuredContent"];
    assert_eq!(v["ouvert"], true);
    assert_eq!(v["lecture_seule"], false);
    assert!(v["modifications"].as_str().unwrap().contains("confirmer"));
    let Traitement::Reponse(Some(r), _) = appel_mode(
        None,
        ModeEcriture::Confirmation,
        "fichier_ouvert",
        json!({}),
    ) else {
        panic!()
    };
    assert_eq!(r["result"]["structuredContent"]["ouvert"], false);

    let init = |mode| match traiter_avec(
        None,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
        jour(11, 30),
        "test",
        mode,
    ) {
        Traitement::Reponse(Some(r), _) => r["result"]["instructions"].as_str().unwrap().to_owned(),
        autre => panic!("{autre:?}"),
    };
    assert!(init(ModeEcriture::LectureSeule).contains("lecture seule"));
    assert!(init(ModeEcriture::Automatique).contains("annulables"));
}

#[test]
fn tiers_connus_avec_leur_categorie_habituelle() {
    let (mut f, c) = fichier();
    let categories = f.lister_categories().unwrap();
    let (ancienne, habituelle) = (categories[0].id, categories[1].id);
    let carrefour = f.tiers_ou_creer("Carrefour Market").unwrap();
    f.tiers_ou_creer("Boulangerie Ange").unwrap();
    for (j, cat) in [(2, Some(ancienne)), (5, Some(habituelle)), (9, None)] {
        let mut op = Operation::nouvelle(OperationId(0), c, jour(10, j), Montant::centimes(-900));
        op.tiers_id = Some(carrefour);
        op.categorie_id = cat;
        f.ajouter_operation(&op).unwrap();
    }
    // Nom lu sur le ticket, en capitales et abrégé autrement : le tiers est retrouvé, avec la
    // catégorie de sa dernière opération catégorisée.
    let r = appel(
        &mut f,
        "chercher_tiers",
        json!({"texte": "CARREFOUR MKT LYON"}),
    );
    let t = &r["structuredContent"]["tiers"];
    assert_eq!(r["structuredContent"]["nombre_trouve"], 1, "{r}");
    assert_eq!(t[0]["nom"], "Carrefour Market");
    assert_eq!(t[0]["operations"], 3);
    assert_eq!(t[0]["derniere_operation"], "2026-10-09");
    assert_eq!(t[0]["categorie_habituelle"]["id"], habituelle.0);
    let r = appel(&mut f, "chercher_tiers", json!({"texte": "Carte Bancaire"}));
    assert_eq!(r["structuredContent"]["nombre_trouve"], 0);
    // Sans texte : les plus utilisés d'abord, y compris ceux sans opération.
    let r = appel(&mut f, "chercher_tiers", json!({}));
    assert_eq!(
        r["structuredContent"]["tiers"][0]["nom"],
        "Carrefour Market"
    );
    assert_eq!(r["structuredContent"]["nombre_trouve"], 2);
}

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
    // L'assistant connaît les modes de paiement disponibles, quel que soit le mode.
    for mode in [
        ModeEcriture::LectureSeule,
        ModeEcriture::Confirmation,
        ModeEcriture::Automatique,
    ] {
        let consigne = init(mode);
        for m in pointo_core::MoyenPaiement::TOUS {
            assert!(
                consigne.contains(&format!("{} ({})", m.code(), m.libelle())),
                "{consigne}"
            );
        }
    }
}

#[test]
fn modes_de_paiement_lus_filtres_et_proposes() {
    use pointo_core::MoyenPaiement;
    let (mut f, c) = fichier();
    // Une opération par carte, une par chèque (avec son numéro), la troisième sans mode.
    let mut ops = f.operations_du_compte(c).unwrap();
    ops.sort_by_key(|o| o.date);
    ops[0].moyen_paiement = Some(MoyenPaiement::Carte);
    f.modifier_operation(&ops[0], false).unwrap();
    ops[1].moyen_paiement = Some(MoyenPaiement::Cheque);
    ops[1].numero = Some("0042".into());
    f.modifier_operation(&ops[1], false).unwrap();

    let r = appel(&mut f, "chercher_operations", json!({}));
    let liste = r["structuredContent"]["operations"]
        .as_array()
        .unwrap()
        .clone();
    let de = |memo: &str| liste.iter().find(|o| o["memo"] == memo).unwrap().clone();
    assert_eq!(de("boulangerie")["moyen_paiement"], "carte");
    assert_eq!(de("marché")["moyen_paiement"], "cheque");
    assert_eq!(de("marché")["numero"], "0042");
    assert_eq!(de("salaire")["moyen_paiement"], Value::Null);
    assert!(de("salaire").get("numero").is_none());

    // Filtre par mode : par code, par libellé ou comme sur un ticket (« CB »).
    for mode in ["carte", "Carte", "CB"] {
        let r = appel(
            &mut f,
            "chercher_operations",
            json!({"moyen_paiement": mode}),
        );
        assert_eq!(r["structuredContent"]["nombre_trouve"], 1, "{mode}");
        assert_eq!(
            r["structuredContent"]["operations"][0]["memo"],
            "boulangerie"
        );
    }
    let r = appel(
        &mut f,
        "total_operations",
        json!({"moyen_paiement": "cheque"}),
    );
    assert_eq!(r["structuredContent"]["nombre"], 1, "{r}");
    // Un mode inconnu est refusé avec la liste des modes disponibles.
    let r = appel(
        &mut f,
        "chercher_operations",
        json!({"moyen_paiement": "bitcoin"}),
    );
    assert_eq!(r["isError"], true);
    assert!(r["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("especes (Espèces)"));

    // Le schéma limite le mode aux six valeurs de Pointo.
    let outils = outils_exposes(ModeEcriture::LectureSeule);
    for nom in [
        "chercher_operations",
        "total_operations",
        "proposer_operation",
    ] {
        let o = outils.iter().find(|o| o["name"] == nom).unwrap();
        assert_eq!(
            o["inputSchema"]["properties"]["moyen_paiement"]["enum"],
            json!([
                "carte",
                "prelevement",
                "virement",
                "cheque",
                "especes",
                "tip"
            ]),
            "{nom}"
        );
    }

    // Une proposition garde son mode jusqu'à la boîte « À valider ».
    let r = appel(
        &mut f,
        "proposer_operation",
        json!({"compte_id": c.0, "date": "2026-11-29", "montant_centimes": -1890,
               "tiers": "Pharmacie", "moyen_paiement": "especes"}),
    );
    assert_eq!(r["isError"], false);
    assert_eq!(
        f.lister_brouillons().unwrap()[0].moyen_paiement,
        Some(MoyenPaiement::Especes)
    );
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

// --- Pièces justificatives --------------------------------------------------------------------

/// PDF de test : une page par entrée, avec ce texte, ou scannée (une image JPEG, sans texte).
fn pdf(pages: &[Option<&str>]) -> Vec<u8> {
    use lopdf::content::{Content, Operation as Op};
    use lopdf::{dictionary, Document, Object, Stream};
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let police = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier",
    });
    let mut enfants = Vec::new();
    for page in pages {
        let (ressources, operations) = match page {
            Some(texte) => {
                let mut ops = vec![
                    Op::new("BT", vec![]),
                    Op::new("Tf", vec!["F1".into(), 10.into()]),
                    Op::new("Td", vec![40.into(), 800.into()]),
                    Op::new("TL", vec![12.into()]),
                ];
                for ligne in texte.lines() {
                    ops.push(Op::new("Tj", vec![Object::string_literal(ligne)]));
                    ops.push(Op::new("T*", vec![]));
                }
                ops.push(Op::new("ET", vec![]));
                (dictionary! {"Font" => dictionary! {"F1" => police}}, ops)
            }
            None => {
                let mut jpeg = Vec::new();
                image::RgbImage::from_pixel(40, 60, image::Rgb([240, 240, 240]))
                    .write_to(
                        &mut std::io::Cursor::new(&mut jpeg),
                        image::ImageFormat::Jpeg,
                    )
                    .unwrap();
                let image = doc.add_object(Stream::new(
                    dictionary! {
                        "Type" => "XObject", "Subtype" => "Image", "Width" => 40,
                        "Height" => 60, "ColorSpace" => "DeviceRGB",
                        "BitsPerComponent" => 8, "Filter" => "DCTDecode",
                    },
                    jpeg,
                ));
                (
                    dictionary! {"XObject" => dictionary! {"Im1" => image}},
                    vec![
                        Op::new("q", vec![]),
                        Op::new(
                            "cm",
                            vec![
                                400.into(),
                                0.into(),
                                0.into(),
                                600.into(),
                                0.into(),
                                0.into(),
                            ],
                        ),
                        Op::new("Do", vec!["Im1".into()]),
                        Op::new("Q", vec![]),
                    ],
                )
            }
        };
        let contenu = doc.add_object(Stream::new(
            dictionary! {},
            Content { operations }.encode().unwrap(),
        ));
        enfants.push(Object::from(doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => contenu,
            "Resources" => ressources,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        })));
    }
    let nombre = enfants.len() as i64;
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {"Type" => "Pages", "Kids" => enfants, "Count" => nombre}),
    );
    let catalogue = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages_id});
    doc.trailer.set("Root", catalogue);
    let mut octets = Vec::new();
    doc.save_to(&mut octets).unwrap();
    octets
}

fn photo() -> Vec<u8> {
    let mut jpeg = Vec::new();
    image::RgbImage::from_pixel(30, 30, image::Rgb([200, 10, 10]))
        .write_to(
            &mut std::io::Cursor::new(&mut jpeg),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    jpeg
}

/// Le fichier de test, avec une facture PDF sur la 1re opération et une photo sur la 2e.
fn fichier_avec_pieces() -> (Fichier, Vec<OperationId>) {
    let (mut f, c) = fichier();
    let mut ids: Vec<OperationId> = f
        .operations_du_compte(c)
        .unwrap()
        .into_iter()
        .map(|o| o.id)
        .collect();
    ids.sort_by_key(|i| i.0);
    let facture = pdf(&[Some(
        "BOULANGERIE DU PORT\nFacture 2026-118\nTotal TTC : 25,00 EUR",
    )]);
    f.ajouter_piece_jointe(ids[0], "facture.pdf", &facture)
        .unwrap();
    f.ajouter_piece_jointe(ids[1], "ticket.jpg", &photo())
        .unwrap();
    (f, ids)
}

#[test]
fn recherche_signale_et_filtre_les_operations_avec_justificatif() {
    let (mut f, ids) = fichier_avec_pieces();
    let r = appel(&mut f, "chercher_operations", json!({}));
    let ops = r["structuredContent"]["operations"].as_array().unwrap();
    for o in ops {
        let attendu = if o["id"] == ids[0].0 || o["id"] == ids[1].0 {
            json!(1)
        } else {
            Value::Null
        };
        assert_eq!(o["pieces_jointes"], attendu, "{o}");
    }
    let r = appel(
        &mut f,
        "chercher_operations",
        json!({"avec_pieces_jointes": true}),
    );
    assert_eq!(r["structuredContent"]["nombre_trouve"], 2);
    let r = appel(
        &mut f,
        "chercher_operations",
        json!({"avec_pieces_jointes": false}),
    );
    assert_eq!(r["structuredContent"]["nombre_trouve"], 1);
    assert_eq!(r["structuredContent"]["operations"][0]["memo"], "salaire");
    // Le total suit le même filtre.
    let r = appel(
        &mut f,
        "total_operations",
        json!({"avec_pieces_jointes": true}),
    );
    assert_eq!(r["structuredContent"]["nombre"], 2);
    assert_eq!(r["structuredContent"]["depenses"]["centimes"], -6_500);
    let r = appel(
        &mut f,
        "chercher_operations",
        json!({"avec_pieces_jointes": "oui"}),
    );
    assert_eq!(r["isError"], true);
}

#[test]
fn lire_le_texte_d_une_facture_pdf() {
    let (mut f, ids) = fichier_avec_pieces();
    let r = appel(
        &mut f,
        "lire_piece_jointe",
        json!({"operation_id": ids[0].0}),
    );
    assert_eq!(r["isError"], false, "{r}");
    let s = &r["structuredContent"];
    let texte = s["texte"].as_str().unwrap();
    assert!(texte.contains("BOULANGERIE DU PORT"), "{texte}");
    assert!(texte.contains("Total TTC : 25,00 EUR"), "{texte}");
    assert!(texte.starts_with("--- Page 1 ---"));
    assert_eq!(s["pages"], 1);
    assert_eq!(s["piece"]["type"], "pdf");
    assert_eq!(s["piece"]["nom"], "facture.pdf");
    // L'opération est rendue comme dans chercher_operations (citée par l'assistant).
    assert_eq!(s["operations"][0]["id"], ids[0].0);
    assert_eq!(s["operations"][0]["montant"]["centimes"], -2_500);
    assert!(s.get("page_suivante").is_none());
    // Pas d'image pour un PDF qui a du texte.
    assert_eq!(r["content"].as_array().unwrap().len(), 1);
}

#[test]
fn lire_une_photo_rend_l_image_au_client_mcp() {
    let (mut f, ids) = fichier_avec_pieces();
    let r = appel(
        &mut f,
        "lire_piece_jointe",
        json!({"operation_id": ids[1].0}),
    );
    assert_eq!(r["isError"], false, "{r}");
    assert_eq!(r["structuredContent"]["piece"]["type"], "photo");
    let contenu = r["content"].as_array().unwrap();
    let image = contenu.iter().find(|c| c["type"] == "image").unwrap();
    assert_eq!(image["mimeType"], "image/jpeg");
    use base64::Engine;
    let octets = base64::engine::general_purpose::STANDARD
        .decode(image["data"].as_str().unwrap())
        .unwrap();
    assert!(octets.starts_with(&[0xFF, 0xD8]));
    // L'assistant intégré reçoit l'image à part, pour la faire recopier.
    let l = pieces::lire(&f, &json!({"operation_id": ids[1].0})).unwrap();
    assert_eq!(l.images.len(), 1);
    assert_eq!(l.images[0].legende, "photo");
}

#[test]
fn pdf_long_lu_par_morceaux_et_pages_scannees_en_image() {
    let (mut f, ids) = fichier_avec_pieces();
    let longue = "Ligne de relevé avec un montant de 12,34 EUR\n".repeat(200);
    let mut pages: Vec<Option<&str>> = vec![Some(&longue); 5];
    pages.push(None);
    f.ajouter_piece_jointe(ids[2], "releve.pdf", &pdf(&pages))
        .unwrap();
    let r = appel(
        &mut f,
        "lire_piece_jointe",
        json!({"operation_id": ids[2].0}),
    );
    let s = &r["structuredContent"];
    assert_eq!(s["pages"], 6, "{s}");
    assert!(s["texte"].as_str().unwrap().chars().count() <= pieces::TEXTE_MAX);
    let suivante = s["page_suivante"].as_i64().unwrap();
    assert!(suivante > 1 && suivante <= 6, "{s}");
    assert!(s["remarques"][0].as_str().unwrap().contains("page ="));
    // La suite, jusqu'à la page scannée, rendue en image.
    let mut page = suivante;
    let mut derniere = Value::Null;
    for _ in 0..6 {
        derniere = appel(
            &mut f,
            "lire_piece_jointe",
            json!({"operation_id": ids[2].0, "page": page}),
        );
        match derniere["structuredContent"]["page_suivante"].as_i64() {
            Some(p) => page = p,
            None => break,
        }
    }
    let s = &derniere["structuredContent"];
    assert_eq!(s["pages_scannees"], json!([6]), "{s}");
    assert_eq!(s["images"], json!(["page 6"]));
    assert!(derniere["content"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["type"] == "image"));
}

#[test]
fn lire_piece_jointe_erreurs_utiles_et_lecture_seule() {
    let (mut f, ids) = fichier_avec_pieces();
    let r = appel(&mut f, "lire_piece_jointe", json!({}));
    assert_eq!(r["isError"], true);
    let r = appel(
        &mut f,
        "lire_piece_jointe",
        json!({"operation_id": ids[2].0}),
    );
    assert!(r["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("n'a pas de pièce jointe"));
    let r = appel(
        &mut f,
        "lire_piece_jointe",
        json!({"operation_id": ids[0].0, "piece_id": 999}),
    );
    assert!(r["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("n'est pas jointe"));
    let r = appel(&mut f, "lire_piece_jointe", json!({"operation_id": 99_999}));
    assert!(r["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("introuvable"));
    // Outil de lecture : proposé dans tous les modes, marqué comme tel.
    for mode in [
        ModeEcriture::LectureSeule,
        ModeEcriture::Confirmation,
        ModeEcriture::Automatique,
    ] {
        let outils = outils_exposes(mode);
        let o = outils
            .iter()
            .find(|o| o["name"] == "lire_piece_jointe")
            .unwrap();
        assert_eq!(o["annotations"]["readOnlyHint"], true);
    }
    // Sans fichier ouvert.
    let (r, _) = traiter(
        None,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "lire_piece_jointe", "arguments": {"operation_id": 1}}}),
        jour(11, 30),
        "test",
    );
    assert_eq!(r.unwrap()["result"]["isError"], true);
}

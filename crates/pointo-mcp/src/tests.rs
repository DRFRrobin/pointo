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

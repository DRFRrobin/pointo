//! Lecture d'un faux fichier Money (`tests/donnees/exemple.mny`, données inventées, mot de
//! passe « Exemple ») fabriqué par `tests/donnees/GenererMoney.java`.

use pointo_core::date;
use pointo_core::Montant;
use pointo_money::{lire, ErreurMoney, EtatMoney, FichierMoney, FrequenceMoney};

const EXEMPLE: &[u8] = include_bytes!("donnees/exemple.mny");

fn exemple() -> FichierMoney {
    lire(EXEMPLE, Some("Exemple")).expect("lecture du fichier d'exemple")
}

#[test]
fn mot_de_passe_demande_puis_verifie() {
    assert!(matches!(
        lire(EXEMPLE, None),
        Err(ErreurMoney::MotDePasseRequis)
    ));
    assert!(matches!(
        lire(EXEMPLE, Some("")),
        Err(ErreurMoney::MotDePasseRequis)
    ));
    assert!(matches!(
        lire(EXEMPLE, Some("faux")),
        Err(ErreurMoney::MotDePasseIncorrect)
    ));
    // Money ne distingue pas les majuscules.
    assert!(lire(EXEMPLE, Some("EXEMPLE")).is_ok());
    assert!(lire(EXEMPLE, Some("exemple")).is_ok());
}

#[test]
fn fichiers_abimes_refuses_sans_paniquer() {
    assert!(matches!(
        lire(b"pas un fichier", None),
        Err(ErreurMoney::PasUneBase)
    ));
    assert!(lire(&EXEMPLE[..4096 * 3], Some("Exemple")).is_err());
    // Pages mélangées : erreur propre, pas de panique.
    let mut abime = EXEMPLE.to_vec();
    for (i, o) in abime.iter_mut().enumerate().skip(4096 * 15) {
        *o ^= (i % 251) as u8;
    }
    let _ = lire(&abime, Some("Exemple"));
}

#[test]
fn comptes() {
    let f = exemple();
    let noms: Vec<&str> = f.comptes.iter().map(|c| c.nom.as_str()).collect();
    assert_eq!(
        noms,
        [
            "Compte courant test",
            "Livret d'épargne test",
            "Carte de crédit fermée",
            "Compte en dollars"
        ]
    );
    let courant = &f.comptes[0];
    assert_eq!(courant.solde_initial, Montant::centimes(123_456));
    assert_eq!(courant.ouverture, date::nouvelle(2015, 1, 1));
    assert_eq!(courant.devise.as_deref(), Some("EUR"));
    assert_eq!(courant.commentaire.as_deref(), Some("Compte d'essai"));
    assert!(!courant.ferme);
    assert!(f.comptes[2].ferme);
    assert_eq!(f.comptes[2].type_money, 1);
    assert_eq!(f.comptes[2].solde_initial, Montant::centimes(-5000));
    assert_eq!(f.comptes[3].devise.as_deref(), Some("USD"));
}

#[test]
fn categories_et_tiers() {
    let f = exemple();
    let chemins: Vec<(&str, bool)> = f
        .categories
        .iter()
        .map(|c| (c.chemin.as_str(), c.revenu))
        .collect();
    assert_eq!(
        chemins,
        [
            ("Alimentation", false),
            ("Alimentation:Courses", false),
            ("Alimentation:Restaurant", false),
            ("Logement", false),
            ("Logement:Loyer", false),
            ("Loisirs € et ♪", false),
            ("Salaire", true),
        ]
    );
    let courses = f.categories.iter().find(|c| c.nom == "Courses").unwrap();
    assert_eq!(courses.parent, Some(150));
    let tiers: Vec<&str> = f.tiers.iter().map(|t| t.nom.as_str()).collect();
    assert_eq!(
        tiers,
        [
            "Supermarché Exemple",
            "Bailleur Exemple",
            "Employeur Exemple",
            "Café du Coin"
        ]
    );
}

#[test]
fn operations() {
    let f = exemple();
    // 600 ordinaires − 10 supprimées, + ventilée, 2 jambes de virement, mémo long, dollars.
    assert_eq!(f.operations.len(), 590 + 5);
    assert_eq!(f.nb_annulees, 1);
    let ids: std::collections::HashSet<i64> = f.operations.iter().map(|o| o.id).collect();
    assert_eq!(ids.len(), f.operations.len(), "aucune opération en double");
    assert!(
        (590..600).all(|id| !ids.contains(&id)),
        "lignes supprimées absentes"
    );
    assert!(!ids.contains(&606), "opération annulée absente");
    assert!(!ids.contains(&609), "modèle d'échéance absent");

    let premiere = f.operations.iter().find(|o| o.id == 1).unwrap();
    assert_eq!(premiere.date, date::nouvelle(2020, 1, 1).unwrap());
    assert_eq!(premiere.montant, Montant::centimes(250_000));
    assert_eq!(premiere.memo.as_deref(), Some("Paie 0"));
    assert_eq!(premiere.tiers, Some(3));
    assert_eq!(premiere.categorie, Some(140));
    assert_eq!(premiere.etat, EtatMoney::Rapproche);

    let cheque = f.operations.iter().find(|o| o.id == 8).unwrap();
    assert_eq!(cheque.numero.as_deref(), Some("107"));
    assert_eq!(cheque.montant, Montant::centimes(-1257));

    let etats = |e| {
        f.operations
            .iter()
            .filter(|o| o.compte == 1 && o.etat == e && o.id <= 600)
            .count()
    };
    assert_eq!(etats(EtatMoney::Rapproche), 400);
    assert_eq!(etats(EtatMoney::Pointe), 150);
    assert_eq!(etats(EtatMoney::NonPointe), 40);

    // Ligne agrandie après coup (déplacée sur une autre page).
    let agrandie = f.operations.iter().find(|o| o.id == 10).unwrap();
    assert!(agrandie.memo.as_deref().unwrap().starts_with("agrandi xxx"));

    let long = f.operations.iter().find(|o| o.id == 607).unwrap();
    let memo = long.memo.as_deref().unwrap();
    assert!(memo.starts_with("mémo long 0. ") && memo.ends_with("mémo long 699."));
    assert_eq!(long.compte, 3);
}

#[test]
fn ventilation_et_virement() {
    let f = exemple();
    let ventilee = f.operations.iter().find(|o| o.id == 601).unwrap();
    assert_eq!(ventilee.montant, Montant::centimes(-10_000));
    assert_eq!(ventilee.categorie, None);
    let parts: Vec<(Option<i64>, Montant)> = ventilee
        .ventilation
        .iter()
        .map(|p| (p.categorie, p.montant))
        .collect();
    assert_eq!(
        parts,
        [
            (Some(151), Montant::centimes(-7000)),
            (Some(152), Montant::centimes(-3000))
        ]
    );
    assert_eq!(
        ventilee.ventilation[0].memo.as_deref(),
        Some("part courses")
    );
    assert!(f.operations.iter().all(|o| o.id != 602 && o.id != 603));

    let depart = f.operations.iter().find(|o| o.id == 604).unwrap();
    assert_eq!(
        (depart.compte, depart.compte_lie, depart.operation_liee),
        (1, Some(2), Some(605))
    );
    let arrivee = f.operations.iter().find(|o| o.id == 605).unwrap();
    assert_eq!(
        (arrivee.compte, arrivee.compte_lie, arrivee.operation_liee),
        (2, Some(1), Some(604))
    );
    assert_eq!(arrivee.montant, Montant::centimes(50_000));
}

#[test]
fn echeances() {
    let f = exemple();
    assert_eq!(f.echeances.len(), 1);
    let loyer = &f.echeances[0];
    assert_eq!(loyer.compte, 1);
    assert_eq!(loyer.prochaine, date::nouvelle(2026, 1, 5).unwrap());
    assert_eq!(loyer.frequence, FrequenceMoney::Mois(1));
    assert_eq!(loyer.montant, Montant::centimes(-85_000));
    assert_eq!((loyer.tiers, loyer.categorie), (Some(2), Some(161)));
}

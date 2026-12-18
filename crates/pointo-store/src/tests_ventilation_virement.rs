//! Ventilation avec virement (façon Money) : une ligne qui envoie sa part vers un autre compte.

use pointo_core::solde::totaux_par_categorie;
use pointo_core::{
    Compte, CompteId, Devise, EtatPointage, LigneVentilation, Montant, Operation, OperationId,
    TypeCompte,
};

use crate::Fichier;

fn d(m: u32, j: u32) -> pointo_core::Date {
    pointo_core::date::nouvelle(2026, m, j).unwrap()
}

fn compte(f: &mut Fichier, nom: &str, t: TypeCompte, devise: Devise, solde: i64) -> CompteId {
    f.creer_compte(&Compte::nouveau(
        CompteId(0),
        nom,
        t,
        devise,
        Montant::centimes(solde),
        d(1, 1),
    ))
    .unwrap()
}

/// Mensualité de 584,60 € : 250 € d'intérêts, 30 € d'assurance, 304,60 € de capital vers le prêt.
fn mensualite(f: &mut Fichier, courant: CompteId, pret: CompteId) -> Operation {
    let interets = f.categorie_par_nom("Frais bancaires").unwrap().unwrap();
    let assurance = f.categorie_par_nom("Divers").unwrap().unwrap();
    let mut op = Operation::nouvelle(
        OperationId(0),
        courant,
        d(2, 10),
        Montant::centimes(-58_460),
    );
    op.memo = "Échéance prêt".into();
    op.ventilation = vec![
        LigneVentilation::categorie(interets, Montant::centimes(-25_000), "Intérêts"),
        LigneVentilation::categorie(assurance, Montant::centimes(-3_000), "Assurance"),
        LigneVentilation::virement(pret, Montant::centimes(-30_460), "Capital"),
    ];
    op
}

#[test]
fn la_part_de_capital_arrive_sur_le_compte_de_pret() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", TypeCompte::CompteCourant, Devise::EUR, 0);
    let pret = compte(
        &mut f,
        "Prêt",
        TypeCompte::PretImmobilier,
        Devise::EUR,
        -10_000_000,
    );
    let op = mensualite(&mut f, courant, pret);
    let id = f.ajouter_operation(&op).unwrap();

    let lue = f.obtenir_operation(id).unwrap();
    assert_eq!(lue.ventilation.len(), 3);
    assert_eq!(lue.ventilation[2].compte_virement, Some(pret));
    assert_eq!(lue.ventilation[2].categorie_id, None);
    let miroirs = f.operations_du_compte(pret).unwrap();
    assert_eq!(miroirs.len(), 1);
    let miroir = &miroirs[0];
    assert_eq!(miroir.montant, Montant::centimes(30_460));
    assert_eq!(miroir.date, d(2, 10));
    assert_eq!(miroir.memo, "Capital");
    assert_eq!(miroir.ventilation_source, Some(id));
    assert!(miroir.est_virement());

    // Ni le capital ni le miroir ne comptent en dépense ou en revenu.
    let mut toutes = f.operations_du_compte(courant).unwrap();
    toutes.extend(f.operations_du_compte(pret).unwrap());
    let totaux = totaux_par_categorie(&toutes);
    let total: Montant = totaux.values().copied().sum();
    assert_eq!(total, Montant::centimes(-28_000));
    assert!(!totaux.contains_key(&None));
}

#[test]
fn modifier_garde_le_miroir_et_son_pointage() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", TypeCompte::CompteCourant, Devise::EUR, 0);
    let pret = compte(
        &mut f,
        "Prêt",
        TypeCompte::PretImmobilier,
        Devise::EUR,
        -10_000_000,
    );
    let op = mensualite(&mut f, courant, pret);
    let id = f.ajouter_operation(&op).unwrap();
    let miroir = f.operations_du_compte(pret).unwrap()[0].id;
    f.basculer_pointage(miroir).unwrap();

    // Le miroir ne se modifie pas de son côté.
    let mut m = f.obtenir_operation(miroir).unwrap();
    m.montant = Montant::centimes(1);
    assert!(f.modifier_operation(&m, false).is_err());
    assert!(f.supprimer_operation(miroir, false).is_err());
    // Le mémo et le pointage, si.
    let mut m = f.obtenir_operation(miroir).unwrap();
    m.memo = "Capital février".into();
    f.modifier_operation(&m, false).unwrap();

    // Nouvelle répartition et nouvelle date depuis l'origine : même miroir, dépointé (son
    // montant a changé, il doit être revérifié sur le relevé de l'autre compte).
    let mut op = f.obtenir_operation(id).unwrap();
    op.date = d(2, 11);
    op.ventilation[0].montant = Montant::centimes(-24_900);
    op.ventilation[2].montant = Montant::centimes(-30_560);
    op.ventilation[2].memo.clear();
    f.modifier_operation(&op, false).unwrap();
    let miroirs = f.operations_du_compte(pret).unwrap();
    assert_eq!(miroirs.len(), 1);
    assert_eq!(miroirs[0].id, miroir);
    assert_eq!(miroirs[0].montant, Montant::centimes(30_560));
    assert_eq!(miroirs[0].date, d(2, 11));
    assert_eq!(miroirs[0].memo, "Échéance prêt");
    assert_eq!(miroirs[0].etat, EtatPointage::NonPointe);

    // Retirer la ligne de virement retire le miroir ; Ctrl+Z le rend.
    let mut op = f.obtenir_operation(id).unwrap();
    op.ventilation.pop();
    op.montant = Montant::centimes(-27_900);
    f.modifier_operation(&op, false).unwrap();
    assert!(f.operations_du_compte(pret).unwrap().is_empty());
    f.annuler().unwrap();
    assert_eq!(f.operations_du_compte(pret).unwrap()[0].id, miroir);
}

#[test]
fn supprimer_l_origine_supprime_le_miroir_et_s_annule() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", TypeCompte::CompteCourant, Devise::EUR, 0);
    let pret = compte(
        &mut f,
        "Prêt",
        TypeCompte::PretImmobilier,
        Devise::EUR,
        -10_000_000,
    );
    let op = mensualite(&mut f, courant, pret);
    let id = f.ajouter_operation(&op).unwrap();
    f.supprimer_operation(id, false).unwrap();
    assert!(f.operations_du_compte(pret).unwrap().is_empty());
    assert!(f.operations_du_compte(courant).unwrap().is_empty());
    f.annuler().unwrap();
    assert_eq!(f.operations_du_compte(pret).unwrap().len(), 1);
    let op = f.obtenir_operation(id).unwrap();
    assert_eq!(op.ventilation[2].compte_virement, Some(pret));
}

#[test]
fn virement_refuse_vers_soi_meme_ou_autre_devise() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", TypeCompte::CompteCourant, Devise::EUR, 0);
    let dollars = compte(&mut f, "USD", TypeCompte::CompteCourant, Devise::USD, 0);
    let mut op = mensualite(&mut f, courant, courant);
    assert!(f.ajouter_operation(&op).is_err());
    op.ventilation[2].compte_virement = Some(dollars);
    assert!(f.ajouter_operation(&op).is_err());
    assert!(f.operations_du_compte(courant).unwrap().is_empty());
}

/// Marque une opération comme rapprochée, sans passer par un rapprochement complet.
fn rapprocher(f: &Fichier, id: OperationId) {
    let etat = crate::conversion::vers_texte(&EtatPointage::Rapproche).unwrap();
    f.connexion
        .execute(
            "UPDATE operation SET etat = ?2 WHERE id = ?1",
            rusqlite::params![id.0, etat],
        )
        .unwrap();
}

#[test]
fn miroir_rapproche_protege_depuis_l_origine() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", TypeCompte::CompteCourant, Devise::EUR, 0);
    let pret = compte(
        &mut f,
        "Prêt",
        TypeCompte::PretImmobilier,
        Devise::EUR,
        -10_000_000,
    );
    let op = mensualite(&mut f, courant, pret);
    let id = f.ajouter_operation(&op).unwrap();
    let miroir = f.operations_du_compte(pret).unwrap()[0].id;
    rapprocher(&f, miroir);

    // Changer le montant de la part virée, ou la retirer : refusé, rien ne bouge.
    let mut op = f.obtenir_operation(id).unwrap();
    op.ventilation[0].montant = Montant::centimes(-24_900);
    op.ventilation[2].montant = Montant::centimes(-30_560);
    assert!(f.modifier_operation(&op, false).is_err());
    let mut op = f.obtenir_operation(id).unwrap();
    op.ventilation.pop();
    op.montant = Montant::centimes(-28_000);
    assert!(f.modifier_operation(&op, false).is_err());
    assert_eq!(
        f.obtenir_operation(miroir).unwrap().montant,
        Montant::centimes(30_460)
    );
    // Le mémo de l'origine, lui, se modifie toujours.
    let mut op = f.obtenir_operation(id).unwrap();
    op.memo = "Mensualité".into();
    f.modifier_operation(&op, false).unwrap();

    // Supprimer l'origine : confirmation demandée, puis le miroir part avec trace.
    assert!(f.supprimer_operation(id, false).is_err());
    assert_eq!(f.operations_du_compte(pret).unwrap().len(), 1);
    f.supprimer_operation(id, true).unwrap();
    assert!(f.operations_du_compte(pret).unwrap().is_empty());
}

#[test]
fn supprimer_une_jambe_controle_l_autre() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", TypeCompte::CompteCourant, Devise::EUR, 0);
    let livret = compte(&mut f, "Livret", TypeCompte::LivretA, Devise::EUR, 0);
    f.creer_virement(&crate::virements::DemandeVirement {
        date: d(3, 5),
        compte_source: courant,
        compte_destination: livret,
        montant_debite: Montant::centimes(10_000),
        montant_credite: Montant::centimes(10_000),
        memo: "Épargne".into(),
    })
    .unwrap();
    let jambe_livret = f.operations_du_compte(livret).unwrap()[0].id;
    let jambe_courant = f.operations_du_compte(courant).unwrap()[0].id;
    rapprocher(&f, jambe_livret);
    // La jambe du courant n'est pas pointée, mais l'autre est rapprochée.
    assert!(f.supprimer_operation(jambe_courant, false).is_err());
    assert!(f.supprimer_operations(&[jambe_courant], false).is_err());
    assert_eq!(f.operations_du_compte(livret).unwrap().len(), 1);
    f.supprimer_operation(jambe_courant, true).unwrap();
    assert!(f.operations_du_compte(livret).unwrap().is_empty());
}

#[test]
fn lot_en_echec_ne_laisse_rien() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", TypeCompte::CompteCourant, Devise::EUR, 0);
    let avant_annuler = f.peut_annuler().unwrap();
    let r: crate::ResultatStockage<()> = f.en_un_lot(|f| {
        f.ajouter_operation(&Operation::nouvelle(
            OperationId(0),
            courant,
            d(4, 1),
            Montant::centimes(-100),
        ))?;
        Err(crate::ErreurStockage::DonneeInvalide("échec simulé".into()))
    });
    assert!(r.is_err());
    assert!(f.operations_du_compte(courant).unwrap().is_empty());
    assert_eq!(f.peut_annuler().unwrap(), avant_annuler);
    // Une panique au milieu ne laisse pas non plus de transaction ouverte.
    let panique = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = f.en_un_lot(|f| -> crate::ResultatStockage<()> {
            f.ajouter_operation(&Operation::nouvelle(
                OperationId(0),
                courant,
                d(4, 2),
                Montant::centimes(-200),
            ))?;
            panic!("panique simulée");
        });
    }));
    assert!(panique.is_err());
    assert!(f.operations_du_compte(courant).unwrap().is_empty());
    assert!(f.connexion.is_autocommit());
    // La suite s'écrit normalement.
    f.ajouter_operation(&Operation::nouvelle(
        OperationId(0),
        courant,
        d(4, 3),
        Montant::centimes(-300),
    ))
    .unwrap();
    assert_eq!(f.operations_du_compte(courant).unwrap().len(), 1);
}

#[test]
fn fusion_avec_sous_categories_homonymes_et_brouillon() {
    use pointo_core::NatureCategorie;
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", TypeCompte::CompteCourant, Devise::EUR, 0);
    let a = f
        .creer_categorie(None, "Alim A", NatureCategorie::Depense)
        .unwrap();
    let a_sup = f
        .creer_categorie(Some(a), "Marché", NatureCategorie::Depense)
        .unwrap();
    let b = f
        .creer_categorie(None, "Alim B", NatureCategorie::Depense)
        .unwrap();
    let b_sup = f
        .creer_categorie(Some(b), "Marché", NatureCategorie::Depense)
        .unwrap();
    let mut op = Operation::nouvelle(OperationId(0), courant, d(5, 1), Montant::centimes(-500));
    op.categorie_id = Some(a_sup);
    let id = f.ajouter_operation(&op).unwrap();
    f.connexion
        .execute(
            "INSERT INTO brouillon (source, compte_id, date, montant, categorie_id, ventilation)
             VALUES ('test', ?1, '2026-05-02', -300, ?2, ?3)",
            rusqlite::params![
                courant.0,
                a.0,
                format!(
                    "[{{\"categorie_id\":{},\"centimes\":-300,\"memo\":\"\"}}]",
                    a_sup.0
                )
            ],
        )
        .unwrap();

    f.fusionner_categories(a, b).unwrap();
    assert_eq!(f.obtenir_operation(id).unwrap().categorie_id, Some(b_sup));
    let (cat, vent): (i64, String) = f
        .connexion
        .query_row("SELECT categorie_id, ventilation FROM brouillon", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(cat, b.0);
    assert!(
        vent.contains(&format!("\"categorie_id\":{}", b_sup.0)),
        "{vent}"
    );
    // Un seul Ctrl+Z défait tout.
    f.annuler().unwrap();
    assert_eq!(f.obtenir_operation(id).unwrap().categorie_id, Some(a_sup));
}

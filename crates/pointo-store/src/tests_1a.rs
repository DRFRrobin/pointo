//! Tests de l'étape 1a : registre, filtres, référentiel, virements, taux, annuler, pièces jointes.

use pointo_core::date::{nouvelle, Date};
use pointo_core::regle::{ChampRegle, OperateurRegle, Regle, Sujet};
use pointo_core::{
    Compte, CompteId, Devise, Erreur, EtatPointage, LigneVentilation, Montant, NatureCategorie,
    Operation, OperationId, RegleId, TypeCompte,
};

use crate::operations::{ColonneTri, Filtre};
use crate::virements::DemandeVirement;
use crate::{ErreurStockage, Fichier};

fn d(a: i32, m: u32, j: u32) -> Date {
    nouvelle(a, m, j).unwrap()
}

fn compte(f: &mut Fichier, nom: &str, ouverture: i64, devise: Devise) -> CompteId {
    f.creer_compte(&Compte::nouveau(
        CompteId(0),
        nom,
        TypeCompte::CompteCourant,
        devise,
        Montant::centimes(ouverture),
        d(2026, 1, 1),
    ))
    .unwrap()
}

fn op(compte: CompteId, date: Date, centimes: i64) -> Operation {
    Operation::nouvelle(OperationId(0), compte, date, Montant::centimes(centimes))
}

fn cat(f: &Fichier, nom: &str) -> pointo_core::CategorieId {
    f.categorie_par_nom(nom).unwrap().unwrap()
}

#[test]
fn solde_courant_est_ouverture_plus_cumul() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant", 100_000, Devise::EUR);
    f.ajouter_operation(&op(c, d(2026, 2, 2), -2_000)).unwrap();
    f.ajouter_operation(&op(c, d(2026, 2, 1), 50_000)).unwrap();
    f.ajouter_operation(&op(c, d(2026, 2, 3), -1_050)).unwrap();
    let reg = f
        .registre(c, &Filtre::default(), ColonneTri::Date, false)
        .unwrap();
    let soldes: Vec<i64> = reg.iter().map(|l| l.solde_courant.en_centimes()).collect();
    assert_eq!(soldes, [150_000, 148_000, 146_950]);
}

#[test]
fn filtres_texte_montant_periode_categorie_etat() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant", 0, Devise::EUR);
    let carrefour = f.tiers_ou_creer("Carrefour").unwrap();
    let alimentation = cat(&f, "Alimentation");
    let supermarche = cat(&f, "Supermarché");
    let loyer = cat(&f, "Loyer");

    let mut a = op(c, d(2026, 3, 5), -6_150);
    a.tiers_id = Some(carrefour);
    a.ventilation = vec![
        LigneVentilation {
            categorie_id: Some(supermarche),
            montant: Montant::centimes(-4_210),
            memo: String::new(),
            article: None,
            compte_virement: None,
        },
        LigneVentilation {
            categorie_id: Some(loyer),
            montant: Montant::centimes(-1_940),
            memo: String::new(),
            article: None,
            compte_virement: None,
        },
    ];
    f.ajouter_operation(&a).unwrap();
    let mut b = op(c, d(2026, 3, 20), -75_000);
    b.categorie_id = Some(loyer);
    b.memo = "Loyer mars".into();
    b.etat = EtatPointage::Pointe;
    f.ajouter_operation(&b).unwrap();
    let mut e = op(c, d(2026, 4, 2), 200_000);
    e.memo = "Salaire".into();
    f.ajouter_operation(&e).unwrap();

    let nb = |filtre: Filtre| {
        f.registre(c, &filtre, ColonneTri::Date, false)
            .unwrap()
            .len()
    };
    assert_eq!(nb(Filtre::default()), 3);
    assert_eq!(
        nb(Filtre {
            texte: Some("carre".into()),
            ..Default::default()
        }),
        1
    );
    assert_eq!(
        nb(Filtre {
            texte: Some("loyer".into()),
            ..Default::default()
        }),
        1
    );
    assert_eq!(
        nb(Filtre {
            montant_exact: Some(6_150),
            ..Default::default()
        }),
        1
    );
    assert_eq!(
        nb(Filtre {
            montant_min: Some(10_000),
            montant_max: Some(100_000),
            ..Default::default()
        }),
        1
    );
    assert_eq!(
        nb(Filtre {
            du: Some(d(2026, 3, 10)),
            au: Some(d(2026, 3, 31)),
            ..Default::default()
        }),
        1
    );
    // La catégorie parente retrouve les sous-catégories, y compris dans une ventilation.
    assert_eq!(
        nb(Filtre {
            categorie: Some(alimentation),
            ..Default::default()
        }),
        1
    );
    assert_eq!(
        nb(Filtre {
            categorie: Some(loyer),
            ..Default::default()
        }),
        2
    );
    assert_eq!(
        nb(Filtre {
            etat: Some(EtatPointage::Pointe),
            ..Default::default()
        }),
        1
    );
    assert_eq!(
        nb(Filtre {
            tiers: Some(carrefour),
            ..Default::default()
        }),
        1
    );
    // Le solde courant ne dépend pas du filtre.
    let l = f
        .registre(
            c,
            &Filtre {
                texte: Some("Salaire".into()),
                ..Default::default()
            },
            ColonneTri::Date,
            false,
        )
        .unwrap();
    assert_eq!(
        l[0].solde_courant,
        Montant::centimes(-6_150 - 75_000 + 200_000)
    );
    // Tri par montant décroissant.
    let l = f
        .registre(c, &Filtre::default(), ColonneTri::Montant, true)
        .unwrap();
    assert_eq!(l[0].operation.montant, Montant::centimes(200_000));
}

#[test]
fn ventilation_incoherente_refusee_et_ticket_accepte() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant", 0, Devise::EUR);
    let ligne = |cat, m| LigneVentilation {
        categorie_id: Some(cat),
        montant: Montant::centimes(m),
        memo: String::new(),
        article: None,
        compte_virement: None,
    };
    let mut o = op(c, d(2026, 3, 5), -6_150);
    o.ventilation = vec![
        ligne(cat(&f, "Alimentation"), -4_210),
        ligne(cat(&f, "Maison"), -1_290),
    ];
    assert!(f.ajouter_operation(&o).is_err());
    o.ventilation.push(ligne(cat(&f, "Hygiène"), -650));
    let id = f.ajouter_operation(&o).unwrap();
    assert_eq!(f.obtenir_operation(id).unwrap().ventilation.len(), 3);
}

#[test]
fn saisie_semi_automatique_du_tiers() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant", 0, Devise::EUR);
    let carrefour = f.tiers_ou_creer("Carrefour").unwrap();
    assert_eq!(
        f.tiers_ou_creer("carrefour").unwrap(),
        carrefour,
        "sans tenir compte de la casse"
    );
    f.tiers_ou_creer("Boulangerie").unwrap();
    let mut o = op(c, d(2026, 3, 5), -5_290);
    o.tiers_id = Some(carrefour);
    o.categorie_id = Some(cat(&f, "Supermarché"));
    f.ajouter_operation(&o).unwrap();
    let s = f.suggerer_tiers("Carr").unwrap();
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].tiers.nom, "Carrefour");
    assert_eq!(s[0].derniere_categorie, Some(cat(&f, "Supermarché")));
    assert_eq!(s[0].dernier_montant, Some(Montant::centimes(-5_290)));
}

#[test]
fn fusion_de_categories_bascule_tout() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant", 0, Devise::EUR);
    let a = f
        .creer_categorie(None, "Courses", NatureCategorie::Depense)
        .unwrap();
    let b = cat(&f, "Alimentation");
    let mut o1 = op(c, d(2026, 3, 5), -1_000);
    o1.categorie_id = Some(a);
    let mut o2 = op(c, d(2026, 3, 6), -2_000);
    o2.ventilation = vec![LigneVentilation {
        categorie_id: Some(a),
        montant: Montant::centimes(-2_000),
        memo: String::new(),
        article: None,
        compte_virement: None,
    }];
    let (i1, i2) = (
        f.ajouter_operation(&o1).unwrap(),
        f.ajouter_operation(&o2).unwrap(),
    );
    f.fusionner_categories(a, b).unwrap();
    assert_eq!(f.obtenir_operation(i1).unwrap().categorie_id, Some(b));
    assert_eq!(
        f.obtenir_operation(i2).unwrap().ventilation[0].categorie_id,
        Some(b)
    );
    assert!(f.lister_categories().unwrap().iter().all(|x| x.id != a));
    // Deux niveaux seulement, et pas de fusion d'une catégorie dans elle-même.
    let sous = cat(&f, "Supermarché");
    assert!(f
        .creer_categorie(Some(sous), "Trop profond", NatureCategorie::Depense)
        .is_err());
    assert!(f.fusionner_categories(b, b).is_err());
}

#[test]
fn regles_appliquees_par_priorite() {
    fn sujet<'a>(libelles: &'a [&'a str]) -> Sujet<'a> {
        Sujet {
            libelles,
            ..Sujet::default()
        }
    }
    let mut f = Fichier::en_memoire().unwrap();
    let carrefour = f.tiers_ou_creer("Carrefour").unwrap();
    let regle = |valeur: &str, categorie, priorite| Regle {
        id: RegleId(0),
        champ: ChampRegle::Libelle,
        operateur: OperateurRegle::Contient,
        valeur: valeur.into(),
        categorie: Some(categorie),
        tiers: Some(carrefour),
        priorite,
        montant_min: None,
        montant_max: None,
        compte: None,
    };
    f.creer_regle(&regle("carref", cat(&f, "Alimentation"), 20))
        .unwrap();
    f.creer_regle(&regle("carref mkt", cat(&f, "Supermarché"), 10))
        .unwrap();
    let r = f
        .appliquer_regles(&sujet(&["CB CARREF MKT LYON"]))
        .unwrap()
        .unwrap();
    assert_eq!(r.categorie, Some(cat(&f, "Supermarché")));
    assert!(f.appliquer_regles(&sujet(&["SNCF"])).unwrap().is_none());
    let vide = Regle {
        valeur: " ".into(),
        ..regle("x", cat(&f, "Loyer"), 1)
    };
    assert!(f.creer_regle(&vide).is_err());
}

#[test]
fn virement_deux_jambes_synchronisees() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", 100_000, Devise::EUR);
    let livret = compte(&mut f, "Livret A", 0, Devise::EUR);
    let demande = DemandeVirement {
        date: d(2026, 3, 5),
        compte_source: courant,
        compte_destination: livret,
        montant_debite: Montant::centimes(30_000),
        montant_credite: Montant::centimes(30_000),
        memo: "Épargne".into(),
    };
    let v = f.creer_virement(&demande).unwrap();
    let (sortie, entree) = f.obtenir_virement(v).unwrap();
    assert_eq!(sortie.montant, Montant::centimes(-30_000));
    assert_eq!(entree.montant, Montant::centimes(30_000));

    // Le registre de chaque compte montre d'où vient et où va le virement.
    for c in [courant, livret] {
        let lignes = f
            .registre(c, &Filtre::default(), ColonneTri::Date, false)
            .unwrap();
        assert_eq!(
            lignes[0].virement,
            Some(("Courant".to_owned(), "Livret A".to_owned()))
        );
    }

    // Le virement n'est pas une dépense.
    let ops = f.operations_du_compte(courant).unwrap();
    let totaux = pointo_core::solde::totaux_par_categorie(&ops);
    assert!(totaux.values().all(|m| m.est_nul()) || totaux.is_empty());

    // Modification synchronisée.
    f.modifier_virement(
        v,
        &DemandeVirement {
            montant_debite: Montant::centimes(25_000),
            montant_credite: Montant::centimes(25_000),
            ..demande.clone()
        },
        false,
    )
    .unwrap();
    let (s2, e2) = f.obtenir_virement(v).unwrap();
    assert_eq!(
        (s2.montant, e2.montant),
        (Montant::centimes(-25_000), Montant::centimes(25_000))
    );

    // Une jambe pointée qui change de compte perd son pointage (il valait pour l'ancien
    // compte) ; celle qui reste sur son compte le garde.
    f.basculer_pointage(s2.id).unwrap();
    f.basculer_pointage(e2.id).unwrap();
    let joint = compte(&mut f, "Compte joint", 0, Devise::EUR);
    f.modifier_virement(
        v,
        &DemandeVirement {
            compte_source: joint,
            montant_debite: Montant::centimes(25_000),
            montant_credite: Montant::centimes(25_000),
            ..demande.clone()
        },
        false,
    )
    .unwrap();
    let (s3, e3) = f.obtenir_virement(v).unwrap();
    assert_eq!(s3.compte_id, joint);
    assert_eq!(s3.etat, EtatPointage::NonPointe);
    assert_eq!(e3.etat, EtatPointage::Pointe);
    f.annuler().unwrap();

    // Montants différents entre deux comptes de même devise : refusé.
    assert!(f
        .creer_virement(&DemandeVirement {
            montant_credite: Montant::centimes(1),
            ..demande.clone()
        })
        .is_err());

    // Supprimer la sortie supprime l'entrée.
    f.supprimer_operation(sortie.id, false).unwrap();
    assert!(f.operations_du_compte(livret).unwrap().is_empty());
    assert!(f.operations_du_compte(courant).unwrap().is_empty());
}

#[test]
fn virement_entre_devises() {
    let mut f = Fichier::en_memoire().unwrap();
    let eur = compte(&mut f, "Courant", 0, Devise::EUR);
    let usd = compte(&mut f, "Compte USD", 0, Devise::USD);
    let v = f
        .creer_virement(&DemandeVirement {
            date: d(2026, 3, 5),
            compte_source: eur,
            compte_destination: usd,
            montant_debite: Montant::centimes(9_200),
            montant_credite: Montant::centimes(10_000),
            memo: String::new(),
        })
        .unwrap();
    let (s, e) = f.obtenir_virement(v).unwrap();
    assert_eq!(
        (s.montant, e.montant),
        (Montant::centimes(-9_200), Montant::centimes(10_000))
    );
}

#[test]
fn operation_rapprochee_protegee() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant", 0, Devise::EUR);
    let mut o = op(c, d(2026, 3, 5), -1_000);
    o.etat = EtatPointage::Rapproche;
    let id = f.ajouter_operation(&o).unwrap();
    let mut modifiee = f.obtenir_operation(id).unwrap();
    modifiee.memo = "changé".into();
    assert!(matches!(
        f.modifier_operation(&modifiee, false),
        Err(ErreurStockage::Metier(Erreur::OperationRapprochee))
    ));
    f.modifier_operation(&modifiee, true).unwrap();
    assert!(f.supprimer_operation(id, false).is_err());
}

#[test]
fn taux_de_change_et_operation_en_devise() {
    let mut f = Fichier::en_memoire().unwrap();
    assert_eq!(f.devise_reference().unwrap(), Devise::EUR);
    f.definir_taux(Devise::USD, d(2026, 1, 1), 900_000).unwrap();
    f.definir_taux(Devise::USD, d(2026, 3, 1), 920_000).unwrap();
    assert_eq!(
        f.taux_pour(Devise::USD, d(2026, 2, 1)).unwrap(),
        Some(900_000)
    );
    assert_eq!(
        f.taux_pour(Devise::USD, d(2026, 6, 1)).unwrap(),
        Some(920_000)
    );
    assert_eq!(f.taux_pour(Devise::GBP, d(2026, 6, 1)).unwrap(), None);
    assert_eq!(
        f.convertir_en_reference(Montant::centimes(10_000), Devise::USD, d(2026, 6, 1))
            .unwrap(),
        Some(Montant::centimes(9_200))
    );
    assert!(f
        .definir_taux(Devise::EUR, d(2026, 1, 1), 1_000_000)
        .is_err());

    // Une opération en devise étrangère garde montant d'origine et taux.
    let c = compte(&mut f, "Courant", 0, Devise::EUR);
    let mut o = op(c, d(2026, 3, 5), -9_200);
    o.origine = Some(pointo_core::operation::MontantOrigine {
        devise: Devise::USD,
        montant: Montant::centimes(-10_000),
        taux_micro: 920_000,
    });
    let id = f.ajouter_operation(&o).unwrap();
    assert_eq!(f.obtenir_operation(id).unwrap().origine, o.origine);
}

#[test]
fn trois_modifications_trois_annulations_retour_a_l_etat_initial() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant", 0, Devise::EUR);
    let id = f.ajouter_operation(&op(c, d(2026, 3, 5), -1_000)).unwrap();
    f.annuler().unwrap(); // annule l'ajout
    assert!(f.operations_du_compte(c).unwrap().is_empty());
    f.refaire().unwrap();
    let id2 = f.operations_du_compte(c).unwrap()[0].id;
    assert_eq!(id, id2);

    let initial = f.obtenir_operation(id).unwrap();
    for (memo, montant) in [("un", -1_100), ("deux", -1_200), ("trois", -1_300)] {
        let mut o = f.obtenir_operation(id).unwrap();
        o.memo = memo.into();
        o.montant = Montant::centimes(montant);
        f.modifier_operation(&o, false).unwrap();
    }
    assert_eq!(f.obtenir_operation(id).unwrap().memo, "trois");
    for _ in 0..3 {
        assert!(f.annuler().unwrap());
    }
    assert_eq!(f.obtenir_operation(id).unwrap(), initial);
    assert!(f.peut_refaire().unwrap());
    f.refaire().unwrap();
    assert_eq!(f.obtenir_operation(id).unwrap().memo, "un");
    // Une nouvelle commande vide la pile « rétablir ».
    let mut o = f.obtenir_operation(id).unwrap();
    o.memo = "autre".into();
    f.modifier_operation(&o, false).unwrap();
    assert!(!f.peut_refaire().unwrap());
}

#[test]
fn annuler_une_suppression_de_virement_restaure_les_deux_jambes() {
    let mut f = Fichier::en_memoire().unwrap();
    let a = compte(&mut f, "A", 0, Devise::EUR);
    let b = compte(&mut f, "B", 0, Devise::EUR);
    let v = f
        .creer_virement(&DemandeVirement {
            date: d(2026, 3, 5),
            compte_source: a,
            compte_destination: b,
            montant_debite: Montant::centimes(500),
            montant_credite: Montant::centimes(500),
            memo: String::new(),
        })
        .unwrap();
    f.supprimer_virement(v, false).unwrap();
    assert!(f.operations_du_compte(a).unwrap().is_empty());
    f.annuler().unwrap();
    assert_eq!(f.operations_du_compte(a).unwrap().len(), 1);
    assert_eq!(f.operations_du_compte(b).unwrap().len(), 1);
    assert!(f.obtenir_virement(v).is_ok());
}

#[test]
fn le_journal_d_annulation_ne_survit_pas_a_la_session() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("x.pointo");
    {
        let mut f = Fichier::creer(&chemin).unwrap();
        compte(&mut f, "Courant", 0, Devise::EUR);
        assert!(f.peut_annuler().unwrap());
    }
    let f = Fichier::ouvrir(&chemin).unwrap();
    assert!(!f.peut_annuler().unwrap());
}

#[test]
fn lecture_seule_refuse_les_ecritures() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("x.pointo");
    let _premier = Fichier::creer(&chemin).unwrap();
    let mut second = Fichier::ouvrir(&chemin).unwrap();
    assert!(second.lecture_seule());
    assert!(matches!(
        second.tiers_ou_creer("X"),
        Err(ErreurStockage::LectureSeule)
    ));
    assert!(matches!(
        second.annuler(),
        Err(ErreurStockage::LectureSeule)
    ));
}

#[test]
fn carte_a_debit_differe_prelevement_enregistre_une_seule_fois() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", 100_000, Devise::EUR);
    let mut carte = Compte::nouveau(
        CompteId(0),
        "Carte CB",
        TypeCompte::CarteDebitDiffere,
        Devise::EUR,
        Montant::ZERO,
        d(2026, 1, 1),
    );
    carte.compte_lie = Some(courant);
    carte.jour_prelevement = Some(28);
    let carte = f.creer_compte(&carte).unwrap();
    for (j, m) in [(3, -1_000), (12, -2_550), (21, -700)] {
        f.ajouter_operation(&op(carte, d(2026, 3, j), m)).unwrap();
    }
    let crees = f.generer_prelevements_carte(2026, 3).unwrap();
    assert_eq!(crees.len(), 1);
    let (sortie, entree) = f.obtenir_virement(crees[0]).unwrap();
    assert_eq!(sortie.compte_id, courant);
    assert_eq!(sortie.montant, Montant::centimes(-4_250));
    assert_eq!(entree.compte_id, carte);
    assert_eq!(sortie.date, d(2026, 3, 28));
    assert!(
        f.generer_prelevements_carte(2026, 3).unwrap().is_empty(),
        "idempotent"
    );
}

#[test]
fn photo_reduite_a_environ_300_ko() {
    use image::{ImageBuffer, Rgb};
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant", 0, Devise::EUR);
    let id = f.ajouter_operation(&op(c, d(2026, 3, 5), -1_000)).unwrap();
    // Faux ticket 3000 × 2400 : dégradé et grain, comme une photo.
    let mut graine = 12345u32;
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(3000, 2400, |x, y| {
        graine = graine.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let bruit = (graine >> 28) as u8;
        Rgb([
            (x / 12) as u8 ^ bruit,
            (y / 10) as u8 ^ bruit,
            ((x + y) / 20) as u8,
        ])
    });
    let mut original = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut original, 95)
        .encode_image(&img)
        .unwrap();
    assert!(
        original.len() > 1_500_000,
        "la source doit être lourde : {} octets",
        original.len()
    );
    let piece = f
        .ajouter_piece_jointe(id, "ticket.jpeg", &original)
        .unwrap();
    let pieces = f.pieces_jointes(id).unwrap();
    assert_eq!(pieces.len(), 1);
    assert!(pieces[0].taille <= 350_000, "{} octets", pieces[0].taille);
    assert_eq!(pieces[0].nom, "ticket.jpg");
    assert!(f
        .miniature(piece)
        .unwrap()
        .unwrap()
        .starts_with("data:image/jpeg;base64,"));
    // PDF : conservé tel quel, sans miniature.
    let pdf = f
        .ajouter_piece_jointe(id, "facture.pdf", b"%PDF-1.4 test")
        .unwrap();
    assert_eq!(f.contenu_piece(pdf).unwrap().1, b"%PDF-1.4 test");
    assert!(f.miniature(pdf).unwrap().is_none());
    assert_eq!(
        f.fichier_piece(pdf).unwrap(),
        ("facture.pdf".to_owned(), b"%PDF-1.4 test".to_vec())
    );
    // Registre : deux pièces, et le PDF à ouvrir directement.
    let resume = f.resume_pieces().unwrap();
    assert_eq!(resume.len(), 1);
    assert_eq!(resume[&id].nombre, 2);
    assert_eq!(resume[&id].premier_pdf, Some(pdf));
    f.supprimer_piece_jointe(piece).unwrap();
    assert_eq!(f.pieces_jointes(id).unwrap().len(), 1);
    assert!(f
        .ajouter_piece_jointe(id, "x.txt", b"pas une image")
        .is_err());
}

/// JPEG 40 × 20 (paysage) avec une étiquette EXIF « orientation » (6 : tourner de 90° à droite).
fn jpeg_avec_orientation(orientation: u8) -> Vec<u8> {
    use image::{ImageBuffer, Rgb};
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
        ImageBuffer::from_fn(40, 20, |x, _| Rgb([(x * 6) as u8, 80, 160]));
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
        .encode_image(&img)
        .unwrap();
    // Segment APP1 « Exif » : en-tête TIFF petit-boutiste, un seul champ (0x0112, SHORT).
    let mut exif = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    exif.extend_from_slice(&[orientation, 0, 0, 0, 0, 0, 0, 0]);
    let longueur = (exif.len() + 2) as u16;
    let mut sortie = vec![0xFF, 0xD8, 0xFF, 0xE1];
    sortie.extend_from_slice(&longueur.to_be_bytes());
    sortie.extend_from_slice(&exif);
    sortie.extend_from_slice(&jpeg[2..]);
    sortie
}

fn dimensions_piece(f: &Fichier, piece: i64) -> (u32, u32) {
    let (_, contenu) = f.contenu_piece(piece).unwrap();
    let img = image::load_from_memory(&contenu).unwrap();
    (img.width(), img.height())
}

#[test]
fn photo_de_telephone_enregistree_dans_le_bon_sens_et_tournable() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant", 0, Devise::EUR);
    let id = f.ajouter_operation(&op(c, d(2026, 3, 5), -1_000)).unwrap();
    // Prise en portrait : couchée dans le fichier, l'EXIF dit de la tourner.
    let piece = f
        .ajouter_piece_jointe(id, "IMG_7360.jpg", &jpeg_avec_orientation(6))
        .unwrap();
    assert_eq!(dimensions_piece(&f, piece), (20, 40));
    // Tournée à la main (photo prise de travers, sans EXIF) : enregistrée ainsi.
    f.tourner_piece_jointe(piece, 1).unwrap();
    assert_eq!(dimensions_piece(&f, piece), (40, 20));
    f.tourner_piece_jointe(piece, -1).unwrap();
    assert_eq!(dimensions_piece(&f, piece), (20, 40));
    let pdf = f
        .ajouter_piece_jointe(id, "facture.pdf", b"%PDF-1.4 test")
        .unwrap();
    assert!(f.tourner_piece_jointe(pdf, 1).is_err());
}

#[test]
fn operation_deplacee_vers_un_autre_compte_perd_son_pointage() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant", 0, Devise::EUR);
    let joint = compte(&mut f, "Compte joint", 0, Devise::EUR);
    let mut o = op(courant, d(2026, 3, 5), -4_200);
    o.etat = EtatPointage::Pointe;
    let id = f.ajouter_operation(&o).unwrap();
    let mut o = f.obtenir_operation(id).unwrap();
    o.memo = "Pharmacie".into();
    f.modifier_operation(&o, false).unwrap();
    assert_eq!(f.obtenir_operation(id).unwrap().etat, EtatPointage::Pointe);
    o.compte_id = joint;
    f.modifier_operation(&o, false).unwrap();
    let deplacee = f.obtenir_operation(id).unwrap();
    assert_eq!(deplacee.compte_id, joint);
    assert_eq!(deplacee.etat, EtatPointage::NonPointe);
}

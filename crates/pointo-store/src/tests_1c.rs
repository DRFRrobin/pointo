//! Tests de l'étape 1c : échéances (persistance, génération, rappels, virements récurrents).

use pointo_core::date::JourSemaine;
use pointo_core::date::{nouvelle, Date};
use pointo_core::{
    Compte, CompteId, Devise, Duree, Echeance, EcheanceId, Frequence, JourEcheance, ModeEcheance,
    Montant, TypeCompte,
};

use crate::Fichier;

fn d(a: i32, m: u32, j: u32) -> Date {
    nouvelle(a, m, j).unwrap()
}

fn compte(f: &mut Fichier, nom: &str) -> CompteId {
    f.creer_compte(&Compte::nouveau(
        CompteId(0),
        nom,
        TypeCompte::CompteCourant,
        Devise::EUR,
        Montant::ZERO,
        d(2026, 1, 1),
    ))
    .unwrap()
}

fn loyer(compte: CompteId, debut: Date, mode: ModeEcheance) -> Echeance {
    Echeance {
        id: EcheanceId(0),
        compte_id: compte,
        compte_destination: None,
        tiers_id: None,
        categorie_id: None,
        ventilation: Vec::new(),
        montant: Montant::centimes(-75_000),
        memo: "Loyer".into(),
        frequence: Frequence::MENSUELLE,
        jour: JourEcheance::Fixe(5),
        date_debut: debut,
        duree: Duree::SansFin,
        mode,
        report_jour_ouvre: false,
    }
}

#[test]
fn chaque_variante_de_jour_et_de_duree_fait_l_aller_retour() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant");
    let jours = [
        JourEcheance::CommeLaDateDeDebut,
        JourEcheance::Fixe(5),
        JourEcheance::DernierDuMois,
        JourEcheance::NiemeJourSemaine {
            rang: 2,
            jour: JourSemaine::Mardi,
        },
    ];
    let durees = [
        Duree::SansFin,
        Duree::JusquAu(d(2027, 6, 30)),
        Duree::Occurrences(12),
    ];
    for jour in jours {
        for duree in durees {
            let mut e = loyer(c, d(2026, 9, 5), ModeEcheance::Rappel);
            e.jour = jour;
            e.duree = duree;
            e.report_jour_ouvre = true;
            let id = f.creer_echeance(&e).unwrap();
            let relue = f.obtenir_echeance(id).unwrap().echeance;
            e.id = id;
            assert_eq!(relue, e);
        }
    }
    assert_eq!(f.lister_echeances().unwrap().len(), 12);
}

#[test]
fn pointo_ferme_deux_mois_genere_deux_loyers_pas_trois() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant");
    // Loyer le 5 de chaque mois depuis le 5 septembre ; on ouvre le fichier le 30 novembre :
    // septembre, octobre et novembre sont échus (3), pas décembre.
    f.creer_echeance(&loyer(c, d(2026, 9, 5), ModeEcheance::Automatique))
        .unwrap();
    let r = f.generer_echeances(d(2026, 11, 30)).unwrap();
    assert_eq!(r.creees, 3);
    let ops = f.operations_du_compte(c).unwrap();
    let dates: Vec<_> = ops.iter().map(|o| o.date).collect();
    assert_eq!(dates, [d(2026, 9, 5), d(2026, 10, 5), d(2026, 11, 5)]);
    assert!(ops.iter().all(|o| o.echeance_id.is_some()));
    // Un second démarrage le même jour ne recrée rien.
    assert_eq!(f.generer_echeances(d(2026, 11, 30)).unwrap().creees, 0);
    // Le 5 décembre, une seule de plus.
    assert_eq!(f.generer_echeances(d(2026, 12, 5)).unwrap().creees, 1);
    assert_eq!(f.operations_du_compte(c).unwrap().len(), 4);
}

#[test]
fn la_generation_est_une_seule_commande_annulable() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant");
    f.creer_echeance(&loyer(c, d(2026, 9, 5), ModeEcheance::Automatique))
        .unwrap();
    f.generer_echeances(d(2026, 11, 30)).unwrap();
    assert_eq!(f.operations_du_compte(c).unwrap().len(), 3);
    assert!(f.annuler().unwrap());
    assert!(f.operations_du_compte(c).unwrap().is_empty());
    // L'échéance est revenue à son état d'avant : on peut regénérer.
    assert_eq!(f.generer_echeances(d(2026, 11, 30)).unwrap().creees, 3);
}

#[test]
fn rappel_valider_avec_montant_ajuste_ou_ignorer() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant");
    let id = f
        .creer_echeance(&loyer(c, d(2026, 9, 5), ModeEcheance::Rappel))
        .unwrap();
    let r = f.generer_echeances(d(2026, 11, 10)).unwrap();
    assert_eq!(r.creees, 0);
    let dates: Vec<_> = r.a_valider.iter().map(|o| o.date).collect();
    assert_eq!(dates, [d(2026, 9, 5), d(2026, 10, 5), d(2026, 11, 5)]);
    assert!(f.operations_du_compte(c).unwrap().is_empty());

    // Dans l'ordre seulement.
    assert!(f.valider_occurrence(id, d(2026, 10, 5), None).is_err());
    // Septembre validé avec un loyer ajusté, octobre ignoré, novembre validé tel quel.
    f.valider_occurrence(id, d(2026, 9, 5), Some(Montant::centimes(-76_000)))
        .unwrap();
    f.ignorer_occurrence(id, d(2026, 10, 5)).unwrap();
    f.valider_occurrence(id, d(2026, 11, 5), None).unwrap();
    let montants: Vec<_> = f
        .operations_du_compte(c)
        .unwrap()
        .iter()
        .map(|o| o.montant.en_centimes())
        .collect();
    assert_eq!(montants, [-76_000, -75_000]);
    assert!(f.echeances_dues(d(2026, 11, 10)).unwrap().is_empty());
}

#[test]
fn virement_recurrent_cree_les_deux_jambes() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant");
    let livret = compte(&mut f, "Livret");
    let mut e = loyer(courant, d(2026, 11, 1), ModeEcheance::Automatique);
    e.compte_destination = Some(livret);
    e.montant = Montant::centimes(20_000);
    e.memo = "Épargne".into();
    e.jour = JourEcheance::Fixe(1);
    f.creer_echeance(&e).unwrap();
    assert_eq!(f.generer_echeances(d(2026, 11, 30)).unwrap().creees, 1);
    let sortie = &f.operations_du_compte(courant).unwrap()[0];
    let entree = &f.operations_du_compte(livret).unwrap()[0];
    assert_eq!(sortie.montant.en_centimes(), -20_000);
    assert_eq!(entree.montant.en_centimes(), 20_000);
    assert_eq!(sortie.virement_id, entree.virement_id);
    assert!(sortie.echeance_id.is_some() && entree.echeance_id.is_some());
}

#[test]
fn virement_recurrent_refuse_deux_devises() {
    let mut f = Fichier::en_memoire().unwrap();
    let courant = compte(&mut f, "Courant");
    let dollars = f
        .creer_compte(&Compte::nouveau(
            CompteId(0),
            "Dollars",
            TypeCompte::CompteCourant,
            Devise::nouvelle("USD").unwrap(),
            Montant::ZERO,
            d(2026, 1, 1),
        ))
        .unwrap();
    let mut e = loyer(courant, d(2026, 11, 1), ModeEcheance::Automatique);
    e.compte_destination = Some(dollars);
    assert!(f.creer_echeance(&e).is_err());
}

#[test]
fn echeances_a_venir_sur_30_jours() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant");
    f.creer_echeance(&loyer(c, d(2026, 11, 5), ModeEcheance::Automatique))
        .unwrap();
    // Au 20 novembre : novembre est échu (créé), décembre (le 5) est dans les 30 jours.
    f.generer_echeances(d(2026, 11, 20)).unwrap();
    let venir = f.echeances_a_venir(d(2026, 11, 20), 30).unwrap();
    assert_eq!(venir.len(), 1);
    assert_eq!(venir[0].date, d(2026, 12, 5));
    assert_eq!(venir[0].libelle, "Loyer");
    // Au 20 novembre, rien de plus loin que 30 jours.
    assert_eq!(f.echeances_a_venir(d(2026, 11, 20), 10).unwrap().len(), 0);
}

#[test]
fn modifier_et_supprimer_une_echeance() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant");
    let id = f
        .creer_echeance(&loyer(c, d(2026, 9, 5), ModeEcheance::Automatique))
        .unwrap();
    f.generer_echeances(d(2026, 10, 10)).unwrap(); // septembre et octobre créés
    let mut e = f.obtenir_echeance(id).unwrap().echeance;
    e.montant = Montant::centimes(-80_000);
    f.modifier_echeance(&e).unwrap();
    // Le prochain loyer (novembre) prend le nouveau montant ; les deux premiers ne changent pas.
    f.generer_echeances(d(2026, 11, 10)).unwrap();
    let montants: Vec<_> = f
        .operations_du_compte(c)
        .unwrap()
        .iter()
        .map(|o| o.montant.en_centimes())
        .collect();
    assert_eq!(montants, [-75_000, -75_000, -80_000]);

    f.supprimer_echeance(id).unwrap();
    assert!(f.lister_echeances().unwrap().is_empty());
    let ops = f.operations_du_compte(c).unwrap();
    assert_eq!(ops.len(), 3, "les opérations déjà générées restent");
    assert!(ops.iter().all(|o| o.echeance_id.is_none()));
}

#[test]
fn echeance_a_nombre_d_occurrences_se_termine() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant");
    let mut e = loyer(c, d(2026, 9, 5), ModeEcheance::Automatique);
    e.duree = Duree::Occurrences(2);
    let id = f.creer_echeance(&e).unwrap();
    assert_eq!(f.generer_echeances(d(2027, 6, 1)).unwrap().creees, 2);
    assert_eq!(f.obtenir_echeance(id).unwrap().prochaine, None);
}

#[test]
fn avancer_la_date_de_debut_avant_tout_traitement_ne_saute_aucune_occurrence() {
    // Bug : une échéance créée pour le 5 décembre, ramenée au 5 novembre avant d'avoir servi,
    // repartait du 5 décembre (l'ancien pointeur) et le loyer de novembre n'était jamais proposé.
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant");
    let id = f
        .creer_echeance(&loyer(c, d(2026, 12, 5), ModeEcheance::Rappel))
        .unwrap();
    let mut e = f.obtenir_echeance(id).unwrap().echeance;
    e.date_debut = d(2026, 11, 5);
    f.modifier_echeance(&e).unwrap();
    assert_eq!(
        f.obtenir_echeance(id).unwrap().prochaine,
        Some(d(2026, 11, 5))
    );
    let dues = f.generer_echeances(d(2026, 11, 10)).unwrap().a_valider;
    assert_eq!(dues.len(), 1);
    assert_eq!(dues[0].date, d(2026, 11, 5));
}

#[test]
fn modifier_apres_un_traitement_garde_les_occurrences_deja_traitees() {
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant");
    let id = f
        .creer_echeance(&loyer(c, d(2026, 9, 5), ModeEcheance::Rappel))
        .unwrap();
    f.valider_occurrence(id, d(2026, 9, 5), None).unwrap();
    // Changer seulement le montant : la prochaine reste octobre, septembre n'est pas reproposé.
    let mut e = f.obtenir_echeance(id).unwrap().echeance;
    e.montant = Montant::centimes(-80_000);
    f.modifier_echeance(&e).unwrap();
    assert_eq!(
        f.obtenir_echeance(id).unwrap().prochaine,
        Some(d(2026, 10, 5))
    );
}

#[test]
fn prolonger_une_echeance_terminee_ne_repropose_pas_une_occurrence_ignoree() {
    // Bug : en prolongeant une échéance terminée, Pointo repartait de la dernière opération
    // créée ; une dernière occurrence ignorée était donc proposée une seconde fois.
    let mut f = Fichier::en_memoire().unwrap();
    let c = compte(&mut f, "Courant");
    let mut e = loyer(c, d(2026, 9, 5), ModeEcheance::Rappel);
    e.duree = Duree::Occurrences(2);
    let id = f.creer_echeance(&e).unwrap();
    f.valider_occurrence(id, d(2026, 9, 5), None).unwrap();
    f.ignorer_occurrence(id, d(2026, 10, 5)).unwrap();
    assert_eq!(f.obtenir_echeance(id).unwrap().prochaine, None);

    let mut e = f.obtenir_echeance(id).unwrap().echeance;
    e.duree = Duree::Occurrences(4);
    f.modifier_echeance(&e).unwrap();
    assert_eq!(
        f.obtenir_echeance(id).unwrap().prochaine,
        Some(d(2026, 11, 5))
    );
}

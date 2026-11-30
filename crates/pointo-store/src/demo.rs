//! Fichier de démonstration (1d.9) : trois mois fictifs, construits par rapport à la date du
//! jour, pour découvrir Pointo sans saisir ses propres comptes. Toutes les données sont
//! inventées.

use pointo_core::date::{self, Date};
use pointo_core::{
    Compte, CompteId, Devise, Duree, EcheanceId, EtatPointage, Frequence, JourEcheance, Montant,
    MoyenPaiement, Operation, OperationId, TypeCompte,
};
use pointo_core::{Echeance, ModeEcheance};

use crate::virements::DemandeVirement;
use crate::{journal, ErreurStockage, Fichier, ResultatStockage};

/// Une dépense ou une recette récurrente du scénario : (jour du mois, tiers, catégorie,
/// montant de base en centimes, moyen de paiement).
type Ligne = (u32, &'static str, &'static str, i64, MoyenPaiement);

const MENSUEL: &[Ligne] = &[
    (
        1,
        "Société Exemple SA",
        "Salaire",
        245_000,
        MoyenPaiement::Virement,
    ),
    (
        3,
        "Boulangerie du Coin",
        "Boulangerie",
        -780,
        MoyenPaiement::Carte,
    ),
    (
        6,
        "Supermarché Démo",
        "Supermarché",
        -8_437,
        MoyenPaiement::Carte,
    ),
    (
        8,
        "Énergie Fictive",
        "Électricité",
        -6_840,
        MoyenPaiement::Prelevement,
    ),
    (
        12,
        "Opérateur Imaginaire",
        "Internet",
        -2_999,
        MoyenPaiement::Prelevement,
    ),
    (
        13,
        "Supermarché Démo",
        "Supermarché",
        -6_215,
        MoyenPaiement::Carte,
    ),
    (
        15,
        "Le Petit Bistrot",
        "Restaurant",
        -4_200,
        MoyenPaiement::Carte,
    ),
    (
        17,
        "Boulangerie du Coin",
        "Boulangerie",
        -1_050,
        MoyenPaiement::Carte,
    ),
    (
        19,
        "Station Service Démo",
        "Carburant",
        -5_830,
        MoyenPaiement::Carte,
    ),
    (
        20,
        "Supermarché Démo",
        "Supermarché",
        -9_122,
        MoyenPaiement::Carte,
    ),
    (
        24,
        "Pharmacie de la Place",
        "Pharmacie",
        -1_690,
        MoyenPaiement::Carte,
    ),
    (
        27,
        "Supermarché Démo",
        "Supermarché",
        -7_354,
        MoyenPaiement::Carte,
    ),
];

fn date_du_mois(debut_mois: Date, jour: u32) -> ResultatStockage<Date> {
    let jour = jour.min(date::jour(date::dernier_du_mois(debut_mois)));
    date::avec_jour(debut_mois, jour)
        .ok_or_else(|| ErreurStockage::DonneeInvalide("date de démonstration".into()))
}

impl Fichier {
    /// Fichier en mémoire avec quatre comptes et trois mois d'opérations fictives se terminant
    /// à `aujourd_hui` : salaire, courses, factures, un loyer en échéance automatique, un
    /// virement mensuel vers le Livret A et le remboursement du prêt. Les mois passés sont
    /// rapprochés, le mois en cours est pointé jusqu'à il y a cinq jours.
    pub fn demonstration(aujourd_hui: Date) -> ResultatStockage<Self> {
        let invalide = || ErreurStockage::DonneeInvalide("date de démonstration".into());
        let mois_courant = date::avec_jour(aujourd_hui, 1).ok_or_else(invalide)?;
        // Premier jour du mois, deux mois avant le mois en cours.
        let mois_precedent =
            |d: Date| date::ajouter_jours(d, -1).and_then(|veille| date::avec_jour(veille, 1));
        let premier_mois = mois_precedent(mois_courant)
            .and_then(mois_precedent)
            .ok_or_else(invalide)?;
        let ouverture = date::ajouter_jours(premier_mois, -1).ok_or_else(invalide)?;

        let mut f = Fichier::en_memoire()?;
        let nouveau = |nom: &str, type_c: TypeCompte, centimes: i64| {
            Compte::nouveau(
                CompteId(0),
                nom,
                type_c,
                Devise::EUR,
                Montant::centimes(centimes),
                ouverture,
            )
        };
        let courant = f.creer_compte(&nouveau(
            "Compte courant",
            TypeCompte::CompteCourant,
            150_000,
        ))?;
        let livret = f.creer_compte(&nouveau("Livret A", TypeCompte::LivretA, 500_000))?;
        f.creer_compte(&nouveau("PEA", TypeCompte::Pea, 1_200_000))?;
        let pret = f.creer_compte(&nouveau(
            "Prêt immobilier",
            TypeCompte::PretImmobilier,
            -9_800_000,
        ))?;

        let etat_pour = |d: Date| {
            if d < mois_courant {
                EtatPointage::Rapproche
            } else if date::jours_entre(d, aujourd_hui) > 5 {
                EtatPointage::Pointe
            } else {
                EtatPointage::NonPointe
            }
        };

        // Loyer : échéance automatique, générée jusqu'à aujourd'hui.
        let loyer = Echeance {
            id: EcheanceId(0),
            compte_id: courant,
            compte_destination: None,
            tiers_id: Some(f.tiers_ou_creer("Agence Immobilière Démo")?),
            categorie_id: f.categorie_par_nom("Loyer")?,
            ventilation: Vec::new(),
            montant: Montant::centimes(-75_000),
            memo: "Loyer".into(),
            frequence: Frequence::MENSUELLE,
            jour: JourEcheance::Fixe(5),
            date_debut: date_du_mois(premier_mois, 5)?,
            duree: Duree::SansFin,
            mode: ModeEcheance::Automatique,
            report_jour_ouvre: false,
        };
        f.creer_echeance(&loyer)?;
        f.generer_echeances(aujourd_hui)?;

        let mut debut = premier_mois;
        let mut rang = 0i64;
        while debut <= aujourd_hui {
            for &(jour, tiers, categorie, base, moyen) in MENSUEL {
                let d = date_du_mois(debut, jour)?;
                if d > aujourd_hui {
                    continue;
                }
                // Variation déterministe d'un mois à l'autre, sauf pour les montants fixes.
                let montant = if matches!(categorie, "Salaire" | "Internet") {
                    base
                } else {
                    base + base * ((rang * 7 + i64::from(jour)) % 9 - 4) / 20
                };
                let mut op =
                    Operation::nouvelle(OperationId(0), courant, d, Montant::centimes(montant));
                op.tiers_id = Some(f.tiers_ou_creer(tiers)?);
                op.categorie_id = f.categorie_par_nom(categorie)?;
                op.moyen_paiement = Some(moyen);
                op.etat = etat_pour(d);
                f.ajouter_operation(&op)?;
            }
            for (jour, destination, centimes, memo) in [
                (2, livret, 20_000, "Épargne mensuelle"),
                (10, pret, 65_000, "Remboursement du prêt"),
            ] {
                let d = date_du_mois(debut, jour)?;
                if d > aujourd_hui {
                    continue;
                }
                f.creer_virement(&DemandeVirement {
                    date: d,
                    compte_source: courant,
                    compte_destination: destination,
                    montant_debite: Montant::centimes(centimes),
                    montant_credite: Montant::centimes(centimes),
                    memo: memo.into(),
                })?;
            }
            debut = date::ajouter_mois(debut, 1).ok_or_else(invalide)?;
            rang += 1;
        }

        // Les virements et le loyer suivent l'état de pointage du mois.
        for compte in [courant, livret, pret] {
            for mut op in f.operations_du_compte(compte)? {
                let etat = etat_pour(op.date);
                if op.etat != etat {
                    op.etat = etat;
                    f.modifier_operation(&op, true)?;
                }
            }
        }

        // Une démonstration démarre propre : rien à annuler, rien à enregistrer.
        journal::vider(&f.connexion)?;
        f.modifie = false;
        Ok(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trois_mois_qui_se_terminent_aujourd_hui() {
        for (a, m, j) in [(2026, 11, 30), (2026, 3, 31), (2027, 1, 1)] {
            let jour = date::nouvelle(a, m, j).unwrap();
            let f = Fichier::demonstration(jour).unwrap();
            let comptes = f.lister_comptes().unwrap();
            assert_eq!(comptes.len(), 4);
            let ops = f.operations_du_compte(comptes[0].id).unwrap();
            assert!(ops.len() >= 30, "{} opérations au {jour}", ops.len());
            assert!(ops.iter().all(|o| o.date <= jour));
            assert!(ops.iter().any(|o| o.virement_id.is_some()));
            assert!(ops.iter().any(|o| o.echeance_id.is_some()));
            assert!(ops.iter().any(|o| o.etat == EtatPointage::Rapproche));
            assert!(ops.iter().any(|o| o.etat == EtatPointage::NonPointe));
            assert!(ops
                .iter()
                .filter(|o| o.virement_id.is_none())
                .all(|o| o.categorie_id.is_some() && o.tiers_id.is_some()));
            let premiere = ops.iter().map(|o| o.date).min().unwrap();
            let rang_mois = |d: Date| date::annee(d) * 12 + date::mois(d) as i32;
            assert_eq!(
                rang_mois(jour) - rang_mois(premiere),
                2,
                "{premiere} → {jour}"
            );
            assert!(!f.peut_annuler().unwrap());
            assert_eq!(f.lister_echeances().unwrap().len(), 1);
        }
    }
}

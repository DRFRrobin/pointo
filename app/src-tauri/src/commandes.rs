//! Commandes de l'Accueil et des comptes (liste, création, fermeture, suppression).
//! Dans un module à part pour servir aussi à la version navigateur (app/web).

use pointo_core::date::Date;
use pointo_core::{solde, CompteId, GroupeCompte, Montant, TypeCompte};
use pointo_store::Fichier;
use serde::Serialize;

use crate::comptes::CompteForm;
use crate::session::{Etat, Resultat};
use crate::{anomalies, budgets, echeances, placements, rangement};

/// Un compte sur l'Accueil.
#[derive(Serialize)]
pub struct LigneAccueil {
    pub id: i64,
    pub nom: String,
    pub type_compte: &'static str,
    pub devise: String,
    pub solde_actuel: String,
    pub solde_pointe: String,
    pub solde_a_venir: String,
    /// Solde à 30 jours : solde à venir + échéances des 30 prochains jours et rappels en attente (F-25).
    pub solde_prevu: String,
    /// Montant brut en centimes, pour colorer les soldes négatifs côté interface.
    pub actuel_centimes: i64,
}

#[derive(Serialize)]
pub struct GroupeAccueil {
    pub titre: String,
    pub comptes: Vec<LigneAccueil>,
}

#[derive(Serialize)]
pub struct TotalAccueil {
    pub devise: String,
    pub actuel: String,
    pub pointe: String,
    pub a_venir: String,
}

/// Vue « Accueil » (F-07) : comptes groupés et patrimoine par devise.
#[derive(Serialize)]
pub struct Accueil {
    pub groupes: Vec<GroupeAccueil>,
    pub totaux: Vec<TotalAccueil>,
    /// Patrimoine converti dans la devise de référence (F-07, F-09), si tous les taux sont connus.
    pub patrimoine: Option<TotalAccueil>,
    /// Devises dont aucun taux n'est saisi : le patrimoine converti est alors incomplet.
    pub devises_sans_taux: Vec<String>,
    /// Échéances des 30 prochains jours (F-25).
    pub a_venir: Vec<echeances::OccurrenceDto>,
    /// Budgets du mois dépassés, bientôt atteints ou en avance sur le rythme (3.3).
    pub budgets: Vec<budgets::AlerteBudgetDto>,
    /// Points à vérifier dans les opérations récentes (3.6).
    pub anomalies: anomalies::AnomaliesDto,
}

#[derive(Serialize)]
pub struct TypeCompteDto {
    pub code: TypeCompte,
    pub libelle: &'static str,
    pub groupe: GroupeCompte,
}

#[tauri::command]
pub fn types_de_compte() -> Vec<TypeCompteDto> {
    TypeCompte::TOUS
        .iter()
        .map(|t| TypeCompteDto {
            code: *t,
            libelle: t.libelle(),
            groupe: t.groupe_par_defaut(),
        })
        .collect()
}

#[tauri::command(async)]
pub fn liste_comptes(etat: tauri::State<'_, Etat>) -> Resultat<Vec<CompteForm>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let comptes = f.lister_comptes().map_err(|e| e.to_string())?;
        let rubriques = f.lister_rubriques().map_err(|e| e.to_string())?;
        let places = f
            .places_des_comptes(&comptes, &rubriques)
            .map_err(|e| e.to_string())?;
        Ok(comptes
            .iter()
            .map(|c| CompteForm {
                rubrique_id: places.get(&c.id).map(|p| p.rubrique),
                ..CompteForm::depuis_compte(c)
            })
            .collect())
    })
}

/// Crée (`id` = 0) ou modifie un compte (F-04, F-05).
#[tauri::command(async)]
pub fn enregistrer_compte(etat: tauri::State<'_, Etat>, compte: CompteForm) -> Resultat<i64> {
    etat.avec(|s| {
        let rubrique = compte.rubrique_id;
        let compte = compte.vers_compte()?;
        let fichier = s.fichier_mut()?;
        // Le compte et sa catégorie dans la barre latérale : une seule commande (un Ctrl+Z).
        fichier
            .en_un_lot(|f| {
                let id = if compte.id.0 == 0 {
                    f.creer_compte(&compte)?
                } else {
                    f.modifier_compte(&compte)?;
                    compte.id
                };
                if let Some(r) = rubrique {
                    f.changer_rubrique_du_compte(id, r)?;
                }
                Ok(id.0)
            })
            .map_err(|e| e.to_string())
    })
}

#[tauri::command(async)]
pub fn fermer_compte(etat: tauri::State<'_, Etat>, id: i64, ferme: bool) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .fermer_compte(CompteId(id), ferme)
            .map_err(|e| e.to_string())
    })
}

#[tauri::command(async)]
pub fn supprimer_compte(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .supprimer_compte(CompteId(id))
            .map_err(|e| e.to_string())
    })
}

#[tauri::command(async)]
pub fn accueil(etat: tauri::State<'_, Etat>) -> Resultat<Accueil> {
    etat.avec(|s| construire_accueil(s.fichier()?, pointo_core::date::aujourd_hui()))
}

pub fn construire_accueil(fichier: &Fichier, aujourd_hui: Date) -> Resultat<Accueil> {
    let mut lignes: Vec<(pointo_core::Compte, LigneAccueil)> = Vec::new();
    let mut a_totaliser = Vec::new();
    let reference = fichier.devise_reference().map_err(|e| e.to_string())?;
    // Échéances des 30 prochains jours et rappels en attente : elles pèsent sur le solde prévu.
    let a_venir = fichier
        .echeances_a_venir(aujourd_hui, 30)
        .map_err(|e| e.to_string())?;
    let en_attente: Vec<_> = fichier
        .echeances_dues(aujourd_hui)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|o| o.mode == pointo_core::ModeEcheance::Rappel)
        .collect();
    let mut converti = [Montant::ZERO; 3];
    let mut sans_taux: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for compte in fichier.lister_comptes().map_err(|e| e.to_string())? {
        if compte.ferme {
            continue;
        }
        let s = placements::avec_titres(
            fichier,
            compte.id,
            fichier
                .soldes_du_compte(&compte, aujourd_hui)
                .map_err(|e| e.to_string())?,
            aujourd_hui,
        )?;
        a_totaliser.push((compte.devise, s));
        let en_reference = |montant: Montant| {
            fichier
                .convertir_en_reference(montant, compte.devise, aujourd_hui)
                .map_err(|e| e.to_string())
        };
        match (
            en_reference(s.actuel)?,
            en_reference(s.pointe)?,
            en_reference(s.a_venir)?,
        ) {
            (Some(a), Some(p), Some(v)) => {
                converti[0] += a;
                converti[1] += p;
                converti[2] += v;
            }
            _ => {
                sans_taux.insert(compte.devise.code().to_owned());
            }
        }
        let ligne = LigneAccueil {
            id: compte.id.0,
            nom: compte.nom.clone(),
            type_compte: compte.type_compte.libelle(),
            devise: compte.devise.code().to_owned(),
            solde_actuel: s.actuel.formater(compte.devise),
            solde_pointe: s.pointe.formater(compte.devise),
            solde_a_venir: s.a_venir.formater(compte.devise),
            solde_prevu: (s.a_venir
                + a_venir
                    .iter()
                    .chain(&en_attente)
                    .map(|o| echeances::impact_sur(o, compte.id))
                    .fold(Montant::ZERO, |a, b| a + b))
            .formater(compte.devise),
            actuel_centimes: s.actuel.en_centimes(),
        };
        lignes.push((compte, ligne));
    }
    // Mêmes catégories et même ordre que la barre latérale (Gérer › Comptes).
    let tri = fichier.tri_comptes().map_err(|e| e.to_string())?;
    let groupes = rangement::regrouper(fichier, lignes, tri, |l| l.actuel_centimes)?
        .into_iter()
        .filter(|(_, comptes)| !comptes.is_empty())
        .map(|(r, comptes)| GroupeAccueil {
            titre: r.nom,
            comptes,
        })
        .collect();
    let totaux = solde::totaux_par_devise(a_totaliser)
        .into_iter()
        .map(|(devise, t)| TotalAccueil {
            devise: devise.code().to_owned(),
            actuel: t.actuel.formater(devise),
            pointe: t.pointe.formater(devise),
            a_venir: t.a_venir.formater(devise),
        })
        .collect();
    let patrimoine = sans_taux.is_empty().then(|| TotalAccueil {
        devise: reference.code().to_owned(),
        actuel: converti[0].formater(reference),
        pointe: converti[1].formater(reference),
        a_venir: converti[2].formater(reference),
    });
    Ok(Accueil {
        groupes,
        totaux,
        patrimoine,
        devises_sans_taux: sans_taux.into_iter().collect(),
        a_venir: a_venir
            .iter()
            .map(|o| echeances::occurrence_en_dto(fichier, o))
            .collect::<Result<Vec<_>, String>>()?,
        budgets: budgets::alertes_accueil(fichier, aujourd_hui)?,
        anomalies: anomalies::lister(fichier, aujourd_hui)?,
    })
}

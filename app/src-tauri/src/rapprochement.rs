//! Commandes du pointage et du rapprochement (étape 1c) : bascule d'état dans le registre,
//! écran de rapprochement, historique, journal d'audit.
//!
//! Les montants et les dates échangés avec l'interface sont des textes ; les règles (écart,
//! ajustement, protection des opérations rapprochées) sont dans `pointo-core` / `pointo-store`.

use pointo_core::date::Date;
use pointo_core::{
    CompteId, Devise, EtatPointage, Montant, OperationId, RapprochementId, TypeCompte,
};
use pointo_store::rapprochements::EtatRapprochement;
use pointo_store::Fichier;
use serde::Serialize;

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

fn date_de(texte: &str) -> Resultat<Date> {
    texte
        .trim()
        .parse()
        .map_err(|_| format!("Date du relevé invalide : « {texte} » (attendu : AAAA-MM-JJ)."))
}

fn montant_de(texte: &str, devise: Devise) -> Resultat<Montant> {
    Montant::analyser(texte, devise).map_err(|_| format!("Solde du relevé invalide : « {texte} »."))
}

/// Nom du « relevé » selon le type de compte (F-42 : caisse et cartes à débit différé).
fn libelle_releve(t: TypeCompte) -> &'static str {
    match t {
        TypeCompte::Especes => "Comptage de la caisse",
        TypeCompte::CarteDebitDiffere => "Relevé de la carte",
        _ => "Relevé bancaire",
    }
}

#[derive(Debug, Serialize)]
pub struct OperationRapproDto {
    pub id: i64,
    pub date: String,
    pub tiers: String,
    pub memo: String,
    pub montant: String,
    pub centimes: i64,
    pub pointee: bool,
    /// Montant égal à l'écart, ou moitié de l'écart (mauvais signe) : à regarder en premier.
    pub suspecte: bool,
    /// Ressemble à une autre opération (même montant, même tiers, quelques jours d'écart).
    pub doublon: bool,
}

#[derive(Debug, Serialize)]
pub struct RapprochementDto {
    pub id: i64,
    pub date_releve: String,
    pub solde_debut: String,
    pub solde_fin: String,
    pub total_pointe: String,
    pub ecart: String,
    pub ecart_centimes: i64,
    pub operations: Vec<OperationRapproDto>,
}

#[derive(Debug, Serialize)]
pub struct HistoriqueDto {
    pub id: i64,
    pub date_releve: String,
    pub date_cloture: String,
    pub solde_debut: String,
    pub solde_fin: String,
    /// Montant de l'opération « Écart de rapprochement », s'il y en a une.
    pub ajustement: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct VueRapprochement {
    pub libelle_releve: &'static str,
    pub devise: String,
    /// Solde de début du prochain rapprochement.
    pub solde_debut: String,
    pub en_cours: Option<RapprochementDto>,
    pub historique: Vec<HistoriqueDto>,
    /// Solde du dernier relevé OFX importé, plus récent que le dernier rapprochement :
    /// pré-remplit le rapprochement lancé depuis le registre.
    pub releve_propose: Option<ReleveProposeDto>,
}

#[derive(Debug, Serialize)]
pub struct ReleveProposeDto {
    pub date: String,
    pub solde: String,
}

fn dto_en_cours(f: &Fichier, e: EtatRapprochement, devise: Devise) -> Resultat<RapprochementDto> {
    let noms: std::collections::HashMap<i64, String> = f
        .lister_tiers()
        .map_err(msg)?
        .into_iter()
        .map(|t| (t.id.0, t.nom))
        .collect();
    let doublons: std::collections::HashSet<i64> =
        e.doublons.iter().flat_map(|(a, b)| [a.0, b.0]).collect();
    let r = &e.rapprochement;
    Ok(RapprochementDto {
        id: r.id.0,
        date_releve: r.date_releve.to_string(),
        solde_debut: r.solde_debut.formater_nombre(devise),
        solde_fin: r.solde_fin.formater_nombre(devise),
        total_pointe: e.total_pointe.formater_nombre(devise),
        ecart: e.ecart.formater_nombre(devise),
        ecart_centimes: e.ecart.en_centimes(),
        operations: e
            .operations
            .iter()
            .map(|o| OperationRapproDto {
                id: o.id.0,
                date: o.date.to_string(),
                tiers: o
                    .tiers_id
                    .and_then(|t| noms.get(&t.0).cloned())
                    .or_else(|| o.libelle_bancaire.clone())
                    .unwrap_or_default(),
                memo: o.memo.clone(),
                montant: o.montant.formater_nombre(devise),
                centimes: o.montant.en_centimes(),
                pointee: o.etat == EtatPointage::Pointe,
                suspecte: e.suspects.contains(&o.id),
                doublon: doublons.contains(&o.id.0),
            })
            .collect(),
    })
}

pub fn construire_vue(f: &Fichier, compte: CompteId) -> Resultat<VueRapprochement> {
    let infos = f.obtenir_compte(compte).map_err(msg)?;
    let devise = infos.devise;
    let en_cours = match f.rapprochement_en_cours(compte).map_err(msg)? {
        Some(r) => {
            let etat = f.etat_rapprochement(r.id).map_err(msg)?;
            Some(dto_en_cours(f, etat, devise)?)
        }
        None => None,
    };
    let historique = f
        .historique_rapprochements(compte)
        .map_err(msg)?
        .into_iter()
        .map(|r| {
            let ajustement = match r.ajustement_id {
                Some(a) => f
                    .obtenir_operation(a)
                    .ok()
                    .map(|o| o.montant.formater_nombre(devise)),
                None => None,
            };
            HistoriqueDto {
                id: r.id.0,
                date_releve: r.date_releve.to_string(),
                date_cloture: r.date_cloture.map(|d| d.to_string()).unwrap_or_default(),
                solde_debut: r.solde_debut.formater_nombre(devise),
                solde_fin: r.solde_fin.formater_nombre(devise),
                ajustement,
            }
        })
        .collect::<Vec<_>>();
    let dernier = f
        .historique_rapprochements(compte)
        .map_err(msg)?
        .iter()
        .map(|r| r.date_releve)
        .max();
    let releve_propose = f
        .dernier_solde_releve(compte)
        .map_err(msg)?
        .filter(|r| dernier.is_none_or(|d| r.date > d))
        .map(|r| ReleveProposeDto {
            date: r.date.to_string(),
            solde: r.solde.formater_nombre(devise),
        });
    Ok(VueRapprochement {
        releve_propose,
        libelle_releve: libelle_releve(infos.type_compte),
        devise: devise.code().to_owned(),
        solde_debut: f
            .solde_debut_rapprochement(compte)
            .map_err(msg)?
            .formater_nombre(devise),
        en_cours,
        historique,
    })
}

#[tauri::command(async)]
pub fn vue_rapprochement(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
) -> Resultat<VueRapprochement> {
    etat.avec(|s| construire_vue(s.fichier()?, CompteId(compte_id)))
}

#[tauri::command(async)]
pub fn demarrer_rapprochement(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    date_releve: String,
    solde_fin: String,
) -> Resultat<i64> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        let devise = f.obtenir_compte(CompteId(compte_id)).map_err(msg)?.devise;
        let date = date_de(&date_releve)?;
        let solde = montant_de(&solde_fin, devise)?;
        f.demarrer_rapprochement(CompteId(compte_id), date, solde)
            .map(|id| id.0)
            .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn modifier_rapprochement(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    id: i64,
    date_releve: String,
    solde_fin: String,
) -> Resultat<()> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        let devise = f.obtenir_compte(CompteId(compte_id)).map_err(msg)?.devise;
        let date = date_de(&date_releve)?;
        let solde = montant_de(&solde_fin, devise)?;
        f.modifier_rapprochement(RapprochementId(id), date, solde)
            .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn abandonner_rapprochement(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .abandonner_rapprochement(RapprochementId(id))
            .map_err(msg)
    })
}

/// Termine le rapprochement ; renvoie le nombre d'opérations rapprochées.
#[tauri::command(async)]
pub fn terminer_rapprochement(
    etat: tauri::State<'_, Etat>,
    id: i64,
    ajuster: bool,
) -> Resultat<usize> {
    etat.avec(|s| {
        s.fichier_mut()?
            .terminer_rapprochement(
                RapprochementId(id),
                ajuster,
                pointo_core::date::aujourd_hui(),
            )
            .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn annuler_dernier_rapprochement(etat: tauri::State<'_, Etat>, compte_id: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .annuler_dernier_rapprochement(CompteId(compte_id))
            .map_err(msg)
    })
}

#[derive(Debug, Serialize)]
pub struct PointageDto {
    pub etat: EtatPointage,
    pub symbole: &'static str,
}

/// Clic ou barre d'espace sur la colonne d'état du registre.
#[tauri::command(async)]
pub fn basculer_pointage(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<PointageDto> {
    etat.avec(|s| {
        let nouveau = s
            .fichier_mut()?
            .basculer_pointage(OperationId(id))
            .map_err(msg)?;
        Ok(PointageDto {
            etat: nouveau,
            symbole: nouveau.symbole(),
        })
    })
}

/// Pointage d'une sélection de lignes du registre (un seul Ctrl+Z) ; retourne le nombre changé.
#[tauri::command(async)]
pub fn pointer_operations(
    etat: tauri::State<'_, Etat>,
    ids: Vec<i64>,
    pointe: bool,
) -> Resultat<usize> {
    etat.avec(|s| {
        let ids: Vec<OperationId> = ids.into_iter().map(OperationId).collect();
        s.fichier_mut()?
            .pointer_operations(&ids, pointe)
            .map_err(msg)
    })
}

#[derive(Debug, Serialize)]
pub struct EntreeAuditDto {
    pub date: String,
    pub action: String,
    pub objet: String,
    pub avant: Option<String>,
    pub apres: Option<String>,
}

#[tauri::command(async)]
pub fn journal_audit(etat: tauri::State<'_, Etat>) -> Resultat<Vec<EntreeAuditDto>> {
    etat.avec(|s| {
        Ok(s.fichier()?
            .journal_audit(200)
            .map_err(msg)?
            .into_iter()
            .map(|e| EntreeAuditDto {
                date: e.date,
                action: e.action,
                objet: e.objet,
                avant: e.avant,
                apres: e.apres,
            })
            .collect())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Operation};

    #[test]
    fn la_vue_montre_ecart_total_pointe_et_historique() {
        let mut f = Fichier::en_memoire().unwrap();
        let d = |j| pointo_core::date::nouvelle(2026, 11, j).unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Caisse",
                TypeCompte::Especes,
                Devise::EUR,
                Montant::centimes(5_000),
                pointo_core::date::nouvelle(2026, 1, 1).unwrap(),
            ))
            .unwrap();
        let a = f
            .ajouter_operation(&Operation::nouvelle(
                OperationId(0),
                c,
                d(5),
                Montant::centimes(-1_250),
            ))
            .unwrap();
        f.basculer_pointage(a).unwrap();
        f.demarrer_rapprochement(c, d(30), Montant::centimes(3_750))
            .unwrap();
        let vue = construire_vue(&f, c).unwrap();
        assert_eq!(vue.libelle_releve, "Comptage de la caisse");
        let r = vue.en_cours.unwrap();
        assert_eq!(r.ecart_centimes, 0);
        assert_eq!(r.operations.len(), 1);
        assert!(r.operations[0].pointee);
        assert!(vue.historique.is_empty());
    }
}

//! Boîte « À valider » côté application (2.5) : liste des opérations proposées par un
//! assistant, validation (l'opération entre au registre) ou rejet. Chaque décision s'annule
//! d'un Ctrl+Z.

use pointo_store::brouillons::Brouillon;
use pointo_store::{ErreurStockage, Fichier};
use serde::Serialize;

use crate::registre::{enregistrer_operation_dans, OperationForm};
use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

#[derive(Debug, Serialize)]
pub struct PartDto {
    categorie_id: i64,
    categorie: String,
    montant: String,
    memo: String,
}

#[derive(Debug, Serialize)]
pub struct BrouillonDto {
    id: i64,
    cree_le: String,
    source: String,
    compte_id: i64,
    compte: String,
    date: String,
    montant: String,
    centimes: i64,
    tiers: Option<String>,
    categorie_id: Option<i64>,
    memo: String,
    ventilation: Vec<PartDto>,
    /// Mode de paiement proposé (`carte`, `cheque`…), comme dans le formulaire d'opération.
    moyen_paiement: Option<pointo_core::MoyenPaiement>,
}

fn en_dto(f: &Fichier, b: Brouillon) -> Resultat<BrouillonDto> {
    let compte = f.obtenir_compte(b.compte_id).map_err(msg)?;
    let libelles = f.libelles_categories().map_err(msg)?;
    Ok(BrouillonDto {
        id: b.id,
        cree_le: b.cree_le,
        source: b.source,
        compte_id: b.compte_id.0,
        compte: compte.nom,
        date: b.date.to_string(),
        montant: b.montant.formater_nombre(compte.devise),
        centimes: b.montant.en_centimes(),
        tiers: b.tiers,
        categorie_id: b.categorie_id.map(|c| c.0),
        memo: b.memo,
        moyen_paiement: b.moyen_paiement,
        ventilation: b
            .ventilation
            .into_iter()
            .map(|p| PartDto {
                categorie: libelles.get(&p.categorie_id).cloned().unwrap_or_default(),
                categorie_id: p.categorie_id,
                montant: pointo_core::Montant::centimes(p.centimes).formater_nombre(compte.devise),
                memo: p.memo,
            })
            .collect(),
    })
}

#[tauri::command(async)]
pub fn liste_brouillons(etat: tauri::State<'_, Etat>) -> Resultat<Vec<BrouillonDto>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        f.lister_brouillons()
            .map_err(msg)?
            .into_iter()
            .map(|b| en_dto(f, b))
            .collect()
    })
}

/// Valide un brouillon tel que l'utilisateur l'a éventuellement corrigé : l'opération est
/// créée et le brouillon retiré, en une seule étape annulable.
pub fn valider_dans(f: &mut Fichier, id: i64, operation: &OperationForm) -> Resultat<i64> {
    f.obtenir_brouillon(id).map_err(msg)?;
    f.en_un_lot(|f| {
        let op = enregistrer_operation_dans(f, operation, false)
            .map_err(ErreurStockage::DonneeInvalide)?;
        f.supprimer_brouillon(id)?;
        Ok(op)
    })
    .map_err(msg)
}

#[tauri::command(async)]
pub fn valider_brouillon(
    etat: tauri::State<'_, Etat>,
    id: i64,
    operation: OperationForm,
) -> Resultat<i64> {
    etat.avec(|s| valider_dans(s.fichier_mut()?, id, &operation))
}

#[tauri::command(async)]
pub fn rejeter_brouillon(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.supprimer_brouillon(id).map_err(msg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, CompteId, Devise, Montant, TypeCompte};

    #[test]
    fn brouillon_valide_devient_operation_et_s_annule_d_un_coup() {
        let mut f = Fichier::en_memoire().unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                pointo_core::date::nouvelle(2026, 1, 1).unwrap(),
            ))
            .unwrap();
        let id = f
            .ajouter_brouillon(&Brouillon {
                id: 0,
                cree_le: String::new(),
                source: "test".into(),
                compte_id: c,
                date: pointo_core::date::nouvelle(2026, 11, 29).unwrap(),
                montant: Montant::centimes(-1_890),
                tiers: Some("Pharmacie".into()),
                categorie_id: None,
                memo: String::new(),
                ventilation: vec![],
                moyen_paiement: Some(pointo_core::MoyenPaiement::Carte),
            })
            .unwrap();
        let dto = en_dto(&f, f.obtenir_brouillon(id).unwrap()).unwrap();
        assert_eq!(dto.montant, "-18,90");
        assert_eq!(
            serde_json::to_value(&dto).unwrap()["moyen_paiement"],
            "carte"
        );
        let form: OperationForm = serde_json::from_value(serde_json::json!({
            "id": 0, "compte_id": c.0, "date": dto.date, "tiers": "Pharmacie du centre",
            "montant": dto.montant, "moyen_paiement": dto.moyen_paiement
        }))
        .unwrap();
        valider_dans(&mut f, id, &form).unwrap();
        assert!(f.lister_brouillons().unwrap().is_empty());
        let ops = f.operations_du_compte(c).unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(
            ops[0].moyen_paiement,
            Some(pointo_core::MoyenPaiement::Carte)
        );
        assert!(f.annuler().unwrap());
        assert!(f.operations_du_compte(c).unwrap().is_empty());
        assert_eq!(f.lister_brouillons().unwrap().len(), 1);
    }
}

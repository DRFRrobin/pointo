//! Écran de validation d'un ticket photographié (2.3, F-60, F-63) : aperçu de la photo,
//! opérations existantes auxquelles la rattacher, puis validation. L'IA a seulement proposé ;
//! c'est ici que l'utilisateur décide. Sans IA ou si la lecture échoue, l'écran s'ouvre vide
//! avec la photo (F-63).

use pointo_core::date::{self, Date};
use pointo_core::{CompteId, Montant, OperationId};
use pointo_store::{ErreurStockage, Fichier};
use serde::Serialize;

use crate::registre::{enregistrer_operation_dans, OperationForm};
use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Écart de date toléré pour proposer un rattachement, à montant égal.
const JOURS_MONTANT_EGAL: i64 = 10;
/// À montant proche (1 € d'écart au plus, pourboire, arrondi), l'écart de date toléré est plus court.
const JOURS_MONTANT_PROCHE: i64 = 3;
const ECART_MONTANT_PROCHE: i64 = 100;
const CANDIDATS_MAX: usize = 5;

/// Aperçu de la photo (en couleurs, remise à l'endroit), en URL `data:`.
#[tauri::command]
pub fn apercu_ticket(chemin: String) -> Resultat<String> {
    let octets = std::fs::read(&chemin).map_err(|e| format!("Lecture impossible : {e}"))?;
    let jpeg = pointo_ia::photo::apercu(&octets).map_err(msg)?;
    Ok(format!(
        "data:image/jpeg;base64,{}",
        pointo_ia::client::base64(&jpeg)
    ))
}

/// Opération existante à laquelle la photo pourrait être rattachée.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CandidatDto {
    pub id: i64,
    pub date: String,
    pub libelle: String,
    pub montant: String,
    pub ecart_jours: i64,
    /// Même montant que le ticket, au centime près.
    pub montant_egal: bool,
    /// L'opération a déjà une pièce jointe.
    pub a_une_piece: bool,
}

pub fn candidats_dans(
    f: &Fichier,
    compte: CompteId,
    montant: Montant,
    jour: Date,
) -> Resultat<Vec<CandidatDto>> {
    let devise = f.obtenir_compte(compte).map_err(msg)?.devise;
    let tiers = f.lister_tiers().map_err(msg)?;
    let cible = montant.en_centimes();
    let mut trouves: Vec<_> = f
        .operations_du_compte(compte)
        .map_err(msg)?
        .into_iter()
        .filter(|o| !o.est_virement())
        .filter_map(|o| {
            let ecart_montant = (o.montant.en_centimes() - cible).abs();
            let ecart_jours = date::jours_entre(jour, o.date);
            let garde = (ecart_montant == 0 && ecart_jours.abs() <= JOURS_MONTANT_EGAL)
                || (ecart_montant <= ECART_MONTANT_PROCHE
                    && ecart_jours.abs() <= JOURS_MONTANT_PROCHE);
            garde.then_some((ecart_montant, ecart_jours, o))
        })
        .collect();
    trouves.sort_by_key(|(m, j, _)| (*m, j.abs()));
    trouves
        .into_iter()
        .take(CANDIDATS_MAX)
        .map(|(ecart_montant, ecart_jours, o)| {
            let nom = o
                .tiers_id
                .and_then(|t| tiers.iter().find(|x| x.id == t))
                .map(|t| t.nom.clone());
            Ok(CandidatDto {
                id: o.id.0,
                date: o.date.to_string(),
                libelle: nom.unwrap_or_else(|| o.memo.clone()),
                montant: o.montant.formater_nombre(devise),
                ecart_jours,
                montant_egal: ecart_montant == 0,
                a_une_piece: !f.pieces_jointes(o.id).map_err(msg)?.is_empty(),
            })
        })
        .collect()
}

#[tauri::command]
pub fn candidats_ticket(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    centimes: i64,
    date: String,
) -> Resultat<Vec<CandidatDto>> {
    let jour: Date = date
        .parse()
        .map_err(|_| format!("Date invalide : {date}"))?;
    etat.avec(|s| {
        candidats_dans(
            s.fichier()?,
            CompteId(compte_id),
            Montant::centimes(centimes),
            jour,
        )
    })
}

fn nom_photo(chemin: &str) -> String {
    std::path::Path::new(chemin)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ticket.jpg")
        .to_owned()
}

/// Valide le ticket : crée l'opération (ou complète celle choisie) et y joint la photo, le
/// tout en une seule étape annulable. Rattachée à une opération existante, la photo ne change
/// ni la date ni le montant ; la catégorie et le tiers ne sont repris que s'ils manquaient.
pub fn valider_dans(
    f: &mut Fichier,
    nom: &str,
    photo: &[u8],
    operation: &OperationForm,
    rattacher: Option<i64>,
) -> Resultat<i64> {
    let invalide = |e: String| ErreurStockage::DonneeInvalide(e);
    f.en_un_lot(|f| {
        let id = match rattacher {
            None => enregistrer_operation_dans(f, operation, false).map_err(invalide)?,
            Some(id) => {
                let mut op = f.obtenir_operation(OperationId(id))?;
                let mut change = false;
                if op.categorie_id.is_none() && op.ventilation.is_empty() {
                    if let Some(c) = operation.categorie_id {
                        op.categorie_id = Some(pointo_core::CategorieId(c));
                        change = true;
                    }
                }
                if op.tiers_id.is_none() && !operation.tiers.trim().is_empty() {
                    op.tiers_id = Some(f.tiers_ou_creer(operation.tiers.trim())?);
                    change = true;
                }
                if change {
                    // Compléter une opération rapprochée sans toucher au montant reste permis.
                    f.modifier_operation(&op, true)?;
                }
                id
            }
        };
        f.ajouter_piece_jointe(OperationId(id), nom, photo)?;
        Ok(id)
    })
    .map_err(msg)
}

#[tauri::command]
pub fn valider_ticket(
    etat: tauri::State<'_, Etat>,
    chemin: String,
    operation: OperationForm,
    rattacher: Option<i64>,
) -> Resultat<i64> {
    let octets = std::fs::read(&chemin).map_err(|e| format!("Lecture impossible : {e}"))?;
    etat.avec(|s| {
        valider_dans(
            s.fichier_mut()?,
            &nom_photo(&chemin),
            &octets,
            &operation,
            rattacher,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise, Operation, TypeCompte};

    fn jour(j: u32) -> Date {
        date::nouvelle(2026, 11, j).unwrap()
    }

    fn photo() -> Vec<u8> {
        let mut png = Vec::new();
        image::RgbImage::from_pixel(40, 60, image::Rgb([240, 240, 240]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        png
    }

    fn fichier() -> (Fichier, CompteId) {
        let mut f = Fichier::en_memoire().unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                jour(1),
            ))
            .unwrap();
        (f, c)
    }

    fn ajouter(f: &mut Fichier, c: CompteId, j: u32, centimes: i64) -> OperationId {
        f.ajouter_operation(&Operation::nouvelle(
            OperationId(0),
            c,
            jour(j),
            Montant::centimes(centimes),
        ))
        .unwrap()
    }

    fn formulaire(c: CompteId) -> OperationForm {
        serde_json::from_value(serde_json::json!({
            "id": 0, "compte_id": c.0, "date": "2026-11-20", "tiers": "Primeur du coin",
            "montant": "-12,50", "categorie_id": null
        }))
        .unwrap()
    }

    #[test]
    fn candidats_par_montant_puis_par_date() {
        let (mut f, c) = fichier();
        let egal_loin = ajouter(&mut f, c, 28, -1_250);
        let egal_pres = ajouter(&mut f, c, 21, -1_250);
        let proche = ajouter(&mut f, c, 19, -1_300);
        ajouter(&mut f, c, 5, -1_250); // trop loin
        ajouter(&mut f, c, 20, -5_000); // autre montant
        ajouter(&mut f, c, 26, -1_300); // proche mais trop loin pour un montant différent
        let ids: Vec<i64> = candidats_dans(&f, c, Montant::centimes(-1_250), jour(20))
            .unwrap()
            .iter()
            .map(|x| x.id)
            .collect();
        assert_eq!(ids, vec![egal_pres.0, egal_loin.0, proche.0]);
    }

    #[test]
    fn nouvelle_operation_avec_photo_annulable_d_un_coup() {
        let (mut f, c) = fichier();
        let id = valider_dans(&mut f, "ticket.png", &photo(), &formulaire(c), None).unwrap();
        let op = f.obtenir_operation(OperationId(id)).unwrap();
        assert_eq!(op.montant, Montant::centimes(-1_250));
        assert!(op.tiers_id.is_some());
        assert_eq!(f.pieces_jointes(OperationId(id)).unwrap().len(), 1);
        assert!(f.annuler().unwrap());
        assert!(f.operations_du_compte(c).unwrap().is_empty());
    }

    #[test]
    fn rattachement_complete_sans_changer_le_montant() {
        let (mut f, c) = fichier();
        let existante = ajouter(&mut f, c, 21, -1_300);
        let categorie = f.lister_categories().unwrap()[0].id;
        let mut form = formulaire(c);
        form.categorie_id = Some(categorie.0);
        let id = valider_dans(&mut f, "ticket.png", &photo(), &form, Some(existante.0)).unwrap();
        assert_eq!(id, existante.0);
        let op = f.obtenir_operation(existante).unwrap();
        assert_eq!(op.montant, Montant::centimes(-1_300));
        assert_eq!(op.categorie_id, Some(categorie));
        assert!(op.tiers_id.is_some());
        assert_eq!(f.pieces_jointes(existante).unwrap().len(), 1);
        assert_eq!(f.operations_du_compte(c).unwrap().len(), 1);
    }
}

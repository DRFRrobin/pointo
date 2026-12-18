//! Écran de validation d'un ticket photographié (2.3, F-60, F-63) : aperçu de la photo,
//! opérations existantes auxquelles la rattacher, puis validation. L'IA a seulement proposé ;
//! c'est ici que l'utilisateur décide. Sans IA ou si la lecture échoue, l'écran s'ouvre vide
//! avec la photo (F-63).

use pointo_core::date::{self, Date};
use pointo_core::Devise;
use pointo_core::{CompteId, Montant, OperationId};
use pointo_ia::{ArticleExtrait, TicketExtrait};
use pointo_store::{ErreurStockage, Fichier};
use serde::{Deserialize, Serialize};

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
#[tauri::command(async)]
pub fn apercu_ticket(chemin: String) -> Resultat<String> {
    let octets = std::fs::read(&chemin).map_err(|e| format!("Lecture impossible : {e}"))?;
    let jpeg = pointo_ia::photo::apercu(&octets).map_err(msg)?;
    Ok(url_jpeg(&jpeg))
}

fn url_jpeg(jpeg: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", pointo_ia::client::base64(jpeg))
}

/// Photo de ticket en grand, pour la visionneuse (zoom, plein écran).
#[tauri::command]
pub async fn image_ticket(chemin: String) -> Resultat<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let octets = std::fs::read(&chemin).map_err(|e| format!("Lecture impossible : {e}"))?;
        pointo_ia::photo::image_grande(&octets)
            .map(|j| url_jpeg(&j))
            .map_err(msg)
    })
    .await
    .map_err(msg)?
}

/// Photo jointe à une opération, en grand, pour la visionneuse.
#[tauri::command]
pub async fn image_piece(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<String> {
    let (mime, contenu) = etat.avec(|s| s.fichier()?.contenu_piece(id).map_err(msg))?;
    if !mime.starts_with("image/") {
        return Err("Cette pièce jointe n'est pas une photo.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        pointo_ia::photo::image_grande(&contenu)
            .map(|j| url_jpeg(&j))
            .map_err(msg)
    })
    .await
    .map_err(msg)?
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

#[tauri::command(async)]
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

/// Ticket tel que l'utilisateur l'a validé, quand il a corrigé la lecture de l'IA (F-61).
#[derive(Debug, Deserialize)]
pub struct ExempleForm {
    pub commercant: Option<String>,
    pub date: Option<String>,
    pub total_centimes: i64,
    pub devise: String,
    #[serde(default)]
    pub articles: Vec<ArticleExempleForm>,
}

#[derive(Debug, Deserialize)]
pub struct ArticleExempleForm {
    pub libelle: String,
    pub quantite: Option<u32>,
    pub centimes: i64,
    pub categorie: Option<String>,
}

impl ExempleForm {
    fn en_ticket(&self) -> TicketExtrait {
        TicketExtrait {
            commercant: self.commercant.clone().filter(|c| !c.trim().is_empty()),
            date: self.date.as_deref().and_then(|d| d.parse().ok()),
            total_ttc: Montant::centimes(self.total_centimes.abs()),
            devise: Devise::nouvelle(&self.devise).unwrap_or(Devise::EUR),
            moyen_paiement: None,
            articles: self
                .articles
                .iter()
                .map(|a| ArticleExtrait {
                    libelle: a.libelle.clone(),
                    quantite: a.quantite,
                    prix: Montant::centimes(a.centimes),
                    categorie_proposee: a.categorie.clone(),
                })
                .collect(),
            confiance: Vec::new(),
            numero_cheque: None,
            emetteur_cheque: None,
        }
    }
}

/// Exemples mémorisés dans le fichier, du plus récent au plus ancien.
pub fn exemples_dans(f: &Fichier, nombre: usize) -> Vec<TicketExtrait> {
    f.exemples_ia(nombre)
        .unwrap_or_default()
        .iter()
        .filter_map(|j| serde_json::from_str(j).ok())
        .collect()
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
    exemple: Option<&ExempleForm>,
) -> Resultat<i64> {
    let exemple = exemple
        .map(|e| serde_json::to_string(&e.en_ticket()))
        .transpose()
        .map_err(msg)?;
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
        if let Some(e) = &exemple {
            f.ajouter_exemple_ia(e)?;
        }
        Ok(id)
    })
    .map_err(msg)
}

#[tauri::command(async)]
pub fn valider_ticket(
    etat: tauri::State<'_, Etat>,
    chemin: String,
    operation: OperationForm,
    rattacher: Option<i64>,
    exemple: Option<ExempleForm>,
) -> Resultat<i64> {
    let octets = std::fs::read(&chemin).map_err(|e| format!("Lecture impossible : {e}"))?;
    etat.avec(|s| {
        valider_dans(
            s.fichier_mut()?,
            &nom_photo(&chemin),
            &octets,
            &operation,
            rattacher,
            exemple.as_ref(),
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
        let id = valider_dans(&mut f, "ticket.png", &photo(), &formulaire(c), None, None).unwrap();
        let op = f.obtenir_operation(OperationId(id)).unwrap();
        assert_eq!(op.montant, Montant::centimes(-1_250));
        assert!(op.tiers_id.is_some());
        assert_eq!(f.pieces_jointes(OperationId(id)).unwrap().len(), 1);
        assert!(f.annuler().unwrap());
        assert!(f.operations_du_compte(c).unwrap().is_empty());
    }

    #[test]
    fn correction_memorisee_comme_exemple() {
        let (mut f, c) = fichier();
        let exemple: ExempleForm = serde_json::from_value(serde_json::json!({
            "commercant": "Primeur du coin", "date": "2026-11-20", "total_centimes": -1250,
            "devise": "EUR",
            "articles": [{"libelle": "Pommes", "quantite": 2, "centimes": 1250,
                          "categorie": "Fruits et légumes"}]
        }))
        .unwrap();
        valider_dans(
            &mut f,
            "t.png",
            &photo(),
            &formulaire(c),
            None,
            Some(&exemple),
        )
        .unwrap();
        let exemples = exemples_dans(&f, 5);
        assert_eq!(exemples.len(), 1);
        assert_eq!(exemples[0].commercant.as_deref(), Some("Primeur du coin"));
        assert_eq!(exemples[0].total_ttc, Montant::centimes(1_250));
        assert_eq!(
            exemples[0].articles[0].categorie_proposee.as_deref(),
            Some("Fruits et légumes")
        );
    }

    #[test]
    fn rattachement_complete_sans_changer_le_montant() {
        let (mut f, c) = fichier();
        let existante = ajouter(&mut f, c, 21, -1_300);
        let categorie = f.lister_categories().unwrap()[0].id;
        let mut form = formulaire(c);
        form.categorie_id = Some(categorie.0);
        let id = valider_dans(
            &mut f,
            "ticket.png",
            &photo(),
            &form,
            Some(existante.0),
            None,
        )
        .unwrap();
        assert_eq!(id, existante.0);
        let op = f.obtenir_operation(existante).unwrap();
        assert_eq!(op.montant, Montant::centimes(-1_300));
        assert_eq!(op.categorie_id, Some(categorie));
        assert!(op.tiers_id.is_some());
        assert_eq!(f.pieces_jointes(existante).unwrap().len(), 1);
        assert_eq!(f.operations_du_compte(c).unwrap().len(), 1);
    }
}

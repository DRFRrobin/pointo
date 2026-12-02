//! Commandes d'export (étape 1d) : archive complète, exports partiels d'un compte, et
//! sauvegardes (liste, restauration).

use pointo_core::date::Date;
use pointo_core::CompteId;
use pointo_export::operations::{self as formats, LigneExport};
use pointo_export::ReglagesCsv;
use pointo_store::operations::{ColonneTri, Filtre};
use pointo_store::sauvegarde::{lister_sauvegardes, restaurer};
use pointo_store::Fichier;
use serde::Serialize;

use crate::session::{Etat, Resultat, Session};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

fn date_option(texte: &str, quoi: &str) -> Resultat<Option<Date>> {
    let t = texte.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse()
        .map(Some)
        .map_err(|_| format!("{quoi} invalide : « {texte} » (attendu : AAAA-MM-JJ)."))
}

fn ecrire(chemin: &str, octets: &[u8]) -> Resultat<()> {
    std::fs::write(chemin, octets).map_err(|e| format!("Écriture impossible : {e}"))
}

/// Les opérations d'un compte, prêtes à exporter, entre `du` et `au` (facultatifs).
pub fn lignes_du_compte(
    f: &Fichier,
    compte: CompteId,
    du: Option<Date>,
    au: Option<Date>,
) -> Resultat<Vec<LigneExport>> {
    let filtre = Filtre {
        du,
        au,
        ..Filtre::default()
    };
    Ok(f.registre(compte, &filtre, ColonneTri::Date, false)
        .map_err(msg)?
        .into_iter()
        .map(|l| LigneExport {
            id: l.operation.id.0,
            date: l.operation.date,
            tiers: l
                .tiers
                .or_else(|| l.operation.libelle_bancaire.clone())
                .unwrap_or_default(),
            categorie: l.categorie.unwrap_or_default(),
            memo: l.operation.memo.clone(),
            montant: l.operation.montant,
            numero: l.operation.numero.clone().unwrap_or_default(),
            etat: l.operation.etat,
        })
        .collect())
}

/// Produit l'export d'un compte au format demandé (`csv`, `xlsx`, `qif`, `ofx`).
pub fn exporter_compte(
    f: &Fichier,
    compte: CompteId,
    format: &str,
    du: Option<Date>,
    au: Option<Date>,
) -> Resultat<Vec<u8>> {
    let infos = f.obtenir_compte(compte).map_err(msg)?;
    let lignes = lignes_du_compte(f, compte, du, au)?;
    Ok(match format {
        "csv" => formats::csv(&lignes, infos.devise, &ReglagesCsv::default()),
        "xlsx" => formats::xlsx(&lignes, infos.devise),
        "qif" => formats::qif(&lignes, infos.devise),
        "ofx" => formats::ofx(
            &lignes,
            infos.devise,
            infos.numero.as_deref().unwrap_or(&infos.nom),
            pointo_core::date::aujourd_hui(),
        ),
        autre => return Err(format!("Format d'export inconnu : « {autre} ».")),
    })
}

#[tauri::command]
pub fn exporter_operations(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    format: String,
    chemin: String,
    du: String,
    au: String,
) -> Resultat<usize> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let (du, au) = (
            date_option(&du, "Date de début")?,
            date_option(&au, "Date de fin")?,
        );
        let n = lignes_du_compte(f, CompteId(compte_id), du, au)?.len();
        ecrire(
            &chemin,
            &exporter_compte(f, CompteId(compte_id), &format, du, au)?,
        )?;
        Ok(n)
    })
}

#[tauri::command]
pub fn exporter_archive(etat: tauri::State<'_, Etat>, chemin: String) -> Resultat<()> {
    etat.avec(|s| ecrire(&chemin, &s.fichier()?.exporter_archive().map_err(msg)?))
}

#[derive(Debug, Serialize)]
pub struct SauvegardeDto {
    pub chemin: String,
    pub date: String,
    pub taille_ko: u64,
}

fn chemin_ouvert(s: &Session) -> Resultat<std::path::PathBuf> {
    s.fichier()?
        .chemin()
        .map(std::path::Path::to_path_buf)
        .ok_or_else(|| "Le fichier de démonstration n'a pas de sauvegardes.".to_owned())
}

#[tauri::command]
pub fn liste_sauvegardes(etat: tauri::State<'_, Etat>) -> Resultat<Vec<SauvegardeDto>> {
    etat.avec(|s| {
        let Ok(chemin) = chemin_ouvert(s) else {
            return Ok(Vec::new());
        };
        Ok(lister_sauvegardes(&chemin)
            .map_err(msg)?
            .into_iter()
            .map(|x| SauvegardeDto {
                chemin: x.chemin.display().to_string(),
                date: x.date,
                taille_ko: x.taille.div_ceil(1024),
            })
            .collect())
    })
}

/// Restaure une sauvegarde : ferme le fichier, le remplace (l'état actuel est gardé en
/// sauvegarde), puis le rouvre.
pub fn restaurer_dans(s: &mut Session, sauvegarde: &str) -> Resultat<()> {
    let chemin = chemin_ouvert(s)?;
    if s.fichier()?.lecture_seule() {
        return Err("Le fichier est ouvert en lecture seule : restauration impossible.".into());
    }
    let phrase = s.fichier()?.mot_de_passe().map(str::to_owned);
    s.fermer();
    let resultat = restaurer(&chemin, std::path::Path::new(sauvegarde), phrase.as_deref()).map_err(|e| {
        crate::chiffrement::message_ouverture(&e)
            .map(|m| format!("{m} La sauvegarde a peut-être un autre mot de passe que le fichier actuel."))
            .unwrap_or_else(|| e.to_string())
    });
    s.ouvrir_protege(&chemin.display().to_string(), false, phrase.as_deref())?;
    resultat
}

#[tauri::command]
pub fn restaurer_sauvegarde(etat: tauri::State<'_, Etat>, chemin: String) -> Resultat<()> {
    etat.avec(|s| restaurer_dans(s, &chemin))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise, Montant, Operation, OperationId, TypeCompte};

    #[test]
    fn chaque_format_d_export_produit_un_fichier() {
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
        for j in [3, 20] {
            f.ajouter_operation(&Operation::nouvelle(
                OperationId(0),
                c,
                pointo_core::date::nouvelle(2026, 11, j).unwrap(),
                Montant::centimes(-990),
            ))
            .unwrap();
        }
        let du = pointo_core::date::nouvelle(2026, 11, 10);
        assert_eq!(lignes_du_compte(&f, c, du, None).unwrap().len(), 1);
        for format in ["csv", "xlsx", "qif", "ofx"] {
            assert!(!exporter_compte(&f, c, format, None, None)
                .unwrap()
                .is_empty());
        }
        assert!(exporter_compte(&f, c, "pdf", None, None).is_err());
    }
}

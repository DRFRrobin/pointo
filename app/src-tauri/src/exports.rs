//! Commandes d'export (étape 1d) : archive complète, exports partiels d'un compte, et
//! sauvegardes (liste, restauration).

use pointo_core::date::Date;
use pointo_core::CompteId;
use pointo_export::operations::{self as formats, LigneExport};
use pointo_export::ReglagesCsv;
use pointo_store::operations::{ColonneTri, Filtre};
use pointo_store::sauvegarde::{lister_sauvegardes, lister_sauvegardes_dans, restaurer};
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

#[tauri::command(async)]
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

#[tauri::command(async)]
pub fn exporter_archive(etat: tauri::State<'_, Etat>, chemin: String) -> Resultat<()> {
    etat.avec(|s| ecrire(&chemin, &s.fichier()?.exporter_archive().map_err(msg)?))
}

#[derive(Debug, Serialize)]
pub struct SauvegardeDto {
    pub chemin: String,
    pub date: String,
    pub taille_ko: u64,
    /// Copie de secours rangée sur ce PC (pas dans le dossier `Sauvegardes` du fichier).
    pub secours: bool,
}

fn chemin_ouvert(s: &Session) -> Resultat<std::path::PathBuf> {
    s.fichier()?
        .chemin()
        .map(std::path::Path::to_path_buf)
        .ok_or_else(|| "Le fichier de démonstration n'a pas de sauvegardes.".to_owned())
}

/// Sauvegardes du fichier ouvert : celles du dossier `Sauvegardes`, puis les copies de
/// secours de ce PC qui n'y sont plus (dossier perdu, clé USB absente…), la plus récente
/// d'abord.
pub fn sauvegardes_de(s: &Session) -> Resultat<Vec<SauvegardeDto>> {
    let Ok(chemin) = chemin_ouvert(s) else {
        return Ok(Vec::new());
    };
    let mut liste: Vec<SauvegardeDto> = lister_sauvegardes(&chemin)
        .map_err(msg)?
        .into_iter()
        .map(|x| dto(x, false))
        .collect();
    if let Some(secours) = s.fichier()?.dossier_secours() {
        let principales: std::collections::HashSet<String> =
            liste.iter().map(|x| nom_seul(&x.chemin)).collect();
        liste.extend(
            lister_sauvegardes_dans(&chemin, secours)
                .unwrap_or_default()
                .into_iter()
                .map(|x| dto(x, true))
                .filter(|x| !principales.contains(&nom_seul(&x.chemin))),
        );
        liste.sort_by(|a, b| b.date.cmp(&a.date));
    }
    Ok(liste)
}

fn nom_seul(chemin: &str) -> String {
    std::path::Path::new(chemin)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn dto(x: pointo_store::sauvegarde::Sauvegarde, secours: bool) -> SauvegardeDto {
    SauvegardeDto {
        chemin: x.chemin.display().to_string(),
        date: x.date,
        taille_ko: x.taille.div_ceil(1024),
        secours,
    }
}

#[tauri::command(async)]
pub fn liste_sauvegardes(etat: tauri::State<'_, Etat>) -> Resultat<Vec<SauvegardeDto>> {
    etat.avec(|s| sauvegardes_de(s))
}

/// Restaure une sauvegarde : la met de côté (la sauvegarde de fermeture pourrait sinon
/// l'élaguer), ferme le fichier, le remplace (l'état actuel est gardé en sauvegarde, journal
/// compris), puis le rouvre.
///
/// Le fichier garde **sa protection actuelle** : une sauvegarde en clair, ou faite avec un
/// ancien mot de passe (`phrase_sauvegarde`, demandé à l'utilisateur), est restaurée puis
/// reprotégée avec le secret d'aujourd'hui. Rien ne redevient lisible sans mot de passe
/// en silence.
pub fn restaurer_dans(
    s: &mut Session,
    sauvegarde: &str,
    phrase_sauvegarde: Option<String>,
) -> Resultat<()> {
    let chemin = chemin_ouvert(s)?;
    if s.fichier()?.lecture_seule() {
        return Err("Le fichier est ouvert en lecture seule : restauration impossible.".into());
    }
    let phrase = s.fichier()?.mot_de_passe().map(str::to_owned);
    let sauvegarde = std::path::Path::new(sauvegarde);
    let phrase_sauvegarde = match phrase_sauvegarde {
        Some(p) => Some(p),
        None if pointo_store::fichier_chiffre(sauvegarde) => phrase.clone(),
        None => None,
    };
    let de_cote = pointo_store::sauvegarde::mettre_de_cote(sauvegarde).map_err(msg)?;
    s.fermer();
    let resultat = restaurer(
        &chemin,
        &de_cote,
        phrase_sauvegarde.as_deref(),
        phrase.as_deref(),
    )
    .map_err(|e| {
        crate::chiffrement::message_ouverture(&e)
            .map(|_| {
                "Cette sauvegarde a un autre mot de passe que le fichier actuel (elle date d'avant un changement de mot de passe) : saisissez le mot de passe qu'avait le fichier à cette date.".to_owned()
            })
            .unwrap_or_else(|| e.to_string())
    });
    let _ = std::fs::remove_file(&de_cote);
    let phrase_ouverture = if resultat.is_ok() {
        phrase_sauvegarde.clone()
    } else {
        phrase.clone()
    };
    s.ouvrir_protege(
        &chemin.display().to_string(),
        false,
        phrase_ouverture.as_deref(),
    )?;
    resultat?;
    if phrase_sauvegarde != phrase {
        s.fichier_mut()?
            .definir_mot_de_passe(phrase.as_deref())
            .map_err(|e| {
                format!("La sauvegarde est restaurée, mais sa protection n'a pas pu être remise à jour ({e}). Vérifiez Paramètres › Sécurité.")
            })?;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn restaurer_sauvegarde(
    etat: tauri::State<'_, Etat>,
    chemin: String,
    secret: Option<crate::chiffrement::Secret>,
) -> Resultat<()> {
    let phrase = match &secret {
        Some(x) => crate::chiffrement::phrase(x)?,
        None => None,
    };
    etat.avec(|s| restaurer_dans(s, &chemin, phrase))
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

    #[test]
    fn sauvegarde_en_clair_restauree_sur_un_fichier_chiffre() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("Famille.pointo");
        let mut s = Session::nouvelle(None);
        s.creer(chemin.to_str().unwrap()).unwrap();
        let dossier = pointo_store::sauvegarde::dossier_sauvegardes(&chemin);
        let copie = s.fichier().unwrap().sauvegarder(&dossier).unwrap();
        s.fichier_mut()
            .unwrap()
            .definir_mot_de_passe(Some("cheval-batterie"))
            .unwrap();
        // La sauvegarde d'avant la protection se restaure (avant : « mot de passe
        // incorrect »). Depuis 0.1.86, le fichier rouvert garde sa protection actuelle
        // (avant : il redevenait lisible sans mot de passe, sans prévenir).
        restaurer_dans(&mut s, copie.to_str().unwrap(), None).unwrap();
        assert!(s.etat().ouvert);
        assert!(s
            .fichier()
            .unwrap()
            .verifier_mot_de_passe("cheval-batterie"));
        s.fermer();
        assert!(pointo_store::fichier_chiffre(&chemin));
    }

    #[test]
    fn sauvegarde_d_un_ancien_mot_de_passe_restauree_avec_lui() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("Famille.pointo");
        let mut s = Session::nouvelle(None);
        s.creer_protege(chemin.to_str().unwrap(), Some("ancien-secret"))
            .unwrap();
        // Copie hors du dossier Sauvegardes : elle n'est pas convertie au changement.
        let ailleurs = d.path().join("ailleurs");
        let copie = s.fichier().unwrap().sauvegarder(&ailleurs).unwrap();
        s.fichier_mut()
            .unwrap()
            .definir_mot_de_passe(Some("nouveau-secret"))
            .unwrap();
        let erreur = restaurer_dans(&mut s, copie.to_str().unwrap(), None).unwrap_err();
        assert!(erreur.contains("autre mot de passe"), "{erreur}");
        assert!(s.etat().ouvert, "le fichier actuel est rouvert");
        restaurer_dans(
            &mut s,
            copie.to_str().unwrap(),
            Some("ancien-secret".to_owned()),
        )
        .unwrap();
        assert!(s.fichier().unwrap().verifier_mot_de_passe("nouveau-secret"));
    }

    #[test]
    fn restaurer_la_plus_ancienne_sauvegarde_apres_une_modification() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("Famille.pointo");
        let mut s = Session::nouvelle(None);
        s.creer(chemin.to_str().unwrap()).unwrap();
        let dossier = pointo_store::sauvegarde::dossier_sauvegardes(&chemin);
        std::fs::create_dir_all(&dossier).unwrap();
        let f = s.fichier().unwrap();
        let premiere = f.sauvegarder(&dossier).unwrap();
        // Neuf autres du même jour (noms posés à la main pour ne pas attendre).
        for i in 0..9 {
            std::fs::copy(
                &premiere,
                dossier.join(format!("Famille_2026-11-02_09-{i:02}-00.pointo")),
            )
            .unwrap();
        }
        let plus_ancienne = dossier.join("Famille_2026-11-02_08-00-00.pointo");
        std::fs::rename(&premiere, &plus_ancienne).unwrap();
        s.fichier_mut()
            .unwrap()
            .ecrire_cle_api("essai", Some("x"))
            .unwrap();
        restaurer_dans(&mut s, plus_ancienne.to_str().unwrap(), None).unwrap();
        assert!(s.etat().ouvert);
        assert_eq!(s.fichier().unwrap().cle_api("essai").unwrap(), None);
    }
}

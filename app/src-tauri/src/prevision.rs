//! Prévision du solde d'un compte (registre et Accueil) : échéances attendues affichées en gris
//! sous la ligne « aujourd'hui », et courbe jour par jour. Le calcul est dans
//! `pointo_core::prevision` ; ici la collecte des opérations futures et des échéances.

use pointo_core::date::{self, Date};
use pointo_core::prevision::{courbe, point_bas, Mouvement, PointPrevision};
use pointo_core::{solde, CompteId, ModeEcheance, Montant};
use pointo_store::echeances::Occurrence;
use pointo_store::Fichier;
use serde::Serialize;

use crate::echeances::impact_sur;
use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Ce qui pèse sur un compte dans les `jours` prochains jours : solde actuel, opérations déjà
/// saisies à une date future, échéances attendues (et rappels en retard, encore à payer).
pub struct Attendu {
    pub solde_actuel: Montant,
    pub mouvements: Vec<Mouvement>,
    /// Occurrences d'échéances qui touchent ce compte, avec leur effet sur son solde.
    pub occurrences: Vec<(Occurrence, Montant, bool)>,
}

pub fn attendu(f: &Fichier, compte: CompteId, aujourd_hui: Date, jours: i64) -> Resultat<Attendu> {
    let infos = f.obtenir_compte(compte).map_err(msg)?;
    let ops = f.operations_du_compte(compte).map_err(msg)?;
    let s = solde::calculer(&infos, &ops, aujourd_hui);
    let mut mouvements: Vec<Mouvement> = ops
        .iter()
        .filter(|o| o.date > aujourd_hui)
        .map(|o| Mouvement {
            date: o.date,
            montant: o.montant,
        })
        .collect();
    let mut occurrences = Vec::new();
    let en_retard = f
        .echeances_dues(aujourd_hui)
        .map_err(msg)?
        .into_iter()
        .filter(|o| o.mode == ModeEcheance::Rappel)
        .map(|o| (o, true));
    let a_venir = f
        .echeances_a_venir(aujourd_hui, jours)
        .map_err(msg)?
        .into_iter()
        .map(|o| (o, false));
    for (o, retard) in en_retard.chain(a_venir) {
        let effet = impact_sur(&o, compte);
        if effet.est_nul() && o.compte_id != compte && o.compte_destination != Some(compte) {
            continue;
        }
        mouvements.push(Mouvement {
            date: o.date,
            montant: effet,
        });
        occurrences.push((o, effet, retard));
    }
    Ok(Attendu {
        solde_actuel: s.actuel,
        mouvements,
        occurrences,
    })
}

/// Solde prévu au dernier jour du mois en cours.
pub fn solde_fin_de_mois(f: &Fichier, compte: CompteId, aujourd_hui: Date) -> Resultat<Montant> {
    let fin = date::dernier_du_mois(aujourd_hui);
    let jours = date::jours_entre(aujourd_hui, fin);
    let a = attendu(f, compte, aujourd_hui, jours)?;
    let points = courbe(a.solde_actuel, aujourd_hui, &a.mouvements, jours);
    Ok(points.last().map_or(a.solde_actuel, |p| p.solde))
}

#[derive(Debug, Serialize)]
pub struct LignePrevueDto {
    pub echeance_id: i64,
    pub date: String,
    pub libelle: String,
    pub categorie: String,
    pub montant: String,
    pub centimes: i64,
    /// Solde après cette échéance, en partant du solde à venir du registre.
    pub solde: String,
    pub solde_centimes: i64,
    /// Rappel dont la date est passée, pas encore validé.
    pub en_retard: bool,
    /// Rappel à valider (sinon saisie automatique).
    pub rappel: bool,
    pub virement: bool,
}

#[derive(Debug, Serialize)]
pub struct PointDto {
    pub date: String,
    pub centimes: i64,
}

#[derive(Debug, Serialize)]
pub struct PrevisionDto {
    pub devise: String,
    pub lignes: Vec<LignePrevueDto>,
    pub points: Vec<PointDto>,
    pub point_bas: Option<PointDto>,
    pub point_bas_texte: String,
    pub solde_fin: String,
    pub solde_fin_centimes: i64,
}

fn point(p: PointPrevision) -> PointDto {
    PointDto {
        date: p.date.to_string(),
        centimes: p.solde.en_centimes(),
    }
}

pub fn construire(
    f: &Fichier,
    compte: CompteId,
    aujourd_hui: Date,
    jours: i64,
) -> Resultat<PrevisionDto> {
    let infos = f.obtenir_compte(compte).map_err(msg)?;
    let devise = infos.devise;
    let a = attendu(f, compte, aujourd_hui, jours)?;
    let ops = f.operations_du_compte(compte).map_err(msg)?;
    let a_venir = solde::calculer(&infos, &ops, aujourd_hui).a_venir;
    let libelles = f.libelles_categories().map_err(msg)?;
    let mut cumul = a_venir;
    let mut occurrences = a.occurrences;
    occurrences.sort_by_key(|(o, _, _)| (o.date, o.echeance_id.0));
    let mut lignes = Vec::new();
    for (o, effet, retard) in occurrences {
        cumul += effet;
        let categorie = f
            .obtenir_echeance(o.echeance_id)
            .ok()
            .and_then(|s| s.echeance.categorie_id)
            .and_then(|c| libelles.get(&c.0).cloned())
            .unwrap_or_default();
        lignes.push(LignePrevueDto {
            echeance_id: o.echeance_id.0,
            date: o.date.to_string(),
            libelle: o.libelle.clone(),
            categorie: if o.compte_destination.is_some() {
                "Virement".to_owned()
            } else {
                categorie
            },
            montant: effet.formater_nombre(devise),
            centimes: effet.en_centimes(),
            solde: cumul.formater_nombre(devise),
            solde_centimes: cumul.en_centimes(),
            en_retard: retard,
            rappel: o.mode == ModeEcheance::Rappel,
            virement: o.compte_destination.is_some(),
        });
    }
    let points = courbe(a.solde_actuel, aujourd_hui, &a.mouvements, jours);
    let bas = point_bas(&points);
    let fin = points.last().map_or(a.solde_actuel, |p| p.solde);
    Ok(PrevisionDto {
        devise: devise.code().to_owned(),
        lignes,
        point_bas_texte: bas.map(|p| p.solde.formater(devise)).unwrap_or_default(),
        point_bas: bas.map(point),
        points: points.into_iter().map(point).collect(),
        solde_fin: fin.formater(devise),
        solde_fin_centimes: fin.en_centimes(),
    })
}

/// Échéances à venir d'un compte (lignes grises du registre) et courbe de prévision.
#[tauri::command]
pub fn prevision_compte(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    jours: i64,
) -> Resultat<PrevisionDto> {
    etat.avec(|s| {
        construire(
            s.fichier()?,
            CompteId(compte_id),
            date::aujourd_hui(),
            jours.clamp(1, 366),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour() -> Date {
        date::nouvelle(2026, 11, 20).unwrap()
    }

    #[test]
    fn demonstration_le_loyer_est_attendu() {
        let f = Fichier::demonstration(jour()).unwrap();
        let courant = f.lister_comptes().unwrap()[0].id;
        let p = construire(&f, courant, jour(), 60).unwrap();
        assert_eq!(p.points.len(), 61);
        assert!(!p.lignes.is_empty(), "des échéances sont attendues");
        // Les lignes sont dans l'ordre des dates et le solde suit le cumul.
        let mut dates: Vec<&str> = p.lignes.iter().map(|l| l.date.as_str()).collect();
        let copie = dates.clone();
        dates.sort_unstable();
        assert_eq!(dates, copie);
        let bas = p.point_bas.unwrap();
        assert!(p.points.iter().all(|x| x.centimes >= bas.centimes));
        let fin = solde_fin_de_mois(&f, courant, jour()).unwrap();
        assert_eq!(
            Some(fin.en_centimes()),
            p.points
                .iter()
                .find(|x| x.date == "2026-11-30")
                .map(|x| x.centimes)
        );
    }
}

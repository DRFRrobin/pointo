//! Commandes du récapitulatif par catégorie (étape 1d) : tableau, détail d'une catégorie,
//! export PDF. Le calcul est dans `pointo_core::recapitulatif` ; ici seulement la collecte des
//! opérations et la mise en forme pour l'écran.

use pointo_core::date::Date;
use pointo_core::recapitulatif::{
    bornes_du_mois, recapitulatif_mensuel, recapitulatif_periode, LigneRecap,
};
use pointo_core::{CategorieId, CompteId, Devise, Montant, Operation};
use pointo_export::pdf::{rapport_pdf, LignePdf};
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Ce que l'utilisateur choisit : un mois (avec comparaisons) ou une période libre.
#[derive(Debug, Clone, Deserialize)]
pub struct ParamRecap {
    /// `None` : tous les comptes ouverts de la devise.
    pub compte_id: Option<i64>,
    pub devise: String,
    /// `"mois"` ou `"periode"`.
    pub mode: String,
    pub annee: i32,
    pub mois: u32,
    pub debut: String,
    pub fin: String,
}

#[derive(Debug, Serialize)]
pub struct LigneRecapDto {
    /// `None` : sans catégorie.
    pub categorie_id: Option<i64>,
    pub libelle: String,
    pub total: String,
    pub centimes: i64,
    pub mois_precedent: Option<String>,
    pub moyenne_12_mois: Option<String>,
    pub moyenne_12_mois_centimes: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct RecapDto {
    pub titre: String,
    pub devise: String,
    pub comparaisons: bool,
    pub lignes: Vec<LigneRecapDto>,
    pub total_depenses: String,
    pub total_revenus: String,
}

struct Calcul {
    devise: Devise,
    debut: Date,
    fin: Date,
    mensuel: bool,
    annee: i32,
    mois: u32,
    operations: Vec<Operation>,
}

fn preparer(f: &Fichier, p: &ParamRecap) -> Resultat<Calcul> {
    let devise = Devise::nouvelle(&p.devise).map_err(msg)?;
    let (debut, fin, mensuel) = if p.mode == "mois" {
        let (d, fi) = bornes_du_mois(p.annee, p.mois).ok_or("Mois invalide.")?;
        (d, fi, true)
    } else {
        let d: Date = p
            .debut
            .trim()
            .parse()
            .map_err(|_| format!("Date de début invalide : « {} ».", p.debut))?;
        let fi: Date = p
            .fin
            .trim()
            .parse()
            .map_err(|_| format!("Date de fin invalide : « {} ».", p.fin))?;
        if fi < d {
            return Err("La date de fin précède la date de début.".to_owned());
        }
        (d, fi, false)
    };
    let comptes: Vec<CompteId> = match p.compte_id {
        Some(id) => vec![CompteId(id)],
        None => f
            .lister_comptes()
            .map_err(msg)?
            .into_iter()
            .filter(|c| !c.ferme && c.devise == devise)
            .map(|c| c.id)
            .collect(),
    };
    let mut operations = Vec::new();
    for c in comptes {
        operations.extend(f.operations_du_compte(c).map_err(msg)?);
    }
    Ok(Calcul {
        devise,
        debut,
        fin,
        mensuel,
        annee: p.annee,
        mois: p.mois,
        operations,
    })
}

const MOIS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

fn titre(c: &Calcul) -> String {
    if c.mensuel {
        format!(
            "Récapitulatif – {} {}",
            MOIS[(c.mois as usize).saturating_sub(1).min(11)],
            c.annee
        )
    } else {
        format!("Récapitulatif – du {} au {}", c.debut, c.fin)
    }
}

fn lignes_de(c: &Calcul) -> Vec<LigneRecap> {
    if c.mensuel {
        recapitulatif_mensuel(&c.operations, c.annee, c.mois)
    } else {
        recapitulatif_periode(&c.operations, c.debut, c.fin)
    }
}

pub fn construire(f: &Fichier, p: &ParamRecap) -> Resultat<RecapDto> {
    let c = preparer(f, p)?;
    let libelles = f.libelles_categories().map_err(msg)?;
    let brutes = lignes_de(&c);
    let (mut depenses, mut revenus) = (Montant::ZERO, Montant::ZERO);
    for l in &brutes {
        if l.total.en_centimes() < 0 {
            depenses += l.total;
        } else {
            revenus += l.total;
        }
    }
    let lignes = brutes
        .iter()
        .map(|l| LigneRecapDto {
            categorie_id: l.categorie.map(|x| x.0),
            libelle: match l.categorie {
                Some(id) => libelles
                    .get(&id.0)
                    .cloned()
                    .unwrap_or_else(|| format!("Catégorie {id}")),
                None => "(Sans catégorie)".to_owned(),
            },
            total: l.total.formater_nombre(c.devise),
            centimes: l.total.en_centimes(),
            mois_precedent: l.mois_precedent.map(|m| m.formater_nombre(c.devise)),
            moyenne_12_mois: l.moyenne_12_mois.map(|m| m.formater_nombre(c.devise)),
            moyenne_12_mois_centimes: l.moyenne_12_mois.map(|m| m.en_centimes()),
        })
        .collect();
    Ok(RecapDto {
        titre: titre(&c),
        devise: c.devise.code().to_owned(),
        comparaisons: c.mensuel,
        lignes,
        total_depenses: depenses.formater_nombre(c.devise),
        total_revenus: revenus.formater_nombre(c.devise),
    })
}

#[derive(Debug, Serialize)]
pub struct OperationRecapDto {
    pub id: i64,
    pub compte: String,
    pub date: String,
    pub tiers: String,
    pub memo: String,
    /// Part de l'opération dans la catégorie (pour une opération ventilée).
    pub montant: String,
    pub centimes: i64,
}

/// Opérations derrière un total : clic sur une catégorie du récapitulatif (F-46).
pub fn detail(
    f: &Fichier,
    p: &ParamRecap,
    categorie: Option<i64>,
) -> Resultat<Vec<OperationRecapDto>> {
    let c = preparer(f, p)?;
    let cible = categorie.map(CategorieId);
    let tiers: std::collections::HashMap<i64, String> = f
        .lister_tiers()
        .map_err(msg)?
        .into_iter()
        .map(|t| (t.id.0, t.nom))
        .collect();
    let comptes: std::collections::HashMap<i64, String> = f
        .lister_comptes()
        .map_err(msg)?
        .into_iter()
        .map(|x| (x.id.0, x.nom))
        .collect();
    let mut sortie = Vec::new();
    for o in c
        .operations
        .iter()
        .filter(|o| !o.est_virement() && o.date >= c.debut && o.date <= c.fin)
    {
        let part: Montant = o
            .parts_par_categorie()
            .into_iter()
            .filter(|(cat, _)| *cat == cible)
            .map(|(_, m)| m)
            .sum();
        let concerne = o.parts_par_categorie().iter().any(|(cat, _)| *cat == cible);
        if concerne {
            sortie.push(OperationRecapDto {
                id: o.id.0,
                compte: comptes.get(&o.compte_id.0).cloned().unwrap_or_default(),
                date: o.date.to_string(),
                tiers: o
                    .tiers_id
                    .and_then(|t| tiers.get(&t.0).cloned())
                    .or_else(|| o.libelle_bancaire.clone())
                    .unwrap_or_default(),
                memo: o.memo.clone(),
                montant: part.formater_nombre(c.devise),
                centimes: part.en_centimes(),
            });
        }
    }
    sortie.sort_by(|a, b| a.date.cmp(&b.date).then(a.id.cmp(&b.id)));
    Ok(sortie)
}

pub fn pdf(f: &Fichier, p: &ParamRecap) -> Resultat<Vec<u8>> {
    let c = preparer(f, p)?;
    let libelles = f.libelles_categories().map_err(msg)?;
    let brutes = lignes_de(&c);
    let lignes: Vec<LignePdf> = brutes
        .iter()
        .map(|l| {
            let mut colonnes = vec![l.total.formater_nombre(c.devise)];
            if let (Some(m), Some(a)) = (l.mois_precedent, l.moyenne_12_mois) {
                colonnes.push(m.formater_nombre(c.devise));
                colonnes.push(a.formater_nombre(c.devise));
            }
            let nom = match l.categorie {
                Some(id) => libelles
                    .get(&id.0)
                    .cloned()
                    .unwrap_or_else(|| format!("Catégorie {id}")),
                None => "(Sans catégorie)".to_owned(),
            };
            LignePdf {
                libelle: nom,
                colonnes,
                barre: l.total.en_centimes().abs(),
            }
        })
        .collect();
    let entetes: &[&str] = if c.mensuel {
        &["Total", "Mois préc.", "Moy. 12 mois"]
    } else {
        &["Total"]
    };
    let sous = format!("Devise : {} – virements exclus", c.devise.code());
    Ok(rapport_pdf(&titre(&c), &sous, entetes, &lignes))
}

#[tauri::command(async)]
pub fn recapitulatif(etat: tauri::State<'_, Etat>, param: ParamRecap) -> Resultat<RecapDto> {
    etat.avec(|s| construire(s.fichier()?, &param))
}

#[tauri::command(async)]
pub fn operations_recap(
    etat: tauri::State<'_, Etat>,
    param: ParamRecap,
    categorie_id: Option<i64>,
) -> Resultat<Vec<OperationRecapDto>> {
    etat.avec(|s| detail(s.fichier()?, &param, categorie_id))
}

#[tauri::command(async)]
pub fn exporter_recap_pdf(
    etat: tauri::State<'_, Etat>,
    param: ParamRecap,
    chemin: String,
) -> Resultat<()> {
    etat.avec(|s| {
        let octets = pdf(s.fichier()?, &param)?;
        std::fs::write(&chemin, octets).map_err(|e| format!("Écriture impossible : {e}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, OperationId, TypeCompte};

    #[test]
    fn recapitulatif_et_detail_excluent_les_virements() {
        let mut f = Fichier::en_memoire().unwrap();
        let d = |j| pointo_core::date::nouvelle(2026, 11, j).unwrap();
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
        f.ajouter_operation(&Operation::nouvelle(
            OperationId(0),
            c,
            d(5),
            Montant::centimes(-1_000),
        ))
        .unwrap();
        f.ajouter_operation(&Operation::nouvelle(
            OperationId(0),
            c,
            d(6),
            Montant::centimes(250_000),
        ))
        .unwrap();
        let p = ParamRecap {
            compte_id: None,
            devise: "EUR".into(),
            mode: "mois".into(),
            annee: 2026,
            mois: 11,
            debut: String::new(),
            fin: String::new(),
        };
        let r = construire(&f, &p).unwrap();
        assert!(r.comparaisons);
        assert_eq!(r.titre, "Récapitulatif – novembre 2026");
        assert_eq!(r.lignes.len(), 1);
        assert_eq!(detail(&f, &p, None).unwrap().len(), 2);
        assert!(pdf(&f, &p).unwrap().starts_with(b"%PDF"));
    }
}

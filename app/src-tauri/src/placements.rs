//! Écran Placements (étape 3, tâche 3.10) : titres d'un compte de placement, achats, ventes,
//! dividendes et cours saisis à la main. Le calcul est dans `pointo_core::placement`.

use pointo_core::date::{self, Date};
use pointo_core::placement::{analyser_quantite, formater_quantite, Mouvement, NatureMouvement};
use pointo_core::{solde, CompteId, GroupeCompte, Montant, MouvementId, Soldes, TitreId};
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Soldes d'un compte augmentés de la valeur de ses titres (zéro sans titres).
pub fn avec_titres(f: &Fichier, compte: CompteId, s: Soldes, jour: Date) -> Resultat<Soldes> {
    let v = f.valeur_titres(compte, jour).map_err(msg)?;
    Ok(Soldes {
        actuel: s.actuel + v,
        pointe: s.pointe + v,
        a_venir: s.a_venir + v,
    })
}

#[derive(Debug, Serialize)]
pub struct PositionDto {
    pub titre_id: i64,
    pub nom: String,
    pub isin: String,
    pub quantite: String,
    pub pru: String,
    pub prix_revient: String,
    pub cours: Option<String>,
    pub date_cours: Option<String>,
    pub valorisation: String,
    pub plus_value: Option<String>,
    pub plus_value_centimes: i64,
    /// Plus-value latente en % du prix de revient, une décimale (« +7,8 % »).
    pub plus_value_pct: Option<String>,
    pub realisee: String,
    pub dividendes: String,
    pub soldee: bool,
}

#[derive(Debug, Serialize)]
pub struct MouvementDto {
    pub id: i64,
    pub date: String,
    pub nature: String,
    pub libelle: String,
    pub titre: String,
    pub quantite: String,
    pub montant: String,
}

#[derive(Debug, Serialize)]
pub struct TitreDto {
    pub id: i64,
    pub nom: String,
    pub isin: String,
}

#[derive(Debug, Serialize)]
pub struct PlacementsDto {
    pub compte_id: i64,
    pub compte: String,
    pub devise: String,
    /// L'argent du compte (solde des opérations).
    pub especes: String,
    pub valeur_titres: String,
    pub total: String,
    pub plus_value: String,
    pub plus_value_centimes: i64,
    pub positions: Vec<PositionDto>,
    pub mouvements: Vec<MouvementDto>,
    pub titres: Vec<TitreDto>,
}

fn pourcentage(part: Montant, base: Montant) -> Option<String> {
    if base.en_centimes() <= 0 {
        return None;
    }
    // Dixièmes de pour cent, arrondis.
    let n = i128::from(part.en_centimes()) * 1000;
    let d = i128::from(base.en_centimes());
    let dixiemes = if n >= 0 {
        (n + d / 2) / d
    } else {
        (n - d / 2) / d
    };
    let signe = if dixiemes > 0 {
        "+"
    } else if dixiemes < 0 {
        "−"
    } else {
        ""
    };
    let a = dixiemes.abs();
    Some(format!("{signe}{},{} %", a / 10, a % 10))
}

pub fn construire(f: &Fichier, compte_id: CompteId, aujourd_hui: Date) -> Resultat<PlacementsDto> {
    let c = f.obtenir_compte(compte_id).map_err(msg)?;
    if c.groupe != GroupeCompte::Placements {
        return Err("Les titres se tiennent sur un compte de placement.".into());
    }
    let dv = c.devise;
    let ops = f.operations_du_compte(compte_id).map_err(msg)?;
    let especes = solde::calculer(&c, &ops, aujourd_hui).actuel;
    let ps = f.positions_du_compte(compte_id, aujourd_hui).map_err(msg)?;
    let mut valeur = Montant::ZERO;
    let mut pv = Montant::ZERO;
    let mut positions = Vec::new();
    for p in &ps {
        let x = p.position;
        let v = x.valorisation.unwrap_or(x.prix_revient);
        valeur += v;
        pv += x.plus_value_latente.unwrap_or(Montant::ZERO);
        positions.push(PositionDto {
            titre_id: p.titre.id.0,
            nom: p.titre.nom.clone(),
            isin: p.titre.isin.clone().unwrap_or_default(),
            quantite: formater_quantite(x.quantite),
            pru: x.pru.formater(dv),
            prix_revient: x.prix_revient.formater(dv),
            cours: x.cours.map(|m| m.formater(dv)),
            date_cours: p.date_cours.map(|d| d.to_string()),
            valorisation: v.formater(dv),
            plus_value: x.plus_value_latente.map(|m| m.formater(dv)),
            plus_value_centimes: x.plus_value_latente.map_or(0, Montant::en_centimes),
            plus_value_pct: x
                .plus_value_latente
                .and_then(|m| pourcentage(m, x.prix_revient)),
            realisee: x.plus_value_realisee.formater(dv),
            dividendes: x.dividendes.formater(dv),
            soldee: x.quantite == 0,
        });
    }
    let titres_noms: std::collections::BTreeMap<i64, String> = f
        .lister_titres()
        .map_err(msg)?
        .into_iter()
        .map(|t| (t.id.0, t.nom))
        .collect();
    let mut mouvements: Vec<MouvementDto> = f
        .mouvements_du_compte(compte_id)
        .map_err(msg)?
        .into_iter()
        .map(|m| MouvementDto {
            id: m.id.0,
            date: m.date.to_string(),
            nature: m.nature.code().to_owned(),
            libelle: m.nature.libelle().to_owned(),
            titre: titres_noms.get(&m.titre_id.0).cloned().unwrap_or_default(),
            quantite: if m.quantite == 0 {
                String::new()
            } else {
                formater_quantite(m.quantite)
            },
            montant: m.montant_operation().formater(dv),
        })
        .collect();
    mouvements.reverse();
    Ok(PlacementsDto {
        compte_id: compte_id.0,
        compte: c.nom.clone(),
        devise: dv.code().to_owned(),
        especes: especes.formater(dv),
        valeur_titres: valeur.formater(dv),
        total: (especes + valeur).formater(dv),
        plus_value: pv.formater(dv),
        plus_value_centimes: pv.en_centimes(),
        positions,
        mouvements,
        titres: f
            .lister_titres()
            .map_err(msg)?
            .into_iter()
            .map(|t| TitreDto {
                id: t.id.0,
                nom: t.nom,
                isin: t.isin.unwrap_or_default(),
            })
            .collect(),
    })
}

/// Saisie d'un mouvement : un titre existant (`titre_id`) ou un nouveau (`nom`, `isin`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MouvementForm {
    pub titre_id: Option<i64>,
    pub nom: String,
    pub isin: String,
    /// « achat », « vente » ou « dividende ».
    pub nature: String,
    pub date: String,
    pub quantite: String,
    pub montant: String,
}

pub fn ajouter(f: &mut Fichier, compte_id: CompteId, m: &MouvementForm) -> Resultat<i64> {
    let devise = f.obtenir_compte(compte_id).map_err(msg)?.devise;
    let nature =
        NatureMouvement::depuis_code(&m.nature).ok_or("Choisissez achat, vente ou dividende.")?;
    let date: Date = m.date.parse().map_err(|_| "Date invalide.".to_owned())?;
    let quantite = if nature == NatureMouvement::Dividende {
        0
    } else {
        analyser_quantite(&m.quantite)
            .map_err(|_| format!("Quantité illisible : « {} ».", m.quantite))?
    };
    let montant = Montant::analyser(&m.montant, devise)
        .map_err(|_| format!("Montant invalide : « {} ».", m.montant))?
        .abs();
    let titre = match m.titre_id {
        Some(id) => TitreId(id),
        None => f.titre_ou_creer(&m.nom, Some(&m.isin)).map_err(msg)?,
    };
    let id = f
        .ajouter_mouvement(&Mouvement {
            id: MouvementId(0),
            compte_id,
            titre_id: titre,
            date,
            nature,
            quantite,
            montant,
            operation_id: None,
        })
        .map_err(msg)?;
    Ok(id.0)
}

#[tauri::command(async)]
pub fn placements_compte(etat: tauri::State<'_, Etat>, compte_id: i64) -> Resultat<PlacementsDto> {
    etat.avec(|s| construire(s.fichier()?, CompteId(compte_id), date::aujourd_hui()))
}

#[tauri::command(async)]
pub fn ajouter_mouvement(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    mouvement: MouvementForm,
) -> Resultat<i64> {
    etat.avec(|s| ajouter(s.fichier_mut()?, CompteId(compte_id), &mouvement))
}

#[tauri::command(async)]
pub fn supprimer_mouvement(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .supprimer_mouvement(MouvementId(id))
            .map_err(msg)
    })
}

/// Cours d'un titre à une date (« 125,40 »).
#[tauri::command(async)]
pub fn definir_cours(
    etat: tauri::State<'_, Etat>,
    titre_id: i64,
    date: String,
    prix: String,
) -> Resultat<()> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        let jour: Date = date.parse().map_err(|_| "Date invalide.".to_owned())?;
        let p = Montant::analyser(&prix, f.devise_reference().map_err(msg)?)
            .map_err(|_| format!("Cours invalide : « {prix} »."))?;
        f.definir_cours(TitreId(titre_id), jour, p).map_err(msg)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise, TypeCompte};

    fn d(m: u32, j: u32) -> Date {
        date::nouvelle(2026, m, j).unwrap()
    }

    #[test]
    fn ecran_placements_et_valeur_du_compte() {
        let mut f = Fichier::en_memoire().unwrap();
        let pea = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "PEA",
                TypeCompte::Pea,
                Devise::EUR,
                Montant::centimes(300_000),
                d(1, 1),
            ))
            .unwrap();
        let form = |nature: &str, q: &str, m: &str| MouvementForm {
            nom: "Fonds Monde".into(),
            isin: "LU1681043599".into(),
            nature: nature.into(),
            date: "2026-02-01".into(),
            quantite: q.into(),
            montant: m.into(),
            ..MouvementForm::default()
        };
        ajouter(&mut f, pea, &form("achat", "4,5", "2 025,00")).unwrap();
        assert!(ajouter(&mut f, pea, &form("vente", "5", "10")).is_err());
        let t = f.lister_titres().unwrap()[0].id;
        f.definir_cours(t, d(3, 1), Montant::centimes(48_000))
            .unwrap();

        let p = construire(&f, pea, d(3, 15)).unwrap();
        assert_eq!(p.positions.len(), 1);
        let x = &p.positions[0];
        assert_eq!(x.quantite, "4,5");
        assert_eq!(x.pru, Montant::centimes(45_000).formater(Devise::EUR));
        assert_eq!(
            x.valorisation,
            Montant::centimes(216_000).formater(Devise::EUR)
        );
        assert_eq!(x.plus_value_pct.as_deref(), Some("+6,7 %"));
        assert_eq!(p.especes, Montant::centimes(97_500).formater(Devise::EUR));
        assert_eq!(p.total, Montant::centimes(313_500).formater(Devise::EUR));
        assert_eq!(p.mouvements[0].quantite, "4,5");

        // L'Accueil compte le PEA pour son argent plus ses titres.
        let ops = f.operations_du_compte(pea).unwrap();
        let c = f.obtenir_compte(pea).unwrap();
        let s = avec_titres(&f, pea, solde::calculer(&c, &ops, d(3, 15)), d(3, 15)).unwrap();
        assert_eq!(s.actuel, Montant::centimes(313_500));
    }
}

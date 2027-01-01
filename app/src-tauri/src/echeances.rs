//! Commandes des échéances (étape 1c) : liste, saisie, génération au démarrage, validation des
//! rappels, échéances à 30 jours. Les formulaires échangent des textes ; la logique est dans
//! `pointo-core` (calcul des dates) et `pointo-store` (persistance et génération).

use pointo_core::date::Date;
use pointo_core::{
    CategorieId, CompteId, Devise, Duree, Echeance, EcheanceId, Frequence, JourEcheance,
    ModeEcheance, Montant,
};
use pointo_store::echeances::{EcheanceSuivie, Occurrence};
use pointo_store::Fichier;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

fn date_de(texte: &str, quoi: &str) -> Resultat<Date> {
    texte
        .trim()
        .parse()
        .map_err(|_| format!("{quoi} invalide : « {texte} » (attendu : AAAA-MM-JJ)."))
}

/// Une échéance, telle que l'écran la lit et l'écrit.
#[derive(Debug, Serialize, Deserialize)]
pub struct EcheanceDto {
    /// 0 pour une nouvelle échéance.
    pub id: i64,
    pub compte_id: i64,
    /// Compte destination d'un virement récurrent.
    pub compte_destination: Option<i64>,
    pub tiers: String,
    pub categorie_id: Option<i64>,
    /// Montant saisi (« -750,00 » ; positif pour un virement).
    pub montant: String,
    pub memo: String,
    pub frequence: Frequence,
    pub jour: JourEcheance,
    pub date_debut: String,
    pub duree: Duree,
    pub mode: ModeEcheance,
    pub report_jour_ouvre: bool,
    /// En lecture seulement : prochaine occurrence pas encore traitée.
    #[serde(default)]
    pub prochaine: Option<String>,
    /// En lecture seulement : noms pour l'affichage.
    #[serde(default)]
    pub compte_nom: String,
    #[serde(default)]
    pub destination_nom: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct OccurrenceDto {
    pub echeance_id: i64,
    pub date: String,
    pub compte: String,
    pub compte_destination: Option<String>,
    pub libelle: String,
    pub montant: String,
    pub centimes: i64,
    pub devise: String,
    pub mode: ModeEcheance,
    /// Occurrences que cette ligne représente : plus de 1 pour un rappel dont plusieurs dates
    /// sont passées.
    pub nombre: usize,
}

#[derive(Debug, Serialize)]
pub struct ResumeEcheancesDto {
    pub creees: u32,
    /// Une ligne par échéance : sa plus ancienne occurrence en attente, la seule qui se traite.
    /// Une par date ferait des dizaines de milliers de lignes pour des rappels vieux de 15 ans.
    pub a_valider: Vec<OccurrenceDto>,
    /// Occurrences en attente en tout, et celles dont la date est passée.
    pub nombre: usize,
    pub en_retard: usize,
}

fn nom_compte(f: &Fichier, id: CompteId) -> Resultat<String> {
    Ok(f.obtenir_compte(id).map_err(msg)?.nom)
}

fn echeance_en_dto(f: &Fichier, s: &EcheanceSuivie) -> Resultat<EcheanceDto> {
    let e = &s.echeance;
    let compte = f.obtenir_compte(e.compte_id).map_err(msg)?;
    let tiers = match e.tiers_id {
        Some(t) => f
            .lister_tiers()
            .map_err(msg)?
            .into_iter()
            .find(|x| x.id == t)
            .map(|x| x.nom)
            .unwrap_or_default(),
        None => String::new(),
    };
    Ok(EcheanceDto {
        id: e.id.0,
        compte_id: e.compte_id.0,
        compte_destination: e.compte_destination.map(|c| c.0),
        tiers,
        categorie_id: e.categorie_id.map(|c| c.0),
        montant: e.montant.formater_nombre(compte.devise),
        memo: e.memo.clone(),
        frequence: e.frequence,
        jour: e.jour,
        date_debut: e.date_debut.to_string(),
        duree: e.duree,
        mode: e.mode,
        report_jour_ouvre: e.report_jour_ouvre,
        prochaine: s.prochaine.map(|d| d.to_string()),
        compte_nom: compte.nom,
        destination_nom: match e.compte_destination {
            Some(c) => Some(nom_compte(f, c)?),
            None => None,
        },
    })
}

pub fn occurrence_en_dto(f: &Fichier, o: &Occurrence) -> Resultat<OccurrenceDto> {
    let compte = f.obtenir_compte(o.compte_id).map_err(msg)?;
    Ok(OccurrenceDto {
        echeance_id: o.echeance_id.0,
        date: o.date.to_string(),
        compte: compte.nom,
        compte_destination: match o.compte_destination {
            Some(c) => Some(nom_compte(f, c)?),
            None => None,
        },
        libelle: o.libelle.clone(),
        montant: o.montant.formater_nombre(compte.devise),
        centimes: o.montant.en_centimes(),
        devise: compte.devise.code().to_owned(),
        mode: o.mode,
        nombre: 1,
    })
}

/// Effet d'une occurrence sur le solde d'un compte (virement : sortie et entrée).
pub fn impact_sur(o: &Occurrence, compte: CompteId) -> Montant {
    match o.compte_destination {
        Some(destination) if destination == compte => o.montant.abs(),
        Some(_) if o.compte_id == compte => -o.montant.abs(),
        Some(_) => Montant::ZERO,
        None if o.compte_id == compte => o.montant,
        None => Montant::ZERO,
    }
}

fn dto_vers_echeance(f: &Fichier, dto: &EcheanceDto) -> Resultat<Echeance> {
    let compte = f.obtenir_compte(CompteId(dto.compte_id)).map_err(msg)?;
    let montant = Montant::analyser(&dto.montant, compte.devise)
        .map_err(|_| format!("Montant invalide : « {} ».", dto.montant))?;
    Ok(Echeance {
        id: EcheanceId(dto.id),
        compte_id: CompteId(dto.compte_id),
        compte_destination: dto.compte_destination.map(CompteId),
        tiers_id: None, // posé par l'appelant (création à la volée du tiers)
        categorie_id: dto.categorie_id.map(CategorieId),
        ventilation: Vec::new(),
        montant,
        memo: dto.memo.trim().to_owned(),
        frequence: dto.frequence,
        jour: dto.jour,
        date_debut: date_de(&dto.date_debut, "Date de début")?,
        duree: dto.duree,
        mode: dto.mode,
        report_jour_ouvre: dto.report_jour_ouvre,
    })
}

pub fn enregistrer_dans(f: &mut Fichier, dto: &EcheanceDto) -> Resultat<i64> {
    let mut e = dto_vers_echeance(f, dto)?;
    let nom_tiers = dto.tiers.trim().to_owned();
    f.en_un_lot(|f| {
        if !nom_tiers.is_empty() {
            e.tiers_id = Some(f.tiers_ou_creer(&nom_tiers)?);
        }
        if dto.id == 0 {
            Ok(f.creer_echeance(&e)?.0)
        } else {
            f.modifier_echeance(&e)?;
            Ok(e.id.0)
        }
    })
    .map_err(msg)
}

pub fn traiter_dans(f: &mut Fichier, aujourd_hui: Date) -> Resultat<ResumeEcheancesDto> {
    let r = f.generer_echeances(aujourd_hui).map_err(msg)?;
    let mut a_valider: Vec<OccurrenceDto> = Vec::new();
    let mut rangs = HashMap::new();
    for o in &r.a_valider {
        if let Some(&i) = rangs.get(&o.echeance_id) {
            let ligne: &mut OccurrenceDto = &mut a_valider[i];
            ligne.nombre += 1;
        } else {
            rangs.insert(o.echeance_id, a_valider.len());
            a_valider.push(occurrence_en_dto(f, o)?);
        }
    }
    Ok(ResumeEcheancesDto {
        creees: r.creees,
        a_valider,
        nombre: r.a_valider.len(),
        en_retard: r.a_valider.iter().filter(|o| o.date < aujourd_hui).count(),
    })
}

#[tauri::command(async)]
pub fn liste_echeances(etat: tauri::State<'_, Etat>) -> Resultat<Vec<EcheanceDto>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let mut res = Vec::new();
        for e in f.lister_echeances().map_err(msg)? {
            res.push(echeance_en_dto(f, &e)?);
        }
        Ok(res)
    })
}

#[tauri::command(async)]
pub fn enregistrer_echeance(etat: tauri::State<'_, Etat>, echeance: EcheanceDto) -> Resultat<i64> {
    etat.avec(|s| enregistrer_dans(s.fichier_mut()?, &echeance))
}

#[tauri::command(async)]
pub fn supprimer_echeance(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .supprimer_echeance(EcheanceId(id))
            .map_err(msg)
    })
}

/// À appeler à l'ouverture d'un fichier : crée les opérations des échéances automatiques échues
/// et renvoie les rappels à valider.
#[tauri::command(async)]
pub fn traiter_echeances(etat: tauri::State<'_, Etat>) -> Resultat<ResumeEcheancesDto> {
    etat.avec(|s| traiter_dans(s.fichier_mut()?, pointo_core::date::aujourd_hui()))
}

#[tauri::command(async)]
pub fn valider_occurrence(
    etat: tauri::State<'_, Etat>,
    echeance_id: i64,
    date: String,
    montant: Option<String>,
) -> Resultat<()> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        let e = f.obtenir_echeance(EcheanceId(echeance_id)).map_err(msg)?;
        let devise: Devise = f.obtenir_compte(e.echeance.compte_id).map_err(msg)?.devise;
        let montant = match montant.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
            Some(m) => Some(
                Montant::analyser(m, devise).map_err(|_| format!("Montant invalide : « {m} »."))?,
            ),
            None => None,
        };
        f.valider_occurrence(EcheanceId(echeance_id), date_de(&date, "Date")?, montant)
            .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn ignorer_occurrence(
    etat: tauri::State<'_, Etat>,
    echeance_id: i64,
    date: String,
) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .ignorer_occurrence(EcheanceId(echeance_id), date_de(&date, "Date")?)
            .map_err(msg)
    })
}

/// Échéances des `jours` prochains jours (30 par défaut, F-25 ; l'Échéancier et son calendrier
/// regardent plus loin). `avec_aujourd_hui` : celles du jour aussi (rappels de Windows).
#[tauri::command(async)]
pub fn echeances_a_venir(
    etat: tauri::State<'_, Etat>,
    jours: Option<i64>,
    avec_aujourd_hui: Option<bool>,
) -> Resultat<Vec<OccurrenceDto>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        // Le moteur part du lendemain du jour donné : donner la veille inclut aujourd'hui.
        let recul = i64::from(avec_aujourd_hui.unwrap_or(false));
        let aujourd_hui = pointo_core::date::aujourd_hui();
        let depuis = pointo_core::date::ajouter_jours(aujourd_hui, -recul).unwrap_or(aujourd_hui);
        let mut res = Vec::new();
        for o in f
            .echeances_a_venir(depuis, jours.unwrap_or(30).clamp(1, 400) + recul)
            .map_err(msg)?
        {
            res.push(occurrence_en_dto(f, &o)?);
        }
        Ok(res)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, TypeCompte};

    fn d(a: i32, m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(a, m, j).unwrap()
    }

    #[test]
    fn saisie_generation_et_impact() {
        let mut f = Fichier::en_memoire().unwrap();
        let courant = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                d(2026, 1, 1),
            ))
            .unwrap();
        let dto = EcheanceDto {
            id: 0,
            compte_id: courant.0,
            compte_destination: None,
            tiers: "Propriétaire".into(),
            categorie_id: None,
            montant: "-750,00".into(),
            memo: "Loyer".into(),
            frequence: Frequence::MENSUELLE,
            jour: JourEcheance::Fixe(5),
            date_debut: "2026-09-05".into(),
            duree: Duree::SansFin,
            mode: ModeEcheance::Automatique,
            report_jour_ouvre: false,
            prochaine: None,
            compte_nom: String::new(),
            destination_nom: None,
        };
        let id = enregistrer_dans(&mut f, &dto).unwrap();
        let relue = echeance_en_dto(&f, &f.obtenir_echeance(EcheanceId(id)).unwrap()).unwrap();
        assert_eq!(relue.tiers, "Propriétaire");
        assert_eq!(relue.montant, "-750,00");
        assert_eq!(relue.prochaine.as_deref(), Some("2026-09-05"));

        let r = traiter_dans(&mut f, d(2026, 10, 10)).unwrap();
        assert_eq!(r.creees, 2);
        assert!(r.a_valider.is_empty());

        let venir = f.echeances_a_venir(d(2026, 10, 10), 30).unwrap();
        assert_eq!(venir.len(), 1);
        assert_eq!(impact_sur(&venir[0], courant).en_centimes(), -75_000);
        assert_eq!(impact_sur(&venir[0], CompteId(999)), Montant::ZERO);
        let dto_venir = occurrence_en_dto(&f, &venir[0]).unwrap();
        assert_eq!(dto_venir.libelle, "Propriétaire");
        assert_eq!(dto_venir.date, "2026-11-05");

        // Un rappel oublié depuis 15 ans : une ligne, pas 180.
        let dto = EcheanceDto {
            date_debut: "2011-10-10".into(),
            jour: JourEcheance::Fixe(10),
            mode: ModeEcheance::Rappel,
            ..dto
        };
        enregistrer_dans(&mut f, &dto).unwrap();
        let r = traiter_dans(&mut f, d(2026, 10, 10)).unwrap();
        assert_eq!(r.a_valider.len(), 1);
        assert_eq!(r.a_valider[0].date, "2011-10-10");
        assert_eq!(
            (r.a_valider[0].nombre, r.nombre, r.en_retard),
            (181, 181, 180)
        );
    }

    /// Le formulaire « Modifier l'échéance » envoie ce JSON (Echeances.svelte, `versDto`) :
    /// il doit se lire et s'enregistrer de bout en bout, montant en débit compris.
    #[test]
    fn modification_depuis_le_json_du_formulaire() {
        let mut f = Fichier::en_memoire().unwrap();
        let courant = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                d(2026, 1, 1),
            ))
            .unwrap();
        let json = |id: i64, montant: &str| {
            format!(
                r#"{{"id":{id},"compte_id":{},"compte_destination":null,"tiers":"Apple Inc",
                "categorie_id":null,"montant":"{montant}","memo":"",
                "frequence":{{"periode":"mois","intervalle":1}},"jour":{{"fixe":3}},
                "date_debut":"2026-11-03","duree":"sans_fin","mode":"rappel",
                "report_jour_ouvre":false}}"#,
                courant.0
            )
        };
        let dto: EcheanceDto = serde_json::from_str(&json(0, "-19,99")).unwrap();
        let id = enregistrer_dans(&mut f, &dto).unwrap();
        let dto: EcheanceDto = serde_json::from_str(&json(id, "-21,99")).unwrap();
        assert_eq!(enregistrer_dans(&mut f, &dto).unwrap(), id);
        let relue = echeance_en_dto(&f, &f.obtenir_echeance(EcheanceId(id)).unwrap()).unwrap();
        assert_eq!(relue.montant, "-21,99");
        assert_eq!(relue.tiers, "Apple Inc");
        assert_eq!(f.lister_echeances().unwrap().len(), 1);
    }
}

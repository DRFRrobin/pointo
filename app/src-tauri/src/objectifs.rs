//! Commandes des objectifs d'épargne (écran Budgets et Accueil) : liste avec progression, saisie,
//! suppression. Le calcul est dans `pointo_core::objectif`.

use pointo_core::date::{self, Date};
use pointo_core::objectif::{suivre, EtatObjectif, Objectif};
use pointo_core::{CompteId, Montant};
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};

use crate::placements;
use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

#[derive(Debug, Serialize)]
pub struct ObjectifDto {
    pub id: i64,
    pub nom: String,
    pub compte_id: i64,
    pub compte: String,
    /// `AAAA-MM-JJ`
    pub date_cible: String,
    pub montant: String,
    /// Montant tel qu'à saisir (« 5 000,00 »).
    pub montant_saisie: String,
    /// Solde actuel du compte.
    pub solde: String,
    pub reste: String,
    pub par_mois: Option<String>,
    pub pourcent: i64,
    pub etat: EtatObjectif,
}

/// Ce que saisit l'utilisateur ; `id` = 0 pour un nouvel objectif.
#[derive(Debug, Deserialize)]
pub struct ObjectifForm {
    pub id: i64,
    pub nom: String,
    pub compte_id: i64,
    pub montant: String,
    pub date_cible: String,
}

/// Objectifs des comptes ouverts, du plus proche au plus lointain.
pub fn lister(f: &Fichier, aujourd_hui: Date) -> Resultat<Vec<ObjectifDto>> {
    let objectifs = f.lister_objectifs().map_err(msg)?;
    if objectifs.is_empty() {
        return Ok(Vec::new());
    }
    let comptes = f.lister_comptes().map_err(msg)?;
    let mut sortie = Vec::new();
    for o in objectifs {
        let Some(c) = comptes.iter().find(|c| c.id == o.compte && !c.ferme) else {
            continue;
        };
        // Même solde que sur l'Accueil (titres compris pour un compte de placement).
        let soldes = f.soldes_du_compte(c, aujourd_hui).map_err(msg)?;
        let solde = placements::avec_titres(f, c.id, soldes, aujourd_hui)?.actuel;
        let s = suivre(&o, solde, aujourd_hui);
        let fmt = |m: Montant| m.formater(c.devise);
        sortie.push(ObjectifDto {
            id: o.id,
            compte_id: c.id.0,
            compte: c.nom.clone(),
            date_cible: o.date_cible.to_string(),
            montant: fmt(o.montant),
            montant_saisie: o.montant.formater_nombre(c.devise),
            solde: fmt(solde),
            reste: fmt(s.reste),
            par_mois: s.par_mois.map(fmt),
            pourcent: s.pourcent,
            etat: s.etat,
            nom: o.nom,
        });
    }
    Ok(sortie)
}

pub fn enregistrer(f: &mut Fichier, saisie: &ObjectifForm, aujourd_hui: Date) -> Resultat<i64> {
    if saisie.nom.trim().is_empty() {
        return Err("Donnez un nom à l'objectif.".into());
    }
    let compte = f
        .lister_comptes()
        .map_err(msg)?
        .into_iter()
        .find(|c| c.id.0 == saisie.compte_id)
        .ok_or("Choisissez le compte où vous épargnez.")?;
    let montant = Montant::analyser(&saisie.montant, compte.devise)
        .ok()
        .filter(|m| m.en_centimes() > 0)
        .ok_or_else(|| format!("Montant invalide : « {} ».", saisie.montant.trim()))?;
    let date_cible = saisie
        .date_cible
        .parse::<Date>()
        .ok()
        .filter(|d| date::plausible(*d))
        .ok_or("Choisissez la date de l'objectif.")?;
    // Un objectif dont la date est passée reste modifiable (son nom, son montant).
    if saisie.id == 0 && date_cible <= aujourd_hui {
        return Err("La date de l'objectif doit être dans le futur.".into());
    }
    let existants = f.lister_objectifs().map_err(msg)?;
    if existants
        .iter()
        .any(|o| o.compte == compte.id && o.id != saisie.id)
    {
        return Err(
            "Ce compte a déjà un objectif : modifiez-le, ou choisissez un autre compte.".into(),
        );
    }
    f.enregistrer_objectif(&Objectif {
        id: saisie.id,
        nom: saisie.nom.clone(),
        compte: CompteId(saisie.compte_id),
        montant,
        date_cible,
    })
    .map_err(msg)
}

#[tauri::command(async)]
pub fn objectifs(etat: tauri::State<'_, Etat>) -> Resultat<Vec<ObjectifDto>> {
    etat.avec(|s| lister(s.fichier()?, date::aujourd_hui()))
}

#[tauri::command(async)]
pub fn enregistrer_objectif(etat: tauri::State<'_, Etat>, objectif: ObjectifForm) -> Resultat<i64> {
    etat.avec(|s| enregistrer(s.fichier_mut()?, &objectif, date::aujourd_hui()))
}

#[tauri::command(async)]
pub fn supprimer_objectif(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.supprimer_objectif(id).map_err(msg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise, Operation, OperationId, TypeCompte};

    #[test]
    fn progression_selon_le_solde_du_compte() {
        let auj = date::nouvelle(2027, 1, 1).unwrap();
        let mut f = Fichier::en_memoire().unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Livret A",
                TypeCompte::LivretA,
                Devise::EUR,
                Montant::centimes(30_000),
                date::nouvelle(2026, 1, 1).unwrap(),
            ))
            .unwrap();
        let versement = |jour, centimes| {
            Operation::nouvelle(OperationId(0), c, jour, Montant::centimes(centimes))
        };
        f.ajouter_operation(&versement(auj, 10_000)).unwrap();
        // Un versement futur ne compte pas encore.
        f.ajouter_operation(&versement(date::nouvelle(2027, 2, 1).unwrap(), 5_000))
            .unwrap();
        let mut saisie = ObjectifForm {
            id: 0,
            nom: "Vacances".into(),
            compte_id: c.0,
            montant: "1 000".into(),
            date_cible: "2027-07-01".into(),
        };
        saisie.id = enregistrer(&mut f, &saisie, auj).unwrap();
        let l = lister(&f, auj).unwrap();
        assert_eq!((l.len(), l[0].pourcent), (1, 40));
        assert_eq!(l[0].par_mois.as_deref(), Some("100,00 €"));

        saisie.montant = "abc".into();
        assert!(enregistrer(&mut f, &saisie, auj).is_err());
        saisie.montant = "500".into();
        saisie.date_cible = "2026-12-31".into();
        assert!(enregistrer(&mut f, &saisie, auj).is_ok());
        assert_eq!(lister(&f, auj).unwrap()[0].etat, EtatObjectif::DatePassee);
        saisie.id = 0;
        saisie.date_cible = "2027-08-01".into();
        let refus = enregistrer(&mut f, &saisie, auj).unwrap_err();
        assert!(refus.contains("déjà un objectif"), "{refus}");
        saisie.date_cible = "2026-12-31".into();
        assert!(enregistrer(&mut f, &saisie, auj).is_err());

        f.fermer_compte(c, true).unwrap();
        assert!(lister(&f, auj).unwrap().is_empty());
    }
}

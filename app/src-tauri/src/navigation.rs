//! Barre latérale des comptes (façon Money), en-tête du compte dans le registre et recherche
//! globale (Ctrl+K). Rien n'est calculé ici qui ne le soit déjà ailleurs : soldes de
//! `pointo_core::solde`, prévision de `crate::prevision`, recherche du registre.

use std::collections::HashMap;

use pointo_core::date::{self, Date};
use pointo_core::{Compte, CompteId, ModeEcheance, Montant};
use pointo_store::operations::Filtre;
use pointo_store::rangement::TriComptes;
use pointo_store::Fichier;
use serde::Serialize;

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Un compte dans la barre latérale et dans l'en-tête de son registre.
#[derive(Debug, Serialize)]
pub struct ResumeCompte {
    pub id: i64,
    pub nom: String,
    pub type_compte: pointo_core::TypeCompte,
    pub libelle_type: &'static str,
    pub banque: String,
    pub numero_masque: String,
    pub devise: String,
    pub solde_actuel: String,
    pub actuel_centimes: i64,
    pub solde_pointe: String,
    pub solde_a_venir: String,
    /// Solde prévu le dernier jour du mois (opérations futures et échéances comprises).
    pub solde_fin_de_mois: String,
    pub fin_de_mois_centimes: i64,
    pub dernier_import: Option<String>,
    pub rapprochement_en_cours: bool,
    /// Date du relevé du dernier rapprochement terminé.
    pub dernier_rapprochement: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct GroupeResume {
    /// Catégorie de comptes (Gérer › Comptes).
    pub id: i64,
    pub titre: String,
    pub comptes: Vec<ResumeCompte>,
}

#[derive(Debug, Serialize)]
pub struct ResumeComptes {
    /// Catégories non vides, dans l'ordre choisi ; comptes triés selon `tri`.
    pub groupes: Vec<GroupeResume>,
    pub tri: TriComptes,
    /// Patrimoine converti dans la devise de référence ; `None` si un taux manque.
    pub patrimoine: Option<String>,
    pub patrimoine_centimes: Option<i64>,
    /// Rappels d'échéance dont la date est passée.
    pub echeances_en_retard: usize,
    /// Rappels à valider aujourd'hui ou en retard (badge de l'Échéancier).
    pub echeances_a_valider: usize,
}

pub fn construire_resume(f: &Fichier, aujourd_hui: Date) -> Resultat<ResumeComptes> {
    let mut elements: Vec<(Compte, ResumeCompte)> = Vec::new();
    let mut patrimoine = Some(Montant::ZERO);
    for c in f.lister_comptes().map_err(msg)? {
        if c.ferme {
            continue;
        }
        let s = crate::placements::avec_titres(
            f,
            c.id,
            f.soldes_du_compte(&c, aujourd_hui).map_err(msg)?,
            aujourd_hui,
        )?;
        let fin = crate::prevision::solde_fin_de_mois(f, c.id, aujourd_hui)?
            + f.valeur_titres(c.id, aujourd_hui).map_err(msg)?;
        patrimoine = match (
            patrimoine,
            f.convertir_en_reference(s.actuel, c.devise, aujourd_hui)
                .map_err(msg)?,
        ) {
            (Some(p), Some(m)) => Some(p + m),
            _ => None,
        };
        let historique = f.historique_rapprochements(c.id).map_err(msg)?;
        let resume = ResumeCompte {
            id: c.id.0,
            nom: c.nom.clone(),
            type_compte: c.type_compte,
            libelle_type: c.type_compte.libelle(),
            banque: c.banque.clone().unwrap_or_default(),
            numero_masque: c.numero_masque().unwrap_or_default(),
            devise: c.devise.code().to_owned(),
            solde_actuel: s.actuel.formater(c.devise),
            actuel_centimes: s.actuel.en_centimes(),
            solde_pointe: s.pointe.formater(c.devise),
            solde_a_venir: s.a_venir.formater(c.devise),
            solde_fin_de_mois: fin.formater(c.devise),
            fin_de_mois_centimes: fin.en_centimes(),
            dernier_import: f
                .date_dernier_import(c.id)
                .map_err(msg)?
                .map(|d| d.to_string()),
            rapprochement_en_cours: f.rapprochement_en_cours(c.id).map_err(msg)?.is_some(),
            dernier_rapprochement: historique
                .iter()
                .map(|r| r.date_releve)
                .max()
                .map(|d| d.to_string()),
        };
        elements.push((c, resume));
    }
    let tri = f.tri_comptes().map_err(msg)?;
    let groupes = crate::rangement::regrouper(f, elements, tri, |r| r.actuel_centimes)?
        .into_iter()
        .filter(|(_, comptes)| !comptes.is_empty())
        .map(|(r, comptes)| GroupeResume {
            id: r.id,
            titre: r.nom,
            comptes,
        })
        .collect();
    let reference = f.devise_reference().map_err(msg)?;
    let rappels: Vec<_> = f
        .echeances_dues(aujourd_hui)
        .map_err(msg)?
        .into_iter()
        .filter(|o| o.mode == ModeEcheance::Rappel)
        .collect();
    Ok(ResumeComptes {
        groupes,
        tri,
        patrimoine: patrimoine.map(|p| p.formater(reference)),
        patrimoine_centimes: patrimoine.map(Montant::en_centimes),
        echeances_en_retard: rappels.iter().filter(|o| o.date < aujourd_hui).count(),
        echeances_a_valider: rappels.len(),
    })
}

#[tauri::command(async)]
pub fn resume_comptes(etat: tauri::State<'_, Etat>) -> Resultat<ResumeComptes> {
    etat.avec(|s| construire_resume(s.fichier()?, date::aujourd_hui()))
}

/// Une opération trouvée par la recherche globale (Ctrl+K).
#[derive(Debug, Serialize)]
pub struct OperationTrouvee {
    pub id: i64,
    pub compte_id: i64,
    pub compte: String,
    pub date: String,
    pub tiers: String,
    pub categorie: String,
    pub memo: String,
    pub montant: String,
    pub centimes: i64,
}

/// Opérations de tous les comptes ouverts qui contiennent `texte` (tiers, mémo, libellé,
/// n° de chèque, catégorie), les plus récentes d'abord.
pub fn rechercher(f: &Fichier, texte: &str, limite: usize) -> Resultat<Vec<OperationTrouvee>> {
    let texte = texte.trim();
    if texte.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let filtre = Filtre {
        texte: Some(texte.to_owned()),
        ..Filtre::default()
    };
    let comptes: HashMap<i64, Compte> = f
        .lister_comptes()
        .map_err(msg)?
        .into_iter()
        .filter(|c| !c.ferme)
        .map(|c| (c.id.0, c))
        .collect();
    let ids: Vec<CompteId> = comptes.values().map(|c| c.id).collect();
    // Les plus récentes de tous les comptes ouverts, lues directement : seules `limite`
    // opérations sont chargées, au lieu du registre complet de chaque compte.
    let mut trouvees = Vec::new();
    for l in f
        .rechercher_operations(&filtre, &ids, limite)
        .map_err(msg)?
    {
        let o = &l.operation;
        let Some(c) = comptes.get(&o.compte_id.0) else {
            continue;
        };
        trouvees.push(OperationTrouvee {
            id: o.id.0,
            compte_id: c.id.0,
            compte: c.nom.clone(),
            date: o.date.to_string(),
            tiers: l
                .tiers
                .clone()
                .or_else(|| o.libelle_bancaire.clone())
                .unwrap_or_default(),
            categorie: l.categorie.clone().unwrap_or_default(),
            memo: o.memo.clone(),
            montant: o.montant.formater(c.devise),
            centimes: o.montant.en_centimes(),
        });
    }
    trouvees.sort_by(|a, b| (&b.date, b.id).cmp(&(&a.date, a.id)));
    trouvees.truncate(limite);
    Ok(trouvees)
}

#[tauri::command(async)]
pub fn rechercher_operations(
    etat: tauri::State<'_, Etat>,
    texte: String,
) -> Resultat<Vec<OperationTrouvee>> {
    etat.avec(|s| rechercher(s.fichier()?, &texte, 12))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour() -> Date {
        date::nouvelle(2026, 11, 20).unwrap()
    }

    #[test]
    fn resume_de_la_demonstration() {
        let f = Fichier::demonstration(jour()).unwrap();
        let r = construire_resume(&f, jour()).unwrap();
        assert_eq!(r.groupes[0].titre, "Comptes courants");
        assert!(r.patrimoine.is_some());
        let total: i64 = r
            .groupes
            .iter()
            .flat_map(|g| &g.comptes)
            .map(|c| c.actuel_centimes)
            .sum();
        assert_eq!(r.patrimoine_centimes, Some(total));
    }

    #[test]
    fn recherche_dans_tous_les_comptes() {
        let f = Fichier::demonstration(jour()).unwrap();
        assert!(
            rechercher(&f, "a", 10).unwrap().is_empty(),
            "au moins 2 lettres"
        );
        let tiers = f.lister_tiers().unwrap();
        let nom = &tiers[0].nom;
        let r = rechercher(&f, &nom[..3.min(nom.len())], 5).unwrap();
        assert!(!r.is_empty());
        assert!(r.len() <= 5);
        assert!(r.windows(2).all(|w| w[0].date >= w[1].date));
    }
}

//! Rangement des comptes (Gérer › Comptes, barre latérale) : catégories de comptes, ordre des
//! comptes et mode de tri, enregistrés dans le fichier (`pointo_store::rangement`).

use std::collections::HashMap;

use pointo_core::{Compte, CompteId, TypeCompte};
use pointo_store::rangement::{RubriqueCompte, TriComptes};
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Range des éléments (un par compte) dans les catégories, dans l'ordre des catégories, puis
/// dans chacune selon `tri`. `solde` donne le solde actuel d'un élément, en centimes. Les
/// catégories vides sont gardées (l'écran Comptes les montre ; la barre latérale les saute).
pub fn regrouper<T>(
    f: &Fichier,
    elements: Vec<(Compte, T)>,
    tri: TriComptes,
    solde: impl Fn(&T) -> i64,
) -> Resultat<Vec<(RubriqueCompte, Vec<T>)>> {
    let rubriques = f.lister_rubriques().map_err(msg)?;
    let comptes: Vec<Compte> = elements.iter().map(|(c, _)| c.clone()).collect();
    let places = f.places_des_comptes(&comptes, &rubriques).map_err(msg)?;
    let activites = if tri == TriComptes::Activite {
        f.dernieres_activites().map_err(msg)?
    } else {
        HashMap::new()
    };
    let rang_type = |t: TypeCompte| TypeCompte::TOUS.iter().position(|x| *x == t);
    let mut par_rubrique: HashMap<i64, Vec<(Compte, T)>> = HashMap::new();
    for (c, t) in elements {
        let r = places.get(&c.id).map(|p| p.rubrique).unwrap_or(0);
        par_rubrique.entry(r).or_default().push((c, t));
    }
    let nom = |c: &Compte| c.nom.to_lowercase();
    let mut resultat = Vec::new();
    for r in rubriques {
        let mut dedans = par_rubrique.remove(&r.id).unwrap_or_default();
        let position = |c: &Compte| places.get(&c.id).map(|p| p.position).unwrap_or(i64::MAX);
        match tri {
            TriComptes::Manuel => dedans.sort_by_key(|a| (position(&a.0), nom(&a.0))),
            TriComptes::Nom => dedans.sort_by_key(|a| (nom(&a.0), a.0.id)),
            TriComptes::Solde => {
                dedans.sort_by(|a, b| (solde(&b.1), nom(&a.0)).cmp(&(solde(&a.1), nom(&b.0))))
            }
            TriComptes::Type => dedans.sort_by(|a, b| {
                (rang_type(a.0.type_compte), nom(&a.0))
                    .cmp(&(rang_type(b.0.type_compte), nom(&b.0)))
            }),
            TriComptes::Activite => dedans.sort_by(|a, b| {
                // Le plus récent d'abord ; les comptes sans opération à la fin, par nom.
                let da = activites.get(&a.0.id);
                let db = activites.get(&b.0.id);
                db.cmp(&da).then_with(|| nom(&a.0).cmp(&nom(&b.0)))
            }),
        }
        resultat.push((r, dedans.into_iter().map(|(_, t)| t).collect()));
    }
    Ok(resultat)
}

/// Un compte dans l'écran de rangement.
#[derive(Debug, Serialize)]
pub struct CompteRange {
    pub id: i64,
    pub nom: String,
    pub libelle_type: &'static str,
    pub ferme: bool,
}

#[derive(Debug, Serialize)]
pub struct RubriqueDto {
    pub id: i64,
    pub nom: String,
    pub comptes: Vec<CompteRange>,
}

#[derive(Debug, Serialize)]
pub struct RangementDto {
    pub tri: TriComptes,
    /// Compte par défaut (utilisé par l'assistant pour ajouter une opération).
    pub defaut: Option<i64>,
    pub rubriques: Vec<RubriqueDto>,
}

/// Le rangement dans l'ordre manuel (celui qu'on modifie), comptes fermés compris.
pub fn construire_rangement(f: &Fichier) -> Resultat<RangementDto> {
    let comptes = f.lister_comptes().map_err(msg)?;
    let elements = comptes
        .into_iter()
        .map(|c| {
            let r = CompteRange {
                id: c.id.0,
                nom: c.nom.clone(),
                libelle_type: c.type_compte.libelle(),
                ferme: c.ferme,
            };
            (c, r)
        })
        .collect();
    Ok(RangementDto {
        tri: f.tri_comptes().map_err(msg)?,
        defaut: f.compte_par_defaut().map_err(msg)?.map(|c| c.0),
        rubriques: regrouper(f, elements, TriComptes::Manuel, |_| 0)?
            .into_iter()
            .map(|(r, comptes)| RubriqueDto {
                id: r.id,
                nom: r.nom,
                comptes,
            })
            .collect(),
    })
}

#[tauri::command(async)]
pub fn rangement_comptes(etat: tauri::State<'_, Etat>) -> Resultat<RangementDto> {
    etat.avec(|s| construire_rangement(s.fichier()?))
}

/// Une catégorie et ses comptes, dans l'ordre voulu.
#[derive(Debug, Deserialize)]
pub struct PlanRubrique {
    pub rubrique: i64,
    pub comptes: Vec<i64>,
}

/// Enregistre l'ordre des catégories et des comptes (un seul Ctrl+Z).
#[tauri::command(async)]
pub fn ranger_comptes(
    etat: tauri::State<'_, Etat>,
    plan: Vec<PlanRubrique>,
) -> Resultat<RangementDto> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        let plan: Vec<(i64, Vec<CompteId>)> = plan
            .into_iter()
            .map(|p| (p.rubrique, p.comptes.into_iter().map(CompteId).collect()))
            .collect();
        f.ranger_comptes(&plan).map_err(msg)?;
        construire_rangement(f)
    })
}

#[tauri::command(async)]
pub fn creer_rubrique(etat: tauri::State<'_, Etat>, nom: String) -> Resultat<RangementDto> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        f.creer_rubrique(&nom).map_err(msg)?;
        construire_rangement(f)
    })
}

#[tauri::command(async)]
pub fn renommer_rubrique(
    etat: tauri::State<'_, Etat>,
    id: i64,
    nom: String,
) -> Resultat<RangementDto> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        f.renommer_rubrique(id, &nom).map_err(msg)?;
        construire_rangement(f)
    })
}

#[tauri::command(async)]
pub fn supprimer_rubrique(
    etat: tauri::State<'_, Etat>,
    id: i64,
    destination: Option<i64>,
) -> Resultat<RangementDto> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        f.supprimer_rubrique(id, destination).map_err(msg)?;
        construire_rangement(f)
    })
}

/// Choisit le compte par défaut (`None` : aucun).
#[tauri::command(async)]
pub fn definir_compte_par_defaut(
    etat: tauri::State<'_, Etat>,
    id: Option<i64>,
) -> Resultat<RangementDto> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        f.definir_compte_par_defaut(id.map(CompteId)).map_err(msg)?;
        construire_rangement(f)
    })
}

#[tauri::command(async)]
pub fn definir_tri_comptes(etat: tauri::State<'_, Etat>, tri: TriComptes) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.definir_tri_comptes(tri).map_err(msg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{date, Montant, Operation, OperationId};

    fn jour() -> pointo_core::Date {
        date::nouvelle(2026, 11, 20).unwrap()
    }

    fn compte(f: &mut Fichier, nom: &str, t: TypeCompte) -> Compte {
        let c = Compte::nouveau(
            CompteId(0),
            nom,
            t,
            pointo_core::Devise::EUR,
            Montant::ZERO,
            jour(),
        );
        let id = f.creer_compte(&c).unwrap();
        f.obtenir_compte(id).unwrap()
    }

    fn noms(f: &Fichier, comptes: &[(Compte, i64)], tri: TriComptes) -> Vec<Vec<String>> {
        regrouper(
            f,
            comptes
                .iter()
                .map(|(c, s)| (c.clone(), (c.nom.clone(), *s)))
                .collect(),
            tri,
            |(_, s)| *s,
        )
        .unwrap()
        .into_iter()
        .map(|(_, v)| v.into_iter().map(|(n, _)| n).collect())
        .collect()
    }

    #[test]
    fn chaque_tri_dans_chaque_categorie() {
        let mut f = Fichier::en_memoire().unwrap();
        let b = compte(&mut f, "banque", TypeCompte::CompteCourant);
        let e = compte(&mut f, "Espèces", TypeCompte::Especes);
        let a = compte(&mut f, "Avenir", TypeCompte::CarteDebitDiffere);
        let l = compte(&mut f, "Livret", TypeCompte::LivretA);
        f.ajouter_operation(&Operation::nouvelle(
            OperationId(0),
            e.id,
            jour(),
            Montant::centimes(-5),
        ))
        .unwrap();
        let liste = [(b, 300), (e, -20), (a, 1_000), (l, 50)];
        let premiere = |tri| noms(&f, &liste, tri)[0].clone();
        assert_eq!(
            premiere(TriComptes::Manuel),
            ["banque", "Espèces", "Avenir"]
        );
        assert_eq!(premiere(TriComptes::Nom), ["Avenir", "banque", "Espèces"]);
        assert_eq!(premiere(TriComptes::Solde), ["Avenir", "banque", "Espèces"]);
        assert_eq!(premiere(TriComptes::Type), ["banque", "Avenir", "Espèces"]);
        assert_eq!(
            premiere(TriComptes::Activite),
            ["Espèces", "Avenir", "banque"]
        );
        // Les autres catégories gardent leur place, vides comprises.
        let toutes = noms(&f, &liste, TriComptes::Nom);
        assert_eq!(toutes.len(), 5);
        assert_eq!(toutes[1], ["Livret"]);
    }

    #[test]
    fn rangement_avec_les_comptes_fermes() {
        let mut f = Fichier::en_memoire().unwrap();
        let c = compte(&mut f, "Ancien", TypeCompte::CompteCourant);
        f.fermer_compte(c.id, true).unwrap();
        let r = construire_rangement(&f).unwrap();
        assert_eq!(r.tri, TriComptes::Manuel);
        assert_eq!(r.rubriques[0].nom, "Comptes courants");
        assert!(r.rubriques[0].comptes[0].ferme);
    }
}

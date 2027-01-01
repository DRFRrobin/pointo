//! Commandes du registre et des référentiels : opérations, tiers, catégories, règles, taux de
//! change, virements, pièces jointes, annuler / rétablir (étape 1a).
//!
//! Les formulaires échangent des **textes** (« 12,50 », `2026-11-29`) : la validation et les
//! messages en français sont ici, la logique métier reste dans `pointo-core` / `pointo-store`.

use std::collections::HashSet;

use pointo_core::date::Date;
use pointo_core::regle::{ChampRegle, OperateurRegle, Regle, Sujet};
use pointo_core::{
    CategorieId, CompteId, Devise, EtatPointage, LigneVentilation, Montant, MoyenPaiement,
    NatureCategorie, Operation, OperationId, RegleId, TiersId, VirementId,
};
use pointo_store::operations::{Classement, ColonneTri, Filtre};
use pointo_store::virements::DemandeVirement;
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

fn texte_vide(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

fn date_de(texte: &str, quoi: &str) -> Resultat<Date> {
    texte
        .trim()
        .parse()
        .map_err(|_| format!("{quoi} invalide : « {texte} » (attendu : AAAA-MM-JJ)."))
}

fn montant_de(texte: &str, devise: Devise, quoi: &str) -> Resultat<Montant> {
    Montant::analyser(texte, devise).map_err(|_| format!("{quoi} invalide : « {texte} »."))
}

// --- Registre -------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct LigneRegistreDto {
    pub id: i64,
    pub date: String,
    /// Tiers, sinon libellé bancaire.
    pub tiers: String,
    pub libelle_bancaire: Option<String>,
    pub categorie: String,
    pub memo: String,
    pub montant: String,
    pub centimes: i64,
    pub solde: String,
    pub solde_centimes: i64,
    pub etat: EtatPointage,
    pub symbole: &'static str,
    pub moyen_paiement: Option<MoyenPaiement>,
    pub numero: String,
    pub virement: bool,
    /// Virement : compte d'où part l'argent et compte où il arrive.
    pub virement_de: Option<String>,
    pub virement_vers: Option<String>,
    /// Virement avec un bénéficiaire externe : une seule opération, `virement` reste faux.
    pub externe: bool,
    pub ventilee: bool,
    pub devise_origine: Option<String>,
    /// Nombre de pièces jointes (trombone dans le registre).
    pub pieces: i64,
    /// Premier PDF joint : le trombone l'ouvre directement dans la visionneuse.
    pub pdf: Option<i64>,
}

/// Filtres du registre tels que saisis (tous facultatifs).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct FiltreForm {
    pub texte: String,
    pub montant_exact: String,
    pub montant_min: String,
    pub montant_max: String,
    pub du: String,
    pub au: String,
    pub categorie_id: Option<i64>,
    pub etat: Option<EtatPointage>,
}

impl FiltreForm {
    fn vers_filtre(&self, devise: Devise) -> Resultat<Filtre> {
        let m = |t: &str, q: &str| -> Resultat<Option<i64>> {
            texte_vide(t)
                .map(|t| montant_de(&t, devise, q).map(Montant::en_centimes))
                .transpose()
        };
        let d = |t: &str, q: &str| texte_vide(t).map(|t| date_de(&t, q)).transpose();
        Ok(Filtre {
            texte: texte_vide(&self.texte),
            montant_exact: m(&self.montant_exact, "Montant exact")?,
            montant_min: m(&self.montant_min, "Montant minimum")?,
            montant_max: m(&self.montant_max, "Montant maximum")?,
            du: d(&self.du, "Date de début")?,
            au: d(&self.au, "Date de fin")?,
            categorie: self.categorie_id.map(CategorieId),
            tiers: None,
            etat: self.etat,
        })
    }
}

/// Virement vers (ou depuis) un bénéficiaire : payé par virement, sans second compte Pointo.
fn est_virement_externe(o: &Operation, beneficiaires: &HashSet<TiersId>) -> bool {
    !o.est_virement()
        && o.moyen_paiement == Some(MoyenPaiement::Virement)
        && o.tiers_id.is_some_and(|t| beneficiaires.contains(&t))
}

pub fn construire_registre(
    f: &Fichier,
    compte: CompteId,
    filtre: &FiltreForm,
    tri: ColonneTri,
    decroissant: bool,
) -> Resultat<Vec<LigneRegistreDto>> {
    let infos = f.obtenir_compte(compte).map_err(msg)?;
    let devise = infos.devise;
    let filtre = filtre.vers_filtre(devise)?;
    let lignes = f.registre(compte, &filtre, tri, decroissant).map_err(msg)?;
    let pieces = f.resume_pieces().map_err(msg)?;
    let beneficiaires = f.beneficiaires().map_err(msg)?;
    Ok(lignes
        .into_iter()
        .map(|l| {
            let o = &l.operation;
            let externe = est_virement_externe(o, &beneficiaires);
            let (virement_de, virement_vers) = match (&l.virement, &l.tiers) {
                (Some((de, vers)), _) => (Some(de.clone()), Some(vers.clone())),
                (None, Some(t)) if externe && o.montant.en_centimes() < 0 => {
                    (Some(infos.nom.clone()), Some(t.clone()))
                }
                (None, Some(t)) if externe => (Some(t.clone()), Some(infos.nom.clone())),
                _ => (None, None),
            };
            LigneRegistreDto {
                id: o.id.0,
                date: o.date.to_string(),
                tiers: l
                    .tiers
                    .clone()
                    .or_else(|| o.libelle_bancaire.clone())
                    .unwrap_or_default(),
                libelle_bancaire: o.libelle_bancaire.clone(),
                categorie: l.categorie.clone().unwrap_or_default(),
                memo: o.memo.clone(),
                montant: o.montant.formater_nombre(devise),
                centimes: o.montant.en_centimes(),
                solde: l.solde_courant.formater_nombre(devise),
                solde_centimes: l.solde_courant.en_centimes(),
                etat: o.etat,
                symbole: o.etat.symbole(),
                moyen_paiement: o.moyen_paiement,
                numero: o.numero.clone().unwrap_or_default(),
                virement: o.est_virement(),
                virement_de,
                virement_vers,
                externe,
                ventilee: !o.ventilation.is_empty(),
                devise_origine: o.origine.map(|x| x.devise.code().to_owned()),
                pieces: pieces.get(&o.id).map_or(0, |p| p.nombre),
                pdf: pieces.get(&o.id).and_then(|p| p.premier_pdf),
            }
        })
        .collect())
}

#[tauri::command(async)]
pub fn registre(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    filtre: FiltreForm,
    tri: ColonneTri,
    decroissant: bool,
) -> Resultat<Vec<LigneRegistreDto>> {
    etat.avec(|s| construire_registre(s.fichier()?, CompteId(compte_id), &filtre, tri, decroissant))
}

// --- Saisie d'une opération -----------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LigneVentilationForm {
    /// Catégorie, ou vide pour une ligne de virement.
    #[serde(default)]
    pub categorie_id: Option<i64>,
    /// Compte vers lequel la ligne vire sa part (façon Money), au lieu d'une catégorie.
    #[serde(default)]
    pub compte_virement: Option<i64>,
    pub montant: String,
    #[serde(default)]
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OperationForm {
    /// 0 pour une nouvelle opération.
    pub id: i64,
    pub compte_id: i64,
    pub date: String,
    #[serde(default)]
    pub tiers: String,
    /// Dans la devise du compte ; peut rester vide si montant d'origine et taux sont donnés.
    #[serde(default)]
    pub montant: String,
    #[serde(default)]
    pub moyen_paiement: Option<MoyenPaiement>,
    #[serde(default)]
    pub numero: String,
    #[serde(default)]
    pub memo: String,
    #[serde(default)]
    pub categorie_id: Option<i64>,
    #[serde(default)]
    pub ventilation: Vec<LigneVentilationForm>,
    #[serde(default)]
    pub etat: Option<EtatPointage>,
    #[serde(default)]
    pub virement_id: Option<i64>,
    /// Opération en devise étrangère (F-10) : code, montant d'origine, taux (vide = dernier taux saisi).
    #[serde(default)]
    pub origine_devise: String,
    #[serde(default)]
    pub origine_montant: String,
    #[serde(default)]
    pub origine_taux: String,
    #[serde(default)]
    pub libelle_bancaire: Option<String>,
    /// Ligne miroir d'une ventilation-virement : le compte de l'opération d'origine (lecture
    /// seule ; elle se modifie là-bas).
    #[serde(default)]
    pub ventilation_source: Option<String>,
    /// Achat, vente ou dividende de titres (lecture seule : se gère dans l'écran Placements).
    #[serde(default)]
    pub placement: bool,
    /// Virement avec un bénéficiaire externe (lecture seule : déduit du tiers et du moyen).
    #[serde(default)]
    pub externe: bool,
    /// Saisie depuis l'onglet « Virement » : le tiers est rangé parmi les bénéficiaires.
    #[serde(default, skip_serializing)]
    pub marquer_beneficiaire: bool,
}

fn operation_en_form(f: &Fichier, o: &Operation) -> Resultat<OperationForm> {
    let compte = f.obtenir_compte(o.compte_id).map_err(msg)?;
    let tiers = match o.tiers_id {
        Some(t) => f
            .lister_tiers()
            .map_err(msg)?
            .into_iter()
            .find(|x| x.id == t)
            .map(|x| x.nom)
            .unwrap_or_default(),
        None => String::new(),
    };
    Ok(OperationForm {
        id: o.id.0,
        compte_id: o.compte_id.0,
        date: o.date.to_string(),
        tiers,
        montant: o.montant.formater_nombre(compte.devise),
        moyen_paiement: o.moyen_paiement,
        numero: o.numero.clone().unwrap_or_default(),
        memo: o.memo.clone(),
        categorie_id: o.categorie_id.map(|c| c.0),
        ventilation: o
            .ventilation
            .iter()
            .map(|l| LigneVentilationForm {
                categorie_id: l.categorie_id.map(|c| c.0),
                compte_virement: l.compte_virement.map(|c| c.0),
                montant: l.montant.formater_nombre(compte.devise),
                memo: l.memo.clone(),
            })
            .collect(),
        etat: Some(o.etat),
        virement_id: o.virement_id.map(|v| v.0),
        origine_devise: o
            .origine
            .map(|x| x.devise.code().to_owned())
            .unwrap_or_default(),
        origine_montant: o
            .origine
            .map(|x| x.montant.formater_nombre(x.devise))
            .unwrap_or_default(),
        origine_taux: o
            .origine
            .map(|x| pointo_core::change::formater_taux(x.taux_micro))
            .unwrap_or_default(),
        libelle_bancaire: o.libelle_bancaire.clone(),
        ventilation_source: match o.ventilation_source {
            Some(source) => {
                let origine = f.obtenir_operation(source).map_err(msg)?;
                Some(f.obtenir_compte(origine.compte_id).map_err(msg)?.nom)
            }
            None => None,
        },
        placement: f.mouvement_de_operation(o.id).map_err(msg)?.is_some(),
        externe: est_virement_externe(o, &f.beneficiaires().map_err(msg)?),
        marquer_beneficiaire: false,
    })
}

/// Valide un formulaire et construit l'opération (sans le tiers, résolu à l'enregistrement).
fn form_vers_operation(
    f: &Fichier,
    form: &OperationForm,
    base: Option<Operation>,
) -> Resultat<Operation> {
    let compte = f.obtenir_compte(CompteId(form.compte_id)).map_err(msg)?;
    let date = date_de(&form.date, "Date")?;
    let origine = match texte_vide(&form.origine_devise) {
        None => None,
        Some(code) => {
            let devise = Devise::nouvelle(&code.to_uppercase()).map_err(msg)?;
            let montant = montant_de(&form.origine_montant, devise, "Montant d'origine")?;
            let taux = match texte_vide(&form.origine_taux) {
                Some(t) => pointo_core::change::analyser_taux(&t).map_err(msg)?,
                None => f
                    .taux_pour(devise, date)
                    .map_err(msg)?
                    .ok_or_else(|| format!("Aucun taux de change saisi pour {code} : saisissez-le d'abord ou indiquez-le ici."))?,
            };
            Some(pointo_core::operation::MontantOrigine {
                devise,
                montant,
                taux_micro: taux,
            })
        }
    };
    let montant = match (texte_vide(&form.montant), origine) {
        (Some(m), _) => montant_de(&m, compte.devise, "Montant")?,
        (None, Some(o)) => pointo_core::change::convertir(o.montant, o.taux_micro).map_err(msg)?,
        (None, None) => return Err("Le montant est obligatoire.".into()),
    };
    let mut op =
        base.unwrap_or_else(|| Operation::nouvelle(OperationId(0), compte.id, date, montant));
    op.compte_id = compte.id;
    op.date = date;
    op.montant = montant;
    op.origine = origine;
    op.moyen_paiement = form.moyen_paiement;
    op.numero = texte_vide(&form.numero);
    op.memo.clone_from(&form.memo);
    op.categorie_id = form.categorie_id.map(CategorieId);
    op.ventilation = form
        .ventilation
        .iter()
        .map(|l| {
            let compte_virement = l.compte_virement.map(CompteId);
            let categorie_id = if compte_virement.is_some() {
                None
            } else {
                Some(CategorieId(l.categorie_id.ok_or(
                    "Chaque ligne de ventilation a une catégorie ou un compte de destination.",
                )?))
            };
            Ok(LigneVentilation {
                categorie_id,
                montant: montant_de(&l.montant, compte.devise, "Montant de la ventilation")?,
                memo: l.memo.clone(),
                article: None,
                compte_virement,
            })
        })
        .collect::<Resultat<_>>()?;
    if !op.ventilation.is_empty() {
        op.categorie_id = None;
        pointo_core::ventilation::verifier(op.montant, &op.ventilation).map_err(msg)?;
    }
    if let Some(e) = form.etat {
        op.etat = e;
    }
    Ok(op)
}

/// Enregistre une opération (création si `id` = 0) : crée le tiers à la volée (F-14) et applique
/// les règles d'affectation si aucune catégorie n'est choisie (F-20). Un seul Ctrl+Z défait tout.
pub fn enregistrer_operation_dans(
    f: &mut Fichier,
    form: &OperationForm,
    confirme: bool,
) -> Resultat<i64> {
    let base = if form.id == 0 {
        None
    } else {
        Some(f.obtenir_operation(OperationId(form.id)).map_err(msg)?)
    };
    let mut op = form_vers_operation(f, form, base)?;
    let nom_tiers = texte_vide(&form.tiers);
    f.en_un_lot(|f| {
        if let Some(nom) = &nom_tiers {
            let id = f.tiers_ou_creer(nom)?;
            op.tiers_id = Some(id);
            if form.marquer_beneficiaire {
                f.definir_beneficiaire(id, true)?;
            }
        } else {
            op.tiers_id = None;
        }
        // Sans tiers, une règle sur le mémo, le montant ou le compte peut encore s'appliquer.
        if op.categorie_id.is_none() && op.ventilation.is_empty() && op.virement_id.is_none() {
            let libelles: Vec<&str> = nom_tiers.iter().map(String::as_str).collect();
            let regle = f.appliquer_regles(&Sujet {
                libelles: &libelles,
                memo: &op.memo,
                montant: Some(op.montant),
                compte: Some(op.compte_id),
            })?;
            op.categorie_id = regle.and_then(|r| r.categorie);
        }
        if form.id == 0 {
            Ok(f.ajouter_operation(&op)?.0)
        } else {
            f.modifier_operation(&op, confirme)?;
            Ok(op.id.0)
        }
    })
    .map_err(msg)
}

#[tauri::command(async)]
pub fn detail_operation(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<OperationForm> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let o = f.obtenir_operation(OperationId(id)).map_err(msg)?;
        operation_en_form(f, &o)
    })
}

#[tauri::command(async)]
pub fn enregistrer_operation(
    etat: tauri::State<'_, Etat>,
    operation: OperationForm,
    confirme: bool,
) -> Resultat<i64> {
    etat.avec(|s| enregistrer_operation_dans(s.fichier_mut()?, &operation, confirme))
}

#[tauri::command(async)]
pub fn supprimer_operation(etat: tauri::State<'_, Etat>, id: i64, confirme: bool) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .supprimer_operation(OperationId(id), confirme)
            .map_err(msg)
    })
}

/// Supprime les opérations sélectionnées dans le registre, en un seul Ctrl+Z.
#[tauri::command(async)]
pub fn supprimer_operations(
    etat: tauri::State<'_, Etat>,
    ids: Vec<i64>,
    confirme: bool,
) -> Resultat<usize> {
    let ids: Vec<OperationId> = ids.into_iter().map(OperationId).collect();
    etat.avec(|s| {
        s.fichier_mut()?
            .supprimer_operations(&ids, confirme)
            .map_err(msg)
    })
}

/// Change la catégorie et / ou le tiers des opérations sélectionnées, en un seul Ctrl+Z.
#[tauri::command(async)]
pub fn classer_operations(
    etat: tauri::State<'_, Etat>,
    ids: Vec<i64>,
    categorie_id: Option<i64>,
    tiers: String,
    confirme: bool,
) -> Resultat<Classement> {
    let ids: Vec<OperationId> = ids.into_iter().map(OperationId).collect();
    etat.avec(|s| {
        s.fichier_mut()?
            .classer_operations(&ids, categorie_id.map(CategorieId), Some(&tiers), confirme)
            .map_err(msg)
    })
}

#[derive(Debug, Serialize)]
pub struct SuggestionDto {
    pub nom: String,
    pub categorie_id: Option<i64>,
    pub montant: Option<String>,
    pub moyen_paiement: Option<MoyenPaiement>,
}

#[tauri::command(async)]
pub fn suggestions_tiers(
    etat: tauri::State<'_, Etat>,
    saisie: String,
    compte_id: i64,
) -> Resultat<Vec<SuggestionDto>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let devise = f.obtenir_compte(CompteId(compte_id)).map_err(msg)?.devise;
        Ok(f.suggerer_tiers(&saisie)
            .map_err(msg)?
            .into_iter()
            .map(|g| SuggestionDto {
                nom: g.tiers.nom,
                categorie_id: g.derniere_categorie.map(|c| c.0),
                montant: g.dernier_montant.map(|m| m.formater_nombre(devise)),
                moyen_paiement: g.dernier_moyen,
            })
            .collect())
    })
}

/// Tiers proposé par le menu du champ Tiers (variantes d'écriture regroupées).
#[derive(Debug, Serialize)]
pub struct TiersProposeDto {
    pub nom: String,
    /// Opérations de ce compte avec ce tiers, dont pointées ou rapprochées.
    pub usages: u32,
    pub pointees: u32,
    /// Autres écritures fusionnées dans cette entrée, pour la recherche.
    pub variantes: Vec<String>,
    pub categorie_id: Option<i64>,
    pub montant: Option<String>,
    pub moyen_paiement: Option<MoyenPaiement>,
}

#[tauri::command(async)]
pub fn tiers_du_compte(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
) -> Resultat<Vec<TiersProposeDto>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let devise = f.obtenir_compte(CompteId(compte_id)).map_err(msg)?.devise;
        Ok(f.tiers_du_compte(CompteId(compte_id))
            .map_err(msg)?
            .into_iter()
            .map(|t| {
                let d = t.derniere.unwrap_or_default();
                TiersProposeDto {
                    nom: t.nom,
                    usages: t.usages,
                    pointees: t.pointees,
                    variantes: t.variantes,
                    categorie_id: d.categorie.map(|c| c.0),
                    montant: d.montant.map(|m| m.formater_nombre(devise)),
                    moyen_paiement: d.moyen,
                }
            })
            .collect())
    })
}

// --- Catégories -----------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct CategorieDto {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub nom: String,
    pub nature: NatureCategorie,
    /// « Parent : Enfant »
    pub libelle: String,
    pub usages: i64,
}

#[tauri::command(async)]
pub fn liste_categories(etat: tauri::State<'_, Etat>) -> Resultat<Vec<CategorieDto>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let libelles = f.libelles_categories().map_err(msg)?;
        let usages = f.usages_categories().map_err(msg)?;
        let mut v: Vec<CategorieDto> = f
            .lister_categories()
            .map_err(msg)?
            .into_iter()
            .map(|c| CategorieDto {
                id: c.id.0,
                parent_id: c.parent_id.map(|p| p.0),
                nature: c.nature,
                libelle: libelles
                    .get(&c.id.0)
                    .cloned()
                    .unwrap_or_else(|| c.nom.clone()),
                usages: usages.get(&c.id.0).copied().unwrap_or(0),
                nom: c.nom,
            })
            .collect();
        v.sort_by_key(|a| a.libelle.to_lowercase());
        Ok(v)
    })
}

#[tauri::command(async)]
pub fn creer_categorie(
    etat: tauri::State<'_, Etat>,
    parent_id: Option<i64>,
    nom: String,
    nature: NatureCategorie,
) -> Resultat<i64> {
    etat.avec(|s| {
        Ok(s.fichier_mut()?
            .creer_categorie(parent_id.map(CategorieId), &nom, nature)
            .map_err(msg)?
            .0)
    })
}

#[tauri::command(async)]
pub fn renommer_categorie(etat: tauri::State<'_, Etat>, id: i64, nom: String) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .renommer_categorie(CategorieId(id), &nom)
            .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn fusionner_categories(etat: tauri::State<'_, Etat>, source: i64, cible: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .fusionner_categories(CategorieId(source), CategorieId(cible))
            .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn supprimer_categorie(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .supprimer_categorie(CategorieId(id))
            .map_err(msg)
    })
}

// --- Règles ---------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize)]
pub struct RegleForm {
    pub id: i64,
    pub champ: ChampRegle,
    pub operateur: OperateurRegle,
    pub valeur: String,
    pub categorie_id: Option<i64>,
    #[serde(default)]
    pub tiers: String,
    pub priorite: i32,
    /// Bornes du montant, sans signe ; vide : pas de condition.
    #[serde(default)]
    pub montant_min: String,
    #[serde(default)]
    pub montant_max: String,
    /// `None` : tous les comptes.
    #[serde(default)]
    pub compte_id: Option<i64>,
}

/// Devise des bornes d'une règle : celle de son compte, sinon celle du fichier.
fn devise_de_regle(f: &Fichier, compte: Option<CompteId>) -> Resultat<Devise> {
    match compte {
        Some(c) => Ok(f.obtenir_compte(c).map_err(msg)?.devise),
        None => f.devise_reference().map_err(msg),
    }
}

#[tauri::command(async)]
pub fn liste_regles(etat: tauri::State<'_, Etat>) -> Resultat<Vec<RegleForm>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let tiers = f.lister_tiers().map_err(msg)?;
        f.lister_regles()
            .map_err(msg)?
            .into_iter()
            .map(|r| {
                let devise = devise_de_regle(f, r.compte)?;
                let borne =
                    |m: Option<Montant>| m.map(|m| m.formater_nombre(devise)).unwrap_or_default();
                Ok(RegleForm {
                    montant_min: borne(r.montant_min),
                    montant_max: borne(r.montant_max),
                    compte_id: r.compte.map(|c| c.0),
                    id: r.id.0,
                    champ: r.champ,
                    operateur: r.operateur,
                    valeur: r.valeur,
                    categorie_id: r.categorie.map(|c| c.0),
                    tiers: r
                        .tiers
                        .and_then(|t| tiers.iter().find(|x| x.id == t).map(|x| x.nom.clone()))
                        .unwrap_or_default(),
                    priorite: r.priorite,
                })
            })
            .collect()
    })
}

#[tauri::command(async)]
pub fn enregistrer_regle(etat: tauri::State<'_, Etat>, regle: RegleForm) -> Resultat<()> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        let compte = regle.compte_id.map(CompteId);
        let devise = devise_de_regle(f, compte)?;
        let borne = |texte: &str, quoi: &str| {
            texte_vide(texte)
                .map(|t| montant_de(&t, devise, quoi).map(Montant::abs))
                .transpose()
        };
        let montant_min = borne(&regle.montant_min, "Montant minimum")?;
        let montant_max = borne(&regle.montant_max, "Montant maximum")?;
        f.en_un_lot(|f| {
            let tiers: Option<TiersId> = match texte_vide(&regle.tiers) {
                Some(nom) => Some(f.tiers_ou_creer(&nom)?),
                None => None,
            };
            let r = Regle {
                id: RegleId(regle.id),
                champ: regle.champ,
                operateur: regle.operateur,
                valeur: regle.valeur.clone(),
                categorie: regle.categorie_id.map(CategorieId),
                tiers,
                priorite: regle.priorite,
                montant_min,
                montant_max,
                compte,
            };
            if regle.id == 0 {
                f.creer_regle(&r).map(|_| ())
            } else {
                f.modifier_regle(&r)
            }
        })
        .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn supprimer_regle(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.supprimer_regle(RegleId(id)).map_err(msg))
}

/// Une opération que les règles changeraient (« Appliquer à l'historique »).
#[derive(Debug, Serialize)]
pub struct ChangementRegleDto {
    pub id: i64,
    pub date: String,
    pub compte: String,
    pub libelle: String,
    pub montant_centimes: i64,
    pub devise: String,
    pub categorie_avant: Option<i64>,
    /// `None` : catégorie inchangée.
    pub categorie_apres: Option<i64>,
    pub tiers_avant: String,
    /// Vide : tiers inchangé.
    pub tiers_apres: String,
    /// Une catégorie ou un tiers déjà choisi serait remplacé.
    pub remplace: bool,
    pub rapprochee: bool,
}

pub fn apercu_regles_dans(f: &Fichier, regle: Option<i64>) -> Resultat<Vec<ChangementRegleDto>> {
    let changements = f
        .apercu_regles_historique(regle.map(RegleId))
        .map_err(msg)?;
    let noms: std::collections::HashMap<i64, String> = f
        .lister_tiers()
        .map_err(msg)?
        .into_iter()
        .map(|t| (t.id.0, t.nom))
        .collect();
    let comptes: std::collections::HashMap<i64, (String, String)> = f
        .lister_comptes()
        .map_err(msg)?
        .into_iter()
        .map(|c| (c.id.0, (c.nom, c.devise.code().to_owned())))
        .collect();
    let nom = |t: Option<TiersId>| t.and_then(|t| noms.get(&t.0).cloned()).unwrap_or_default();
    Ok(changements
        .into_iter()
        .map(|c| {
            let (remplace, rapprochee) = (c.remplace(), c.rapprochee());
            let o = c.operation;
            let (compte, devise) = comptes.get(&o.compte_id.0).cloned().unwrap_or_default();
            let tiers_avant = nom(o.tiers_id);
            ChangementRegleDto {
                id: o.id.0,
                date: o.date.to_string(),
                compte,
                libelle: texte_vide(&tiers_avant)
                    .or(o.libelle_bancaire)
                    .unwrap_or(o.memo),
                montant_centimes: o.montant.en_centimes(),
                devise,
                categorie_avant: o.categorie_id.map(|c| c.0),
                categorie_apres: c.categorie.map(|c| c.0),
                tiers_avant,
                tiers_apres: nom(c.tiers),
                remplace,
                rapprochee,
            }
        })
        .collect())
}

/// Aperçu : rien n'est modifié. `regle` vide : toutes les règles.
#[tauri::command(async)]
pub fn apercu_regles(
    etat: tauri::State<'_, Etat>,
    regle: Option<i64>,
) -> Resultat<Vec<ChangementRegleDto>> {
    etat.avec(|s| apercu_regles_dans(s.fichier()?, regle))
}

/// Applique les règles aux opérations choisies dans l'aperçu, en un seul Ctrl+Z.
#[tauri::command(async)]
pub fn appliquer_regles_historique(
    etat: tauri::State<'_, Etat>,
    regle: Option<i64>,
    operations: Vec<i64>,
) -> Resultat<usize> {
    let choisies: Vec<OperationId> = operations.into_iter().map(OperationId).collect();
    etat.avec(|s| {
        s.fichier_mut()?
            .appliquer_regles_historique(regle.map(RegleId), &choisies)
            .map_err(msg)
    })
}

// --- Taux de change -------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct TauxDto {
    pub devise: String,
    pub date: String,
    pub taux: String,
}

#[derive(Debug, Serialize)]
pub struct DevisesDto {
    pub reference: String,
    pub taux: Vec<TauxDto>,
}

#[tauri::command(async)]
pub fn liste_taux(etat: tauri::State<'_, Etat>) -> Resultat<DevisesDto> {
    etat.avec(|s| {
        let f = s.fichier()?;
        Ok(DevisesDto {
            reference: f.devise_reference().map_err(msg)?.code().to_owned(),
            taux: f
                .lister_taux()
                .map_err(msg)?
                .into_iter()
                .map(|t| TauxDto {
                    devise: t.devise.code().to_owned(),
                    date: t.date.to_string(),
                    taux: pointo_core::change::formater_taux(t.taux_micro),
                })
                .collect(),
        })
    })
}

#[tauri::command(async)]
pub fn definir_taux(
    etat: tauri::State<'_, Etat>,
    devise: String,
    date: String,
    taux: String,
) -> Resultat<()> {
    etat.avec(|s| {
        let devise = Devise::nouvelle(&devise.trim().to_uppercase()).map_err(msg)?;
        let date = date_de(&date, "Date")?;
        let taux = pointo_core::change::analyser_taux(&taux).map_err(msg)?;
        s.fichier_mut()?
            .definir_taux(devise, date, taux)
            .map_err(msg)
    })
}

#[tauri::command(async)]
pub fn supprimer_taux(etat: tauri::State<'_, Etat>, devise: String, date: String) -> Resultat<()> {
    etat.avec(|s| {
        let devise = Devise::nouvelle(&devise).map_err(msg)?;
        s.fichier_mut()?
            .supprimer_taux(devise, date_de(&date, "Date")?)
            .map_err(msg)
    })
}

// --- Virements ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize)]
pub struct VirementForm {
    /// 0 pour un nouveau virement.
    pub id: i64,
    pub date: String,
    pub compte_source: i64,
    pub compte_destination: i64,
    pub montant_debite: String,
    /// Vide = même montant (deux comptes de même devise).
    #[serde(default)]
    pub montant_credite: String,
    #[serde(default)]
    pub memo: String,
}

fn virement_vers_demande(f: &Fichier, v: &VirementForm) -> Resultat<DemandeVirement> {
    let source = f.obtenir_compte(CompteId(v.compte_source)).map_err(msg)?;
    let destination = f
        .obtenir_compte(CompteId(v.compte_destination))
        .map_err(msg)?;
    let debite = montant_de(&v.montant_debite, source.devise, "Montant débité")?.abs();
    let credite = match texte_vide(&v.montant_credite) {
        Some(m) => montant_de(&m, destination.devise, "Montant crédité")?.abs(),
        None if source.devise == destination.devise => debite,
        None => {
            return Err(
                "Entre deux devises, indiquez le montant reçu sur le compte destination.".into(),
            )
        }
    };
    Ok(DemandeVirement {
        date: date_de(&v.date, "Date")?,
        compte_source: source.id,
        compte_destination: destination.id,
        montant_debite: debite,
        montant_credite: credite,
        memo: v.memo.clone(),
    })
}

#[tauri::command(async)]
pub fn enregistrer_virement(
    etat: tauri::State<'_, Etat>,
    virement: VirementForm,
    confirme: bool,
) -> Resultat<i64> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        let d = virement_vers_demande(f, &virement)?;
        if virement.id == 0 {
            Ok(f.creer_virement(&d).map_err(msg)?.0)
        } else {
            f.modifier_virement(VirementId(virement.id), &d, confirme)
                .map_err(msg)?;
            Ok(virement.id)
        }
    })
}

#[tauri::command(async)]
pub fn detail_virement(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<VirementForm> {
    etat.avec(|s| {
        let f = s.fichier()?;
        let (sortie, entree) = f.obtenir_virement(VirementId(id)).map_err(msg)?;
        let dev_s = f.obtenir_compte(sortie.compte_id).map_err(msg)?.devise;
        let dev_e = f.obtenir_compte(entree.compte_id).map_err(msg)?.devise;
        Ok(VirementForm {
            id,
            date: sortie.date.to_string(),
            compte_source: sortie.compte_id.0,
            compte_destination: entree.compte_id.0,
            montant_debite: sortie.montant.abs().formater_nombre(dev_s),
            montant_credite: entree.montant.formater_nombre(dev_e),
            memo: sortie.memo,
        })
    })
}

#[tauri::command(async)]
pub fn supprimer_virement(etat: tauri::State<'_, Etat>, id: i64, confirme: bool) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .supprimer_virement(VirementId(id), confirme)
            .map_err(msg)
    })
}

/// Génère les prélèvements de cartes à débit différé pour un mois ; retourne leur nombre.
#[tauri::command(async)]
pub fn generer_prelevements_carte(
    etat: tauri::State<'_, Etat>,
    annee: i32,
    mois: u32,
) -> Resultat<usize> {
    etat.avec(|s| {
        Ok(s.fichier_mut()?
            .generer_prelevements_carte(annee, mois)
            .map_err(msg)?
            .len())
    })
}

// --- Annuler / rétablir ---------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct EtatAnnuler {
    pub annuler: bool,
    pub refaire: bool,
}

#[tauri::command(async)]
pub fn etat_annuler(etat: tauri::State<'_, Etat>) -> Resultat<EtatAnnuler> {
    etat.avec(|s| {
        let f = s.fichier()?;
        Ok(EtatAnnuler {
            annuler: !f.lecture_seule() && f.peut_annuler().map_err(msg)?,
            refaire: !f.lecture_seule() && f.peut_refaire().map_err(msg)?,
        })
    })
}

#[tauri::command(async)]
pub fn annuler(etat: tauri::State<'_, Etat>) -> Resultat<bool> {
    etat.avec(|s| s.fichier_mut()?.annuler().map_err(msg))
}

#[tauri::command(async)]
pub fn refaire(etat: tauri::State<'_, Etat>) -> Resultat<bool> {
    etat.avec(|s| s.fichier_mut()?.refaire().map_err(msg))
}

// --- Pièces jointes -------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct PieceDto {
    pub id: i64,
    pub nom: String,
    pub type_mime: String,
    pub taille: i64,
    /// URL `data:` de la miniature (photos seulement).
    pub miniature: Option<String>,
}

#[tauri::command(async)]
pub fn liste_pieces(etat: tauri::State<'_, Etat>, operation_id: i64) -> Resultat<Vec<PieceDto>> {
    etat.avec(|s| {
        let f = s.fichier()?;
        f.pieces_jointes(OperationId(operation_id))
            .map_err(msg)?
            .into_iter()
            .map(|p| {
                Ok(PieceDto {
                    miniature: f.miniature(p.id).map_err(msg)?,
                    id: p.id,
                    nom: p.nom,
                    type_mime: p.type_mime,
                    taille: p.taille,
                })
            })
            .collect()
    })
}

#[tauri::command(async)]
pub fn ajouter_piece(
    etat: tauri::State<'_, Etat>,
    operation_id: i64,
    chemin: String,
) -> Resultat<i64> {
    etat.avec(|s| {
        let octets = crate::lecture::lire(&chemin, crate::lecture::PIECE_MAX)?;
        let nom = std::path::Path::new(&chemin)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("piece")
            .to_owned();
        s.fichier_mut()?
            .ajouter_piece_jointe(OperationId(operation_id), &nom, &octets)
            .map_err(msg)
    })
}

/// Contenu brut d'une pièce jointe (octets), pour la visionneuse PDF de l'interface. Rien ne
/// quitte l'ordinateur : le PDF est dessiné dans la fenêtre de Pointo.
#[tauri::command(async)]
pub fn contenu_piece(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<tauri::ipc::Response> {
    let (_, contenu) = etat.avec(|s| s.fichier()?.contenu_piece(id).map_err(msg))?;
    Ok(tauri::ipc::Response::new(contenu))
}

/// Lit un PDF choisi sur le disque (ticket ou facture à lire), pour l'afficher et le préparer à
/// la lecture. Refuse tout autre fichier.
pub fn lire_pdf(chemin: &str) -> Resultat<Vec<u8>> {
    let octets = crate::lecture::lire(chemin, crate::lecture::PIECE_MAX)?;
    if !octets.starts_with(b"%PDF") {
        return Err("Ce fichier n'est pas un PDF.".into());
    }
    Ok(octets)
}

#[tauri::command(async)]
pub fn contenu_pdf(chemin: String) -> Resultat<tauri::ipc::Response> {
    lire_pdf(&chemin).map(tauri::ipc::Response::new)
}

/// Enregistre une copie de la pièce jointe à l'endroit choisi (« Enregistrer sous… »).
#[tauri::command(async)]
pub fn enregistrer_piece(etat: tauri::State<'_, Etat>, id: i64, chemin: String) -> Resultat<()> {
    let (_, contenu) = etat.avec(|s| s.fichier()?.fichier_piece(id).map_err(msg))?;
    std::fs::write(&chemin, contenu).map_err(|e| format!("Enregistrement impossible : {e}"))
}

/// Nom de fichier sans caractère interdit par Windows, pour la copie temporaire.
pub fn nom_de_fichier_sur(nom: &str) -> String {
    let propre: String = nom
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            // Sens d'écriture inversé : « facture\u{202E}fdp.exe » s'afficherait « factureexe.pdf ».
            '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => '_',
            c => c,
        })
        .collect();
    let propre = propre.trim().trim_end_matches('.').trim();
    // Noms de périphériques de Windows : « CON.pdf » ne désigne pas un fichier.
    let base = propre.split('.').next().unwrap_or_default().trim_end();
    let base = base.to_ascii_uppercase();
    let numerote = |p: &str| {
        base.strip_prefix(p)
            .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
    };
    if matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numerote("COM") || numerote("LPT")
    {
        return format!("_{propre}");
    }
    if propre.is_empty() {
        "piece.pdf".to_owned()
    } else {
        propre.to_owned()
    }
}

/// Copie d'une pièce jointe dans le dossier temporaire de Pointo (le fichier de comptes n'est
/// pas touché) : pour l'ouvrir avec un autre programme ou la faire relire par l'IA.
fn dossier_copies() -> std::path::PathBuf {
    std::env::temp_dir().join("Pointo").join("pieces")
}

/// Efface les copies de justificatifs ouvertes ou réanalysées : elles sont en clair, même
/// quand le fichier .pointo est chiffré. Appelé au démarrage et à la fermeture de Pointo.
pub fn effacer_copies_temporaires() {
    let _ = std::fs::remove_dir_all(dossier_copies());
}

fn copie_temporaire(etat: &Etat, id: i64) -> Resultat<std::path::PathBuf> {
    let (nom, contenu) = etat.avec(|s| s.fichier()?.fichier_piece(id).map_err(msg))?;
    // Dossier nommé d'après le contenu : les numéros de pièces se recoupent d'un fichier à
    // l'autre, une copie ne doit pas en écraser une autre.
    let dossier = dossier_copies().join(&pointo_store::pieces::empreinte(&contenu)[..16]);
    std::fs::create_dir_all(&dossier).map_err(|e| format!("Copie impossible : {e}"))?;
    // Extension d'après le contenu, jamais celle du nom d'origine : une pièce « facture.hta »
    // (fichier .pointo reçu d'un tiers) qui commence par %PDF serait sinon exécutée par
    // Windows à l'ouverture.
    let extension = if contenu.starts_with(b"%PDF") {
        "pdf"
    } else {
        "jpg"
    };
    let base = nom_de_fichier_sur(&nom);
    let base = base.rsplit_once('.').map_or(base.as_str(), |(b, _)| b);
    let chemin = dossier.join(format!("{base}.{extension}"));
    std::fs::write(&chemin, contenu).map_err(|e| format!("Copie impossible : {e}"))?;
    Ok(chemin)
}

/// « Réanalyser » : chemin d'une copie de la pièce, à relire comme un ticket.
#[tauri::command(async)]
pub fn copie_piece(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<String> {
    Ok(copie_temporaire(&etat, id)?.to_string_lossy().into_owned())
}

/// Tourne une photo jointe d'un quart de tour et l'enregistre dans ce sens.
#[tauri::command(async)]
pub fn tourner_piece(etat: tauri::State<'_, Etat>, id: i64, quarts: i32) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .tourner_piece_jointe(id, quarts)
            .map_err(msg)
    })
}

/// Ouvre la pièce jointe avec le programme habituel de Windows (lecteur PDF, visionneuse de
/// photos) : une copie est écrite dans le dossier temporaire, le fichier de comptes n'est pas
/// touché.
#[tauri::command(async)]
pub fn ouvrir_piece(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    let chemin = copie_temporaire(&etat, id)?;
    #[cfg(windows)]
    let mut commande =
        std::process::Command::new(pointo_core::programmes::outil_windows("explorer.exe"));
    #[cfg(target_os = "macos")]
    let mut commande = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut commande = std::process::Command::new("xdg-open");
    // Version navigateur (app/web) : pas d'autre programme à lancer.
    #[cfg(not(any(windows, unix)))]
    return Err(format!(
        "Ouvrez « {} » depuis la visionneuse de Pointo.",
        chemin.display()
    ));
    #[cfg(any(windows, unix))]
    {
        commande
            .arg(&chemin)
            .spawn()
            .map_err(|e| format!("Aucun programme n'a pu ouvrir le fichier : {e}"))?;
        Ok(())
    }
}

#[tauri::command(async)]
pub fn supprimer_piece(etat: tauri::State<'_, Etat>, id: i64) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.supprimer_piece_jointe(id).map_err(msg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, TypeCompte};

    fn jour(m: u32, j: u32) -> Date {
        pointo_core::date::nouvelle(2026, m, j).unwrap()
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
                jour(1, 1),
            ))
            .unwrap();
        (f, c)
    }

    fn form(c: CompteId, montant: &str) -> OperationForm {
        OperationForm {
            id: 0,
            compte_id: c.0,
            date: "2026-11-29".into(),
            tiers: String::new(),
            montant: montant.into(),
            moyen_paiement: None,
            numero: String::new(),
            memo: String::new(),
            categorie_id: None,
            ventilation: vec![],
            etat: None,
            virement_id: None,
            origine_devise: String::new(),
            origine_montant: String::new(),
            origine_taux: String::new(),
            libelle_bancaire: None,
            ventilation_source: None,
            placement: false,
            externe: false,
            marquer_beneficiaire: false,
        }
    }

    #[test]
    fn ligne_de_ventilation_vers_un_autre_compte() {
        let (mut f, c) = fichier();
        let pret = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Prêt",
                TypeCompte::PretImmobilier,
                Devise::EUR,
                Montant::centimes(-10_000_000),
                jour(1, 1),
            ))
            .unwrap();
        let frais = f.categorie_par_nom("Frais bancaires").unwrap().unwrap();
        let mut saisie = form(c, "-554,60");
        saisie.ventilation = vec![
            LigneVentilationForm {
                categorie_id: Some(frais.0),
                compte_virement: None,
                montant: "-250,00".into(),
                memo: "Intérêts".into(),
            },
            LigneVentilationForm {
                // Une catégorie restée choisie est ignorée : la ligne vire vers le prêt.
                categorie_id: Some(frais.0),
                compte_virement: Some(pret.0),
                montant: "-304,60".into(),
                memo: "Capital".into(),
            },
        ];
        let id = enregistrer_operation_dans(&mut f, &saisie, false).unwrap();
        let relue = operation_en_form(&f, &f.obtenir_operation(OperationId(id)).unwrap()).unwrap();
        assert_eq!(relue.ventilation[1].compte_virement, Some(pret.0));
        assert_eq!(relue.ventilation[1].categorie_id, None);
        let miroir = &f.operations_du_compte(pret).unwrap()[0];
        assert_eq!(miroir.montant, Montant::centimes(30_460));
        let vue = operation_en_form(&f, miroir).unwrap();
        assert_eq!(vue.ventilation_source.as_deref(), Some("Courant"));
        let lignes =
            construire_registre(&f, pret, &FiltreForm::default(), ColonneTri::Date, false).unwrap();
        assert_eq!(lignes[0].categorie, "Ventilation de Courant");
        assert!(lignes[0].virement);

        // Une ligne sans catégorie ni compte est refusée avec un message clair.
        saisie.ventilation[0].categorie_id = None;
        let e = enregistrer_operation_dans(&mut f, &saisie, false).unwrap_err();
        assert!(e.contains("catégorie ou un compte"), "{e}");
    }

    #[test]
    fn virement_vers_un_beneficiaire_externe() {
        let (mut f, c) = fichier();
        let mut saisie = form(c, "-50,00");
        saisie.tiers = "Élise Exemple".into();
        saisie.moyen_paiement = Some(MoyenPaiement::Virement);
        saisie.marquer_beneficiaire = true;
        let id = enregistrer_operation_dans(&mut f, &saisie, false).unwrap();
        let lire = |f: &Fichier| {
            construire_registre(f, c, &FiltreForm::default(), ColonneTri::Date, false).unwrap()
        };
        let l = &lire(&f)[0];
        assert!(l.externe && !l.virement);
        assert_eq!(l.virement_de.as_deref(), Some("Courant"));
        assert_eq!(l.virement_vers.as_deref(), Some("Élise Exemple"));
        assert_eq!(l.solde_centimes, -5_000);

        // Corrigée en argent reçu : le trajet s'inverse, le tiers reste bénéficiaire.
        let mut relu =
            operation_en_form(&f, &f.obtenir_operation(OperationId(id)).unwrap()).unwrap();
        assert!(relu.externe && !relu.marquer_beneficiaire);
        relu.montant = "50,00".into();
        enregistrer_operation_dans(&mut f, &relu, false).unwrap();
        assert_eq!(lire(&f)[0].virement_de.as_deref(), Some("Élise Exemple"));

        // Payée par carte, ce n'est plus un virement.
        relu.moyen_paiement = Some(MoyenPaiement::Carte);
        enregistrer_operation_dans(&mut f, &relu, false).unwrap();
        assert!(!lire(&f)[0].externe);
        assert_eq!(lire(&f)[0].virement_de, None);

        // Trois écritures, trois Ctrl+Z : opération et bénéficiaire disparaissent ensemble.
        for _ in 0..3 {
            assert!(f.annuler().unwrap());
        }
        assert!(f.lister_tiers().unwrap().is_empty());
        assert!(f.operations_du_compte(c).unwrap().is_empty());
    }

    #[test]
    fn saisie_cree_le_tiers_et_s_annule_d_un_coup() {
        let (mut f, c) = fichier();
        let mut saisie = form(c, "-12,50");
        saisie.tiers = "Boulangerie Dupont".into();
        let id = enregistrer_operation_dans(&mut f, &saisie, false).unwrap();
        assert_eq!(f.lister_tiers().unwrap().len(), 1);
        let lignes =
            construire_registre(&f, c, &FiltreForm::default(), ColonneTri::Date, false).unwrap();
        assert_eq!(lignes[0].tiers, "Boulangerie Dupont");
        assert_eq!(lignes[0].centimes, -1_250);
        // Relecture / modification par formulaire.
        let mut relu =
            operation_en_form(&f, &f.obtenir_operation(OperationId(id)).unwrap()).unwrap();
        assert_eq!(relu.montant, "-12,50");
        relu.memo = "pain".into();
        enregistrer_operation_dans(&mut f, &relu, false).unwrap();
        // Un seul annuler pour la modification, un seul pour la saisie complète (tiers compris).
        assert!(f.annuler().unwrap());
        assert!(f.annuler().unwrap());
        assert!(f.lister_tiers().unwrap().is_empty());
        assert!(f.operations_du_compte(c).unwrap().is_empty());
    }

    #[test]
    fn registre_signale_les_pieces_et_le_pdf_a_ouvrir() {
        let (mut f, c) = fichier();
        let sans = enregistrer_operation_dans(&mut f, &form(c, "-5,00"), false).unwrap();
        let avec = enregistrer_operation_dans(&mut f, &form(c, "-89,00"), false).unwrap();
        let pdf = f
            .ajouter_piece_jointe(OperationId(avec), "Facture EDF.pdf", b"%PDF-1.7 facture")
            .unwrap();
        let lignes =
            construire_registre(&f, c, &FiltreForm::default(), ColonneTri::Date, false).unwrap();
        let ligne = |id| lignes.iter().find(|l| l.id == id).unwrap();
        assert_eq!((ligne(sans).pieces, ligne(sans).pdf), (0, None));
        assert_eq!((ligne(avec).pieces, ligne(avec).pdf), (1, Some(pdf)));
    }

    #[test]
    fn seul_un_pdf_est_lu_pour_la_visionneuse() {
        let d = tempfile::tempdir().unwrap();
        let pdf = d.path().join("ticket.pdf");
        std::fs::write(&pdf, b"%PDF-1.4 ticket").unwrap();
        assert_eq!(lire_pdf(pdf.to_str().unwrap()).unwrap(), b"%PDF-1.4 ticket");
        let autre = d.path().join("notes.pdf");
        std::fs::write(&autre, b"secret").unwrap();
        assert_eq!(
            lire_pdf(autre.to_str().unwrap()).unwrap_err(),
            "Ce fichier n'est pas un PDF."
        );
    }

    #[test]
    fn nom_de_copie_accepte_par_windows() {
        assert_eq!(nom_de_fichier_sur("Facture EDF.pdf"), "Facture EDF.pdf");
        assert_eq!(nom_de_fichier_sur("a/b\\c:d?.pdf"), "a_b_c_d_.pdf");
        assert_eq!(nom_de_fichier_sur(" .. "), "piece.pdf");
        assert_eq!(nom_de_fichier_sur("con.pdf"), "_con.pdf");
        assert_eq!(nom_de_fichier_sur("LPT1"), "_LPT1");
        assert_eq!(nom_de_fichier_sur("Compte.pdf"), "Compte.pdf");
        assert_eq!(nom_de_fichier_sur("a\u{202E}fdp.exe"), "a_fdp.exe");
    }

    #[test]
    fn messages_de_validation_en_francais() {
        let (mut f, c) = fichier();
        let err = enregistrer_operation_dans(&mut f, &form(c, ""), false).unwrap_err();
        assert_eq!(err, "Le montant est obligatoire.");
        let mut m = form(c, "abc");
        assert!(enregistrer_operation_dans(&mut f, &m, false)
            .unwrap_err()
            .starts_with("Montant invalide"));
        m = form(c, "-1");
        m.date = "29/11/2026".into();
        assert!(enregistrer_operation_dans(&mut f, &m, false)
            .unwrap_err()
            .contains("AAAA-MM-JJ"));
    }

    #[test]
    fn operation_en_dollars_avec_taux_saisi() {
        let (mut f, c) = fichier();
        f.definir_taux(Devise::USD, jour(11, 1), 920_000).unwrap();
        let mut saisie = form(c, "");
        saisie.origine_devise = "usd".into();
        saisie.origine_montant = "-100,00".into();
        let id = enregistrer_operation_dans(&mut f, &saisie, false).unwrap();
        let op = f.obtenir_operation(OperationId(id)).unwrap();
        assert_eq!(op.montant, Montant::centimes(-9_200));
        assert_eq!(op.origine.unwrap().taux_micro, 920_000);
        // Sans taux connu pour la devise : message clair.
        let mut gbp = form(c, "");
        gbp.origine_devise = "GBP".into();
        gbp.origine_montant = "-10".into();
        assert!(enregistrer_operation_dans(&mut f, &gbp, false)
            .unwrap_err()
            .contains("Aucun taux"));
    }

    #[test]
    fn regle_appliquee_a_la_saisie() {
        let (mut f, c) = fichier();
        let loyer = f.categorie_par_nom("Loyer").unwrap().unwrap();
        f.creer_regle(&Regle {
            id: RegleId(0),
            champ: ChampRegle::Libelle,
            operateur: OperateurRegle::Contient,
            valeur: "agence".into(),
            categorie: Some(loyer),
            tiers: None,
            priorite: 1,
            montant_min: None,
            montant_max: None,
            compte: None,
        })
        .unwrap();
        let mut saisie = form(c, "-700");
        saisie.tiers = "Agence du Centre".into();
        let id = enregistrer_operation_dans(&mut f, &saisie, false).unwrap();
        assert_eq!(
            f.obtenir_operation(OperationId(id)).unwrap().categorie_id,
            Some(loyer)
        );
    }

    #[test]
    fn filtres_saisis_en_texte() {
        let (mut f, c) = fichier();
        enregistrer_operation_dans(&mut f, &form(c, "-12,50"), false).unwrap();
        enregistrer_operation_dans(&mut f, &form(c, "-80"), false).unwrap();
        let filtre = FiltreForm {
            montant_min: "50".into(),
            ..Default::default()
        };
        assert_eq!(
            construire_registre(&f, c, &filtre, ColonneTri::Date, false)
                .unwrap()
                .len(),
            1
        );
        let faux = FiltreForm {
            du: "hier".into(),
            ..Default::default()
        };
        assert!(construire_registre(&f, c, &faux, ColonneTri::Date, false).is_err());
    }
}

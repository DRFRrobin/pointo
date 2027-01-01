//! Opérations du registre : lecture complète, saisie, modification, suppression, filtres (F-12 à F-16).

use std::collections::{HashMap, HashSet};

use pointo_core::date::Date;
use pointo_core::operation::MontantOrigine;
use pointo_core::{
    CategorieId, CompteId, Devise, Erreur, EtatPointage, LigneVentilation, Montant, Operation,
    OperationId, TiersId,
};
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::conversion::{depuis_texte, vers_texte};
use crate::{ErreurStockage, Fichier, ResultatStockage};

const COLONNES: &str = "id, compte_id, date, date_valeur, tiers_id, montant, devise_origine,
    montant_origine, taux_micro, moyen_paiement, numero, memo, categorie_id, etat,
    rapprochement_id, virement_id, echeance_id, import_id, id_bancaire, libelle_bancaire,
    ventilation_source,
    EXISTS (SELECT 1 FROM mouvement_titre m
            WHERE m.operation_id = operation.id AND m.nature <> 'dividende')";

fn date_depuis(texte: &str) -> ResultatStockage<Date> {
    texte
        .parse()
        .map_err(|_| ErreurStockage::DonneeInvalide(format!("date « {texte} »")))
}

/// Texte d'une colonne, emprunté à SQLite (sans copie) ; `None` pour NULL.
fn texte_de<'a>(r: &'a Row<'_>, i: usize) -> ResultatStockage<Option<&'a str>> {
    r.get_ref(i)?.as_str_or_null().map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(i, rusqlite::types::Type::Text, Box::new(e))
            .into()
    })
}

fn texte_requis<'a>(r: &'a Row<'_>, i: usize) -> ResultatStockage<&'a str> {
    texte_de(r, i)?.ok_or_else(|| {
        rusqlite::Error::InvalidColumnType(i, "texte".into(), rusqlite::types::Type::Null).into()
    })
}

fn operation_depuis(r: &Row<'_>) -> ResultatStockage<Operation> {
    // Les colonnes texte courtes (dates, état, devise, moyen) sont lues sans allocation :
    // c'est le cœur de la lecture du registre, appelé pour chaque opération du compte.
    let origine = match (
        texte_de(r, 6)?,
        r.get::<_, Option<i64>>(7)?,
        r.get::<_, Option<i64>>(8)?,
    ) {
        (Some(d), Some(m), Some(t)) => Some(MontantOrigine {
            devise: Devise::nouvelle(d)?,
            montant: Montant::centimes(m),
            taux_micro: t,
        }),
        _ => None,
    };
    let mut op = Operation::nouvelle(
        OperationId(r.get(0)?),
        CompteId(r.get(1)?),
        date_depuis(texte_requis(r, 2)?)?,
        Montant::centimes(r.get(5)?),
    );
    op.date_valeur = texte_de(r, 3)?.map(date_depuis).transpose()?;
    op.tiers_id = r.get::<_, Option<i64>>(4)?.map(TiersId);
    op.origine = origine;
    op.moyen_paiement = texte_de(r, 9)?.map(depuis_texte).transpose()?;
    op.numero = r.get(10)?;
    op.memo = r.get(11)?;
    op.categorie_id = r.get::<_, Option<i64>>(12)?.map(CategorieId);
    op.etat = depuis_texte(texte_requis(r, 13)?)?;
    op.rapprochement_id = r
        .get::<_, Option<i64>>(14)?
        .map(pointo_core::RapprochementId);
    op.virement_id = r.get::<_, Option<i64>>(15)?.map(pointo_core::VirementId);
    op.echeance_id = r.get::<_, Option<i64>>(16)?.map(pointo_core::EcheanceId);
    op.import_id = r.get::<_, Option<i64>>(17)?.map(pointo_core::ImportId);
    op.id_bancaire = r.get(18)?;
    op.libelle_bancaire = r.get(19)?;
    op.ventilation_source = r.get::<_, Option<i64>>(20)?.map(OperationId);
    op.placement = r.get(21)?;
    Ok(op)
}

/// Une ligne de ventilation lue depuis `categorie_id, montant, memo, article, compte_virement`
/// à partir de la colonne `debut`.
fn ligne_depuis(r: &Row<'_>, debut: usize) -> rusqlite::Result<LigneVentilation> {
    Ok(LigneVentilation {
        categorie_id: r.get::<_, Option<i64>>(debut)?.map(CategorieId),
        montant: Montant::centimes(r.get(debut + 1)?),
        memo: r.get(debut + 2)?,
        article: r.get(debut + 3)?,
        compte_virement: r.get::<_, Option<i64>>(debut + 4)?.map(CompteId),
    })
}

fn lignes_de(c: &Connection, op: OperationId) -> ResultatStockage<Vec<LigneVentilation>> {
    let mut req = c.prepare(
        "SELECT categorie_id, montant, memo, article, compte_virement FROM ligne_ventilation
         WHERE operation_id = ?1 ORDER BY id",
    )?;
    let lignes = req.query_map([op.0], |r| ligne_depuis(r, 0))?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

pub(crate) fn lire_operation(c: &Connection, id: OperationId) -> ResultatStockage<Operation> {
    let mut op = c
        .query_row(
            &format!("SELECT {COLONNES} FROM operation WHERE id = ?1"),
            [id.0],
            |r| Ok(operation_depuis(r)),
        )
        .optional()?
        .ok_or_else(|| ErreurStockage::Introuvable(format!("opération {id}")))??;
    op.ventilation = lignes_de(c, id)?;
    Ok(op)
}

pub(crate) fn inserer_operation(c: &Connection, op: &Operation) -> ResultatStockage<OperationId> {
    verifier_bornes(op)?;
    pointo_core::ventilation::verifier(op.montant, &op.ventilation)?;
    c.execute(
        "INSERT INTO operation (compte_id, date, date_valeur, tiers_id, montant, devise_origine,
                                montant_origine, taux_micro, moyen_paiement, numero, memo,
                                categorie_id, etat, rapprochement_id, virement_id, echeance_id,
                                import_id, id_bancaire, libelle_bancaire, ventilation_source)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)",
        params![
            op.compte_id.0,
            op.date.to_string(),
            op.date_valeur.map(|d| d.to_string()),
            op.tiers_id.map(|t| t.0),
            op.montant.en_centimes(),
            op.origine.map(|o| o.devise.code().to_owned()),
            op.origine.map(|o| o.montant.en_centimes()),
            op.origine.map(|o| o.taux_micro),
            op.moyen_paiement.as_ref().map(vers_texte).transpose()?,
            op.numero,
            op.memo,
            op.categorie_id.map(|x| x.0),
            vers_texte(&op.etat)?,
            op.rapprochement_id.map(|x| x.0),
            op.virement_id.map(|x| x.0),
            op.echeance_id.map(|x| x.0),
            op.import_id.map(|x| x.0),
            op.id_bancaire,
            op.libelle_bancaire,
            op.ventilation_source.map(|x| x.0),
        ],
    )?;
    let id = OperationId(c.last_insert_rowid());
    let mut avec_id = op.clone();
    avec_id.id = id;
    ecrire_ventilation(c, &avec_id, Vec::new())?;
    Ok(id)
}

/// Opérations miroirs des lignes de virement d'une opération ventilée : (compte, opération).
fn miroirs_de(c: &Connection, op: OperationId) -> ResultatStockage<Vec<(CompteId, OperationId)>> {
    let mut req = c.prepare(
        "SELECT compte_virement, operation_liee FROM ligne_ventilation
         WHERE operation_id = ?1 AND operation_liee IS NOT NULL ORDER BY id",
    )?;
    let lignes = req.query_map([op.0], |r| {
        Ok((CompteId(r.get(0)?), OperationId(r.get(1)?)))
    })?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

/// Écrit les lignes de ventilation de `op` (celles d'avant ont été retirées). Une ligne de
/// virement a son opération miroir sur l'autre compte, de montant opposé, à la même date :
/// celle d'avant vers le même compte est mise à jour (son pointage est gardé), sinon une
/// nouvelle est créée. Les miroirs d'avant qui ne servent plus sont supprimés.
fn ecrire_ventilation(
    c: &Connection,
    op: &Operation,
    mut anciens: Vec<(CompteId, OperationId)>,
) -> ResultatStockage<()> {
    for l in &op.ventilation {
        let liee = match l.compte_virement {
            None => None,
            Some(compte) => {
                if compte == op.compte_id {
                    return Err(ErreurStockage::DonneeInvalide(
                        "une ligne de ventilation ne peut pas virer vers le compte lui-même".into(),
                    ));
                }
                let devises: Vec<String> = {
                    let mut req = c.prepare("SELECT devise FROM compte WHERE id IN (?1, ?2)")?;
                    let d = req.query_map([op.compte_id.0, compte.0], |r| r.get(0))?;
                    d.collect::<Result<_, _>>()?
                };
                if devises.len() == 2 && devises[0] != devises[1] {
                    return Err(ErreurStockage::DonneeInvalide(
                        "une ligne de virement relie deux comptes de même devise".into(),
                    ));
                }
                let memo = if l.memo.is_empty() {
                    op.memo.clone()
                } else {
                    l.memo.clone()
                };
                let reprise = anciens.iter().position(|(c, _)| *c == compte);
                Some(match reprise.map(|i| anciens.remove(i)) {
                    Some((_, miroir)) => {
                        let avant = lire_operation(c, miroir)?;
                        let change = avant.date != op.date || avant.montant != -l.montant;
                        // Le miroir appartient au relevé de l'autre compte : rapproché, il
                        // ne change pas en silence ; pointé, il doit être repointé.
                        if change && avant.etat == EtatPointage::Rapproche {
                            return Err(miroir_rapproche());
                        }
                        let etat = if change && avant.etat == EtatPointage::Pointe {
                            EtatPointage::NonPointe
                        } else {
                            avant.etat
                        };
                        c.execute(
                            "UPDATE operation SET date = ?2, montant = ?3, memo = ?4, tiers_id = ?5
                             WHERE id = ?1",
                            params![
                                miroir.0,
                                op.date.to_string(),
                                (-l.montant).en_centimes(),
                                memo,
                                op.tiers_id.map(|t| t.0)
                            ],
                        )?;
                        if etat != avant.etat {
                            let mut m = lire_operation(c, miroir)?;
                            m.etat = etat;
                            mettre_a_jour_operation(c, &m)?;
                        }
                        miroir
                    }
                    None => {
                        let mut m =
                            Operation::nouvelle(OperationId(0), compte, op.date, -l.montant);
                        m.memo = memo;
                        m.tiers_id = op.tiers_id;
                        m.ventilation_source = Some(op.id);
                        inserer_operation(c, &m)?
                    }
                })
            }
        };
        c.execute(
            "INSERT INTO ligne_ventilation (operation_id, categorie_id, montant, memo, article,
                                            compte_virement, operation_liee)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                op.id.0,
                l.categorie_id.map(|x| x.0),
                l.montant.en_centimes(),
                l.memo,
                l.article,
                l.compte_virement.map(|x| x.0),
                liee.map(|x| x.0),
            ],
        )?;
    }
    for (_, miroir) in anciens {
        if lire_operation(c, miroir)?.etat == EtatPointage::Rapproche {
            return Err(miroir_rapproche());
        }
        c.execute("DELETE FROM operation WHERE id = ?1", [miroir.0])?;
    }
    Ok(())
}

fn miroir_rapproche() -> ErreurStockage {
    ErreurStockage::DonneeInvalide(
        "la part virée sur l'autre compte y est déjà rapprochée : annulez d'abord ce \
         rapprochement pour modifier son montant, sa date ou la retirer"
            .into(),
    )
}

pub(crate) fn mettre_a_jour_operation(c: &Connection, op: &Operation) -> ResultatStockage<()> {
    verifier_bornes(op)?;
    pointo_core::ventilation::verifier(op.montant, &op.ventilation)?;
    let n = c.execute(
        "UPDATE operation SET compte_id=?2, date=?3, date_valeur=?4, tiers_id=?5, montant=?6,
                devise_origine=?7, montant_origine=?8, taux_micro=?9, moyen_paiement=?10,
                numero=?11, memo=?12, categorie_id=?13, etat=?14, rapprochement_id=?15,
                virement_id=?16, echeance_id=?17, import_id=?18, id_bancaire=?19,
                libelle_bancaire=?20, ventilation_source=?21
         WHERE id=?1",
        params![
            op.id.0,
            op.compte_id.0,
            op.date.to_string(),
            op.date_valeur.map(|d| d.to_string()),
            op.tiers_id.map(|t| t.0),
            op.montant.en_centimes(),
            op.origine.map(|o| o.devise.code().to_owned()),
            op.origine.map(|o| o.montant.en_centimes()),
            op.origine.map(|o| o.taux_micro),
            op.moyen_paiement.as_ref().map(vers_texte).transpose()?,
            op.numero,
            op.memo,
            op.categorie_id.map(|x| x.0),
            vers_texte(&op.etat)?,
            op.rapprochement_id.map(|x| x.0),
            op.virement_id.map(|x| x.0),
            op.echeance_id.map(|x| x.0),
            op.import_id.map(|x| x.0),
            op.id_bancaire,
            op.libelle_bancaire,
            op.ventilation_source.map(|x| x.0),
        ],
    )?;
    if n == 0 {
        return Err(ErreurStockage::Introuvable(format!("opération {}", op.id)));
    }
    let anciens = miroirs_de(c, op.id)?;
    c.execute(
        "DELETE FROM ligne_ventilation WHERE operation_id = ?1",
        [op.id.0],
    )?;
    ecrire_ventilation(c, op, anciens)
}

/// Filtres du registre (F-16). Tous les critères renseignés s'appliquent ensemble.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filtre {
    /// Cherché dans le tiers, le mémo, le libellé bancaire, le n° de chèque et la catégorie.
    pub texte: Option<String>,
    /// Montant exact en valeur absolue (centimes).
    pub montant_exact: Option<i64>,
    pub montant_min: Option<i64>,
    pub montant_max: Option<i64>,
    pub du: Option<Date>,
    pub au: Option<Date>,
    /// Catégorie ou l'une de ses sous-catégories, y compris dans une ventilation.
    pub categorie: Option<CategorieId>,
    pub tiers: Option<TiersId>,
    pub etat: Option<EtatPointage>,
}

/// Colonne de tri du registre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ColonneTri {
    #[default]
    Date,
    Tiers,
    Categorie,
    Montant,
    Etat,
}

/// Une ligne du registre, prête à afficher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LigneRegistre {
    pub operation: Operation,
    pub tiers: Option<String>,
    /// « Parent : Enfant », ou « Ventilation » si l'opération est ventilée.
    pub categorie: Option<String>,
    /// Solde du compte après cette opération (F-12), indépendant des filtres.
    pub solde_courant: Montant,
    /// Pour une jambe de virement : noms du compte source et du compte destination.
    pub virement: Option<(String, String)>,
}

impl Filtre {
    fn sql(&self, compte: CompteId) -> (String, Vec<Value>) {
        self.sql_sur("o.compte_id = ?".to_owned(), vec![Value::Integer(compte.0)])
    }

    /// Conditions du filtre, après la condition `premiere` (et ses valeurs).
    fn sql_sur(&self, premiere: String, valeurs: Vec<Value>) -> (String, Vec<Value>) {
        let mut conditions = vec![premiere];
        let mut valeurs = valeurs;
        if let Some(t) = self
            .texte
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            // La barre oblique inverse d'abord : c'est le caractère d'échappement de LIKE.
            let motif = format!(
                "%{}%",
                t.replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_")
            );
            conditions.push(
                "(t.nom LIKE ? ESCAPE '\\' OR o.memo LIKE ? ESCAPE '\\'
                  OR o.libelle_bancaire LIKE ? ESCAPE '\\' OR o.numero LIKE ? ESCAPE '\\'
                  OR c.nom LIKE ? ESCAPE '\\')"
                    .to_owned(),
            );
            for _ in 0..5 {
                valeurs.push(Value::Text(motif.clone()));
            }
        }
        if let Some(m) = self.montant_exact {
            conditions.push("ABS(o.montant) = ?".into());
            valeurs.push(Value::Integer(m.abs()));
        }
        if let Some(m) = self.montant_min {
            conditions.push("ABS(o.montant) >= ?".into());
            valeurs.push(Value::Integer(m.abs()));
        }
        if let Some(m) = self.montant_max {
            conditions.push("ABS(o.montant) <= ?".into());
            valeurs.push(Value::Integer(m.abs()));
        }
        if let Some(d) = self.du {
            conditions.push("o.date >= ?".into());
            valeurs.push(Value::Text(d.to_string()));
        }
        if let Some(d) = self.au {
            conditions.push("o.date <= ?".into());
            valeurs.push(Value::Text(d.to_string()));
        }
        if let Some(cat) = self.categorie {
            let famille = "(SELECT id FROM categorie WHERE id = ?1 OR parent_id = ?1)";
            conditions.push(format!(
                "(o.categorie_id IN {f} OR EXISTS (SELECT 1 FROM ligne_ventilation l
                   WHERE l.operation_id = o.id AND l.categorie_id IN {f}))",
                f = famille.replace("?1", "?")
            ));
            // la famille apparaît deux fois, chacune avec deux « ? »
            for _ in 0..4 {
                valeurs.push(Value::Integer(cat.0));
            }
        }
        if let Some(t) = self.tiers {
            conditions.push("o.tiers_id = ?".into());
            valeurs.push(Value::Integer(t.0));
        }
        if let Some(e) = self.etat {
            conditions.push("o.etat = ?".into());
            valeurs.push(Value::Text(vers_texte(&e).unwrap_or_default()));
        }
        (conditions.join(" AND "), valeurs)
    }
}

pub(crate) fn operations_du_compte_tx(
    c: &Connection,
    compte: CompteId,
) -> ResultatStockage<Vec<Operation>> {
    let mut req = c.prepare(&format!(
        "SELECT {COLONNES} FROM operation WHERE compte_id = ?1 ORDER BY date, id"
    ))?;
    let mut lignes = req.query([compte.0])?;
    let mut ops = Vec::new();
    while let Some(l) = lignes.next()? {
        ops.push(operation_depuis(l)?);
    }
    let mut par_op: HashMap<i64, Vec<LigneVentilation>> = HashMap::new();
    let mut req = c.prepare(
        "SELECT l.operation_id, l.categorie_id, l.montant, l.memo, l.article, l.compte_virement
         FROM ligne_ventilation l JOIN operation o ON o.id = l.operation_id
         WHERE o.compte_id = ?1 ORDER BY l.id",
    )?;
    let lignes = req.query_map([compte.0], |r| {
        Ok((r.get::<_, i64>(0)?, ligne_depuis(r, 1)?))
    })?;
    for l in lignes {
        let (op, ligne) = l?;
        par_op.entry(op).or_default().push(ligne);
    }
    for op in &mut ops {
        op.ventilation = par_op.remove(&op.id.0).unwrap_or_default();
    }
    Ok(ops)
}

/// Noms affichés à côté des opérations : tiers, catégorie (« Parent : Enfant »), et pour le
/// miroir d'une ventilation-virement « Ventilation de <compte d'origine> ».
struct Etiquettes {
    noms_tiers: HashMap<i64, String>,
    libelles: HashMap<i64, String>,
    noms_comptes: HashMap<i64, String>,
    /// Compte de chaque opération d'origine d'une ventilation-virement.
    comptes_sources: HashMap<i64, i64>,
}

impl Etiquettes {
    fn lire(f: &Fichier, ops: &[Operation]) -> ResultatStockage<Self> {
        Ok(Etiquettes {
            noms_tiers: f
                .lister_tiers()?
                .into_iter()
                .map(|t| (t.id.0, t.nom))
                .collect(),
            libelles: f.libelles_categories()?,
            noms_comptes: f
                .lister_comptes()?
                .into_iter()
                .map(|c| (c.id.0, c.nom))
                .collect(),
            comptes_sources: comptes_des_operations(
                &f.connexion,
                ops.iter().filter_map(|o| o.ventilation_source),
            )?,
        })
    }

    fn tiers(&self, o: &Operation) -> Option<String> {
        o.tiers_id.and_then(|t| self.noms_tiers.get(&t.0).cloned())
    }

    fn categorie(&self, o: &Operation) -> Option<String> {
        if let Some(source) = o.ventilation_source {
            Some(
                match self
                    .comptes_sources
                    .get(&source.0)
                    .and_then(|c| self.noms_comptes.get(c))
                {
                    Some(nom) => format!("Ventilation de {nom}"),
                    None => "Ventilation".to_owned(),
                },
            )
        } else if o.ventilation.is_empty() {
            o.categorie_id
                .and_then(|c| self.libelles.get(&c.0).cloned())
        } else {
            Some("Ventilation".to_owned())
        }
    }
}

/// Une opération trouvée par [`Fichier::rechercher_operations`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LigneTrouvee {
    pub operation: Operation,
    pub tiers: Option<String>,
    /// Comme [`LigneRegistre::categorie`].
    pub categorie: Option<String>,
}

/// Comptes source et destination de chaque virement qui touche `compte`, en une requête.
fn comptes_des_virements(
    c: &Connection,
    compte: CompteId,
) -> ResultatStockage<HashMap<i64, (i64, i64)>> {
    let mut req = c.prepare(
        "SELECT v.id, s.compte_id, e.compte_id FROM virement v
         JOIN operation s ON s.id = v.operation_sortie_id
         JOIN operation e ON e.id = v.operation_entree_id
         WHERE s.compte_id = ?1 OR e.compte_id = ?1",
    )?;
    let lignes = req.query_map([compte.0], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?),
        ))
    })?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

/// Compte de chacune des opérations `ids` (celles qui existent), en une requête.
fn comptes_des_operations(
    c: &Connection,
    ids: impl Iterator<Item = OperationId>,
) -> ResultatStockage<HashMap<i64, i64>> {
    let ids: Vec<Value> = ids.map(|i| Value::Integer(i.0)).collect();
    let mut comptes = HashMap::new();
    // Par paquets, sous la limite du nombre de paramètres de SQLite.
    for paquet in ids.chunks(500) {
        let marques = vec!["?"; paquet.len()].join(",");
        let mut req = c.prepare(&format!(
            "SELECT id, compte_id FROM operation WHERE id IN ({marques})"
        ))?;
        let lignes = req.query_map(params_from_iter(paquet), |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })?;
        for l in lignes {
            let (id, compte) = l?;
            comptes.insert(id, compte);
        }
    }
    Ok(comptes)
}

/// Bilan d'un changement de catégorie ou de tiers en lot ([`Fichier::classer_operations`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Classement {
    pub modifiees: usize,
    /// Opérations qui ne peuvent pas recevoir le changement (virement, ventilation, titres).
    pub ignorees: usize,
}

impl Fichier {
    /// Ajoute une opération (et sa ventilation) dans une transaction.
    pub fn ajouter_operation(&mut self, op: &Operation) -> ResultatStockage<OperationId> {
        self.ecrire()?;
        let tx = self.connexion.savepoint()?;
        let id = inserer_operation(&tx, op)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn obtenir_operation(&self, id: OperationId) -> ResultatStockage<Operation> {
        lire_operation(&self.connexion, id)
    }

    /// Modifie une opération. Une opération **rapprochée** n'est modifiable qu'avec
    /// `confirme = true` (F-39). Une opération de virement doit passer par `modifier_virement`
    /// pour ses montants et sa date ; ici seuls tiers, mémo, catégorie, état… sont libres.
    pub fn modifier_operation(&mut self, op: &Operation, confirme: bool) -> ResultatStockage<()> {
        self.ecrire()?;
        let avant = lire_operation(&self.connexion, op.id)?;
        if avant.etat == EtatPointage::Rapproche && !confirme {
            return Err(Erreur::OperationRapprochee.into());
        }
        if let Some(source) = avant.ventilation_source {
            if avant.montant != op.montant
                || avant.date != op.date
                || avant.compte_id != op.compte_id
                || op.ventilation_source != Some(source)
            {
                return Err(ErreurStockage::DonneeInvalide(
                    "cette opération vient de la ventilation d'une opération d'un autre compte : \
                     modifiez-la là-bas"
                        .into(),
                ));
            }
        }
        if (avant.montant != op.montant || avant.date != op.date || avant.compte_id != op.compte_id)
            && crate::placements::mouvement_de(&self.connexion, op.id)?.is_some()
        {
            return Err(ErreurStockage::DonneeInvalide(
                "cette opération est un mouvement de titres : modifiez-le dans l'écran Placements"
                    .into(),
            ));
        }
        if let Some(v) = avant.virement_id {
            if avant.montant != op.montant
                || avant.date != op.date
                || avant.compte_id != op.compte_id
            {
                return Err(ErreurStockage::DonneeInvalide(format!(
                    "l'opération fait partie du virement {v} : modifiez le virement"
                )));
            }
        }
        // Changée de compte, l'opération perd son pointage : il valait pour le relevé de
        // l'ancien compte, et fausserait le solde pointé et le rapprochement du nouveau.
        let mut op = op.clone();
        if avant.compte_id != op.compte_id {
            op.etat = EtatPointage::NonPointe;
            op.rapprochement_id = None;
        }
        let op = &op;
        let tx = self.connexion.savepoint()?;
        mettre_a_jour_operation(&tx, op)?;
        if avant.etat == EtatPointage::Rapproche {
            crate::audit::tracer(
                &tx,
                "modification d'une opération rapprochée",
                &avant,
                Some(op),
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Supprime une opération ; pour un virement, supprime aussi l'autre jambe (F-26).
    pub fn supprimer_operation(&mut self, id: OperationId, confirme: bool) -> ResultatStockage<()> {
        self.ecrire()?;
        let op = lire_operation(&self.connexion, id)?;
        // L'autre jambe disparaît aussi : elle a droit au même contrôle (rapprochée →
        // confirmation et trace), sinon un relevé déjà clos de l'autre compte devient faux.
        if let Some(v) = op.virement_id {
            return self.supprimer_virement(v, confirme);
        }
        if op.etat == EtatPointage::Rapproche && !confirme {
            return Err(Erreur::OperationRapprochee.into());
        }
        if op.ventilation_source.is_some() {
            return Err(ErreurStockage::DonneeInvalide(
                "cette opération vient de la ventilation d'une opération d'un autre compte : \
                 supprimez ou modifiez la ligne là-bas"
                    .into(),
            ));
        }
        if let Some(m) = crate::placements::mouvement_de(&self.connexion, id)? {
            self.verifier_retrait_mouvement(op.compte_id, m)?;
        }
        let tx = self.connexion.savepoint()?;
        if op.etat == EtatPointage::Rapproche {
            crate::audit::tracer(&tx, "suppression d'une opération rapprochée", &op, None)?;
        }
        // Un achat, une vente ou un dividende disparaît avec son opération.
        tx.execute(
            "DELETE FROM mouvement_titre WHERE operation_id = ?1",
            [id.0],
        )?;
        // Les lignes d'abord (elles désignent leurs miroirs), puis les miroirs. Un miroir
        // rapproché sur l'autre compte demande la même confirmation que l'opération.
        let miroirs = miroirs_de(&tx, id)?;
        for (_, m) in &miroirs {
            let miroir = lire_operation(&tx, *m)?;
            if miroir.etat == EtatPointage::Rapproche {
                if !confirme {
                    return Err(Erreur::OperationRapprochee.into());
                }
                crate::audit::tracer(&tx, "suppression d'une opération rapprochée", &miroir, None)?;
            }
        }
        tx.execute(
            "DELETE FROM ligne_ventilation WHERE operation_id = ?1",
            [id.0],
        )?;
        for (_, m) in miroirs {
            tx.execute("DELETE FROM operation WHERE id = ?1", [m.0])?;
        }
        tx.execute("DELETE FROM operation WHERE id = ?1", [id.0])?;
        tx.commit()?;
        Ok(())
    }

    /// Supprime plusieurs opérations d'un coup (sélection du registre), en **un seul** Ctrl+Z.
    /// Tout est vérifié avant la première suppression : une seule opération refusée (rapprochée
    /// sans `confirme`, ligne venue d'une ventilation…) et rien n'est supprimé. Les identifiants
    /// déjà disparus (autre jambe d'un virement sélectionnée aussi) sont ignorés. Retourne le
    /// nombre d'opérations supprimées.
    pub fn supprimer_operations(
        &mut self,
        ids: &[OperationId],
        confirme: bool,
    ) -> ResultatStockage<usize> {
        if self.lecture_seule() {
            return Err(ErreurStockage::LectureSeule);
        }
        for &id in ids {
            let op = lire_operation(&self.connexion, id)?;
            if op.etat == EtatPointage::Rapproche && !confirme {
                return Err(Erreur::OperationRapprochee.into());
            }
            if op.ventilation_source.is_some() {
                return Err(ErreurStockage::DonneeInvalide(
                    "une opération vient de la ventilation d'une opération d'un autre compte : \
                     supprimez ou modifiez la ligne là-bas"
                        .into(),
                ));
            }
            if let Some(m) = crate::placements::mouvement_de(&self.connexion, id)? {
                self.verifier_retrait_mouvement(op.compte_id, m)?;
            }
        }
        // Le lot est une transaction : un refus en cours de route (titres d'un placement…)
        // défait tout ce qui a déjà été supprimé — tout ou rien.
        self.en_un_lot(|f| {
            let mut n = 0;
            for &id in ids {
                if lire_operation(&f.connexion, id).is_err() {
                    continue;
                }
                f.supprimer_operation(id, confirme)?;
                n += 1;
            }
            Ok(n)
        })
    }

    /// Change la catégorie et / ou le tiers de plusieurs opérations (sélection du registre), en
    /// **un seul** Ctrl+Z ; `None` laisse le champ tel quel. Virements, parts venues d'une
    /// ventilation et mouvements de titres gardent les leurs, une opération ventilée garde ses
    /// catégories. Une opération rapprochée à changer sans `confirme` refuse tout le lot.
    pub fn classer_operations(
        &mut self,
        ids: &[OperationId],
        categorie: Option<CategorieId>,
        tiers: Option<&str>,
        confirme: bool,
    ) -> ResultatStockage<Classement> {
        self.ecrire()?;
        let tiers = tiers.map(str::trim).filter(|t| !t.is_empty());
        self.en_un_lot(|f| {
            let mut bilan = Classement::default();
            let mut tiers_id = None;
            let mut vues = HashSet::new();
            for &id in ids {
                if !vues.insert(id) {
                    continue;
                }
                let avant = lire_operation(&f.connexion, id)?;
                let fixe = avant.est_virement()
                    || avant.ventilation_source.is_some()
                    || crate::placements::mouvement_de(&f.connexion, id)?.is_some();
                let categorie = categorie.filter(|_| avant.ventilation.is_empty());
                if fixe || (categorie.is_none() && tiers.is_none()) {
                    bilan.ignorees += 1;
                    continue;
                }
                let mut op = avant.clone();
                if categorie.is_some() {
                    op.categorie_id = categorie;
                }
                if let Some(nom) = tiers {
                    // Créé seulement si une opération au moins le reçoit.
                    if tiers_id.is_none() {
                        tiers_id = Some(f.tiers_ou_creer(nom)?);
                    }
                    op.tiers_id = tiers_id;
                }
                if op != avant {
                    f.modifier_operation(&op, confirme)?;
                    bilan.modifiees += 1;
                }
            }
            Ok(bilan)
        })
    }

    /// Toutes les opérations d'un compte, ventilation comprise, triées par date puis saisie.
    pub fn operations_du_compte(&self, compte: CompteId) -> ResultatStockage<Vec<Operation>> {
        operations_du_compte_tx(&self.connexion, compte)
    }

    /// Les soldes d'un compte (actuel, pointé, à venir) à la date `aujourd_hui`, calculés par
    /// SQLite sans charger les opérations. Même résultat que [`pointo_core::solde::calculer`]
    /// sur [`Fichier::operations_du_compte`].
    pub fn soldes_du_compte(
        &self,
        compte: &pointo_core::Compte,
        aujourd_hui: Date,
    ) -> ResultatStockage<pointo_core::solde::Soldes> {
        let (a_venir, actuel, pointe): (i64, i64, i64) = self.connexion.query_row(
            "SELECT COALESCE(SUM(montant), 0),
                    COALESCE(SUM(CASE WHEN date <= ?2 THEN montant END), 0),
                    COALESCE(SUM(CASE WHEN etat <> 'non_pointe' THEN montant END), 0)
             FROM operation WHERE compte_id = ?1",
            params![compte.id.0, aujourd_hui.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let ouverture = compte.solde_ouverture;
        Ok(pointo_core::solde::Soldes {
            actuel: ouverture + Montant::centimes(actuel),
            pointe: ouverture + Montant::centimes(pointe),
            a_venir: ouverture + Montant::centimes(a_venir),
        })
    }

    /// Date et montant des opérations du compte datées après `jour` (exclu), par date puis
    /// saisie : ce qui pèsera sur le solde (prévision), sans charger tout le registre.
    pub fn mouvements_apres(
        &self,
        compte: CompteId,
        jour: Date,
    ) -> ResultatStockage<Vec<(Date, Montant)>> {
        let mut req = self.connexion.prepare(
            "SELECT date, montant FROM operation WHERE compte_id = ?1 AND date > ?2
             ORDER BY date, id",
        )?;
        let mut lignes = req.query(params![compte.0, jour.to_string()])?;
        let mut mouvements = Vec::new();
        while let Some(l) = lignes.next()? {
            mouvements.push((
                date_depuis(texte_requis(l, 0)?)?,
                Montant::centimes(l.get(1)?),
            ));
        }
        Ok(mouvements)
    }

    /// Le registre d'un compte : opérations filtrées et triées, avec le solde courant ligne à
    /// ligne (F-12, F-16). Le solde courant est celui du compte, qu'un filtre soit actif ou non.
    pub fn registre(
        &self,
        compte: CompteId,
        filtre: &Filtre,
        tri: ColonneTri,
        decroissant: bool,
    ) -> ResultatStockage<Vec<LigneRegistre>> {
        let infos = self.obtenir_compte(compte)?;
        let ops = self.operations_du_compte(compte)?;
        let (condition, valeurs) = filtre.sql(compte);
        // Sans critère, toutes les opérations sont retenues : inutile de le demander à SQLite.
        let retenues: Option<std::collections::HashSet<i64>> = if valeurs.len() == 1 {
            None
        } else {
            let mut req = self.connexion.prepare(&format!(
                "SELECT o.id FROM operation o
                 LEFT JOIN tiers t ON t.id = o.tiers_id
                 LEFT JOIN categorie c ON c.id = o.categorie_id
                 WHERE {condition}"
            ))?;
            let ids = req.query_map(params_from_iter(valeurs), |r| r.get::<_, i64>(0))?;
            Some(ids.collect::<Result<_, _>>()?)
        };
        let etiquettes = Etiquettes::lire(self, &ops)?;
        let virements = comptes_des_virements(&self.connexion, compte)?;
        let nom_compte = |id: i64| {
            etiquettes
                .noms_comptes
                .get(&id)
                .cloned()
                .unwrap_or_else(|| format!("compte {id}"))
        };
        let mut lignes: Vec<LigneRegistre> = Vec::with_capacity(match &retenues {
            Some(r) => r.len(),
            None => ops.len(),
        });
        let mut courant = infos.solde_ouverture;
        for o in ops {
            // Le solde courant est celui du compte : il avance même sur les lignes filtrées.
            courant += o.montant;
            if retenues.as_ref().is_some_and(|r| !r.contains(&o.id.0)) {
                continue;
            }
            let virement = o
                .virement_id
                .and_then(|v| virements.get(&v.0))
                .map(|(s, e)| (nom_compte(*s), nom_compte(*e)));
            lignes.push(LigneRegistre {
                solde_courant: courant,
                virement,
                tiers: etiquettes.tiers(&o),
                categorie: etiquettes.categorie(&o),
                operation: o,
            });
        }
        lignes.sort_by(|a, b| {
            let ordre = match tri {
                ColonneTri::Date => {
                    (a.operation.date, a.operation.id).cmp(&(b.operation.date, b.operation.id))
                }
                ColonneTri::Tiers => a.tiers.cmp(&b.tiers),
                ColonneTri::Categorie => a.categorie.cmp(&b.categorie),
                ColonneTri::Montant => a.operation.montant.cmp(&b.operation.montant),
                ColonneTri::Etat => (a.operation.etat as u8).cmp(&(b.operation.etat as u8)),
            };
            if decroissant {
                ordre.reverse()
            } else {
                ordre
            }
        });
        Ok(lignes)
    }

    /// Les `limite` opérations les plus récentes (date puis saisie, décroissantes) des comptes
    /// `comptes` qui passent le filtre : même choix que le registre de chaque compte filtré et
    /// trié par date décroissante, mais SQLite ne lit que les lignes renvoyées (recherche
    /// globale, Ctrl+K).
    pub fn rechercher_operations(
        &self,
        filtre: &Filtre,
        comptes: &[CompteId],
        limite: usize,
    ) -> ResultatStockage<Vec<LigneTrouvee>> {
        if comptes.is_empty() || limite == 0 {
            return Ok(Vec::new());
        }
        let marques = vec!["?"; comptes.len()].join(",");
        let (condition, mut valeurs) = filtre.sql_sur(
            format!("o.compte_id IN ({marques})"),
            comptes.iter().map(|c| Value::Integer(c.0)).collect(),
        );
        valeurs.push(Value::Integer(i64::try_from(limite).unwrap_or(i64::MAX)));
        let ids: Vec<i64> = {
            let mut req = self.connexion.prepare(&format!(
                "SELECT o.id FROM operation o
                 LEFT JOIN tiers t ON t.id = o.tiers_id
                 LEFT JOIN categorie c ON c.id = o.categorie_id
                 WHERE {condition}
                 ORDER BY o.date DESC, o.id DESC LIMIT ?"
            ))?;
            let ids = req.query_map(params_from_iter(valeurs), |r| r.get::<_, i64>(0))?;
            ids.collect::<Result<_, _>>()?
        };
        let ops = ids
            .into_iter()
            .map(|id| lire_operation(&self.connexion, OperationId(id)))
            .collect::<ResultatStockage<Vec<_>>>()?;
        let etiquettes = Etiquettes::lire(self, &ops)?;
        Ok(ops
            .into_iter()
            .map(|o| LigneTrouvee {
                tiers: etiquettes.tiers(&o),
                categorie: etiquettes.categorie(&o),
                operation: o,
            })
            .collect())
    }

    /// Numéro du prochain chèque d'un compte : le plus grand numéro de chèque déjà saisi, plus
    /// un, avec le même nombre de chiffres (« 0041 » → « 0042 »). `None` sans chèque numéroté.
    pub fn prochain_numero_cheque(&self, compte: CompteId) -> ResultatStockage<Option<String>> {
        let mut req = self.connexion.prepare(
            "SELECT numero FROM operation
             WHERE compte_id = ?1 AND moyen_paiement = 'cheque' AND numero IS NOT NULL",
        )?;
        let numeros = req.query_map([compte.0], |r| r.get::<_, String>(0))?;
        let mut plus_grand: Option<(u64, usize)> = None;
        for n in numeros {
            let n = n?;
            let chiffres = n.trim();
            if chiffres.is_empty() || !chiffres.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let Ok(valeur) = chiffres.parse::<u64>() else {
                continue;
            };
            if plus_grand.is_none_or(|(v, _)| valeur > v) {
                plus_grand = Some((valeur, chiffres.len()));
            }
        }
        Ok(plus_grand.map(|(v, largeur)| format!("{:0largeur$}", v.saturating_add(1))))
    }
}

/// Plus grand montant accepté : 1 000 milliards (en centimes ou unité équivalente). Au-delà,
/// les additions débordent sans bruit en version optimisée et `SUM()` de SQLite échoue, ce qui
/// rendrait le registre et l'Accueil du compte inutilisables (montant venu de l'assistant).
pub(crate) const MONTANT_MAX: i64 = 100_000_000_000_000;

fn verifier_bornes(op: &Operation) -> ResultatStockage<()> {
    let hors = |m: Montant| {
        m.en_centimes()
            .checked_abs()
            .is_none_or(|v| v > MONTANT_MAX)
    };
    if hors(op.montant)
        || op.ventilation.iter().any(|l| hors(l.montant))
        || op.origine.as_ref().is_some_and(|o| hors(o.montant))
    {
        return Err(ErreurStockage::DonneeInvalide(
            "montant trop grand (1 000 milliards au plus)".into(),
        ));
    }
    if [Some(op.date), op.date_valeur]
        .into_iter()
        .flatten()
        .any(|d| !pointo_core::date::plausible(d))
    {
        return Err(ErreurStockage::DonneeInvalide(
            "date hors de 1900 à 2100 (année mal saisie ?)".into(),
        ));
    }
    Ok(())
}

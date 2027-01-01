//! Import des relevés : profils CSV mémorisés, empreinte de fichier, analyse (Nouvelles /
//! Déjà saisies / Ignorées), validation en un seul lot annulable (F-30 à F-37, § 4.2).

use std::collections::HashMap;

use pointo_core::date::Date;
use pointo_core::{
    CategorieId, CompteId, EcheanceId, EtatPointage, ImportId, LigneVentilation, NatureCategorie,
    Operation, OperationId, TiersId,
};
use pointo_import::doublons::{self, Decision, Reglages};
use pointo_import::formats::csv::ProfilCsv;
use pointo_import::LigneImportee;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::operations::{inserer_operation, lire_operation, mettre_a_jour_operation};
use crate::pieces::empreinte;
use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Où une ligne importée est rangée sur l'écran de validation (F-33).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Groupe {
    Nouvelle,
    DejaSaisie,
    Ignoree,
}

/// Une ligne analysée, avec ce que Pointo proposerait d'en faire.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LigneAnalysee {
    pub ligne: LigneImportee,
    pub groupe: Groupe,
    /// Opération saisie à la main qui absorberait la ligne (groupe `DejaSaisie`).
    pub operation_existante: Option<OperationId>,
    pub confiance: u8,
    /// Catégorie proposée pour une nouvelle opération, et d'où elle vient.
    pub categorie: Option<CategorieId>,
    pub origine_categorie: Option<&'static str>,
    pub tiers: Option<String>,
    /// Échéance attendue que cette ligne règle (F-35) : à la validation, l'opération créée lui
    /// est rattachée et l'occurrence est marquée comme passée.
    pub echeance: Option<EcheanceAttendue>,
}

/// Occurrence d'échéance reconnue dans une ligne de relevé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EcheanceAttendue {
    pub echeance_id: EcheanceId,
    pub date: Date,
    pub libelle: String,
}

/// Écart de date toléré entre l'échéance et la ligne du relevé (jours).
const ECART_JOURS_ECHEANCE: i64 = 7;

/// Import antérieur du même fichier (avertissement de réimport, § 4.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportAnterieur {
    pub id: ImportId,
    pub date: String,
    pub fichier: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnalyseImport {
    pub empreinte: String,
    pub deja_importe: Option<ImportAnterieur>,
    pub lignes: Vec<LigneAnalysee>,
}

/// Décision finale de l'utilisateur pour une ligne (il peut déplacer entre groupes, F-33).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum DecisionFinale {
    Creer,
    Fusionner { operation: OperationId },
    Ignorer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InfosFichier {
    pub nom: String,
    pub empreinte: String,
    pub format: String,
    pub profil: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ResumeImport {
    pub import: ImportId,
    pub creees: u32,
    pub fusionnees: u32,
    pub ignorees: u32,
}

/// Identifiant stable pour une ligne sans identifiant bancaire (CSV, QIF) : empreinte de son
/// contenu et de son rang parmi les lignes identiques du fichier. Réimporter le fichier retrouve
/// les mêmes identifiants, donc ignore les lignes déjà importées.
fn identifiant_synthetique(l: &LigneImportee, rang: usize) -> String {
    let brut = format!(
        "{}|{}|{}|{rang}",
        l.date,
        l.montant.en_centimes(),
        l.libelle
    );
    format!("auto:{}", &empreinte(brut.as_bytes())[..20])
}

/// Donne un identifiant à chaque ligne qui n'en a pas.
pub fn completer_identifiants(lignes: &mut [LigneImportee]) {
    let mut vus: HashMap<(Date, i64, String), usize> = HashMap::new();
    for l in lignes.iter_mut() {
        let rang = vus
            .entry((l.date, l.montant.en_centimes(), l.libelle.clone()))
            .and_modify(|n| *n += 1)
            .or_insert(0);
        if l.id_bancaire.is_none() {
            l.id_bancaire = Some(identifiant_synthetique(l, *rang));
        }
    }
    // Certaines banques répètent un identifiant dans un même relevé : sans suffixe, l'index
    // unique ferait échouer tout l'import. Le suffixe suit l'ordre du fichier, donc reste le
    // même à chaque réimport (les doublons restent reconnus).
    let mut deja: HashMap<String, usize> = HashMap::new();
    for l in lignes.iter_mut() {
        if let Some(id) = &mut l.id_bancaire {
            let n = deja.entry(id.clone()).or_insert(0);
            *n += 1;
            if *n > 1 {
                id.push_str(&format!("#{n}"));
            }
        }
    }
}

/// Tiers et règles lus une fois pour classer toutes les lignes d'un relevé.
struct ContexteClassement {
    noms_tiers: HashMap<i64, String>,
    regles: Vec<pointo_core::regle::Regle>,
}

impl Fichier {
    // --- Profils CSV (1b.5) --------------------------------------------------------------

    pub fn lister_profils(&self) -> ResultatStockage<Vec<ProfilCsv>> {
        let mut req = self
            .connexion
            .prepare("SELECT profil FROM profil_import ORDER BY nom")?;
        let lignes = req.query_map([], |r| r.get::<_, String>(0))?;
        let mut profils = Vec::new();
        for l in lignes {
            profils.push(
                serde_json::from_str(&l?).map_err(|e| {
                    ErreurStockage::DonneeInvalide(format!("profil d'import : {e}"))
                })?,
            );
        }
        Ok(profils)
    }

    /// Mémorise (ou remplace) un profil, identifié par son nom.
    pub fn enregistrer_profil(&mut self, profil: &ProfilCsv) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
        if profil.nom.trim().is_empty() {
            return Err(ErreurStockage::DonneeInvalide(
                "le profil n'a pas de nom".into(),
            ));
        }
        let json = serde_json::to_string(profil)
            .map_err(|e| ErreurStockage::DonneeInvalide(e.to_string()))?;
        self.connexion.execute(
            "INSERT INTO profil_import (nom, profil) VALUES (?1, ?2)
             ON CONFLICT(nom) DO UPDATE SET profil = excluded.profil",
            params![profil.nom, json],
        )?;
        Ok(())
    }

    pub fn supprimer_profil(&mut self, nom: &str) -> ResultatStockage<()> {
        self.ecrire_hors_annulation()?;
        self.connexion
            .execute("DELETE FROM profil_import WHERE nom = ?1", [nom])?;
        Ok(())
    }

    // --- Analyse (1b.6, 1b.7, 1b.9) ------------------------------------------------------

    /// Import antérieur du même fichier (même empreinte), le cas échéant.
    pub fn import_precedent(&self, empreinte: &str) -> ResultatStockage<Option<ImportAnterieur>> {
        Ok(self
            .connexion
            .query_row(
                "SELECT id, date, fichier FROM import WHERE empreinte = ?1 ORDER BY id DESC LIMIT 1",
                [empreinte],
                |r| {
                    Ok(ImportAnterieur {
                        id: ImportId(r.get(0)?),
                        date: r.get(1)?,
                        fichier: r.get(2)?,
                    })
                },
            )
            .optional()?)
    }

    /// Classe les lignes d'un relevé pour un compte : nouvelles, déjà saisies (avec l'opération
    /// à fusionner), ignorées (identifiant bancaire déjà connu), et propose une catégorie.
    pub fn analyser_import(
        &self,
        compte: CompteId,
        octets: &[u8],
        mut lignes: Vec<LigneImportee>,
    ) -> ResultatStockage<AnalyseImport> {
        completer_identifiants(&mut lignes);
        let noms_tiers: HashMap<i64, String> = self
            .lister_tiers()?
            .into_iter()
            .map(|t| (t.id.0, t.nom))
            .collect();
        let existantes: Vec<(Operation, String)> = self
            .operations_du_compte(compte)?
            .into_iter()
            .map(|o| {
                let nom = o
                    .tiers_id
                    .and_then(|t| noms_tiers.get(&t.0).cloned())
                    .unwrap_or_else(|| o.memo.clone());
                (o, nom)
            })
            .collect();
        let decisions = doublons::classer(&lignes, &existantes, Reglages::default());
        let contexte = self.contexte_classement()?;
        let mut analysees = Vec::new();
        for (ligne, decision) in lignes.into_iter().zip(decisions) {
            let (groupe, operation_existante, confiance) = match decision {
                Decision::Nouvelle => (Groupe::Nouvelle, None, 0),
                Decision::DejaSaisie {
                    operation,
                    confiance,
                } => (Groupe::DejaSaisie, Some(operation), confiance),
                Decision::Ignoree => (Groupe::Ignoree, None, 100),
            };
            let (categorie, origine, tiers) = if groupe == Groupe::Nouvelle {
                self.proposer_classement(compte, &ligne, &contexte)?
            } else {
                (None, None, None)
            };
            analysees.push(LigneAnalysee {
                echeance: None,
                ligne,
                groupe,
                operation_existante,
                confiance,
                categorie,
                origine_categorie: origine,
                tiers,
            });
        }
        // Échéances attendues (1b.9) : seulement pour les nouvelles lignes.
        let candidates: Vec<Option<&LigneImportee>> = analysees
            .iter()
            .map(|a| (a.groupe == Groupe::Nouvelle).then_some(&a.ligne))
            .collect();
        let reconnues = self.echeances_reconnues(compte, &candidates)?;
        for (a, r) in analysees.iter_mut().zip(reconnues) {
            if let Some(attendue) = r {
                let e = self.obtenir_echeance(attendue.echeance_id)?.echeance;
                if let Some(c) = e.categorie_id {
                    a.categorie = Some(c);
                    a.origine_categorie = Some("échéance");
                }
                if let Some(t) = e.tiers_id {
                    a.tiers = self
                        .libelles_tiers_import()?
                        .remove(&t.0)
                        .or(a.tiers.take());
                }
                a.echeance = Some(attendue);
            }
        }
        let empreinte = empreinte(octets);
        Ok(AnalyseImport {
            deja_importe: self.import_precedent(&empreinte)?,
            empreinte,
            lignes: analysees,
        })
    }

    fn libelles_tiers_import(&self) -> ResultatStockage<HashMap<i64, String>> {
        Ok(self
            .lister_tiers()?
            .into_iter()
            .map(|t| (t.id.0, t.nom))
            .collect())
    }

    /// Reconnaît les échéances attendues (F-35, 1b.9) : pour chaque ligne candidate, une
    /// occurrence pas encore passée du même compte (hors virements), à 7 jours près, de même
    /// sens et de montant égal ou proche (10 %, au moins 1 €). Chaque occurrence ne sert qu'une
    /// fois ; à écart égal, le montant exact puis la date la plus proche l'emportent. Le résultat
    /// ne dépend que des lignes : l'analyse et la validation trouvent les mêmes.
    fn echeances_reconnues(
        &self,
        compte: CompteId,
        lignes: &[Option<&LigneImportee>],
    ) -> ResultatStockage<Vec<Option<EcheanceAttendue>>> {
        let mut resultat = vec![None; lignes.len()];
        let Some(derniere) = lignes.iter().flatten().map(|l| l.date).max() else {
            return Ok(resultat);
        };
        let horizon =
            pointo_core::date::ajouter_jours(derniere, ECART_JOURS_ECHEANCE).unwrap_or(derniere);
        let libres: Vec<_> = self
            .echeances_dues(horizon)?
            .into_iter()
            .filter(|o| o.compte_id == compte && o.compte_destination.is_none())
            .collect();
        // Paires possibles, de la meilleure à la moins bonne.
        let mut paires = Vec::new();
        for (i, l) in lignes.iter().enumerate() {
            let Some(l) = l else { continue };
            for (j, o) in libres.iter().enumerate() {
                if l.montant.est_debit() != o.montant.est_debit() {
                    continue;
                }
                let jours = pointo_core::date::jours_entre(o.date, l.date).abs();
                let ecart = (l.montant.en_centimes() - o.montant.en_centimes()).abs();
                let tolere = (o.montant.en_centimes().abs() / 10).max(100);
                if jours <= ECART_JOURS_ECHEANCE && ecart <= tolere {
                    paires.push((ecart != 0, jours, ecart, i, j));
                }
            }
        }
        paires.sort();
        let mut prises = vec![false; libres.len()];
        for (_, _, _, i, j) in paires {
            if resultat[i].is_none() && !prises[j] {
                prises[j] = true;
                let o = &libres[j];
                resultat[i] = Some(EcheanceAttendue {
                    echeance_id: o.echeance_id,
                    date: o.date,
                    libelle: o.libelle.clone(),
                });
            }
        }
        Ok(resultat)
    }

    /// Catégorie et tiers proposés : catégorie du fichier, puis règles, puis historique du tiers (F-35).
    /// `contexte` garde les tiers et les règles lus une fois pour tout le relevé.
    fn proposer_classement(
        &self,
        compte: CompteId,
        ligne: &LigneImportee,
        contexte: &ContexteClassement,
    ) -> ResultatStockage<(Option<CategorieId>, Option<&'static str>, Option<String>)> {
        let regle = pointo_core::regle::premiere_regle(
            &contexte.regles,
            &pointo_core::regle::Sujet {
                libelles: &[&ligne.libelle],
                memo: "",
                montant: Some(ligne.montant),
                compte: Some(compte),
            },
        )
        .map(|r| (r.categorie, r.tiers));
        let tiers_id: Option<TiersId> = self
            .tiers_du_libelle(&ligne.libelle)?
            .or(regle.and_then(|r| r.1))
            .or(match ligne.tiers.as_deref() {
                Some(nom) => self.tiers_par_nom(nom)?,
                None => None,
            });
        let tiers = match tiers_id {
            Some(t) => match contexte.noms_tiers.get(&t.0) {
                Some(nom) => Some(nom.clone()),
                // Tiers créé depuis la lecture du contexte (par une ligne précédente).
                None => self
                    .connexion
                    .query_row("SELECT nom FROM tiers WHERE id = ?1", [t.0], |r| r.get(0))
                    .optional()?,
            },
            None => None,
        }
        .or_else(|| ligne.tiers.clone());
        if let Some(chemin) = ligne.categorie.as_deref() {
            if let Some(c) = self.categorie_par_chemin(chemin)? {
                return Ok((Some(c), Some("fichier"), tiers));
            }
        }
        if let Some(c) = regle.and_then(|r| r.0) {
            return Ok((Some(c), Some("règle"), tiers));
        }
        if let Some(t) = tiers_id {
            let derniere: Option<Option<i64>> = self
                .connexion
                .query_row(
                    "SELECT categorie_id FROM operation WHERE tiers_id = ?1 AND categorie_id IS NOT NULL
                     ORDER BY date DESC, id DESC LIMIT 1",
                    [t.0],
                    |r| r.get(0),
                )
                .optional()?;
            let defaut: Option<i64> = self.connexion.query_row(
                "SELECT categorie_par_defaut FROM tiers WHERE id = ?1",
                [t.0],
                |r| r.get(0),
            )?;
            if let Some(c) = derniere.flatten().or(defaut) {
                return Ok((Some(CategorieId(c)), Some("historique"), tiers));
            }
        }
        Ok((None, None, tiers))
    }

    fn contexte_classement(&self) -> ResultatStockage<ContexteClassement> {
        Ok(ContexteClassement {
            noms_tiers: self
                .lister_tiers()?
                .into_iter()
                .map(|t| (t.id.0, t.nom))
                .collect(),
            regles: self.lister_regles()?,
        })
    }

    fn tiers_par_nom(&self, nom: &str) -> ResultatStockage<Option<TiersId>> {
        Ok(self
            .connexion
            .query_row(
                "SELECT id FROM tiers WHERE nom = ?1 COLLATE NOCASE",
                [nom.trim()],
                |r| r.get(0),
            )
            .optional()?
            .map(TiersId))
    }

    /// Derniers classements faits à partir d'un relevé (2.6) : libellé de la banque, tiers et
    /// catégorie, un par libellé, les plus récents d'abord. Ils servent d'exemples à l'IA.
    pub fn exemples_classement(
        &self,
        n: usize,
    ) -> ResultatStockage<Vec<(String, Option<String>, CategorieId)>> {
        let mut requete = self.connexion.prepare(
            "SELECT o.libelle_bancaire, t.nom, o.categorie_id FROM operation o
             LEFT JOIN tiers t ON t.id = o.tiers_id
             WHERE o.libelle_bancaire IS NOT NULL AND o.libelle_bancaire <> ''
               AND o.categorie_id IS NOT NULL
             ORDER BY o.date DESC, o.id DESC LIMIT 2000",
        )?;
        let lignes = requete.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                CategorieId(r.get(2)?),
            ))
        })?;
        let mut vus = std::collections::HashSet::new();
        let mut exemples = Vec::new();
        for l in lignes {
            let l = l?;
            if vus.insert(l.0.to_lowercase()) {
                exemples.push(l);
                if exemples.len() >= n {
                    break;
                }
            }
        }
        Ok(exemples)
    }

    /// Retrouve « Parent:Enfant » (ou « Catégorie »), sans tenir compte de la casse.
    pub fn categorie_par_chemin(&self, chemin: &str) -> ResultatStockage<Option<CategorieId>> {
        let morceaux: Vec<&str> = chemin
            .split([':', '/'])
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .collect();
        let id: Option<i64> = match morceaux[..] {
            [nom] => self
                .connexion
                .query_row(
                    "SELECT id FROM categorie WHERE nom = ?1 COLLATE NOCASE ORDER BY parent_id IS NOT NULL LIMIT 1",
                    [nom],
                    |r| r.get(0),
                )
                .optional()?,
            [parent, enfant] => self
                .connexion
                .query_row(
                    "SELECT e.id FROM categorie e JOIN categorie p ON p.id = e.parent_id
                     WHERE p.nom = ?1 COLLATE NOCASE AND e.nom = ?2 COLLATE NOCASE",
                    [parent, enfant],
                    |r| r.get(0),
                )
                .optional()?,
            _ => None,
        };
        Ok(id.map(CategorieId))
    }

    /// Comme [`Fichier::categorie_par_chemin`], en créant ce qui manque (migration depuis Money).
    pub(crate) fn categorie_ou_creer(
        &mut self,
        chemin: &str,
        nature: NatureCategorie,
    ) -> ResultatStockage<Option<CategorieId>> {
        if let Some(c) = self.categorie_par_chemin(chemin)? {
            return Ok(Some(c));
        }
        let morceaux: Vec<&str> = chemin
            .split([':', '/'])
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .collect();
        match morceaux[..] {
            [nom] => Ok(Some(self.creer_categorie_sans_lot(None, nom, nature)?)),
            [parent, enfant] => {
                let p = match self.categorie_par_chemin(parent)? {
                    Some(p) => p,
                    None => self.creer_categorie_sans_lot(None, parent, nature)?,
                };
                Ok(Some(self.creer_categorie_sans_lot(
                    Some(p),
                    enfant,
                    nature,
                )?))
            }
            _ => Ok(None),
        }
    }

    fn creer_categorie_sans_lot(
        &mut self,
        parent: Option<CategorieId>,
        nom: &str,
        nature: NatureCategorie,
    ) -> ResultatStockage<CategorieId> {
        self.connexion.execute(
            "INSERT INTO categorie (parent_id, nom, nature) VALUES (?1, ?2, ?3)",
            params![
                parent.map(|p| p.0),
                nom,
                crate::conversion::vers_texte(&nature)?
            ],
        )?;
        Ok(CategorieId(self.connexion.last_insert_rowid()))
    }

    // --- Validation (1b.8, 1b.10, 1b.11) -------------------------------------------------

    /// Applique les décisions de l'utilisateur en **un seul lot** : une sauvegarde du fichier est
    /// faite d'abord, puis `annuler()` défait tout l'import d'un coup (F-37).
    ///
    /// * `Creer` : nouvelle opération, classée par fichier / règles / historique du tiers ;
    /// * `Fusionner` : l'opération saisie garde catégorie, ventilation, mémo et pièces jointes, et
    ///   reçoit le libellé bancaire, la date de valeur et l'identifiant bancaire (F-34) ;
    /// * `pointer` : marque les opérations importées comme pointées (F-36, désactivé par défaut).
    pub fn valider_import(
        &mut self,
        compte: CompteId,
        infos: &InfosFichier,
        lignes: Vec<(LigneImportee, DecisionFinale)>,
        pointer: bool,
        aujourd_hui: Date,
    ) -> ResultatStockage<ResumeImport> {
        self.valider_import_avec_solde(compte, infos, lignes, pointer, aujourd_hui, None)
    }

    /// [`Fichier::valider_import`], qui applique aussi le solde initial du relevé (`solde`)
    /// à un compte encore vide : solde et lignes forment un seul Ctrl+Z, et une erreur
    /// d'import ne laisse pas le solde d'ouverture modifié.
    pub fn valider_import_avec_solde(
        &mut self,
        compte: CompteId,
        infos: &InfosFichier,
        lignes: Vec<(LigneImportee, DecisionFinale)>,
        pointer: bool,
        aujourd_hui: Date,
        solde: Option<pointo_import::SoldeInitial>,
    ) -> ResultatStockage<ResumeImport> {
        if self.lecture_seule {
            return Err(ErreurStockage::LectureSeule);
        }
        // Avant le lot : une sauvegarde (`VACUUM INTO`) est impossible dans une transaction.
        if self.chemin().is_some() {
            self.sauvegarder_partout()?;
        }
        // Le lot est une transaction : une seule écriture sur le disque au lieu d'une par
        // ligne, et en cas d'erreur le fichier reste tel qu'avant l'import.
        self.en_un_lot(|f| {
            if let Some(s) = solde {
                let mut c = f.obtenir_compte(compte)?;
                if f.operations_du_compte(compte)?.is_empty() {
                    c.solde_ouverture = s.montant;
                    c.date_ouverture = s.date;
                    f.modifier_compte(&c)?;
                }
            }
            f.valider_import_dans_la_transaction(compte, infos, lignes, pointer, aujourd_hui)
        })
    }

    fn valider_import_dans_la_transaction(
        &mut self,
        compte: CompteId,
        infos: &InfosFichier,
        lignes: Vec<(LigneImportee, DecisionFinale)>,
        pointer: bool,
        aujourd_hui: Date,
    ) -> ResultatStockage<ResumeImport> {
        let mut lignes = lignes;
        let seules: Vec<_> = lignes.iter().map(|(l, _)| l.clone()).collect();
        let mut seules = seules;
        completer_identifiants(&mut seules);
        for ((l, _), complete) in lignes.iter_mut().zip(seules) {
            l.id_bancaire = complete.id_bancaire;
        }
        self.connexion.execute(
            "INSERT INTO import (date, fichier, empreinte, format, profil) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![aujourd_hui.to_string(), infos.nom, infos.empreinte, infos.format, infos.profil],
        )?;
        let import = ImportId(self.connexion.last_insert_rowid());
        let candidates: Vec<Option<&LigneImportee>> = lignes
            .iter()
            .map(|(l, d)| (*d == DecisionFinale::Creer).then_some(l))
            .collect();
        let mut reconnues = self.echeances_reconnues(compte, &candidates)?.into_iter();
        let contexte = self.contexte_classement()?;
        let mut passees = Vec::new();
        let (mut creees, mut fusionnees, mut ignorees) = (0u32, 0u32, 0u32);
        for (ligne, decision) in lignes {
            let attendue = reconnues.next().flatten();
            match decision {
                DecisionFinale::Ignorer => ignorees += 1,
                DecisionFinale::Fusionner { operation } => {
                    let mut op = lire_operation(&self.connexion, operation)?;
                    if op.compte_id != compte {
                        return Err(ErreurStockage::DonneeInvalide(
                            "l'opération à fusionner appartient à un autre compte".into(),
                        ));
                    }
                    if op.id_bancaire.is_some() {
                        return Err(ErreurStockage::DonneeInvalide(
                            "cette opération est déjà liée à une ligne de relevé".into(),
                        ));
                    }
                    op.libelle_bancaire = Some(ligne.libelle.clone());
                    op.date_valeur = ligne.date_valeur.or(op.date_valeur);
                    op.id_bancaire = ligne.id_bancaire.clone();
                    op.numero = op.numero.or(ligne.numero_cheque.clone());
                    op.import_id = Some(import);
                    if pointer && op.etat == EtatPointage::NonPointe {
                        op.etat = EtatPointage::Pointe;
                    }
                    mettre_a_jour_operation(&self.connexion, &op)?;
                    fusionnees += 1;
                }
                DecisionFinale::Creer => {
                    let mut op =
                        self.operation_depuis_ligne(compte, &ligne, import, pointer, &contexte)?;
                    if let Some(a) = attendue {
                        let e = self.obtenir_echeance(a.echeance_id)?.echeance;
                        if ligne.ventilation.is_empty() && e.categorie_id.is_some() {
                            op.categorie_id = e.categorie_id;
                        }
                        op.tiers_id = e.tiers_id.or(op.tiers_id);
                        if op.memo.is_empty() {
                            op.memo.clone_from(&e.memo);
                        }
                        op.echeance_id = Some(a.echeance_id);
                        passees.push((a.date, a.echeance_id));
                    }
                    inserer_operation(&self.connexion, &op)?;
                    creees += 1;
                }
            }
        }
        // L'échéance avance : ses occurrences réglées par le relevé sont passées, dans l'ordre.
        passees.sort_by_key(|(d, id)| (*d, id.0));
        for (date, id) in passees {
            if let Ok(e) = self.occurrence_attendue(id, date) {
                self.traiter_occurrence(&e, date, None)?;
            }
        }
        self.connexion.execute(
            "UPDATE import SET nb_creees = ?2, nb_fusionnees = ?3, nb_ignorees = ?4 WHERE id = ?1",
            params![import.0, creees, fusionnees, ignorees],
        )?;
        Ok(ResumeImport {
            import,
            creees,
            fusionnees,
            ignorees,
        })
    }

    fn operation_depuis_ligne(
        &mut self,
        compte: CompteId,
        ligne: &LigneImportee,
        import: ImportId,
        pointer: bool,
        contexte: &ContexteClassement,
    ) -> ResultatStockage<Operation> {
        let (categorie, _, tiers) = self.proposer_classement(compte, ligne, contexte)?;
        let nature = if ligne.montant.est_debit() {
            NatureCategorie::Depense
        } else {
            NatureCategorie::Revenu
        };
        let mut op = Operation::nouvelle(OperationId(0), compte, ligne.date, ligne.montant);
        op.date_valeur = ligne.date_valeur;
        op.libelle_bancaire = Some(ligne.libelle.clone());
        op.id_bancaire = ligne.id_bancaire.clone();
        op.numero = ligne.numero_cheque.clone();
        op.import_id = Some(import);
        if pointer {
            op.etat = EtatPointage::Pointe;
        }
        // Recherché et créé sous le même nom nettoyé : sinon « EDF  » est créé deux fois et
        // la contrainte d'unicité fait échouer tout l'import.
        if let Some(nom) = tiers.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()) {
            let id = match self.tiers_par_nom(&nom)? {
                Some(id) => id,
                None => {
                    self.connexion
                        .execute("INSERT INTO tiers (nom) VALUES (?1)", [&nom])?;
                    TiersId(self.connexion.last_insert_rowid())
                }
            };
            op.tiers_id = Some(id);
        }
        if ligne.ventilation.is_empty() {
            op.categorie_id = categorie;
        } else {
            for part in &ligne.ventilation {
                let part_nature = if part.montant.est_debit() {
                    NatureCategorie::Depense
                } else {
                    NatureCategorie::Revenu
                };
                // Part sans catégorie, virée vers un compte (`S[Livret]` de Money) ou sur plus
                // de deux niveaux : rangée dans « Non classé », l'information gardée dans le
                // mémo, plutôt que de faire échouer tout l'import.
                let nom = part.categorie.trim();
                let classee = if nom.is_empty() || nom.starts_with('[') {
                    None
                } else {
                    self.categorie_ou_creer(nom, part_nature)?
                };
                let (c, memo) = match classee {
                    Some(c) => (c, part.memo.clone()),
                    None => {
                        let c = self
                            .categorie_ou_creer("Non classé", part_nature)?
                            .ok_or_else(|| {
                                ErreurStockage::DonneeInvalide("catégorie « Non classé »".into())
                            })?;
                        let note = if nom.is_empty() {
                            String::new()
                        } else {
                            format!("({nom})")
                        };
                        let memo = [part.memo.trim(), note.as_str()]
                            .iter()
                            .filter(|t| !t.is_empty())
                            .copied()
                            .collect::<Vec<_>>()
                            .join(" ");
                        (c, memo)
                    }
                };
                op.ventilation.push(LigneVentilation {
                    categorie_id: Some(c),
                    montant: part.montant,
                    memo,
                    article: None,
                    compte_virement: None,
                });
            }
        }
        if op.categorie_id.is_none() && op.ventilation.is_empty() {
            if let Some(chemin) = ligne.categorie.as_deref() {
                op.categorie_id = self.categorie_ou_creer(chemin, nature)?;
            }
        }
        Ok(op)
    }
}

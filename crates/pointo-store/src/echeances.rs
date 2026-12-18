//! Échéances : persistance (F-21 à F-23), génération au démarrage (F-24), liste à 30 jours et
//! impact prévisionnel (F-25), virements récurrents (F-29).
//!
//! Chaque échéance garde un pointeur `prochaine_date` : la première occurrence **pas encore
//! traitée** (créée, validée ou ignorée). Au démarrage, les occurrences échues sont créées
//! (mode automatique) ou proposées à la validation (mode rappel) ; Pointo fermé deux mois
//! génère donc les deux loyers manqués, jamais un de plus.

use std::collections::HashMap;

use pointo_core::date::{self, Date};
use pointo_core::{
    CategorieId, CompteId, Duree, Echeance, EcheanceId, Frequence, JourEcheance, ModeEcheance,
    Montant, Operation, OperationId, Periode, TiersId,
};
use rusqlite::{params, Row};

use crate::conversion::{depuis_texte, vers_texte};
use crate::operations::inserer_operation;
use crate::virements::{creer_virement_tx, DemandeVirement};
use crate::{ErreurStockage, Fichier, ResultatStockage};

const COLONNES: &str = "id, compte_id, compte_destination, tiers_id, categorie_id, montant, memo, \
    periode, intervalle, jour, date_debut, date_fin, nb_occurrences, mode, report_jour_ouvre, \
    prochaine_date";

/// Une échéance et l'état de sa génération.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EcheanceSuivie {
    pub echeance: Echeance,
    /// Première occurrence pas encore traitée ; `None` quand l'échéance est terminée.
    pub prochaine: Option<Date>,
}

/// Une occurrence d'échéance (échue ou à venir).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    pub echeance_id: EcheanceId,
    pub date: Date,
    pub compte_id: CompteId,
    pub compte_destination: Option<CompteId>,
    /// Tiers, sinon mémo.
    pub libelle: String,
    /// Montant tel que saisi dans l'échéance (négatif = dépense ; positif pour un virement).
    pub montant: Montant,
    pub mode: ModeEcheance,
}

/// Résultat de la génération au démarrage.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResumeGeneration {
    /// Opérations créées automatiquement (un virement compte pour une).
    pub creees: u32,
    /// Occurrences en mode rappel, à valider ou ignorer, dans l'ordre des dates.
    pub a_valider: Vec<Occurrence>,
}

fn date_depuis(texte: &str) -> ResultatStockage<Date> {
    texte
        .parse()
        .map_err(|_| ErreurStockage::DonneeInvalide(format!("date « {texte} »")))
}

fn echeance_depuis(r: &Row<'_>) -> ResultatStockage<EcheanceSuivie> {
    let periode: String = r.get(7)?;
    let jour: String = r.get(9)?;
    let debut: String = r.get(10)?;
    let fin: Option<String> = r.get(11)?;
    let nb: Option<u32> = r.get(12)?;
    let mode: String = r.get(13)?;
    let prochaine: Option<String> = r.get(15)?;
    let duree = match (fin, nb) {
        (Some(f), _) => Duree::JusquAu(date_depuis(&f)?),
        (None, Some(n)) => Duree::Occurrences(n),
        (None, None) => Duree::SansFin,
    };
    Ok(EcheanceSuivie {
        echeance: Echeance {
            id: EcheanceId(r.get(0)?),
            compte_id: CompteId(r.get(1)?),
            compte_destination: r.get::<_, Option<i64>>(2)?.map(CompteId),
            tiers_id: r.get::<_, Option<i64>>(3)?.map(TiersId),
            categorie_id: r.get::<_, Option<i64>>(4)?.map(CategorieId),
            ventilation: Vec::new(),
            montant: Montant::centimes(r.get(5)?),
            memo: r.get(6)?,
            frequence: Frequence {
                periode: depuis_texte::<Periode>(&periode)?,
                intervalle: r.get(8)?,
            },
            jour: serde_json::from_str::<JourEcheance>(&jour)
                .map_err(|e| ErreurStockage::DonneeInvalide(format!("jour d'échéance : {e}")))?,
            date_debut: date_depuis(&debut)?,
            duree,
            mode: depuis_texte::<ModeEcheance>(&mode)?,
            report_jour_ouvre: r.get::<_, i64>(14)? != 0,
        },
        prochaine: prochaine.as_deref().map(date_depuis).transpose()?,
    })
}

fn jour_avant(d: Date) -> Date {
    date::ajouter_jours(d, -1).unwrap_or(d)
}

impl Fichier {
    fn verifier_echeance(&self, e: &Echeance) -> ResultatStockage<()> {
        e.valider()?;
        let fin = match e.duree {
            Duree::JusquAu(d) => Some(d),
            _ => None,
        };
        if [Some(e.date_debut), fin]
            .into_iter()
            .flatten()
            .any(|d| !date::plausible(d))
        {
            return Err(ErreurStockage::DonneeInvalide(
                "date de l'échéance hors de 1900 à 2100".into(),
            ));
        }
        let source = self.obtenir_compte(e.compte_id)?;
        if let Some(dest) = e.compte_destination {
            let destination = self.obtenir_compte(dest)?;
            if dest == e.compte_id {
                return Err(ErreurStockage::DonneeInvalide(
                    "le compte source et le compte destination doivent être différents".into(),
                ));
            }
            if source.devise != destination.devise {
                return Err(ErreurStockage::DonneeInvalide(
                    "un virement récurrent doit relier deux comptes de même devise".into(),
                ));
            }
        }
        Ok(())
    }

    /// Enregistre une nouvelle échéance ; sa première occurrence devient la prochaine à traiter.
    pub fn creer_echeance(&mut self, e: &Echeance) -> ResultatStockage<EcheanceId> {
        self.ecrire()?;
        self.verifier_echeance(e)?;
        let prochaine = e.premiere_occurrence_apres(jour_avant(e.date_debut))?;
        let (fin, nb) = match e.duree {
            Duree::SansFin => (None, None),
            Duree::JusquAu(d) => (Some(d.to_string()), None),
            Duree::Occurrences(n) => (None, Some(n)),
        };
        self.connexion.execute(
            "INSERT INTO echeance (compte_id, compte_destination, tiers_id, categorie_id, montant, \
             memo, periode, intervalle, jour, date_debut, date_fin, nb_occurrences, mode, \
             report_jour_ouvre, prochaine_date) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                e.compte_id.0,
                e.compte_destination.map(|c| c.0),
                e.tiers_id.map(|t| t.0),
                e.categorie_id.map(|c| c.0),
                e.montant.en_centimes(),
                e.memo,
                vers_texte(&e.frequence.periode)?,
                e.frequence.intervalle,
                serde_json::to_string(&e.jour)
                    .map_err(|x| ErreurStockage::DonneeInvalide(x.to_string()))?,
                e.date_debut.to_string(),
                fin,
                nb,
                vers_texte(&e.mode)?,
                i64::from(e.report_jour_ouvre),
                prochaine.map(|d| d.to_string()),
            ],
        )?;
        Ok(EcheanceId(self.connexion.last_insert_rowid()))
    }

    pub fn obtenir_echeance(&self, id: EcheanceId) -> ResultatStockage<EcheanceSuivie> {
        let sql = format!("SELECT {COLONNES} FROM echeance WHERE id = ?1");
        let mut req = self.connexion.prepare(&sql)?;
        let mut lignes = req.query([id.0])?;
        match lignes.next()? {
            Some(r) => echeance_depuis(r),
            None => Err(ErreurStockage::Introuvable(format!("échéance {id}"))),
        }
    }

    pub fn lister_echeances(&self) -> ResultatStockage<Vec<EcheanceSuivie>> {
        let sql = format!("SELECT {COLONNES} FROM echeance ORDER BY date_debut, id");
        let mut req = self.connexion.prepare(&sql)?;
        let mut lignes = req.query([])?;
        let mut res = Vec::new();
        while let Some(r) = lignes.next()? {
            res.push(echeance_depuis(r)?);
        }
        Ok(res)
    }

    /// Modifie une échéance. Les occurrences déjà traitées restent traitées : le pointeur repart de
    /// la première occurrence non traitée du nouveau calendrier.
    pub fn modifier_echeance(&mut self, e: &Echeance) -> ResultatStockage<()> {
        self.ecrire()?;
        self.verifier_echeance(e)?;
        let ancienne = self.obtenir_echeance(e.id)?;
        // Aucune occurrence encore traitée : le nouveau calendrier repart de sa date de début (sinon
        // avancer la date de début ferait sauter les occurrences d'avant l'ancienne date).
        let premiere_ancienne = ancienne
            .echeance
            .premiere_occurrence_apres(jour_avant(ancienne.echeance.date_debut))?;
        let rien_traite = ancienne.prochaine.is_some() && ancienne.prochaine == premiere_ancienne;
        let base = match ancienne.prochaine {
            _ if rien_traite => jour_avant(e.date_debut),
            Some(p) => jour_avant(p),
            None => {
                // Échéance terminée : toutes ses occurrences ont été traitées (créées, validées ou
                // ignorées). On repart de la dernière, pour ne pas reproposer une occurrence ignorée.
                let mut derniere = None;
                let mut curseur = jour_avant(ancienne.echeance.date_debut);
                while let Some(x) = ancienne.echeance.premiere_occurrence_apres(curseur)? {
                    derniere = Some(x);
                    curseur = x;
                }
                derniere.unwrap_or_else(|| jour_avant(e.date_debut))
            }
        };
        let prochaine = e.premiere_occurrence_apres(base)?;
        let (fin, nb) = match e.duree {
            Duree::SansFin => (None, None),
            Duree::JusquAu(d) => (Some(d.to_string()), None),
            Duree::Occurrences(n) => (None, Some(n)),
        };
        self.connexion.execute(
            "UPDATE echeance SET compte_id=?2, compte_destination=?3, tiers_id=?4, categorie_id=?5, \
             montant=?6, memo=?7, periode=?8, intervalle=?9, jour=?10, date_debut=?11, date_fin=?12, \
             nb_occurrences=?13, mode=?14, report_jour_ouvre=?15, prochaine_date=?16 WHERE id=?1",
            params![
                e.id.0,
                e.compte_id.0,
                e.compte_destination.map(|c| c.0),
                e.tiers_id.map(|t| t.0),
                e.categorie_id.map(|c| c.0),
                e.montant.en_centimes(),
                e.memo,
                vers_texte(&e.frequence.periode)?,
                e.frequence.intervalle,
                serde_json::to_string(&e.jour)
                    .map_err(|x| ErreurStockage::DonneeInvalide(x.to_string()))?,
                e.date_debut.to_string(),
                fin,
                nb,
                vers_texte(&e.mode)?,
                i64::from(e.report_jour_ouvre),
                prochaine.map(|d| d.to_string()),
            ],
        )?;
        Ok(())
    }

    /// Supprime une échéance. Les opérations déjà générées restent, détachées de l'échéance.
    pub fn supprimer_echeance(&mut self, id: EcheanceId) -> ResultatStockage<()> {
        self.ecrire()?;
        self.obtenir_echeance(id)?;
        let tx = self.connexion.savepoint()?;
        tx.execute(
            "UPDATE operation SET echeance_id = NULL WHERE echeance_id = ?1",
            [id.0],
        )?;
        tx.execute("DELETE FROM echeance WHERE id = ?1", [id.0])?;
        tx.commit()?;
        Ok(())
    }

    fn libelles_tiers(&self) -> ResultatStockage<HashMap<i64, String>> {
        Ok(self
            .lister_tiers()?
            .into_iter()
            .map(|t| (t.id.0, t.nom))
            .collect())
    }

    fn occurrence(e: &Echeance, date: Date, tiers: &HashMap<i64, String>) -> Occurrence {
        let libelle = e
            .tiers_id
            .and_then(|t| tiers.get(&t.0).cloned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| e.memo.clone());
        Occurrence {
            echeance_id: e.id,
            date,
            compte_id: e.compte_id,
            compte_destination: e.compte_destination,
            libelle,
            montant: e.montant,
            mode: e.mode,
        }
    }

    /// Occurrences échues (jusqu'à `aujourd_hui` inclus) pas encore traitées, par date.
    pub fn echeances_dues(&self, aujourd_hui: Date) -> ResultatStockage<Vec<Occurrence>> {
        let tiers = self.libelles_tiers()?;
        let mut dues = Vec::new();
        for suivie in self.lister_echeances()? {
            let Some(p) = suivie.prochaine else { continue };
            for d in suivie.echeance.occurrences_entre(p, aujourd_hui)? {
                dues.push(Self::occurrence(&suivie.echeance, d, &tiers));
            }
        }
        dues.sort_by_key(|o| (o.date, o.echeance_id.0));
        Ok(dues)
    }

    /// Occurrences des `jours` prochains jours (aujourd'hui exclu), pas encore créées (F-25).
    pub fn echeances_a_venir(
        &self,
        aujourd_hui: Date,
        jours: i64,
    ) -> ResultatStockage<Vec<Occurrence>> {
        let tiers = self.libelles_tiers()?;
        let Some(demain) = date::ajouter_jours(aujourd_hui, 1) else {
            return Ok(Vec::new());
        };
        let Some(fin) = date::ajouter_jours(aujourd_hui, jours) else {
            return Ok(Vec::new());
        };
        let mut venir = Vec::new();
        for suivie in self.lister_echeances()? {
            let Some(p) = suivie.prochaine else { continue };
            let du = p.max(demain);
            for d in suivie.echeance.occurrences_entre(du, fin)? {
                venir.push(Self::occurrence(&suivie.echeance, d, &tiers));
            }
        }
        venir.sort_by_key(|o| (o.date, o.echeance_id.0));
        Ok(venir)
    }

    /// Crée les opérations d'une occurrence et fait avancer le pointeur de l'échéance.
    pub(crate) fn traiter_occurrence(
        &mut self,
        e: &Echeance,
        date: Date,
        montant: Option<Montant>,
    ) -> ResultatStockage<u32> {
        let suivante = e.premiere_occurrence_apres(date)?;
        // Point de sauvegarde plutôt que transaction : s'emboîte dans l'import d'un relevé,
        // qui tourne déjà dans sa propre transaction (et en fait une à lui seul sinon).
        let tx = self.connexion.savepoint()?;
        let mut creees = 0;
        if let Some(montant) = montant {
            if let Some(destination) = e.compte_destination {
                let id = creer_virement_tx(
                    &tx,
                    &DemandeVirement {
                        date,
                        compte_source: e.compte_id,
                        compte_destination: destination,
                        montant_debite: montant.abs(),
                        montant_credite: montant.abs(),
                        memo: e.memo.clone(),
                    },
                )?;
                tx.execute(
                    "UPDATE operation SET echeance_id = ?1 WHERE virement_id = ?2",
                    params![e.id.0, id.0],
                )?;
            } else {
                let mut op = Operation::nouvelle(OperationId(0), e.compte_id, date, montant);
                op.tiers_id = e.tiers_id;
                op.categorie_id = e.categorie_id;
                op.memo.clone_from(&e.memo);
                op.echeance_id = Some(e.id);
                inserer_operation(&tx, &op)?;
            }
            creees = 1;
        }
        tx.execute(
            "UPDATE echeance SET prochaine_date = ?2 WHERE id = ?1",
            params![e.id.0, suivante.map(|d| d.to_string())],
        )?;
        tx.commit()?;
        Ok(creees)
    }

    /// À appeler à l'ouverture du fichier : crée les occurrences échues des échéances
    /// automatiques (une seule commande annulable) et renvoie celles à valider.
    pub fn generer_echeances(&mut self, aujourd_hui: Date) -> ResultatStockage<ResumeGeneration> {
        if self.lecture_seule() {
            return Ok(ResumeGeneration {
                creees: 0,
                a_valider: self
                    .echeances_dues(aujourd_hui)?
                    .into_iter()
                    .filter(|o| o.mode == ModeEcheance::Rappel)
                    .collect(),
            });
        }
        let mut creees = 0;
        let automatiques: Vec<Occurrence> = self
            .echeances_dues(aujourd_hui)?
            .into_iter()
            .filter(|o| o.mode == ModeEcheance::Automatique)
            .collect();
        if !automatiques.is_empty() {
            creees = self.en_un_lot(|f| {
                let mut n = 0;
                for o in &automatiques {
                    let e = f.obtenir_echeance(o.echeance_id)?.echeance;
                    n += f.traiter_occurrence(&e, o.date, Some(e.montant))?;
                }
                Ok(n)
            })?;
        }
        // Mensualités des prêts : une ligne ventilée sur le compte qui paie.
        creees += self.inscrire_echeances_des_prets(aujourd_hui)?;
        let a_valider = self
            .echeances_dues(aujourd_hui)?
            .into_iter()
            .filter(|o| o.mode == ModeEcheance::Rappel)
            .collect();
        Ok(ResumeGeneration { creees, a_valider })
    }

    pub(crate) fn occurrence_attendue(
        &self,
        id: EcheanceId,
        date: Date,
    ) -> ResultatStockage<Echeance> {
        let suivie = self.obtenir_echeance(id)?;
        if suivie.prochaine != Some(date) {
            return Err(ErreurStockage::DonneeInvalide(
                "traitez les occurrences d'une échéance dans l'ordre des dates".into(),
            ));
        }
        Ok(suivie.echeance)
    }

    /// Valide une occurrence en mode rappel, avec un montant ajusté si besoin (F-24).
    pub fn valider_occurrence(
        &mut self,
        id: EcheanceId,
        date: Date,
        montant: Option<Montant>,
    ) -> ResultatStockage<()> {
        self.ecrire()?;
        let e = self.occurrence_attendue(id, date)?;
        self.traiter_occurrence(&e, date, Some(montant.unwrap_or(e.montant)))?;
        Ok(())
    }

    /// Passe une occurrence sans créer d'opération.
    pub fn ignorer_occurrence(&mut self, id: EcheanceId, date: Date) -> ResultatStockage<()> {
        self.ecrire()?;
        let e = self.occurrence_attendue(id, date)?;
        self.traiter_occurrence(&e, date, None)?;
        Ok(())
    }
}

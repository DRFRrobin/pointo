//! Opérations récurrentes : l'échéancier (§ 3.6, F-21 à F-25).
//!
//! Les dates sont calculées **à partir de la date de début** (n-ième occurrence), jamais en
//! ajoutant un mois à l'échéance précédente : sinon une échéance du 31 janvier glisserait
//! au 28 février puis au 28 mars, 28 avril…

use crate::date::{self, Date, JourSemaine, Weekday};
use serde::{Deserialize, Serialize};

use crate::erreur::{Erreur, Resultat};
use crate::ids::{CategorieId, CompteId, EcheanceId, TiersId};
use crate::montant::Montant;
use crate::ventilation::LigneVentilation;

/// Pas élémentaire de la récurrence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Periode {
    Jours,
    Semaines,
    Mois,
}

/// Fréquence = période × intervalle (« tous les N jours / semaines / mois », F-22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frequence {
    pub periode: Periode,
    pub intervalle: u32,
}

impl Frequence {
    pub const QUOTIDIENNE: Frequence = Frequence {
        periode: Periode::Jours,
        intervalle: 1,
    };
    pub const HEBDOMADAIRE: Frequence = Frequence {
        periode: Periode::Semaines,
        intervalle: 1,
    };
    pub const BIMENSUELLE: Frequence = Frequence {
        periode: Periode::Semaines,
        intervalle: 2,
    };
    pub const MENSUELLE: Frequence = Frequence {
        periode: Periode::Mois,
        intervalle: 1,
    };
    pub const BIMESTRIELLE: Frequence = Frequence {
        periode: Periode::Mois,
        intervalle: 2,
    };
    pub const TRIMESTRIELLE: Frequence = Frequence {
        periode: Periode::Mois,
        intervalle: 3,
    };
    pub const SEMESTRIELLE: Frequence = Frequence {
        periode: Periode::Mois,
        intervalle: 6,
    };
    pub const ANNUELLE: Frequence = Frequence {
        periode: Periode::Mois,
        intervalle: 12,
    };
}

/// Choix du jour pour les périodes en mois (ignoré pour les jours et semaines).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JourEcheance {
    /// Même jour que la date de début (ramené au dernier jour si le mois est plus court).
    CommeLaDateDeDebut,
    /// Jour fixe, 1 à 31 (« le 5 ») ; ramené au dernier jour si le mois est plus court.
    Fixe(u8),
    /// Dernier jour du mois.
    DernierDuMois,
    /// N-ième jour de semaine du mois (« 2e mardi ») ; `rang` = 1 à 4, ou 5 pour « dernier ».
    NiemeJourSemaine { rang: u8, jour: JourSemaine },
}

/// Durée de l'échéance (F-23).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Duree {
    SansFin,
    JusquAu(Date),
    Occurrences(u32),
}

/// Saisie automatique ou rappel à valider (F-24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeEcheance {
    Automatique,
    Rappel,
}

/// Une échéance (modèle d'opération + règle de récurrence). Table `echeance`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Echeance {
    pub id: EcheanceId,
    pub compte_id: CompteId,
    /// Compte destination si l'échéance est un virement récurrent (F-29).
    pub compte_destination: Option<CompteId>,
    pub tiers_id: Option<TiersId>,
    pub categorie_id: Option<CategorieId>,
    pub ventilation: Vec<LigneVentilation>,
    /// Montant fixe ou estimé (ajustable à la validation en mode rappel).
    pub montant: Montant,
    pub memo: String,
    pub frequence: Frequence,
    pub jour: JourEcheance,
    pub date_debut: Date,
    pub duree: Duree,
    pub mode: ModeEcheance,
    /// Reporter au jour ouvré suivant si la date tombe un week-end ou un jour férié.
    pub report_jour_ouvre: bool,
}

impl Echeance {
    /// Date de la `n`-ième occurrence (0 = première), avant report éventuel.
    /// `None` si la date sort du calendrier.
    pub fn date_theorique(&self, n: u32) -> Option<Date> {
        let pas = n.checked_mul(self.frequence.intervalle)?;
        match self.frequence.periode {
            Periode::Jours => date::ajouter_jours(self.date_debut, pas.into()),
            Periode::Semaines => date::ajouter_jours(self.date_debut, i64::from(pas) * 7),
            Periode::Mois => {
                let premier = date::avec_jour(self.date_debut, 1)?;
                let jour_debut = date::jour(self.date_debut);
                let du_mois = |k: u32| {
                    jour_dans_le_mois(date::ajouter_mois(premier, k)?, self.jour, jour_debut)
                };
                // Jour fixe (le 5) ou « 2ᵉ mardi » avant la date de début (le 20) : le mois du
                // début n'a pas d'occurrence. Sans ce décalage, l'occurrence 0 tomberait avant le
                // début et « 12 mensualités » n'en donnerait que 11.
                let decalage = if du_mois(0)? < self.date_debut {
                    self.frequence.intervalle
                } else {
                    0
                };
                du_mois(pas.checked_add(decalage)?)
            }
        }
    }

    /// Date effective de la `n`-ième occurrence (après report au jour ouvré si demandé).
    pub fn date_occurrence(&self, n: u32) -> Option<Date> {
        let d = self.date_theorique(n)?;
        Some(if self.report_jour_ouvre {
            jour_ouvre_suivant(d)
        } else {
            d
        })
    }

    /// Toutes les occurrences comprises entre `du` et `au` inclus, dans la limite de la durée.
    /// Sert à la liste des échéances à 30 jours et au solde prévisionnel (F-25).
    pub fn occurrences_entre(&self, du: Date, au: Date) -> Resultat<Vec<Date>> {
        self.valider()?;
        let mut dates = Vec::new();
        for n in 0.. {
            if let Duree::Occurrences(max) = self.duree {
                if n >= max {
                    break;
                }
            }
            let Some(theorique) = self.date_theorique(n) else {
                break;
            };
            if let Duree::JusquAu(fin) = self.duree {
                if theorique > fin {
                    break;
                }
            }
            let effective = self.date_occurrence(n).unwrap_or(theorique);
            if theorique > au && effective > au {
                break;
            }
            // Avec le report au jour ouvré, deux dates théoriques (samedi et dimanche d'une
            // échéance quotidienne) tombent le même lundi : une seule occurrence.
            if effective >= du && effective <= au && dates.last() != Some(&effective) {
                dates.push(effective);
            }
        }
        Ok(dates)
    }

    /// Première occurrence **strictement après** `apres` (ou la toute première si `apres` précède
    /// le début), dans la limite de la durée. `None` quand l'échéance est terminée.
    /// Sert à faire avancer le pointeur « prochaine date » de l'échéance (F-24).
    pub fn premiere_occurrence_apres(&self, apres: Date) -> Resultat<Option<Date>> {
        self.valider()?;
        for n in 0.. {
            if let Duree::Occurrences(max) = self.duree {
                if n >= max {
                    return Ok(None);
                }
            }
            let Some(theorique) = self.date_theorique(n) else {
                return Ok(None);
            };
            if let Duree::JusquAu(fin) = self.duree {
                if theorique > fin {
                    return Ok(None);
                }
            }
            let effective = self.date_occurrence(n).unwrap_or(theorique);
            if effective > apres {
                return Ok(Some(effective));
            }
        }
        Ok(None)
    }

    /// Contrôles de cohérence avant enregistrement.
    pub fn valider(&self) -> Resultat<()> {
        if self.frequence.intervalle == 0 {
            return Err(Erreur::EcheanceInvalide(
                "l'intervalle doit être au moins 1".into(),
            ));
        }
        match self.jour {
            JourEcheance::Fixe(j) if !(1..=31).contains(&j) => {
                Err(Erreur::EcheanceInvalide(format!("jour {j} hors de 1 à 31")))
            }
            JourEcheance::NiemeJourSemaine { rang, .. } if !(1..=5).contains(&rang) => Err(
                Erreur::EcheanceInvalide(format!("rang {rang} hors de 1 à 5")),
            ),
            _ => Ok(()),
        }
    }
}

fn jour_dans_le_mois(premier: Date, jour: JourEcheance, jour_debut: u32) -> Option<Date> {
    let dernier = date::dernier_du_mois(premier);
    let jour_borne = |j: u32| date::avec_jour(premier, j.min(date::jour(dernier)));
    match jour {
        JourEcheance::CommeLaDateDeDebut => jour_borne(jour_debut),
        JourEcheance::Fixe(j) => jour_borne(u32::from(j)),
        JourEcheance::DernierDuMois => Some(dernier),
        JourEcheance::NiemeJourSemaine { rang: 5, jour } => {
            let recul = (date::depuis_lundi(dernier.weekday()) + 7 - jour.depuis_lundi()) % 7;
            date::ajouter_jours(dernier, -i64::from(recul))
        }
        JourEcheance::NiemeJourSemaine { rang, jour } => {
            let avance = (jour.depuis_lundi() + 7 - date::depuis_lundi(premier.weekday())) % 7;
            let d = date::ajouter_jours(premier, i64::from(avance) + 7 * i64::from(rang - 1))?;
            (date::mois(d) == date::mois(premier)).then_some(d)
        }
    }
}

/// Premier jour ouvré (ni samedi, ni dimanche, ni férié en France) à partir de `date` incluse.
pub fn jour_ouvre_suivant(mut jour: Date) -> Date {
    while matches!(jour.weekday(), Weekday::Saturday | Weekday::Sunday) || est_ferie(jour) {
        match date::ajouter_jours(jour, 1) {
            Some(d) => jour = d,
            None => break,
        }
    }
    jour
}

/// Jours fériés en France métropolitaine (Alsace-Moselle non gérée pour l'instant).
pub fn est_ferie(jour: Date) -> bool {
    let fixes = [
        (1, 1),
        (5, 1),
        (5, 8),
        (7, 14),
        (8, 15),
        (11, 1),
        (11, 11),
        (12, 25),
    ];
    if fixes.contains(&(date::mois(jour), date::jour(jour))) {
        return true;
    }
    let Some(paques) = dimanche_de_paques(date::annee(jour)) else {
        return false;
    };
    [1_i64, 39, 50] // lundi de Pâques, Ascension, lundi de Pentecôte
        .iter()
        .filter_map(|&j| date::ajouter_jours(paques, j))
        .any(|f| f == jour)
}

/// Date de Pâques (calendrier grégorien, algorithme de Meeus / Jones / Butcher).
pub fn dimanche_de_paques(annee: i32) -> Option<Date> {
    let a = annee % 19;
    let b = annee / 100;
    let c = annee % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let mois = (h + l - 7 * m + 114) / 31;
    let jour = (h + l - 7 * m + 114) % 31 + 1;
    crate::date::nouvelle(annee, mois as u32, jour as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(a: i32, m: u32, j: u32) -> Date {
        crate::date::nouvelle(a, m, j).unwrap()
    }

    #[test]
    fn occurrences_comptees_a_partir_du_debut() {
        // Prêt de 12 mensualités le 5, signé le 20 novembre : 12 dates, la première en décembre.
        let mut e = echeance(
            date(2026, 11, 20),
            Frequence::MENSUELLE,
            JourEcheance::Fixe(5),
        );
        e.duree = Duree::Occurrences(12);
        let dates = e
            .occurrences_entre(date(2026, 1, 1), date(2030, 1, 1))
            .unwrap();
        assert_eq!(dates.len(), 12);
        assert_eq!(dates[0], date(2026, 12, 5));
        assert_eq!(dates[11], date(2027, 11, 5));
        assert!(dates.iter().all(|d| *d >= e.date_debut));
        // Jour fixe après le début : le mois du début compte.
        let e = echeance(
            date(2026, 11, 2),
            Frequence::MENSUELLE,
            JourEcheance::Fixe(5),
        );
        assert_eq!(e.date_theorique(0), Some(date(2026, 11, 5)));
    }

    fn echeance(debut: Date, frequence: Frequence, jour: JourEcheance) -> Echeance {
        Echeance {
            id: EcheanceId(1),
            compte_id: CompteId(1),
            compte_destination: None,
            tiers_id: None,
            categorie_id: None,
            ventilation: vec![],
            montant: Montant::centimes(-75_000),
            memo: String::new(),
            frequence,
            jour,
            date_debut: debut,
            duree: Duree::SansFin,
            mode: ModeEcheance::Automatique,
            report_jour_ouvre: false,
        }
    }

    #[test]
    fn le_31_tombe_au_dernier_jour_des_mois_courts() {
        // Critère d'acceptation du MVP (§ 11.2).
        let e = echeance(
            date(2027, 1, 31),
            Frequence::MENSUELLE,
            JourEcheance::CommeLaDateDeDebut,
        );
        let dates = e
            .occurrences_entre(date(2027, 1, 1), date(2027, 5, 31))
            .unwrap();
        assert_eq!(
            dates,
            vec![
                date(2027, 1, 31),
                date(2027, 2, 28),
                date(2027, 3, 31),
                date(2027, 4, 30),
                date(2027, 5, 31)
            ]
        );
    }

    #[test]
    fn fevrier_bissextile() {
        let e = echeance(
            date(2028, 1, 15),
            Frequence::MENSUELLE,
            JourEcheance::DernierDuMois,
        );
        assert_eq!(e.date_theorique(1), Some(date(2028, 2, 29)));
    }

    #[test]
    fn deuxieme_mardi_et_dernier_vendredi() {
        let e = echeance(
            date(2026, 12, 1),
            Frequence::MENSUELLE,
            JourEcheance::NiemeJourSemaine {
                rang: 2,
                jour: JourSemaine::Mardi,
            },
        );
        assert_eq!(e.date_theorique(0), Some(date(2026, 12, 8)));
        assert_eq!(e.date_theorique(1), Some(date(2027, 1, 12)));

        let e = echeance(
            date(2026, 12, 1),
            Frequence::MENSUELLE,
            JourEcheance::NiemeJourSemaine {
                rang: 5,
                jour: JourSemaine::Vendredi,
            },
        );
        assert_eq!(e.date_theorique(0), Some(date(2026, 12, 25)));
        assert_eq!(e.date_theorique(1), Some(date(2027, 1, 29)));
    }

    #[test]
    fn credit_sur_240_mois() {
        let mut e = echeance(
            date(2026, 1, 5),
            Frequence::MENSUELLE,
            JourEcheance::Fixe(5),
        );
        e.duree = Duree::Occurrences(240);
        let dates = e
            .occurrences_entre(date(2000, 1, 1), date(2100, 1, 1))
            .unwrap();
        assert_eq!(dates.len(), 240);
        assert_eq!(dates.last(), Some(&date(2045, 12, 5)));
    }

    #[test]
    fn report_au_jour_ouvre_suivant() {
        // Le 5 avril 2026 est le dimanche de Pâques, le 6 le lundi de Pâques (férié).
        let mut e = echeance(
            date(2026, 4, 5),
            Frequence::MENSUELLE,
            JourEcheance::Fixe(5),
        );
        e.report_jour_ouvre = true;
        assert_eq!(e.date_occurrence(0), Some(date(2026, 4, 7)));
    }

    #[test]
    fn hebdomadaire_et_tous_les_10_jours() {
        let e = echeance(
            date(2026, 11, 2),
            Frequence::BIMENSUELLE,
            JourEcheance::CommeLaDateDeDebut,
        );
        assert_eq!(e.date_theorique(2), Some(date(2026, 11, 30)));
        let e = echeance(
            date(2026, 11, 1),
            Frequence {
                periode: Periode::Jours,
                intervalle: 10,
            },
            JourEcheance::CommeLaDateDeDebut,
        );
        assert_eq!(e.date_theorique(3), Some(date(2026, 12, 1)));
    }

    #[test]
    fn paques() {
        assert_eq!(dimanche_de_paques(2026), Some(date(2026, 4, 5)));
        assert_eq!(dimanche_de_paques(2027), Some(date(2027, 3, 28)));
        assert!(est_ferie(date(2027, 5, 6))); // Ascension 2027
    }

    #[test]
    fn echeance_invalide() {
        let mut e = echeance(
            date(2026, 1, 1),
            Frequence::MENSUELLE,
            JourEcheance::Fixe(32),
        );
        assert!(e.valider().is_err());
        e.jour = JourEcheance::Fixe(5);
        e.frequence.intervalle = 0;
        assert!(e.valider().is_err());
    }

    #[test]
    fn report_au_jour_ouvre_sans_doublon() {
        // Bug : une échéance quotidienne reportée au jour ouvré donnait trois fois le lundi
        // (samedi, dimanche et lundi), donc trois opérations créées le même jour.
        let mut e = echeance(
            date(2026, 11, 27),
            Frequence::QUOTIDIENNE,
            JourEcheance::CommeLaDateDeDebut,
        );
        e.report_jour_ouvre = true;
        let dates = e
            .occurrences_entre(date(2026, 11, 27), date(2026, 12, 1))
            .unwrap();
        assert_eq!(
            dates,
            [date(2026, 11, 27), date(2026, 11, 30), date(2026, 12, 1)]
        );
    }
}

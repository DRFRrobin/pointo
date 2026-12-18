//! Tableau d'amortissement d'un compte de prêt (étape 3, tâche 3.9). Le calcul est dans
//! `pointo_core::pret`, l'enregistrement dans `pointo_store::prets`.

use pointo_core::date::{self, Date};
use pointo_core::pret::{restant_du_au, totaux, Assurance, Pret};
use pointo_core::{solde, CompteId, Devise, GroupeCompte, Montant};
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Saisie des paramètres d'un prêt, telle que tapée dans le formulaire.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ParamPret {
    /// « 100 000,00 ».
    pub capital: String,
    /// Taux annuel en % : « 3,00 ».
    pub taux: String,
    pub duree_mois: u32,
    /// « aucune », « taux » (% par an du capital emprunté) ou « mensuelle » (montant par mois).
    pub assurance_mode: String,
    /// « 0,36 » (taux) ou « 30,00 » (montant).
    pub assurance_valeur: String,
    /// AAAA-MM-JJ.
    pub premiere_echeance: String,
    /// Compte d'où partent les mensualités : Pointo y inscrit chacune à sa date.
    pub compte_payeur: Option<i64>,
}

/// Un pourcentage saisi (« 3,5 ») en points de base.
fn points_de_base(texte: &str, quoi: &str) -> Resultat<u32> {
    let t = texte.trim().trim_end_matches('%').trim();
    if t.is_empty() {
        return Ok(0);
    }
    let pb = Montant::analyser(t, Devise::EUR)
        .map_err(|_| format!("{quoi} invalide : « {texte} »."))?
        .en_centimes();
    u32::try_from(pb).map_err(|_| format!("{quoi} ne peut pas être négatif."))
}

impl ParamPret {
    pub fn vers_pret(&self, devise: Devise) -> Resultat<Pret> {
        let capital = Montant::analyser(&self.capital, devise)
            .map_err(|_| format!("Capital invalide : « {} ».", self.capital))?
            .abs();
        let assurance = match self.assurance_mode.as_str() {
            "taux" => Assurance::TauxCapitalInitial(points_de_base(
                &self.assurance_valeur,
                "Taux d'assurance",
            )?),
            "mensuelle" => Assurance::Mensuelle(
                Montant::analyser(&self.assurance_valeur, devise)
                    .map_err(|_| format!("Assurance invalide : « {} ».", self.assurance_valeur))?,
            ),
            _ => Assurance::Aucune,
        };
        let premiere_echeance = self
            .premiere_echeance
            .parse()
            .map_err(|_| "Date de la première échéance invalide.".to_owned())?;
        let pret = Pret {
            capital,
            taux_pb: points_de_base(&self.taux, "Taux")?,
            duree_mois: self.duree_mois,
            assurance,
            premiere_echeance,
        };
        pret.valider().map_err(|e| {
            let t = e.to_string();
            let t = t.strip_prefix("prêt invalide : ").unwrap_or(&t).to_owned();
            let mut c = t.chars();
            c.next()
                .map(|p| p.to_uppercase().collect::<String>() + c.as_str() + ".")
                .unwrap_or_default()
        })?;
        Ok(pret)
    }

    fn depuis_pret(p: &Pret, payeur: Option<CompteId>, devise: Devise) -> Self {
        let pourcent = |pb: u32| Montant::centimes(i64::from(pb)).formater_nombre(Devise::EUR);
        let (mode, valeur) = match p.assurance {
            Assurance::Aucune => ("aucune", String::new()),
            Assurance::TauxCapitalInitial(pb) => ("taux", pourcent(pb)),
            Assurance::Mensuelle(m) => ("mensuelle", m.formater_nombre(devise)),
        };
        ParamPret {
            capital: p.capital.formater_nombre(devise),
            taux: pourcent(p.taux_pb),
            duree_mois: p.duree_mois,
            assurance_mode: mode.to_owned(),
            assurance_valeur: valeur,
            premiere_echeance: p.premiere_echeance.to_string(),
            compte_payeur: payeur.map(|c| c.0),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct LigneDto {
    pub numero: u32,
    pub date: String,
    pub mensualite: String,
    pub interets: String,
    pub capital: String,
    pub assurance: String,
    pub restant_du: String,
    /// Échéance passée (date jusqu'à aujourd'hui inclus).
    pub passee: bool,
}

#[derive(Debug, Serialize)]
pub struct AnneeDto {
    pub annee: i32,
    pub echeances: u32,
    pub interets: String,
    pub capital: String,
    pub assurance: String,
    pub restant_du: String,
}

#[derive(Debug, Serialize)]
pub struct PointDto {
    pub date: String,
    pub centimes: i64,
}

#[derive(Debug, Serialize)]
pub struct ResumeDto {
    pub mensualite: String,
    pub assurance: String,
    /// Mensualité + assurance : ce qui part du compte chaque mois.
    pub total_mensuel: String,
    pub interets_total: String,
    pub assurance_total: String,
    pub cout_total: String,
    pub restant_du: String,
    pub restant_du_centimes: i64,
    pub echeances_payees: u32,
    pub echeances_restantes: u32,
    pub derniere_echeance: String,
    /// Écart entre le solde du compte et le capital restant dû (le solde d'un prêt est
    /// négatif : zéro quand ils concordent).
    pub ecart: String,
    pub ecart_centimes: i64,
}

#[derive(Debug, Serialize)]
pub struct PretDto {
    pub compte_id: i64,
    pub compte: String,
    pub devise: String,
    pub solde_compte: String,
    /// Paramètres enregistrés, ou proposés d'après le compte s'il n'y en a pas encore.
    pub parametres: ParamPret,
    pub enregistre: bool,
    /// Absents si les paramètres ne permettent pas de calculer.
    pub resume: Option<ResumeDto>,
    pub annees: Vec<AnneeDto>,
    pub lignes: Vec<LigneDto>,
    /// Capital restant dû après chaque échéance (avec le capital emprunté en premier point).
    pub points: Vec<PointDto>,
    /// Pointo inscrit chaque mensualité à sa date sur le compte qui paie.
    pub inscription_auto: bool,
    /// Échéances déjà inscrites (ou déjà dans les comptes).
    pub generees: u32,
    /// Échéances passées pas encore inscrites (prêt enregistré avec un compte qui paie).
    pub en_attente: u32,
    /// Nom du compte qui paie, s'il y en a un d'enregistré.
    pub payeur: Option<String>,
}

pub fn construire(
    f: &Fichier,
    compte_id: CompteId,
    saisie: Option<ParamPret>,
    aujourd_hui: Date,
) -> Resultat<PretDto> {
    let compte = f.obtenir_compte(compte_id).map_err(msg)?;
    if compte.groupe != GroupeCompte::Credits {
        return Err("Le tableau d'amortissement concerne un compte de prêt.".into());
    }
    let devise = compte.devise;
    let ops = f.operations_du_compte(compte_id).map_err(msg)?;
    let solde_compte = solde::calculer(&compte, &ops, aujourd_hui).actuel;
    let enregistre = f.pret(compte_id).map_err(msg)?;
    let parametres = match (&saisie, &enregistre) {
        (Some(s), _) => s.clone(),
        (None, Some(e)) => ParamPret::depuis_pret(&e.pret, e.compte_payeur, devise),
        (None, None) => ParamPret {
            capital: compte.solde_ouverture.abs().formater_nombre(devise),
            taux: compte
                .taux_interet_pb
                .map(|pb| Montant::centimes(i64::from(pb)).formater_nombre(Devise::EUR))
                .unwrap_or_default(),
            duree_mois: 240,
            assurance_mode: "aucune".into(),
            assurance_valeur: String::new(),
            premiere_echeance: date::ajouter_mois(compte.date_ouverture, 1)
                .unwrap_or(compte.date_ouverture)
                .to_string(),
            compte_payeur: compte.compte_lie.map(|c| c.0),
        },
    };
    let mut dto = PretDto {
        compte_id: compte_id.0,
        compte: compte.nom.clone(),
        devise: devise.code().to_owned(),
        solde_compte: solde_compte.formater(devise),
        parametres: parametres.clone(),
        enregistre: enregistre.is_some(),
        resume: None,
        annees: Vec::new(),
        lignes: Vec::new(),
        points: Vec::new(),
        inscription_auto: enregistre.is_some_and(|e| e.inscription_auto),
        generees: enregistre.map_or(0, |e| e.generees),
        en_attente: 0,
        payeur: None,
    };
    if let Some(e) = &enregistre {
        if let Some(p) = e.compte_payeur {
            dto.payeur = Some(f.obtenir_compte(p).map_err(msg)?.nom);
            if !e.inscription_auto {
                dto.en_attente = e.en_attente(aujourd_hui).map_err(msg)?;
            }
        }
    }
    // Une saisie incomplète n'est pas une erreur : pas de tableau, simplement.
    let pret = match parametres.vers_pret(devise) {
        Ok(p) => p,
        Err(e) if saisie.is_some() => return Err(e),
        Err(_) => return Ok(dto),
    };
    let tableau = pret.tableau().map_err(msg)?;
    let (interets, assurance, cout) = totaux(&tableau);
    let restant = restant_du_au(&pret, &tableau, aujourd_hui);
    let payees = tableau.iter().filter(|l| l.date <= aujourd_hui).count() as u32;
    let mensualite = pret.mensualite().map_err(msg)?;
    let ecart = solde_compte + restant;
    dto.resume = Some(ResumeDto {
        mensualite: mensualite.formater(devise),
        assurance: pret.assurance_mensuelle().formater(devise),
        total_mensuel: (mensualite + pret.assurance_mensuelle()).formater(devise),
        interets_total: interets.formater(devise),
        assurance_total: assurance.formater(devise),
        cout_total: cout.formater(devise),
        restant_du: restant.formater(devise),
        restant_du_centimes: restant.en_centimes(),
        echeances_payees: payees,
        echeances_restantes: pret.duree_mois - payees,
        derniere_echeance: tableau
            .last()
            .map(|l| l.date.to_string())
            .unwrap_or_default(),
        ecart: ecart.formater(devise),
        ecart_centimes: ecart.en_centimes(),
    });
    for l in &tableau {
        let annee = date::annee(l.date);
        if dto.annees.last().map(|a| a.annee) != Some(annee) {
            dto.annees.push(AnneeDto {
                annee,
                echeances: 0,
                interets: String::new(),
                capital: String::new(),
                assurance: String::new(),
                restant_du: String::new(),
            });
        }
    }
    for a in &mut dto.annees {
        let de_l_annee: Vec<_> = tableau
            .iter()
            .filter(|l| date::annee(l.date) == a.annee)
            .collect();
        a.echeances = de_l_annee.len() as u32;
        a.interets = de_l_annee
            .iter()
            .map(|l| l.interets)
            .sum::<Montant>()
            .formater(devise);
        a.capital = de_l_annee
            .iter()
            .map(|l| l.capital)
            .sum::<Montant>()
            .formater(devise);
        a.assurance = de_l_annee
            .iter()
            .map(|l| l.assurance)
            .sum::<Montant>()
            .formater(devise);
        a.restant_du = de_l_annee
            .last()
            .map(|l| l.restant_du.formater(devise))
            .unwrap_or_default();
    }
    dto.points.push(PointDto {
        date: pret
            .premiere_echeance
            .checked_sub(jiff::Span::new().months(1))
            .unwrap_or(pret.premiere_echeance)
            .to_string(),
        centimes: pret.capital.en_centimes(),
    });
    for l in &tableau {
        dto.points.push(PointDto {
            date: l.date.to_string(),
            centimes: l.restant_du.en_centimes(),
        });
        dto.lignes.push(LigneDto {
            numero: l.numero,
            date: l.date.to_string(),
            mensualite: l.mensualite.formater_nombre(devise),
            interets: l.interets.formater_nombre(devise),
            capital: l.capital.formater_nombre(devise),
            assurance: l.assurance.formater_nombre(devise),
            restant_du: l.restant_du.formater_nombre(devise),
            passee: l.date <= aujourd_hui,
        });
    }
    Ok(dto)
}

#[tauri::command(async)]
pub fn pret_compte(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    param: Option<ParamPret>,
) -> Resultat<PretDto> {
    etat.avec(|s| {
        construire(
            s.fichier()?,
            CompteId(compte_id),
            param,
            date::aujourd_hui(),
        )
    })
}

/// Enregistre les paramètres du prêt d'un compte ; `None` les retire.
#[tauri::command(async)]
pub fn definir_pret(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    param: Option<ParamPret>,
) -> Resultat<()> {
    etat.avec(|s| {
        let f = s.fichier_mut()?;
        let id = CompteId(compte_id);
        let pret = match &param {
            Some(p) => Some(p.vers_pret(f.obtenir_compte(id).map_err(msg)?.devise)?),
            None => None,
        };
        let payeur = param.as_ref().and_then(|p| p.compte_payeur).map(CompteId);
        f.definir_pret(id, pret.as_ref(), payeur, date::aujourd_hui())
            .map_err(msg)
    })
}

/// Inscrit sur le compte qui paie les échéances passées pas encore inscrites, puis les
/// suivantes à leur date. Renvoie le nombre d'opérations créées.
#[tauri::command(async)]
pub fn inscrire_echeances_pret(etat: tauri::State<'_, Etat>, compte_id: i64) -> Resultat<u32> {
    etat.avec(|s| {
        s.fichier_mut()?
            .inscrire_echeances_pret(CompteId(compte_id), date::aujourd_hui())
            .map_err(msg)
    })
}

/// Les échéances passées sont déjà saisies : seules les suivantes seront inscrites.
#[tauri::command(async)]
pub fn ignorer_echeances_pret(etat: tauri::State<'_, Etat>, compte_id: i64) -> Resultat<()> {
    etat.avec(|s| {
        s.fichier_mut()?
            .ignorer_echeances_pret(CompteId(compte_id), date::aujourd_hui())
            .map_err(msg)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, TypeCompte};

    fn d(a: i32, m: u32, j: u32) -> Date {
        date::nouvelle(a, m, j).unwrap()
    }

    #[test]
    fn tableau_d_un_compte_de_pret() {
        let mut f = Fichier::en_memoire().unwrap();
        let mut c = Compte::nouveau(
            CompteId(0),
            "Prêt maison",
            TypeCompte::PretImmobilier,
            Devise::EUR,
            Montant::centimes(-10_000_000),
            d(2026, 1, 10),
        );
        c.taux_interet_pb = Some(300);
        let id = f.creer_compte(&c).unwrap();

        // Sans paramètres enregistrés : proposés d'après le compte.
        let p = construire(&f, id, None, d(2026, 6, 15)).unwrap();
        assert!(!p.enregistre);
        assert_eq!(p.parametres.taux, "3,00");
        assert_eq!(p.parametres.premiere_echeance, "2026-02-10");
        let r = p.resume.as_ref().unwrap();
        assert_eq!(
            r.mensualite,
            Montant::centimes(55_460).formater(Devise::EUR)
        );
        assert_eq!(r.echeances_payees, 5);
        assert_eq!(r.echeances_restantes, 235);
        assert_eq!(p.lignes.len(), 240);
        assert_eq!(p.points.len(), 241);
        assert_eq!(p.annees[0].annee, 2026);
        assert_eq!(p.annees[0].echeances, 11);
        // Le compte n'a pas encore d'échéance : il reste à −100 000 €, l'écart est le
        // capital déjà remboursé.
        assert_eq!(r.ecart_centimes, -10_000_000 + r.restant_du_centimes);

        // Avec une assurance, enregistré.
        let mut saisie = p.parametres.clone();
        saisie.assurance_mode = "taux".into();
        saisie.assurance_valeur = "0,36".into();
        let apercu = construire(&f, id, Some(saisie.clone()), d(2026, 6, 15)).unwrap();
        assert_eq!(
            apercu.resume.unwrap().total_mensuel,
            Montant::centimes(58_460).formater(Devise::EUR)
        );
        let pret = saisie.vers_pret(Devise::EUR).unwrap();
        f.definir_pret(id, Some(&pret), None, d(2026, 6, 15))
            .unwrap();
        let p = construire(&f, id, None, d(2026, 6, 15)).unwrap();
        assert!(p.enregistre);
        assert_eq!(p.parametres.assurance_valeur, "0,36");

        // Saisie fautive : message lisible.
        saisie.duree_mois = 0;
        let e = construire(&f, id, Some(saisie), d(2026, 6, 15)).unwrap_err();
        assert_eq!(e, "La durée doit être comprise entre 1 et 480 mois.");
    }
}

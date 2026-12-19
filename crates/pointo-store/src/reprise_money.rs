//! Reprise d'un fichier Microsoft Money (étape 2.7) : comptes, catégories, tiers, opérations
//! (ventilations, virements, pointage) et échéances, en **un seul lot** annulable par Ctrl+Z,
//! après une sauvegarde du fichier Pointo.
//!
//! Les données arrivent déjà lues par `pointo-money` ([`FichierMoney`]) ; on choisit les comptes
//! Money à reprendre. Seules les catégories et tiers utilisés par ces comptes sont créés, ou
//! retrouvés s'ils existent déjà (même nom).

use std::collections::{HashMap, HashSet};

use pointo_core::date::{self, Date};
use pointo_core::echeance::{Duree, Echeance, Frequence, JourEcheance, ModeEcheance, Periode};
use pointo_core::placement::{Mouvement, NatureMouvement};
use pointo_core::{
    CategorieId, Compte, CompteId, Devise, EcheanceId, EtatPointage, LigneVentilation, Montant,
    MouvementId, NatureCategorie, Operation, OperationId, TiersId, TitreId, TypeCompte,
};
use pointo_money::{
    CompteMoney, EtatMoney, FichierMoney, FrequenceMoney, MouvementMoney, OperationMoney, PartMoney,
};
use serde::Serialize;

use crate::operations::{inserer_operation, mettre_a_jour_operation};
use crate::virements::{creer_virement_tx, DemandeVirement};
use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Ce que la reprise a créé.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct BilanReprise {
    pub comptes: u32,
    pub operations: u32,
    /// Virements entre deux comptes repris (chacun compte pour deux opérations).
    pub virements: u32,
    pub ventilees: u32,
    pub categories: u32,
    pub tiers: u32,
    pub echeances: u32,
    /// Échéances Money non reprises (fréquence inconnue ou incohérente).
    pub echeances_ignorees: u32,
    /// Ventilations reprises sans leur détail (part sans catégorie ou total différent) : le
    /// détail est recopié dans le mémo.
    pub ventilations_en_memo: u32,
    /// Achats de titres repris avec leur quantité.
    pub titres: u32,
    /// Opérations sans date dans Money, reprises à la date de la saisie précédente.
    pub dates_estimees: u32,
    /// Dates d'échéances déjà passées, non reprises : les échéances repartent du jour de la reprise.
    pub dates_passees: u32,
}

/// Type Pointo d'un compte Money. Money ne distingue pas les livrets des comptes courants :
/// leur nom le fait.
pub fn type_compte(c: &CompteMoney) -> TypeCompte {
    if let (0, Some(t)) = (c.type_money, type_d_apres_le_nom(&c.nom)) {
        return t;
    }
    if let (5, Some(t @ (TypeCompte::Pea | TypeCompte::Per | TypeCompte::AssuranceVie))) =
        (c.type_money, type_d_apres_le_nom(&c.nom))
    {
        return t;
    }
    match c.type_money {
        2 => TypeCompte::Especes,
        3 => TypeCompte::AutreActif,
        4 => TypeCompte::AutrePassif,
        5 => TypeCompte::CompteTitres,
        6 => TypeCompte::PretConsommation,
        // 0 bancaire, 1 carte de crédit (à relier ensuite au compte prélevé, si besoin).
        _ => TypeCompte::CompteCourant,
    }
}

fn type_d_apres_le_nom(nom: &str) -> Option<TypeCompte> {
    let nom = nom.to_lowercase();
    let mots: Vec<&str> = nom
        .split(|c: char| !c.is_alphanumeric())
        .filter(|m| !m.is_empty())
        .collect();
    let a = |cherches: &[&str]| mots.iter().any(|m| cherches.contains(m));
    Some(if a(&["pea"]) {
        TypeCompte::Pea
    } else if a(&["per", "perp", "perco"]) {
        TypeCompte::Per
    } else if a(&["pel"]) {
        TypeCompte::Pel
    } else if a(&["cel"]) {
        TypeCompte::Cel
    } else if a(&["lep"]) {
        TypeCompte::Lep
    } else if a(&["ldd", "ldds", "codevi"]) {
        TypeCompte::Ldds
    } else if mots.windows(2).any(|m| m == ["assurance", "vie"]) {
        TypeCompte::AssuranceVie
    } else if !a(&["livret"]) {
        return None;
    } else if a(&["a", "bleu"]) {
        TypeCompte::LivretA
    } else if a(&["développement", "developpement", "durable"]) {
        TypeCompte::Ldds
    } else if a(&["populaire"]) {
        TypeCompte::Lep
    } else if a(&["jeune", "jeunes"]) {
        TypeCompte::LivretJeune
    } else {
        TypeCompte::CompteSurLivret
    })
}

fn etat(e: EtatMoney) -> EtatPointage {
    match e {
        EtatMoney::NonPointe => EtatPointage::NonPointe,
        EtatMoney::Pointe => EtatPointage::Pointe,
        EtatMoney::Rapproche => EtatPointage::Rapproche,
    }
}

fn frequence(f: FrequenceMoney, restantes: Option<u32>) -> Option<(Frequence, Duree)> {
    let suite = restantes.map_or(Duree::SansFin, Duree::Occurrences);
    let (periode, intervalle, duree) = match f {
        FrequenceMoney::UneFois => (Periode::Mois, 1, Duree::Occurrences(1)),
        FrequenceMoney::Jours(n) => (Periode::Jours, n, suite),
        FrequenceMoney::Semaines(n) => (Periode::Semaines, n, suite),
        FrequenceMoney::Mois(n) => (Periode::Mois, n, suite),
        FrequenceMoney::Annees(n) => (Periode::Mois, n.checked_mul(12)?, suite),
        FrequenceMoney::Inconnue(_) => return None,
    };
    Some((
        Frequence {
            periode,
            intervalle,
        },
        duree,
    ))
}

/// Pointo a deux niveaux de catégories : au-delà, les niveaux suivants sont accolés au second
/// (« Auto:Entretien:Pneus » devient « Auto » › « Entretien - Pneus »).
fn chemin_deux_niveaux(chemin: &str) -> String {
    let morceaux: Vec<&str> = chemin.split(':').map(str::trim).collect();
    match morceaux.as_slice() {
        [premier, reste @ ..] if reste.len() > 1 => format!("{premier}:{}", reste.join(" - ")),
        _ => chemin.replace('/', "-"),
    }
}

/// Contexte de la reprise : correspondances Money → Pointo.
struct Reprise<'a> {
    money: &'a FichierMoney,
    comptes: HashMap<i64, CompteId>,
    categories: HashMap<i64, CategorieId>,
    tiers: HashMap<i64, TiersId>,
    titres: HashMap<i64, TitreId>,
    categories_avant: usize,
    tiers_avant: usize,
    bilan: BilanReprise,
}

impl Fichier {
    /// Reprend les comptes Money choisis (identifiants Money) dans ce fichier.
    pub fn reprendre_money(
        &mut self,
        money: &FichierMoney,
        comptes: &[i64],
        aujourd_hui: Date,
    ) -> ResultatStockage<BilanReprise> {
        if self.lecture_seule {
            return Err(ErreurStockage::LectureSeule);
        }
        let choisis: Vec<&CompteMoney> = money
            .comptes
            .iter()
            .filter(|c| comptes.contains(&c.id))
            .collect();
        if choisis.is_empty() {
            return Err(ErreurStockage::DonneeInvalide(
                "aucun compte Money choisi".into(),
            ));
        }
        if self.chemin().is_some() {
            self.sauvegarder_partout()?;
        }
        // Le lot est une transaction : une erreur ne laisse rien de la reprise.
        self.en_un_lot(|f| f.reprendre_tout(money, &choisis, aujourd_hui))
    }

    fn reprendre_tout(
        &mut self,
        money: &FichierMoney,
        choisis: &[&CompteMoney],
        aujourd_hui: Date,
    ) -> ResultatStockage<BilanReprise> {
        let compter = |f: &Fichier, table: &str| -> ResultatStockage<usize> {
            let n: i64 =
                f.connexion
                    .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
            Ok(usize::try_from(n).unwrap_or(0))
        };
        let mut r = Reprise {
            money,
            comptes: HashMap::new(),
            categories: HashMap::new(),
            tiers: HashMap::new(),
            titres: HashMap::new(),
            categories_avant: compter(self, "categorie")?,
            tiers_avant: compter(self, "tiers")?,
            bilan: BilanReprise::default(),
        };

        for c in choisis {
            let premiere = money
                .operations
                .iter()
                .filter(|o| o.compte == c.id)
                .map(|o| o.date)
                .min();
            let ouverture = c.ouverture.or(premiere).unwrap_or(aujourd_hui);
            let devise = c
                .devise
                .as_deref()
                .and_then(|d| Devise::nouvelle(d).ok())
                .unwrap_or(Devise::EUR);
            let mut compte = Compte::nouveau(
                CompteId(0),
                c.nom.clone(),
                type_compte(c),
                devise,
                c.solde_initial,
                ouverture,
            );
            compte.notes = c.commentaire.clone().unwrap_or_default();
            compte.ferme = c.ferme;
            compte.banque.clone_from(&c.banque);
            compte.numero.clone_from(&c.numero);
            let id = self.creer_compte(&compte)?;
            r.comptes.insert(c.id, id);
            r.bilan.comptes += 1;
        }

        let par_id: HashMap<i64, &OperationMoney> =
            money.operations.iter().map(|o| (o.id, o)).collect();
        // shortcut: seuls les achats sont repris en titres ; un compte qui a aussi des ventes ou
        // des dividendes reste en opérations simples, à étendre quand leurs codes `act` sont sûrs.
        let avec_autre_activite: HashSet<i64> = money
            .operations
            .iter()
            .filter(|o| o.mouvement.as_ref().is_some_and(|m| !est_apport(o, m)))
            .map(|o| o.compte)
            .collect();
        let mut faites: HashSet<i64> = HashSet::new();
        for o in &money.operations {
            let Some(&compte) = r.comptes.get(&o.compte) else {
                continue;
            };
            if faites.contains(&o.id) {
                continue;
            }
            r.bilan.dates_estimees += u32::from(o.date_estimee);
            // Virement entre deux comptes repris : les deux jambes ensemble.
            if let Some(autre) = self.jambe_en_face(&r, o, &par_id, &faites) {
                self.creer_virement_money(&mut r, o, autre)?;
                r.bilan.dates_estimees += u32::from(autre.date_estimee);
                faites.insert(o.id);
                faites.insert(autre.id);
                for jambe in [o, autre] {
                    if let (Some(&c), false) = (
                        r.comptes.get(&jambe.compte),
                        avec_autre_activite.contains(&jambe.compte),
                    ) {
                        // L'argent viré dans le compte est dépensé par l'achat.
                        self.reprendre_achat(&mut r, c, jambe, true)?;
                    }
                }
                continue;
            }
            if !avec_autre_activite.contains(&o.compte)
                && self.reprendre_achat(&mut r, compte, o, false)?
            {
                faites.insert(o.id);
                continue;
            }
            let op = self.operation_money(&mut r, compte, o)?;
            inserer_operation(&self.connexion, &op)?;
            faites.insert(o.id);
            r.bilan.operations += 1;
        }

        let hier = date::ajouter_jours(aujourd_hui, -1).unwrap_or(aujourd_hui);
        for e in &money.echeances {
            let Some(&compte) = r.comptes.get(&e.compte) else {
                continue;
            };
            let Some((frequence, duree)) = frequence(e.frequence, e.restantes) else {
                r.bilan.echeances_ignorees += 1;
                continue;
            };
            let mut echeance = Echeance {
                id: EcheanceId(0),
                compte_id: compte,
                compte_destination: e.compte_lie.and_then(|c| r.comptes.get(&c).copied()),
                tiers_id: self.tiers_money(&mut r, e.tiers)?,
                categorie_id: self.categorie_money(&mut r, e.categorie, e.montant)?,
                ventilation: Vec::new(),
                montant: e.montant,
                memo: e.memo.clone().unwrap_or_default(),
                frequence,
                // Jour fixe : repartir d'un 28 février ne change pas une échéance du 31.
                jour: match frequence.periode {
                    Periode::Mois => u8::try_from(date::jour(e.prochaine))
                        .map_or(JourEcheance::CommeLaDateDeDebut, JourEcheance::Fixe),
                    _ => JourEcheance::CommeLaDateDeDebut,
                },
                date_debut: e.prochaine,
                duree,
                // En rappel : rien n'est saisi sans être validé.
                mode: ModeEcheance::Rappel,
                report_jour_ouvre: false,
            };
            let (Ok(passees), Ok(suite)) = (
                echeance.occurrences_entre(e.prochaine, hier),
                echeance.premiere_occurrence_apres(hier),
            ) else {
                r.bilan.echeances_ignorees += 1;
                continue;
            };
            let passees = u32::try_from(passees.len()).unwrap_or(u32::MAX);
            r.bilan.dates_passees += passees;
            // Terminée entre-temps : il n'en reste rien à venir.
            let Some(suite) = suite else { continue };
            echeance.date_debut = suite;
            if let Duree::Occurrences(n) = &mut echeance.duree {
                *n -= passees;
            }
            match self.creer_echeance(&echeance) {
                Ok(_) => r.bilan.echeances += 1,
                Err(ErreurStockage::DonneeInvalide(_) | ErreurStockage::Metier(_)) => {
                    r.bilan.echeances_ignorees += 1;
                }
                Err(autre) => return Err(autre),
            }
        }

        for t in &money.titres {
            let Some(&titre) = r.titres.get(&t.id) else {
                continue;
            };
            for &(date, prix) in &t.cours {
                self.definir_cours(titre, date, prix)?;
            }
        }

        let categories_apres = compter(self, "categorie")?;
        let tiers_apres = compter(self, "tiers")?;
        r.bilan.categories = u32::try_from(categories_apres - r.categories_avant).unwrap_or(0);
        r.bilan.tiers = u32::try_from(tiers_apres - r.tiers_avant).unwrap_or(0);
        Ok(r.bilan)
    }

    /// Reprend un achat de titres avec sa quantité ; faux si l'opération n'en est pas un.
    /// `paye` : l'argent est passé par ce compte ; sinon les parts y entrent seules (épargne
    /// salariale, portefeuille repris), sans opération, pour ne pas fausser le solde d'argent.
    fn reprendre_achat(
        &mut self,
        r: &mut Reprise<'_>,
        compte: CompteId,
        o: &OperationMoney,
        paye: bool,
    ) -> ResultatStockage<bool> {
        let Some(m) = &o.mouvement else {
            return Ok(false);
        };
        let Some(t) = r.money.titres.iter().find(|t| t.id == m.titre) else {
            return Ok(false);
        };
        // Ligne vide de Money (ni part ni montant) : rien à reprendre.
        if m.quantite == 0 {
            return Ok(true);
        }
        let titre = match r.titres.get(&t.id) {
            Some(&titre) => titre,
            None => {
                let titre = self.titre_ou_creer(&t.nom, None)?;
                r.titres.insert(t.id, titre);
                titre
            }
        };
        let mouvement = Mouvement {
            id: MouvementId(0),
            compte_id: compte,
            titre_id: titre,
            date: o.date,
            nature: NatureMouvement::Achat,
            quantite: m.quantite,
            montant: o.montant.abs(),
            operation_id: None,
        };
        if paye {
            self.ajouter_mouvement(&mouvement)?;
        } else {
            self.ajouter_parts_sans_argent(&mouvement)?;
        }
        r.bilan.titres += 1;
        Ok(true)
    }

    /// L'autre jambe d'un virement, si elle est dans un compte repris et pas encore traitée :
    /// celle que Money indique, sinon l'opération du compte d'en face, même jour, montant opposé.
    fn jambe_en_face<'m>(
        &self,
        r: &Reprise<'_>,
        o: &OperationMoney,
        par_id: &HashMap<i64, &'m OperationMoney>,
        faites: &HashSet<i64>,
    ) -> Option<&'m OperationMoney> {
        let compte_lie = o.compte_lie.filter(|c| r.comptes.contains_key(c))?;
        if compte_lie == o.compte {
            return None;
        }
        let autre = match o.operation_liee.and_then(|id| par_id.get(&id)) {
            Some(a) => *a,
            None => *par_id.values().find(|a| {
                a.compte == compte_lie
                    && a.compte_lie == Some(o.compte)
                    && a.date == o.date
                    && a.montant.en_centimes() == -o.montant.en_centimes()
                    && !faites.contains(&a.id)
                    && a.id != o.id
            })?,
        };
        (autre.compte == compte_lie
            && !faites.contains(&autre.id)
            && autre.montant.est_debit() != o.montant.est_debit()
            && !autre.montant.est_nul()
            && !o.montant.est_nul())
        .then_some(autre)
    }

    fn creer_virement_money(
        &mut self,
        r: &mut Reprise<'_>,
        a: &OperationMoney,
        b: &OperationMoney,
    ) -> ResultatStockage<()> {
        let (sortie, entree) = if a.montant.est_debit() {
            (a, b)
        } else {
            (b, a)
        };
        let memo = sortie.memo.clone().or_else(|| entree.memo.clone());
        let demande = DemandeVirement {
            date: sortie.date,
            compte_source: r.comptes[&sortie.compte],
            compte_destination: r.comptes[&entree.compte],
            montant_debite: sortie.montant.abs(),
            montant_credite: entree.montant.abs(),
            memo: memo.unwrap_or_default(),
        };
        let virement = creer_virement_tx(&self.connexion, &demande)?;
        let (s, e) = self.obtenir_virement(virement)?;
        for (mut op, m) in [(s, sortie), (e, entree)] {
            op.date = m.date;
            op.etat = etat(m.etat);
            op.numero.clone_from(&m.numero);
            op.tiers_id = self.tiers_money(r, m.tiers)?;
            mettre_a_jour_operation(&self.connexion, &op)?;
        }
        r.bilan.virements += 1;
        Ok(())
    }

    fn operation_money(
        &mut self,
        r: &mut Reprise<'_>,
        compte: CompteId,
        o: &OperationMoney,
    ) -> ResultatStockage<Operation> {
        let mut op = Operation::nouvelle(OperationId(0), compte, o.date, o.montant);
        op.tiers_id = self.tiers_money(r, o.tiers)?;
        op.numero.clone_from(&o.numero);
        op.etat = etat(o.etat);
        let mut memo = o.memo.clone().unwrap_or_default();
        // Virement dont l'autre compte n'est pas repris : opération simple, compte noté.
        if let Some(nom) = o
            .compte_lie
            .filter(|c| !r.comptes.contains_key(c))
            .and_then(|c| r.money.comptes.iter().find(|x| x.id == c))
            .map(|c| c.nom.clone())
        {
            let sens = if o.montant.est_debit() {
                "vers"
            } else {
                "depuis"
            };
            memo = joindre(&format!("Virement {sens} « {nom} »"), &memo);
        }
        if o.ventilation.is_empty() {
            op.categorie_id = self.categorie_money(r, o.categorie, o.montant)?;
        } else {
            match self.ventilation_money(r, o)? {
                Some(lignes) => {
                    op.ventilation = lignes;
                    r.bilan.ventilees += 1;
                }
                None => {
                    memo = joindre(&memo, &self.ventilation_en_texte(&o.ventilation));
                    r.bilan.ventilations_en_memo += 1;
                }
            }
        }
        if o.date_estimee {
            memo = joindre("Sans date dans Money : date à vérifier", &memo);
        }
        op.memo = memo;
        Ok(op)
    }

    /// Les parts, si toutes ont une catégorie et que leur total est celui de l'opération.
    fn ventilation_money(
        &mut self,
        r: &mut Reprise<'_>,
        o: &OperationMoney,
    ) -> ResultatStockage<Option<Vec<LigneVentilation>>> {
        let total: i64 = o.ventilation.iter().map(|p| p.montant.en_centimes()).sum();
        if total != o.montant.en_centimes()
            || o.ventilation
                .iter()
                .any(|p| p.categorie.is_none() || p.compte_lie.is_some())
        {
            return Ok(None);
        }
        let mut lignes = Vec::with_capacity(o.ventilation.len());
        for p in &o.ventilation {
            let Some(categorie_id) = self.categorie_money(r, p.categorie, p.montant)? else {
                return Ok(None);
            };
            lignes.push(LigneVentilation::categorie(
                categorie_id,
                p.montant,
                p.memo.clone().unwrap_or_default(),
            ));
        }
        if pointo_core::ventilation::verifier(o.montant, &lignes).is_err() {
            return Ok(None);
        }
        Ok(Some(lignes))
    }

    fn ventilation_en_texte(&self, parts: &[PartMoney]) -> String {
        let morceaux: Vec<String> = parts
            .iter()
            .map(|p| {
                let montant = p.montant.formater_nombre(Devise::EUR);
                match &p.memo {
                    Some(m) => format!("{montant} ({m})"),
                    None => montant,
                }
            })
            .collect();
        format!("Ventilation Money : {}", morceaux.join(" ; "))
    }

    fn tiers_money(
        &mut self,
        r: &mut Reprise<'_>,
        id: Option<i64>,
    ) -> ResultatStockage<Option<TiersId>> {
        let Some(id) = id else { return Ok(None) };
        if let Some(&t) = r.tiers.get(&id) {
            return Ok(Some(t));
        }
        let Some(nom) = r.money.tiers.iter().find(|t| t.id == id).map(|t| &t.nom) else {
            return Ok(None);
        };
        let t = self.tiers_ou_creer(nom)?;
        r.tiers.insert(id, t);
        Ok(Some(t))
    }

    fn categorie_money(
        &mut self,
        r: &mut Reprise<'_>,
        id: Option<i64>,
        montant: Montant,
    ) -> ResultatStockage<Option<CategorieId>> {
        let Some(id) = id else { return Ok(None) };
        if let Some(&c) = r.categories.get(&id) {
            return Ok(Some(c));
        }
        let Some(cat) = r.money.categories.iter().find(|c| c.id == id) else {
            return Ok(None);
        };
        // Nature : celle de la branche Money ; sinon le sens de la première opération.
        let revenu = if cat.racine_connue {
            cat.revenu
        } else {
            montant.est_credit()
        };
        let nature = if revenu {
            NatureCategorie::Revenu
        } else {
            NatureCategorie::Depense
        };
        let c = self.categorie_ou_creer(&chemin_deux_niveaux(&cat.chemin), nature)?;
        if let Some(c) = c {
            r.categories.insert(id, c);
        }
        Ok(c)
    }
}

/// Achat repris tel quel : des parts et un coût, ou une ligne vide.
fn est_apport(o: &OperationMoney, m: &MouvementMoney) -> bool {
    m.achat
        && ((m.quantite > 0 && o.montant.est_credit()) || (m.quantite == 0 && o.montant.est_nul()))
}

fn joindre(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => format!("{a} — {b}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chemins_ramenes_a_deux_niveaux() {
        assert_eq!(chemin_deux_niveaux("Auto"), "Auto");
        assert_eq!(chemin_deux_niveaux("Auto:Entretien"), "Auto:Entretien");
        assert_eq!(
            chemin_deux_niveaux("Auto:Entretien:Pneus"),
            "Auto:Entretien - Pneus"
        );
        assert_eq!(chemin_deux_niveaux("Achats/Ventes"), "Achats-Ventes");
    }

    #[test]
    fn frequences_money() {
        assert_eq!(
            frequence(FrequenceMoney::Annees(1), None),
            Some((Frequence::ANNUELLE, Duree::SansFin))
        );
        assert_eq!(
            frequence(FrequenceMoney::UneFois, None).map(|f| f.1),
            Some(Duree::Occurrences(1))
        );
        assert_eq!(
            frequence(FrequenceMoney::Mois(1), Some(17)).map(|f| f.1),
            Some(Duree::Occurrences(17))
        );
        assert_eq!(frequence(FrequenceMoney::Inconnue(9), None), None);
    }

    fn exemple() -> FichierMoney {
        pointo_money::lire(
            include_bytes!("../../pointo-money/tests/donnees/exemple.mny"),
            Some("Exemple"),
        )
        .unwrap()
    }

    fn aujourd_hui() -> Date {
        pointo_core::date::nouvelle(2026, 1, 1).unwrap()
    }

    #[test]
    fn reprise_complete_puis_annulee() {
        let money = exemple();
        let mut f = Fichier::en_memoire().unwrap();
        let categories_avant = f.lister_categories().unwrap().len();
        let bilan = f
            .reprendre_money(&money, &[1, 2, 3, 4], aujourd_hui())
            .unwrap();
        assert_eq!(
            bilan,
            BilanReprise {
                comptes: 4,
                // 595 opérations Money, dont les deux jambes d'un virement.
                operations: 593,
                virements: 1,
                ventilees: 1,
                categories: bilan.categories,
                tiers: 4,
                echeances: 1,
                echeances_ignorees: 0,
                ventilations_en_memo: 0,
                titres: 0,
                dates_estimees: 0,
                dates_passees: bilan.dates_passees,
            }
        );
        // Les catégories qui existent déjà (même chemin) sont reprises telles quelles.
        assert_eq!(
            f.lister_categories().unwrap().len(),
            categories_avant + bilan.categories as usize
        );

        let comptes = f.lister_comptes().unwrap();
        let courant = comptes
            .iter()
            .find(|c| c.nom == "Compte courant test")
            .unwrap();
        assert_eq!(courant.solde_ouverture, Montant::centimes(123_456));
        assert_eq!(courant.devise, Devise::EUR);
        let dollars = comptes
            .iter()
            .find(|c| c.nom == "Compte en dollars")
            .unwrap();
        assert_eq!(dollars.devise.code(), "USD");
        assert!(
            comptes
                .iter()
                .find(|c| c.nom == "Carte de crédit fermée")
                .unwrap()
                .ferme
        );

        let ops = f.operations_du_compte(courant.id).unwrap();
        assert_eq!(ops.len(), 590 + 2);
        let rapprochees = ops
            .iter()
            .filter(|o| o.etat == EtatPointage::Rapproche)
            .count();
        assert_eq!(rapprochees, 400);
        let ventilee = ops.iter().find(|o| o.est_ventilee()).unwrap();
        assert_eq!(ventilee.ventilation.len(), 2);
        assert_eq!(ventilee.montant, Montant::centimes(-10_000));
        let virement = ops.iter().find(|o| o.est_virement()).unwrap();
        let (sortie, entree) = f.obtenir_virement(virement.virement_id.unwrap()).unwrap();
        assert_eq!(sortie.montant, Montant::centimes(-50_000));
        assert_eq!(entree.montant, Montant::centimes(50_000));
        assert_eq!(entree.etat, EtatPointage::Pointe);
        assert_eq!(sortie.memo, "Épargne");

        let courses = f
            .categorie_par_chemin("Alimentation:Courses")
            .unwrap()
            .unwrap();
        let cats = f.lister_categories().unwrap();
        let salaire = cats.iter().find(|c| c.nom == "Salaire").unwrap();
        assert_eq!(salaire.nature, NatureCategorie::Revenu);
        assert_eq!(
            cats.iter().find(|c| c.id == courses).unwrap().nature,
            NatureCategorie::Depense
        );

        let echeances = f.lister_echeances().unwrap();
        assert_eq!(echeances.len(), 1);
        let loyer = &echeances[0].echeance;
        assert_eq!(loyer.frequence, Frequence::MENSUELLE);
        assert_eq!(loyer.mode, ModeEcheance::Rappel);
        assert_eq!(loyer.montant, Montant::centimes(-85_000));

        // Un seul Ctrl+Z défait toute la reprise.
        assert!(f.annuler().unwrap());
        assert!(f.lister_comptes().unwrap().is_empty());
        assert_eq!(f.lister_categories().unwrap().len(), categories_avant);
        assert!(f.lister_echeances().unwrap().is_empty());
    }

    #[test]
    fn echeances_reprises_a_partir_du_jour() {
        let reprise = |restantes| {
            let mut money = exemple();
            let e = &mut money.echeances[0];
            e.prochaine = date::nouvelle(2025, 1, 31).unwrap();
            e.frequence = FrequenceMoney::Mois(1);
            e.restantes = restantes;
            let jour = date::nouvelle(2026, 2, 1).unwrap();
            let mut f = Fichier::en_memoire().unwrap();
            let bilan = f.reprendre_money(&money, &[1, 2, 3, 4], jour).unwrap();
            assert!(f.echeances_dues(jour).unwrap().is_empty());
            let e = f.lister_echeances().unwrap().pop();
            (bilan.dates_passees, e.map(|e| e.echeance))
        };
        // Du 31 janvier 2025 au 31 janvier 2026 : 13 dates passées sur 15.
        let (passees, e) = reprise(Some(15));
        let e = e.unwrap();
        assert_eq!((passees, e.duree), (13, Duree::Occurrences(2)));
        let dates = e
            .occurrences_entre(e.date_debut, date::nouvelle(2027, 1, 1).unwrap())
            .unwrap();
        let attendues = [(2, 28), (3, 31)].map(|(m, j)| date::nouvelle(2026, m, j).unwrap());
        assert_eq!(dates, attendues);
        assert_eq!(reprise(None).1.unwrap().duree, Duree::SansFin);
        // Terminée entre-temps : rien à reprendre.
        assert_eq!(reprise(Some(13)), (13, None));
    }

    #[test]
    fn virement_vers_un_compte_non_repris() {
        let money = exemple();
        let mut f = Fichier::en_memoire().unwrap();
        let bilan = f.reprendre_money(&money, &[1], aujourd_hui()).unwrap();
        assert_eq!((bilan.comptes, bilan.virements), (1, 0));
        let compte = f.lister_comptes().unwrap()[0].id;
        let ops = f.operations_du_compte(compte).unwrap();
        let depart = ops
            .iter()
            .find(|o| o.montant == Montant::centimes(-50_000))
            .unwrap();
        assert!(!depart.est_virement());
        assert_eq!(
            depart.memo,
            "Virement vers « Livret d'épargne test » — Épargne"
        );
    }

    #[test]
    fn types_d_apres_les_noms() {
        let type_de = |type_money, nom: &str| {
            let mut c = exemple().comptes[0].clone();
            c.type_money = type_money;
            c.nom = nom.into();
            type_compte(&c)
        };
        for (nom, attendu) in [
            ("Compte courant", TypeCompte::CompteCourant),
            ("Alice - Livret bleu", TypeCompte::LivretA),
            ("Livret A", TypeCompte::LivretA),
            ("Livret de développement durable", TypeCompte::Ldds),
            ("Livret populaire", TypeCompte::Lep),
            ("Alice - CEL", TypeCompte::Cel),
            ("Livret avenir", TypeCompte::CompteSurLivret),
            ("Assurance vie", TypeCompte::AssuranceVie),
            ("Assurance maison", TypeCompte::CompteCourant),
        ] {
            assert_eq!(type_de(0, nom), attendu, "{nom}");
        }
        assert_eq!(type_de(5, "PEE"), TypeCompte::CompteTitres);
        assert_eq!(type_de(5, "Mon PEA"), TypeCompte::Pea);
        assert_eq!(type_de(1, "Carte Livret A"), TypeCompte::CompteCourant);
    }

    /// Compte 2 changé en compte de placement : le virement reçu paie un achat, et des parts
    /// entrent sans argent.
    fn avec_titres(achat: bool) -> FichierMoney {
        let mut money = exemple();
        money.comptes[1].type_money = 5;
        money.comptes[1].nom = "PEE".into();
        let mouvement = |quantite, achat| {
            Some(MouvementMoney {
                titre: 7,
                quantite,
                achat,
            })
        };
        let arrivee = money.operations.iter_mut().find(|o| o.id == 605).unwrap();
        arrivee.mouvement = mouvement(100_000, true);
        let mut apport = arrivee.clone();
        apport.id = 900;
        apport.montant = Montant::centimes(20_000);
        (apport.compte_lie, apport.operation_liee) = (None, None);
        apport.mouvement = mouvement(50_000, achat);
        money.operations.push(apport);
        money.titres.push(pointo_money::TitreMoney {
            id: 7,
            nom: "Fonds Exemple".into(),
            cours: vec![(aujourd_hui(), Montant::centimes(6_000))],
        });
        money
    }

    #[test]
    fn achats_de_titres_avec_leur_quantite() {
        let mut f = Fichier::en_memoire().unwrap();
        let bilan = f
            .reprendre_money(&avec_titres(true), &[1, 2], aujourd_hui())
            .unwrap();
        assert_eq!((bilan.titres, bilan.virements), (2, 1));
        let compte = f
            .lister_comptes()
            .unwrap()
            .iter()
            .find(|c| c.nom == "PEE")
            .unwrap()
            .id;
        let p = f.positions_du_compte(compte, aujourd_hui()).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].position.quantite, 150_000);
        assert_eq!(p[0].position.prix_revient, Montant::centimes(70_000));
        assert_eq!(p[0].position.valorisation, Some(Montant::centimes(90_000)));
        // L'argent viré est entièrement dépensé, l'apport n'en crée pas.
        let argent: i64 = f
            .operations_du_compte(compte)
            .unwrap()
            .iter()
            .map(|o| o.montant.en_centimes())
            .sum();
        assert_eq!(argent, 0);
        assert!(f.annuler().unwrap());
        assert!(f.lister_titres().unwrap().is_empty());
    }

    #[test]
    fn compte_avec_une_autre_activite_garde_ses_operations() {
        let mut f = Fichier::en_memoire().unwrap();
        let bilan = f
            .reprendre_money(&avec_titres(false), &[1, 2], aujourd_hui())
            .unwrap();
        assert_eq!((bilan.titres, bilan.virements), (0, 1));
        let compte = f
            .lister_comptes()
            .unwrap()
            .iter()
            .find(|c| c.nom == "PEE")
            .unwrap()
            .id;
        assert_eq!(f.operations_du_compte(compte).unwrap().len(), 2);
    }

    #[test]
    fn rien_a_reprendre() {
        let mut f = Fichier::en_memoire().unwrap();
        assert!(f.reprendre_money(&exemple(), &[99], aujourd_hui()).is_err());
    }
}

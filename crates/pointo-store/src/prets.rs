//! Prêts amortissables (étape 3, tâche 3.9) : paramètres du tableau d'amortissement d'un
//! compte de prêt, table `pret`. Le calcul est dans `pointo_core::pret`.
//!
//! Avec un compte payeur, Pointo inscrit chaque mensualité à sa date, façon Money : une
//! opération ventilée sur le compte qui paie, découpée en intérêts (catégorie « Intérêts
//! d'emprunt »), assurance (« Assurance emprunteur ») et capital, envoyé vers le compte de
//! prêt par une ligne de virement (le compte de prêt reçoit l'opération miroir).

use pointo_core::categorie::NatureCategorie;
use pointo_core::pret::{restant_du_au, Assurance, LigneAmortissement, Pret};
use pointo_core::{
    solde, CategorieId, CompteId, Date, GroupeCompte, LigneVentilation, Montant, Operation,
    OperationId,
};
use rusqlite::{params, OptionalExtension};

use crate::{ErreurStockage, Fichier, ResultatStockage};

/// Catégorie des intérêts, créée au besoin.
pub const CATEGORIE_INTERETS: &str = "Intérêts d'emprunt";
/// Catégorie de l'assurance emprunteur, créée au besoin.
pub const CATEGORIE_ASSURANCE: &str = "Assurance emprunteur";

/// Un prêt enregistré et le suivi des mensualités inscrites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PretEnregistre {
    pub compte_id: CompteId,
    pub pret: Pret,
    /// Échéances déjà inscrites (ou déjà comptées dans les comptes).
    pub generees: u32,
    /// Compte d'où part la mensualité.
    pub compte_payeur: Option<CompteId>,
    /// Pointo inscrit lui-même chaque échéance à sa date.
    pub inscription_auto: bool,
}

impl PretEnregistre {
    /// Échéances passées (jusqu'à `aujourd_hui` inclus) qui ne sont pas inscrites.
    pub fn en_attente(&self, aujourd_hui: Date) -> ResultatStockage<u32> {
        let (passees, _) = passees_et_restant(&self.pret, aujourd_hui)?;
        Ok(passees.saturating_sub(self.generees))
    }
}

fn assurance_en_colonnes(a: Assurance) -> (&'static str, i64) {
    match a {
        Assurance::Aucune => ("aucune", 0),
        Assurance::TauxCapitalInitial(pb) => ("taux", i64::from(pb)),
        Assurance::Mensuelle(m) => ("mensuelle", m.en_centimes()),
    }
}

fn assurance_depuis_colonnes(mode: &str, valeur: i64) -> Assurance {
    match mode {
        "taux" => Assurance::TauxCapitalInitial(u32::try_from(valeur).unwrap_or(0)),
        "mensuelle" => Assurance::Mensuelle(Montant::centimes(valeur)),
        _ => Assurance::Aucune,
    }
}

fn tableau_de(pret: &Pret) -> ResultatStockage<Vec<LigneAmortissement>> {
    pret.tableau()
        .map_err(|e| ErreurStockage::DonneeInvalide(e.to_string()))
}

/// Nombre d'échéances passées à `aujourd_hui` (incluses) et capital restant dû.
fn passees_et_restant(pret: &Pret, aujourd_hui: Date) -> ResultatStockage<(u32, Montant)> {
    let tableau = tableau_de(pret)?;
    let passees = tableau.iter().filter(|l| l.date <= aujourd_hui).count() as u32;
    Ok((passees, restant_du_au(pret, &tableau, aujourd_hui)))
}

impl Fichier {
    /// Enregistre (ou remplace) les paramètres du prêt d'un compte de la famille Crédits et le
    /// compte qui paie les mensualités ; `None` retire le prêt. Une seule commande pour Ctrl+Z.
    /// Le compteur d'échéances inscrites est gardé.
    ///
    /// Avec un compte payeur, l'inscription automatique démarre d'elle-même quand rien n'est
    /// à décider : aucune échéance passée, ou un solde du compte de prêt égal au capital
    /// restant dû (les échéances passées y sont déjà). Sinon, l'utilisateur choisit avec
    /// [`Fichier::inscrire_echeances_pret`] ou [`Fichier::ignorer_echeances_pret`].
    pub fn definir_pret(
        &mut self,
        compte: CompteId,
        pret: Option<&Pret>,
        payeur: Option<CompteId>,
        aujourd_hui: Date,
    ) -> ResultatStockage<()> {
        let Some(pret) = pret else {
            self.ecrire()?;
            self.connexion
                .execute("DELETE FROM pret WHERE compte_id = ?1", [compte.0])?;
            return Ok(());
        };
        let c = self.obtenir_compte(compte)?;
        if c.groupe != GroupeCompte::Credits {
            return Err(ErreurStockage::DonneeInvalide(
                "un tableau d'amortissement se rattache à un compte de prêt".into(),
            ));
        }
        if let Some(p) = payeur {
            let cp = self.obtenir_compte(p)?;
            if p == compte || cp.groupe == GroupeCompte::Credits {
                return Err(ErreurStockage::DonneeInvalide(
                    "les mensualités se paient depuis un compte bancaire, pas depuis un prêt"
                        .into(),
                ));
            }
            if cp.devise != c.devise {
                return Err(ErreurStockage::DonneeInvalide(
                    "le compte qui paie doit être dans la devise du prêt".into(),
                ));
            }
        }
        pret.valider()
            .map_err(|e| ErreurStockage::DonneeInvalide(e.to_string()))?;
        let (passees, restant) = passees_et_restant(pret, aujourd_hui)?;
        let solde_pret = self.solde_du_jour(compte, aujourd_hui)?;
        let (mode, valeur) = assurance_en_colonnes(pret.assurance);
        self.en_un_lot(|f| {
            f.connexion.execute(
                "INSERT INTO pret (compte_id, capital, taux_pb, duree_mois, assurance_mode,
                                   assurance_valeur, premiere_echeance, compte_payeur)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (compte_id) DO UPDATE SET capital = excluded.capital,
                   taux_pb = excluded.taux_pb, duree_mois = excluded.duree_mois,
                   assurance_mode = excluded.assurance_mode,
                   assurance_valeur = excluded.assurance_valeur,
                   premiere_echeance = excluded.premiere_echeance,
                   compte_payeur = excluded.compte_payeur",
                params![
                    compte.0,
                    pret.capital.en_centimes(),
                    pret.taux_pb,
                    pret.duree_mois,
                    mode,
                    valeur,
                    pret.premiere_echeance.to_string(),
                    payeur.map(|p| p.0),
                ],
            )?;
            if payeur.is_none() {
                f.connexion.execute(
                    "UPDATE pret SET inscription_auto = 0 WHERE compte_id = ?1 AND inscription_auto = 1",
                    [compte.0],
                )?;
                return Ok(());
            }
            let a_decider = f.connexion.query_row(
                "SELECT inscription_auto = 0 FROM pret WHERE compte_id = ?1",
                [compte.0],
                |r| r.get::<_, bool>(0),
            )?;
            if a_decider && (passees == 0 || solde_pret + restant == Montant::ZERO) {
                f.connexion.execute(
                    "UPDATE pret SET generees = MAX(generees, ?2), inscription_auto = 1
                     WHERE compte_id = ?1",
                    params![compte.0, passees],
                )?;
            }
            Ok(())
        })
    }

    fn solde_du_jour(&self, compte: CompteId, aujourd_hui: Date) -> ResultatStockage<Montant> {
        let c = self.obtenir_compte(compte)?;
        let ops = self.operations_du_compte(compte)?;
        Ok(solde::calculer(&c, &ops, aujourd_hui).actuel)
    }

    /// Catégorie de dépense `nom`, créée si elle manque.
    fn categorie_de_pret(&mut self, nom: &str) -> ResultatStockage<CategorieId> {
        match self.categorie_par_nom(nom)? {
            Some(id) => Ok(id),
            None => self.creer_categorie(None, nom, NatureCategorie::Depense),
        }
    }

    /// L'opération ventilée d'une échéance, sur le compte qui paie.
    fn operation_d_echeance(
        &mut self,
        p: &PretEnregistre,
        payeur: CompteId,
        nom_pret: &str,
        l: &LigneAmortissement,
    ) -> ResultatStockage<Operation> {
        let total = l.mensualite + l.assurance;
        let mut op = Operation::nouvelle(OperationId(0), payeur, l.date, -total);
        op.memo = format!(
            "Échéance {}/{} du prêt « {nom_pret} »",
            l.numero, p.pret.duree_mois
        );
        if !l.interets.est_nul() {
            let cat = self.categorie_de_pret(CATEGORIE_INTERETS)?;
            op.ventilation
                .push(LigneVentilation::categorie(cat, -l.interets, "Intérêts"));
        }
        if !l.assurance.est_nul() {
            let cat = self.categorie_de_pret(CATEGORIE_ASSURANCE)?;
            op.ventilation
                .push(LigneVentilation::categorie(cat, -l.assurance, "Assurance"));
        }
        if !l.capital.est_nul() {
            op.ventilation.push(LigneVentilation::virement(
                p.compte_id,
                -l.capital,
                "Capital remboursé",
            ));
        }
        Ok(op)
    }

    /// Inscrit les échéances pas encore inscrites, jusqu'à `jusqu_au` inclus : pour chacune,
    /// une opération ventilée sur le compte qui paie (intérêts, assurance, capital → compte de
    /// prêt). Une seule commande pour Ctrl+Z. Démarre l'inscription automatique. Renvoie le
    /// nombre d'opérations créées.
    pub fn inscrire_echeances_pret(
        &mut self,
        compte: CompteId,
        jusqu_au: Date,
    ) -> ResultatStockage<u32> {
        let p = self
            .pret(compte)?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("prêt du compte {compte}")))?;
        let payeur = p.compte_payeur.ok_or_else(|| {
            ErreurStockage::DonneeInvalide(
                "choisissez d'abord le compte d'où partent les mensualités".into(),
            )
        })?;
        let nom = self.obtenir_compte(compte)?.nom;
        let tableau = tableau_de(&p.pret)?;
        let a_inscrire: Vec<_> = tableau
            .into_iter()
            .filter(|l| l.numero > p.generees && l.date <= jusqu_au)
            .collect();
        self.en_un_lot(|f| {
            for l in &a_inscrire {
                let op = f.operation_d_echeance(&p, payeur, &nom, l)?;
                f.ajouter_operation(&op)?;
            }
            let generees = a_inscrire.last().map_or(p.generees, |l| l.numero);
            f.connexion.execute(
                "UPDATE pret SET generees = ?2, inscription_auto = 1 WHERE compte_id = ?1",
                params![compte.0, generees],
            )?;
            Ok(a_inscrire.len() as u32)
        })
    }

    /// Les échéances passées sont déjà dans les comptes : les compter comme inscrites sans
    /// créer d'opération, et démarrer l'inscription automatique pour les suivantes.
    pub fn ignorer_echeances_pret(
        &mut self,
        compte: CompteId,
        aujourd_hui: Date,
    ) -> ResultatStockage<()> {
        let p = self
            .pret(compte)?
            .ok_or_else(|| ErreurStockage::Introuvable(format!("prêt du compte {compte}")))?;
        if p.compte_payeur.is_none() {
            return Err(ErreurStockage::DonneeInvalide(
                "choisissez d'abord le compte d'où partent les mensualités".into(),
            ));
        }
        let (passees, _) = passees_et_restant(&p.pret, aujourd_hui)?;
        self.ecrire()?;
        self.connexion.execute(
            "UPDATE pret SET generees = MAX(generees, ?2), inscription_auto = 1
             WHERE compte_id = ?1",
            params![compte.0, passees],
        )?;
        Ok(())
    }

    /// À l'ouverture du fichier : inscrit les échéances échues des prêts en inscription
    /// automatique (comptes ouverts). Renvoie le nombre d'opérations créées.
    pub fn inscrire_echeances_des_prets(&mut self, aujourd_hui: Date) -> ResultatStockage<u32> {
        let comptes: Vec<i64> = {
            let mut req = self.connexion.prepare(
                "SELECT p.compte_id FROM pret p JOIN compte c ON c.id = p.compte_id
                 WHERE p.inscription_auto = 1 AND p.compte_payeur IS NOT NULL AND c.ferme = 0
                 ORDER BY p.compte_id",
            )?;
            let lignes = req.query_map([], |r| r.get(0))?;
            lignes.collect::<Result<_, _>>()?
        };
        let mut creees = 0;
        for id in comptes {
            let compte = CompteId(id);
            let Some(p) = self.pret(compte)? else {
                continue;
            };
            if p.en_attente(aujourd_hui)? > 0 {
                creees += self.inscrire_echeances_pret(compte, aujourd_hui)?;
            }
        }
        Ok(creees)
    }

    /// Prêt d'un compte, s'il en a un.
    pub fn pret(&self, compte: CompteId) -> ResultatStockage<Option<PretEnregistre>> {
        let ligne = self
            .connexion
            .query_row(
                "SELECT capital, taux_pb, duree_mois, assurance_mode, assurance_valeur,
                        premiere_echeance, generees, compte_payeur, inscription_auto
                 FROM pret WHERE compte_id = ?1",
                [compte.0],
                |r| {
                    Ok((
                        (
                            r.get::<_, i64>(0)?,
                            r.get::<_, u32>(1)?,
                            r.get::<_, u32>(2)?,
                            r.get::<_, String>(3)?,
                            r.get::<_, i64>(4)?,
                        ),
                        r.get::<_, String>(5)?,
                        r.get::<_, u32>(6)?,
                        r.get::<_, Option<i64>>(7)?,
                        r.get::<_, bool>(8)?,
                    ))
                },
            )
            .optional()?;
        let Some(((capital, taux_pb, duree_mois, mode, valeur), premiere, generees, payeur, auto)) =
            ligne
        else {
            return Ok(None);
        };
        let premiere_echeance = premiere.parse().map_err(|_| {
            ErreurStockage::DonneeInvalide(format!("date de prêt illisible : {premiere}"))
        })?;
        Ok(Some(PretEnregistre {
            compte_id: compte,
            pret: Pret {
                capital: Montant::centimes(capital),
                taux_pb,
                duree_mois,
                assurance: assurance_depuis_colonnes(&mode, valeur),
                premiere_echeance,
            },
            generees,
            compte_payeur: payeur.map(CompteId),
            inscription_auto: auto,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise, TypeCompte};

    fn d(m: u32, j: u32) -> pointo_core::Date {
        pointo_core::date::nouvelle(2026, m, j).unwrap()
    }

    #[test]
    fn enregistrer_relire_annuler() {
        let mut f = Fichier::en_memoire().unwrap();
        let courant = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                d(1, 1),
            ))
            .unwrap();
        let immo = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Prêt immo",
                TypeCompte::PretImmobilier,
                Devise::EUR,
                Montant::centimes(-10_000_000),
                d(1, 1),
            ))
            .unwrap();
        let mut p = Pret {
            capital: Montant::centimes(10_000_000),
            taux_pb: 300,
            duree_mois: 240,
            assurance: Assurance::TauxCapitalInitial(36),
            premiere_echeance: d(2, 5),
        };
        assert!(f.definir_pret(courant, Some(&p), None, d(1, 15)).is_err());
        assert!(f.pret(immo).unwrap().is_none());
        f.definir_pret(immo, Some(&p), None, d(1, 15)).unwrap();
        let lu = f.pret(immo).unwrap().unwrap();
        assert_eq!(lu.pret, p);
        assert_eq!(lu.generees, 0);

        p.assurance = Assurance::Mensuelle(Montant::centimes(2_500));
        p.duree_mois = 0;
        assert!(f.definir_pret(immo, Some(&p), None, d(1, 15)).is_err());
        p.duree_mois = 180;
        f.definir_pret(immo, Some(&p), None, d(1, 15)).unwrap();
        assert_eq!(f.pret(immo).unwrap().unwrap().pret, p);

        f.annuler().unwrap();
        assert_eq!(f.pret(immo).unwrap().unwrap().pret.duree_mois, 240);
        f.definir_pret(immo, None, None, d(1, 15)).unwrap();
        assert!(f.pret(immo).unwrap().is_none());
        f.annuler().unwrap();
        assert!(f.pret(immo).unwrap().is_some());
    }

    fn compte_t(f: &mut Fichier, nom: &str, t: TypeCompte, solde: i64) -> CompteId {
        f.creer_compte(&Compte::nouveau(
            CompteId(0),
            nom,
            t,
            Devise::EUR,
            Montant::centimes(solde),
            d(1, 1),
        ))
        .unwrap()
    }

    /// 100 000 € à 3 % sur 20 ans, 30 € d'assurance par mois, première échéance le 10 janvier.
    fn cent_mille() -> Pret {
        Pret {
            capital: Montant::centimes(10_000_000),
            taux_pb: 300,
            duree_mois: 240,
            assurance: Assurance::Mensuelle(Montant::centimes(3_000)),
            premiere_echeance: d(1, 10),
        }
    }

    #[test]
    fn chaque_mensualite_est_une_ligne_ventilee_sur_le_compte_qui_paie() {
        let mut f = Fichier::en_memoire().unwrap();
        let courant = compte_t(&mut f, "Courant", TypeCompte::CompteCourant, 0);
        let pret = compte_t(&mut f, "Prêt", TypeCompte::PretImmobilier, -10_000_000);
        // Saisi le 15 mars : trois échéances passées, le solde est encore le capital
        // emprunté. Rien n'est inscrit tant que l'utilisateur n'a pas choisi.
        f.definir_pret(pret, Some(&cent_mille()), Some(courant), d(3, 15))
            .unwrap();
        let p = f.pret(pret).unwrap().unwrap();
        assert_eq!(p.compte_payeur, Some(courant));
        assert!(!p.inscription_auto);
        assert_eq!(p.en_attente(d(3, 15)).unwrap(), 3);
        assert_eq!(f.inscrire_echeances_des_prets(d(3, 15)).unwrap(), 0);

        assert_eq!(f.inscrire_echeances_pret(pret, d(3, 15)).unwrap(), 3);
        let tableau = cent_mille().tableau().unwrap();
        let ops = f.operations_du_compte(courant).unwrap();
        assert_eq!(ops.len(), 3);
        let op = &ops[0];
        // 554,60 € de mensualité + 30 € d'assurance.
        assert_eq!(op.montant, Montant::centimes(-58_460));
        assert_eq!(op.date, d(1, 10));
        assert_eq!(op.memo, "Échéance 1/240 du prêt « Prêt »");
        assert_eq!(op.ventilation.len(), 3);
        let interets = f.categorie_par_nom(CATEGORIE_INTERETS).unwrap().unwrap();
        let assurance = f.categorie_par_nom(CATEGORIE_ASSURANCE).unwrap().unwrap();
        assert_eq!(op.ventilation[0].categorie_id, Some(interets));
        assert_eq!(op.ventilation[0].montant, -tableau[0].interets);
        assert_eq!(op.ventilation[1].categorie_id, Some(assurance));
        assert_eq!(op.ventilation[1].montant, Montant::centimes(-3_000));
        assert_eq!(op.ventilation[2].compte_virement, Some(pret));
        assert_eq!(op.ventilation[2].montant, -tableau[0].capital);
        // Le capital arrive sur le compte de prêt, qui suit le tableau.
        assert_eq!(f.operations_du_compte(pret).unwrap().len(), 3);
        assert_eq!(
            f.solde_du_jour(pret, d(3, 15)).unwrap(),
            -tableau[2].restant_du
        );
        // Un seul Ctrl+Z retire les trois mensualités et leurs miroirs.
        f.annuler().unwrap();
        assert!(f.operations_du_compte(courant).unwrap().is_empty());
        assert!(f.operations_du_compte(pret).unwrap().is_empty());
        f.refaire().unwrap();
        assert_eq!(f.operations_du_compte(courant).unwrap().len(), 3);

        // À l'ouverture, en mai : avril et mai s'ajoutent, et pas deux fois.
        assert_eq!(f.generer_echeances(d(5, 20)).unwrap().creees, 2);
        assert_eq!(f.generer_echeances(d(5, 20)).unwrap().creees, 0);
        assert_eq!(f.pret(pret).unwrap().unwrap().generees, 5);
        assert_eq!(
            f.solde_du_jour(pret, d(5, 20)).unwrap(),
            -tableau[4].restant_du
        );
    }

    #[test]
    fn solde_deja_a_jour_ou_echeances_deja_saisies() {
        let mut f = Fichier::en_memoire().unwrap();
        let courant = compte_t(&mut f, "Courant", TypeCompte::CompteCourant, 0);
        let tableau = cent_mille().tableau().unwrap();
        // Compte ouvert avec le capital restant dû après la 3e échéance : rien à décider.
        let a_jour = compte_t(
            &mut f,
            "A jour",
            TypeCompte::PretImmobilier,
            -tableau[2].restant_du.en_centimes(),
        );
        f.definir_pret(a_jour, Some(&cent_mille()), Some(courant), d(3, 15))
            .unwrap();
        let p = f.pret(a_jour).unwrap().unwrap();
        assert!(p.inscription_auto);
        assert_eq!(p.generees, 3);

        // Solde différent : l'utilisateur dit que les échéances passées sont déjà saisies.
        let autre = compte_t(&mut f, "Autre", TypeCompte::PretConsommation, -9_000_000);
        assert!(f.ignorer_echeances_pret(autre, d(3, 15)).is_err());
        f.definir_pret(autre, Some(&cent_mille()), Some(courant), d(3, 15))
            .unwrap();
        f.ignorer_echeances_pret(autre, d(3, 15)).unwrap();
        assert_eq!(f.pret(autre).unwrap().unwrap().generees, 3);
        assert_eq!(f.generer_echeances(d(4, 10)).unwrap().creees, 2);
        assert_eq!(f.operations_du_compte(a_jour).unwrap().len(), 1);
        assert_eq!(f.operations_du_compte(autre).unwrap().len(), 1);

        // Sans compte payeur, rien n'est inscrit ; un prêt ne paie pas un prêt.
        f.definir_pret(autre, Some(&cent_mille()), None, d(4, 10))
            .unwrap();
        assert!(!f.pret(autre).unwrap().unwrap().inscription_auto);
        assert_eq!(f.generer_echeances(d(6, 10)).unwrap().creees, 2);
        assert!(f
            .definir_pret(autre, Some(&cent_mille()), Some(a_jour), d(4, 10))
            .is_err());
    }

    #[test]
    fn premiere_echeance_a_venir_demarre_seule() {
        let mut f = Fichier::en_memoire().unwrap();
        let courant = compte_t(&mut f, "Courant", TypeCompte::CompteCourant, 0);
        let pret = compte_t(&mut f, "Prêt", TypeCompte::PretImmobilier, -10_000_000);
        f.definir_pret(pret, Some(&cent_mille()), Some(courant), d(1, 2))
            .unwrap();
        let p = f.pret(pret).unwrap().unwrap();
        assert!(p.inscription_auto);
        assert_eq!(p.generees, 0);
        assert_eq!(f.inscrire_echeances_des_prets(d(1, 9)).unwrap(), 0);
        assert_eq!(f.inscrire_echeances_des_prets(d(1, 10)).unwrap(), 1);
    }
}

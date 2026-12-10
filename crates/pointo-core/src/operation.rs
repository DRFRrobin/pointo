//! Opérations du registre (§ 3.4) et états de pointage (§ 5.1).

use crate::date::Date;
use serde::{Deserialize, Serialize};

use crate::erreur::{Erreur, Resultat};
use crate::ids::*;
use crate::montant::{Devise, Montant};
use crate::ventilation::LigneVentilation;

/// État de pointage, repris de Microsoft Money (§ 5.1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatPointage {
    /// Saisie ou importée, pas encore vérifiée.
    #[default]
    NonPointe,
    /// Vérifiée contre le relevé ou le ticket ; rapprochement en cours.
    Pointe,
    /// Incluse dans un rapprochement clôturé ; modifiable sur confirmation seulement.
    Rapproche,
}

impl EtatPointage {
    /// Symbole affiché dans la colonne d'état du registre.
    pub fn symbole(self) -> &'static str {
        match self {
            EtatPointage::NonPointe => "",
            EtatPointage::Pointe => "C",
            EtatPointage::Rapproche => "R",
        }
    }

    /// Clic ou barre d'espace dans la colonne d'état (F-38) :
    /// non pointé ↔ pointé. Une opération rapprochée ne bascule pas.
    pub fn basculer(self) -> Resultat<Self> {
        match self {
            EtatPointage::NonPointe => Ok(EtatPointage::Pointe),
            EtatPointage::Pointe => Ok(EtatPointage::NonPointe),
            EtatPointage::Rapproche => Err(Erreur::OperationRapprochee),
        }
    }
}

/// Moyens de paiement (F-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoyenPaiement {
    Carte,
    Prelevement,
    Virement,
    Cheque,
    Especes,
    Tip,
}

impl MoyenPaiement {
    /// Tous les moyens de paiement, dans l'ordre des listes de Pointo.
    pub const TOUS: [MoyenPaiement; 6] = [
        MoyenPaiement::Carte,
        MoyenPaiement::Prelevement,
        MoyenPaiement::Virement,
        MoyenPaiement::Cheque,
        MoyenPaiement::Especes,
        MoyenPaiement::Tip,
    ];

    /// Code stocké et échangé avec l'IA (`carte`, `prelevement`…), comme en JSON.
    pub fn code(self) -> &'static str {
        match self {
            MoyenPaiement::Carte => "carte",
            MoyenPaiement::Prelevement => "prelevement",
            MoyenPaiement::Virement => "virement",
            MoyenPaiement::Cheque => "cheque",
            MoyenPaiement::Especes => "especes",
            MoyenPaiement::Tip => "tip",
        }
    }

    /// Libellé affiché (« Carte », « Prélèvement »…), comme dans le registre.
    pub fn libelle(self) -> &'static str {
        match self {
            MoyenPaiement::Carte => "Carte",
            MoyenPaiement::Prelevement => "Prélèvement",
            MoyenPaiement::Virement => "Virement",
            MoyenPaiement::Cheque => "Chèque",
            MoyenPaiement::Especes => "Espèces",
            MoyenPaiement::Tip => "TIP",
        }
    }

    /// Moyen désigné par son code ou son libellé, sans tenir compte des accents ni de la casse
    /// (« carte », « Prélèvement », « especes »…).
    pub fn depuis_code(texte: &str) -> Option<Self> {
        let t = sans_accents(texte.trim());
        Self::TOUS
            .into_iter()
            .find(|m| m.code() == t || sans_accents(m.libelle()) == t)
    }

    /// Moyen de paiement d'après ce qu'un ticket imprime (« CB », « Carte bancaire », « Sans
    /// contact », « Espèces », « Chèque »…), ou `None` si rien ne le dit.
    pub fn depuis_ticket(texte: &str) -> Option<Self> {
        if let Some(m) = Self::depuis_code(texte) {
            return Some(m);
        }
        let t = sans_accents(texte);
        let mots: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).collect();
        let mot = |m: &str| mots.contains(&m);
        if t.contains("carte")
            || t.contains("sans contact")
            || t.contains("visa")
            || t.contains("mastercard")
            || mot("cb")
        {
            Some(MoyenPaiement::Carte)
        } else if t.contains("espece") || mot("cash") {
            Some(MoyenPaiement::Especes)
        } else if t.contains("cheque") {
            Some(MoyenPaiement::Cheque)
        } else if t.contains("prelevement") {
            Some(MoyenPaiement::Prelevement)
        } else if t.contains("virement") {
            Some(MoyenPaiement::Virement)
        } else if mot("tip") {
            Some(MoyenPaiement::Tip)
        } else {
            None
        }
    }
}

/// Minuscules sans accents (« Prélèvement » → « prelevement »).
fn sans_accents(texte: &str) -> String {
    texte
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            autre => autre,
        })
        .collect()
}

/// Montant d'origine d'une opération en devise étrangère (F-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MontantOrigine {
    pub devise: Devise,
    pub montant: Montant,
    /// Taux appliqué, en millionièmes (1 USD = 0,921350 EUR → 921_350), sans flottant.
    pub taux_micro: i64,
}

/// Une opération du registre. Correspond à la table `operation`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    pub id: OperationId,
    pub compte_id: CompteId,
    pub date: Date,
    pub date_valeur: Option<Date>,
    pub tiers_id: Option<TiersId>,
    /// Montant dans la devise du compte ; négatif = débit.
    pub montant: Montant,
    pub origine: Option<MontantOrigine>,
    pub moyen_paiement: Option<MoyenPaiement>,
    /// N° de chèque ou référence.
    pub numero: Option<String>,
    pub memo: String,
    /// Catégorie simple. Ignorée si `ventilation` n'est pas vide (F-19).
    pub categorie_id: Option<CategorieId>,
    pub ventilation: Vec<LigneVentilation>,
    pub etat: EtatPointage,
    pub rapprochement_id: Option<RapprochementId>,
    pub virement_id: Option<VirementId>,
    pub echeance_id: Option<EcheanceId>,
    pub import_id: Option<ImportId>,
    /// Identifiant bancaire unique (FITID en OFX), pour la détection des doublons (§ 4.2).
    pub id_bancaire: Option<String>,
    /// Libellé d'origine du relevé, conservé lors d'une fusion (F-34).
    pub libelle_bancaire: Option<String>,
    /// Opération miroir d'une ligne de ventilation-virement : l'opération ventilée d'origine,
    /// sur l'autre compte. Elle compte comme un virement et se modifie depuis l'origine.
    pub ventilation_source: Option<OperationId>,
    /// Achat ou vente de titres d'un compte de placement (table `mouvement_titre`) : de
    /// l'argent changé en titres, ni dépense ni revenu. Lu, jamais écrit : se gère depuis
    /// l'écran Placements.
    #[serde(default)]
    pub placement: bool,
}

impl Operation {
    /// Opération minimale, non pointée.
    pub fn nouvelle(id: OperationId, compte_id: CompteId, date: Date, montant: Montant) -> Self {
        Operation {
            id,
            compte_id,
            date,
            date_valeur: None,
            tiers_id: None,
            montant,
            origine: None,
            moyen_paiement: None,
            numero: None,
            memo: String::new(),
            categorie_id: None,
            ventilation: Vec::new(),
            etat: EtatPointage::NonPointe,
            rapprochement_id: None,
            virement_id: None,
            echeance_id: None,
            import_id: None,
            id_bancaire: None,
            libelle_bancaire: None,
            ventilation_source: None,
            placement: false,
        }
    }

    /// Virement entre deux comptes, y compris l'opération miroir d'une ventilation-virement,
    /// et achat ou vente de titres : ni dépense ni revenu.
    pub fn est_virement(&self) -> bool {
        self.virement_id.is_some() || self.ventilation_source.is_some() || self.placement
    }

    pub fn est_ventilee(&self) -> bool {
        !self.ventilation.is_empty()
    }

    /// Bascule non pointé ↔ pointé (F-38).
    pub fn basculer_pointage(&mut self) -> Resultat<()> {
        self.etat = self.etat.basculer()?;
        Ok(())
    }

    /// Vérifie qu'une modification sensible (montant, date, suppression) est permise.
    /// Une opération rapprochée exige une confirmation explicite, tracée au journal (F-39).
    pub fn verifier_modifiable(&self, confirme: bool) -> Resultat<()> {
        if self.etat == EtatPointage::Rapproche && !confirme {
            return Err(Erreur::OperationRapprochee);
        }
        Ok(())
    }

    /// Répartition par catégorie : les lignes de ventilation, ou la catégorie simple.
    /// Sert au récapitulatif (F-43) : une opération ventilée compte pour sa part dans chaque catégorie.
    /// Les lignes de virement vers un autre compte sont laissées de côté (ni dépense ni revenu).
    pub fn parts_par_categorie(&self) -> Vec<(Option<CategorieId>, Montant)> {
        if self.est_ventilee() {
            self.ventilation
                .iter()
                .filter(|l| !l.est_virement())
                .map(|l| (l.categorie_id, l.montant))
                .collect()
        } else {
            vec![(self.categorie_id, self.montant)]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op() -> Operation {
        Operation::nouvelle(
            OperationId(1),
            CompteId(1),
            crate::date::nouvelle(2026, 11, 29).unwrap(),
            Montant::centimes(-1999),
        )
    }

    #[test]
    fn pointage_bascule_dans_les_deux_sens() {
        let mut o = op();
        assert_eq!(o.etat.symbole(), "");
        o.basculer_pointage().unwrap();
        assert_eq!(o.etat, EtatPointage::Pointe);
        assert_eq!(o.etat.symbole(), "C");
        o.basculer_pointage().unwrap();
        assert_eq!(o.etat, EtatPointage::NonPointe);
    }

    #[test]
    fn operation_rapprochee_protegee() {
        let mut o = op();
        o.etat = EtatPointage::Rapproche;
        assert_eq!(o.basculer_pointage(), Err(Erreur::OperationRapprochee));
        assert_eq!(
            o.verifier_modifiable(false),
            Err(Erreur::OperationRapprochee)
        );
        assert_eq!(o.verifier_modifiable(true), Ok(()));
    }

    #[test]
    fn moyens_de_paiement_codes_libelles_et_tickets() {
        for m in MoyenPaiement::TOUS {
            // Le code est celui du JSON (stockage, interface, IA).
            assert_eq!(
                serde_json::to_value(m).unwrap(),
                serde_json::json!(m.code())
            );
            assert_eq!(MoyenPaiement::depuis_code(m.code()), Some(m));
            assert_eq!(MoyenPaiement::depuis_code(m.libelle()), Some(m));
        }
        assert_eq!(
            MoyenPaiement::depuis_code(" Especes "),
            Some(MoyenPaiement::Especes)
        );
        assert_eq!(MoyenPaiement::depuis_code("CB"), None);
        for (lu, attendu) in [
            ("CB", Some(MoyenPaiement::Carte)),
            ("Carte bancaire", Some(MoyenPaiement::Carte)),
            ("CB SANS CONTACT", Some(MoyenPaiement::Carte)),
            ("VISA", Some(MoyenPaiement::Carte)),
            ("Espèces", Some(MoyenPaiement::Especes)),
            ("CHEQUE", Some(MoyenPaiement::Cheque)),
            ("Prélèvement SEPA", Some(MoyenPaiement::Prelevement)),
            ("TIP", Some(MoyenPaiement::Tip)),
            ("Ticket client", None),
            ("", None),
        ] {
            assert_eq!(MoyenPaiement::depuis_ticket(lu), attendu, "{lu}");
        }
    }
}

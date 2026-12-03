//! Formulaire de compte (F-04, F-05) : conversion entre ce que saisit l'utilisateur
//! (textes) et `pointo_core::Compte`.

use pointo_core::{Compte, CompteId, Devise, GroupeCompte, Montant, TypeCompte};
use serde::{Deserialize, Serialize};

use crate::session::Resultat;

/// Compte tel qu'échangé avec l'interface. `id` = 0 pour un nouveau compte.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompteForm {
    pub id: i64,
    pub nom: String,
    pub type_compte: TypeCompte,
    pub banque: String,
    pub numero: String,
    pub devise: String,
    /// « 1 234,56 »
    pub solde_ouverture: String,
    /// `AAAA-MM-JJ`
    pub date_ouverture: String,
    /// Taux annuel en %, « 3,00 »
    pub taux_interet: String,
    pub plafond: String,
    pub compte_lie: Option<i64>,
    pub jour_prelevement: Option<u8>,
    pub groupe: GroupeCompte,
    pub couleur: String,
    pub notes: String,
    pub ferme: bool,
    /// Numéro masqué, en lecture seule (F-05).
    #[serde(default)]
    pub numero_masque: String,
    #[serde(default)]
    pub libelle_type: String,
    /// Catégorie de comptes où il est rangé (barre latérale) ; `None` : celle de son groupe.
    #[serde(default)]
    pub rubrique_id: Option<i64>,
}

fn vide_en_none(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

impl CompteForm {
    pub fn depuis_compte(c: &Compte) -> Self {
        CompteForm {
            id: c.id.0,
            nom: c.nom.clone(),
            type_compte: c.type_compte,
            banque: c.banque.clone().unwrap_or_default(),
            numero: c.numero.clone().unwrap_or_default(),
            devise: c.devise.code().to_owned(),
            solde_ouverture: c.solde_ouverture.formater_nombre(c.devise),
            date_ouverture: c.date_ouverture.to_string(),
            taux_interet: c
                .taux_interet_pb
                .map(|pb| Montant::centimes(i64::from(pb)).formater_nombre(Devise::EUR))
                .unwrap_or_default(),
            plafond: c
                .plafond
                .map(|p| p.formater_nombre(c.devise))
                .unwrap_or_default(),
            compte_lie: c.compte_lie.map(|c| c.0),
            jour_prelevement: c.jour_prelevement,
            groupe: c.groupe,
            couleur: c.couleur.clone().unwrap_or_default(),
            notes: c.notes.clone(),
            ferme: c.ferme,
            numero_masque: c.numero_masque().unwrap_or_default(),
            libelle_type: c.type_compte.libelle().to_owned(),
            rubrique_id: None,
        }
    }

    /// Valide la saisie et construit le compte. Les messages sont destinés à l'utilisateur.
    pub fn vers_compte(&self) -> Resultat<Compte> {
        let nom = self.nom.trim();
        if nom.is_empty() {
            return Err("Le nom du compte est obligatoire.".into());
        }
        let devise = Devise::nouvelle(&self.devise).map_err(|e| e.to_string())?;
        let solde = Montant::analyser(&self.solde_ouverture, devise)
            .map_err(|_| format!("Solde d'ouverture invalide : « {} ».", self.solde_ouverture))?;
        let date: pointo_core::Date = self
            .date_ouverture
            .parse()
            .map_err(|_| format!("Date d'ouverture invalide : « {} ».", self.date_ouverture))?;
        let taux = match vide_en_none(&self.taux_interet) {
            None => None,
            Some(t) => {
                let pb = Montant::analyser(&t, Devise::EUR)
                    .map_err(|_| format!("Taux d'intérêt invalide : « {t} »."))?
                    .en_centimes();
                Some(u32::try_from(pb).map_err(|_| "Le taux d'intérêt ne peut pas être négatif.")?)
            }
        };
        let plafond = match vide_en_none(&self.plafond) {
            None => None,
            Some(p) => Some(
                Montant::analyser(&p, devise)
                    .map_err(|_| format!("Plafond invalide : « {p} »."))?,
            ),
        };
        if let Some(j) = self.jour_prelevement {
            if !(1..=31).contains(&j) {
                return Err("Le jour de prélèvement doit être compris entre 1 et 31.".into());
            }
        }
        if self.type_compte == TypeCompte::CarteDebitDiffere
            && (self.compte_lie.is_none() || self.jour_prelevement.is_none())
        {
            return Err(
                "Une carte à débit différé doit avoir un compte courant rattaché et un jour de prélèvement."
                    .into(),
            );
        }
        let mut compte = Compte::nouveau(
            CompteId(self.id),
            nom,
            self.type_compte,
            devise,
            solde,
            date,
        );
        compte.banque = vide_en_none(&self.banque);
        compte.numero = vide_en_none(&self.numero);
        compte.taux_interet_pb = taux;
        compte.plafond = plafond;
        compte.compte_lie = self.compte_lie.map(CompteId);
        compte.jour_prelevement = self.jour_prelevement;
        compte.groupe = self.groupe;
        compte.couleur = vide_en_none(&self.couleur);
        compte.notes = self.notes.clone();
        compte.ferme = self.ferme;
        Ok(compte)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formulaire() -> CompteForm {
        CompteForm {
            id: 0,
            nom: "Livret A".into(),
            type_compte: TypeCompte::LivretA,
            banque: "Crédit Mutuel".into(),
            numero: "".into(),
            devise: "eur".into(),
            solde_ouverture: "5 000,50".into(),
            date_ouverture: "2026-01-15".into(),
            taux_interet: "1,5".into(),
            plafond: "22 950".into(),
            compte_lie: None,
            jour_prelevement: None,
            groupe: GroupeCompte::Epargne,
            couleur: "".into(),
            notes: "".into(),
            ferme: false,
            numero_masque: String::new(),
            libelle_type: String::new(),
            rubrique_id: None,
        }
    }

    #[test]
    fn saisie_valide_et_aller_retour() {
        let c = formulaire().vers_compte().unwrap();
        assert_eq!(c.solde_ouverture, Montant::centimes(500_050));
        assert_eq!(c.taux_interet_pb, Some(150));
        assert_eq!(c.plafond, Some(Montant::centimes(2_295_000)));
        assert_eq!(c.banque.as_deref(), Some("Crédit Mutuel"));
        assert_eq!(c.numero, None);
        let retour = CompteForm::depuis_compte(&c);
        assert_eq!(retour.taux_interet, "1,50");
        assert_eq!(retour.libelle_type, "Livret A");
    }

    #[test]
    fn saisies_refusees_avec_un_message_clair() {
        type Cas = (fn(&mut CompteForm), &'static str);
        let cas: [Cas; 5] = [
            (|f| f.nom = "  ".into(), "nom"),
            (|f| f.solde_ouverture = "abc".into(), "Solde"),
            (|f| f.date_ouverture = "29/11/2026".into(), "Date"),
            (|f| f.taux_interet = "-1".into(), "taux"),
            (|f| f.jour_prelevement = Some(40), "jour"),
        ];
        for (modifie, mot) in cas {
            let mut f = formulaire();
            modifie(&mut f);
            let erreur = f.vers_compte().unwrap_err();
            assert!(
                erreur.to_lowercase().contains(&mot.to_lowercase()),
                "{erreur}"
            );
        }
        let mut carte = formulaire();
        carte.type_compte = TypeCompte::CarteDebitDiffere;
        assert!(carte.vers_compte().is_err());
    }
}

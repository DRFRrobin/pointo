//! Comptes (cahier des charges § 3.2, F-04 à F-08).

use crate::date::Date;
use serde::{Deserialize, Serialize};

use crate::ids::CompteId;
use crate::montant::{Devise, Montant};

/// Types de comptes (F-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeCompte {
    CompteCourant,
    CarteDebitDiffere,
    Especes,
    LivretA,
    Ldds,
    Lep,
    LivretJeune,
    CompteSurLivret,
    Pel,
    Cel,
    AssuranceVie,
    Pea,
    CompteTitres,
    Per,
    PretImmobilier,
    PretConsommation,
    Bien,
    AutreActif,
    AutrePassif,
}

/// Groupes d'affichage de la vue « Accueil » (F-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupeCompte {
    Courants,
    Epargne,
    Placements,
    Credits,
    Biens,
}

impl GroupeCompte {
    /// Titre du groupe sur l'Accueil (F-07).
    pub fn libelle(self) -> &'static str {
        match self {
            GroupeCompte::Courants => "Comptes courants",
            GroupeCompte::Epargne => "Épargne",
            GroupeCompte::Placements => "Placements",
            GroupeCompte::Credits => "Crédits",
            GroupeCompte::Biens => "Biens",
        }
    }
}

impl TypeCompte {
    /// Tous les types, dans l'ordre d'affichage du formulaire de création de compte.
    pub const TOUS: [TypeCompte; 19] = [
        TypeCompte::CompteCourant,
        TypeCompte::CarteDebitDiffere,
        TypeCompte::Especes,
        TypeCompte::LivretA,
        TypeCompte::Ldds,
        TypeCompte::Lep,
        TypeCompte::LivretJeune,
        TypeCompte::CompteSurLivret,
        TypeCompte::Pel,
        TypeCompte::Cel,
        TypeCompte::AssuranceVie,
        TypeCompte::Pea,
        TypeCompte::CompteTitres,
        TypeCompte::Per,
        TypeCompte::PretImmobilier,
        TypeCompte::PretConsommation,
        TypeCompte::Bien,
        TypeCompte::AutreActif,
        TypeCompte::AutrePassif,
    ];

    /// Libellé affiché dans l'interface.
    pub fn libelle(self) -> &'static str {
        use TypeCompte::*;
        match self {
            CompteCourant => "Compte courant",
            CarteDebitDiffere => "Carte à débit différé",
            Especes => "Espèces",
            LivretA => "Livret A",
            Ldds => "LDDS",
            Lep => "LEP",
            LivretJeune => "Livret jeune",
            CompteSurLivret => "Compte sur livret",
            Pel => "PEL",
            Cel => "CEL",
            AssuranceVie => "Assurance-vie",
            Pea => "PEA",
            CompteTitres => "Compte-titres",
            Per => "PER",
            PretImmobilier => "Prêt immobilier",
            PretConsommation => "Prêt à la consommation",
            Bien => "Bien (logement, véhicule)",
            AutreActif => "Autre actif",
            AutrePassif => "Autre passif",
        }
    }

    /// Groupe d'affichage par défaut (modifiable par compte).
    pub fn groupe_par_defaut(self) -> GroupeCompte {
        use TypeCompte::*;
        match self {
            CompteCourant | CarteDebitDiffere | Especes => GroupeCompte::Courants,
            LivretA | Ldds | Lep | LivretJeune | CompteSurLivret | Pel | Cel => {
                GroupeCompte::Epargne
            }
            AssuranceVie | Pea | CompteTitres | Per => GroupeCompte::Placements,
            PretImmobilier | PretConsommation | AutrePassif => GroupeCompte::Credits,
            Bien | AutreActif => GroupeCompte::Biens,
        }
    }

    /// Placement suivi en valeur globale au MVP (F-08).
    pub fn est_placement(self) -> bool {
        self.groupe_par_defaut() == GroupeCompte::Placements
    }

    /// Plafond réglementaire connu, en centimes (F-05). Indicatif : à tenir à jour.
    pub fn plafond_reglementaire(self) -> Option<Montant> {
        use TypeCompte::*;
        match self {
            LivretA => Some(Montant::centimes(2_295_000)),
            Ldds => Some(Montant::centimes(1_200_000)),
            Lep => Some(Montant::centimes(1_000_000)),
            LivretJeune => Some(Montant::centimes(160_000)),
            _ => None,
        }
    }
}

/// Un compte (F-05). Correspond à la table `compte`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compte {
    pub id: CompteId,
    pub nom: String,
    pub type_compte: TypeCompte,
    pub banque: Option<String>,
    /// Numéro complet ; l'interface n'en affiche que la fin (voir [`Compte::numero_masque`]).
    pub numero: Option<String>,
    pub devise: Devise,
    pub solde_ouverture: Montant,
    pub date_ouverture: Date,
    /// Taux d'intérêt annuel en points de base (300 = 3,00 %), pour éviter les flottants.
    pub taux_interet_pb: Option<u32>,
    pub plafond: Option<Montant>,
    /// Carte à débit différé : compte courant prélevé (F-06).
    pub compte_lie: Option<CompteId>,
    /// Carte à débit différé : jour du prélèvement mensuel (1 à 31).
    pub jour_prelevement: Option<u8>,
    pub groupe: GroupeCompte,
    /// Couleur d'affichage, `#rrggbb`.
    pub couleur: Option<String>,
    pub notes: String,
    pub ferme: bool,
}

impl Compte {
    /// Nouveau compte avec les valeurs par défaut du type choisi.
    pub fn nouveau(
        id: CompteId,
        nom: impl Into<String>,
        type_compte: TypeCompte,
        devise: Devise,
        solde_ouverture: Montant,
        date_ouverture: Date,
    ) -> Self {
        Compte {
            id,
            nom: nom.into(),
            type_compte,
            banque: None,
            numero: None,
            devise,
            solde_ouverture,
            date_ouverture,
            taux_interet_pb: None,
            plafond: type_compte.plafond_reglementaire(),
            compte_lie: None,
            jour_prelevement: None,
            groupe: type_compte.groupe_par_defaut(),
            couleur: None,
            notes: String::new(),
            ferme: false,
        }
    }

    /// Numéro masqué pour l'affichage : `•••• 4821` (F-05).
    pub fn numero_masque(&self) -> Option<String> {
        self.numero.as_ref().map(|n| {
            let chiffres: Vec<char> = n.chars().filter(|c| !c.is_whitespace()).collect();
            let debut = chiffres.len().saturating_sub(4);
            let fin: String = chiffres[debut..].iter().collect();
            format!("•••• {fin}")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(a: i32, m: u32, j: u32) -> Date {
        crate::date::nouvelle(a, m, j).unwrap()
    }

    #[test]
    fn livret_a_recoit_son_plafond_et_son_groupe() {
        let c = Compte::nouveau(
            CompteId(1),
            "Livret A",
            TypeCompte::LivretA,
            Devise::EUR,
            Montant::ZERO,
            date(2026, 1, 1),
        );
        assert_eq!(c.groupe, GroupeCompte::Epargne);
        assert_eq!(c.plafond, Some(Montant::centimes(2_295_000)));
    }

    #[test]
    fn numero_masque() {
        let mut c = Compte::nouveau(
            CompteId(1),
            "Courant",
            TypeCompte::CompteCourant,
            Devise::EUR,
            Montant::ZERO,
            date(2026, 1, 1),
        );
        c.numero = Some("1027 8000 1234 5678".into());
        assert_eq!(c.numero_masque().as_deref(), Some("•••• 5678"));
    }
}

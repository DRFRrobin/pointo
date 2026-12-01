//! Liste des fichiers récents (F-01). Pure logique : l'application choisit où l'enregistrer
//! (dossier de données de l'utilisateur).

use serde::{Deserialize, Serialize};

/// Nombre de fichiers récents conservés.
pub const MAXIMUM: usize = 10;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recents {
    /// Du plus récent au plus ancien.
    pub chemins: Vec<String>,
}

impl Recents {
    /// Place `chemin` en tête (sans doublon) et ne garde que les [`MAXIMUM`] derniers.
    pub fn ajouter(&mut self, chemin: &str) {
        self.chemins.retain(|c| c != chemin);
        self.chemins.insert(0, chemin.to_owned());
        self.chemins.truncate(MAXIMUM);
    }

    pub fn retirer(&mut self, chemin: &str) {
        self.chemins.retain(|c| c != chemin);
    }

    /// Vide la liste (les fichiers eux-mêmes ne sont pas touchés).
    pub fn vider(&mut self) {
        self.chemins.clear();
    }

    /// Lit la liste depuis du JSON ; un contenu illisible donne une liste vide.
    pub fn depuis_json(texte: &str) -> Self {
        serde_json::from_str(texte).unwrap_or_default()
    }

    pub fn vers_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordre_doublons_et_limite() {
        let mut r = Recents::default();
        for i in 0..12 {
            r.ajouter(&format!("C:/comptes/{i}.pointo"));
        }
        assert_eq!(r.chemins.len(), MAXIMUM);
        assert_eq!(r.chemins[0], "C:/comptes/11.pointo");
        r.ajouter("C:/comptes/5.pointo");
        assert_eq!(r.chemins[0], "C:/comptes/5.pointo");
        assert_eq!(
            r.chemins
                .iter()
                .filter(|c| c.ends_with("/5.pointo"))
                .count(),
            1
        );
        r.retirer("C:/comptes/5.pointo");
        assert!(!r.chemins.contains(&"C:/comptes/5.pointo".to_owned()));
        assert_eq!(r.chemins.len(), MAXIMUM - 1);
        r.vider();
        assert!(r.chemins.is_empty());
    }

    #[test]
    fn json_aller_retour_et_contenu_illisible() {
        let mut r = Recents::default();
        r.ajouter("a.pointo");
        assert_eq!(Recents::depuis_json(&r.vers_json()), r);
        assert_eq!(Recents::depuis_json("pas du json"), Recents::default());
    }
}

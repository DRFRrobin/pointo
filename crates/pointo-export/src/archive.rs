//! Export complet (F-48) : une archive ZIP avec un CSV par table, toutes les données en JSON
//! (`donnees.json`) et les photos des pièces jointes dans `pieces/`. Rien ne reste prisonnier
//! du logiciel : ces fichiers se relisent avec n'importe quel tableur ou éditeur.

use serde_json::{Map, Value};

use crate::zip::Zip;
use crate::{champ_csv, ReglagesCsv};

/// Une valeur de cellule, telle que lue dans le fichier `.pointo`.
#[derive(Debug, Clone, PartialEq)]
pub enum Valeur {
    Nul,
    Entier(i64),
    Reel(f64),
    Texte(String),
    /// Contenu binaire (photo) : écrit à part, la cellule donne son chemin dans l'archive.
    Octets(Vec<u8>),
}

/// Une table du fichier : son nom, ses colonnes et ses lignes.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub nom: String,
    pub colonnes: Vec<String>,
    pub lignes: Vec<Vec<Valeur>>,
}

fn nom_sur(texte: &str) -> String {
    texte
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Construit l'archive. `lisez_moi` est placé en tête (`LISEZ-MOI.txt`).
pub fn archive_complete(tables: &[Table], lisez_moi: &str) -> Vec<u8> {
    let r = ReglagesCsv::default();
    let mut zip = Zip::nouveau();
    zip.ajouter("LISEZ-MOI.txt", lisez_moi.as_bytes());
    let mut json = Map::new();
    for t in tables {
        let mut csv = String::from("\u{feff}");
        csv.push_str(
            &t.colonnes
                .iter()
                .map(|c| champ_csv(c, &r))
                .collect::<Vec<_>>()
                .join(";"),
        );
        csv.push_str("\r\n");
        let mut lignes_json = Vec::new();
        for (n, ligne) in t.lignes.iter().enumerate() {
            let mut objet = Map::new();
            let mut cellules = Vec::new();
            for (c, v) in ligne.iter().enumerate() {
                let colonne = t.colonnes.get(c).cloned().unwrap_or_default();
                let (texte, valeur) = match v {
                    Valeur::Nul => (String::new(), Value::Null),
                    Valeur::Entier(i) => (i.to_string(), Value::from(*i)),
                    Valeur::Reel(x) => (x.to_string(), Value::from(*x)),
                    Valeur::Texte(s) => (champ_csv(s, &r), Value::from(s.clone())),
                    Valeur::Octets(o) => {
                        let id = match ligne.first() {
                            Some(Valeur::Entier(i)) => i.to_string(),
                            _ => (n + 1).to_string(),
                        };
                        let nom = ligne
                            .iter()
                            .zip(&t.colonnes)
                            .find_map(|(v, c)| match (c.as_str(), v) {
                                ("nom", Valeur::Texte(s)) => Some(nom_sur(s)),
                                _ => None,
                            })
                            .unwrap_or_else(|| "piece".into());
                        let chemin = format!("pieces/{}-{id}-{nom}", nom_sur(&t.nom));
                        zip.ajouter(&chemin, o);
                        (champ_csv(&chemin, &r), Value::from(chemin))
                    }
                };
                cellules.push(texte);
                objet.insert(colonne, valeur);
            }
            csv.push_str(&cellules.join(";"));
            csv.push_str("\r\n");
            lignes_json.push(Value::Object(objet));
        }
        zip.ajouter(&format!("tables/{}.csv", nom_sur(&t.nom)), csv.as_bytes());
        json.insert(t.nom.clone(), Value::Array(lignes_json));
    }
    let json = serde_json::to_vec_pretty(&Value::Object(json)).unwrap_or_default();
    zip.ajouter("donnees.json", &json);
    zip.terminer()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_json_et_photos_dans_l_archive() {
        let tables = vec![Table {
            nom: "piece_jointe".into(),
            colonnes: vec!["id".into(), "nom".into(), "contenu".into()],
            lignes: vec![vec![
                Valeur::Entier(7),
                Valeur::Texte("ticket café.jpg".into()),
                Valeur::Octets(vec![0xFF, 0xD8, 0xFF]),
            ]],
        }];
        let zip = archive_complete(&tables, "Export Pointo");
        let texte = String::from_utf8_lossy(&zip);
        assert!(texte.contains("tables/piece_jointe.csv"));
        assert!(texte.contains("pieces/piece_jointe-7-ticket_caf\u{e9}.jpg"));
        assert!(texte.contains("\"nom\": \"ticket café.jpg\""));
        assert!(zip.windows(3).any(|w| w == [0xFF, 0xD8, 0xFF]));
    }
}

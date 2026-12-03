//! Export complet du fichier (F-48) : toutes les tables de données, sans les tables internes
//! (annuler / rétablir), ni les clés d'API (`cle_api`), ni les paramètres techniques (clés
//! commençant par `_`).

use pointo_export::archive::{archive_complete, Table, Valeur};
use rusqlite::types::ValueRef;

use crate::{Fichier, ResultatStockage};

/// `cle_api` : les clés d'API ne sortent jamais du fichier.
const TABLES_INTERNES: &[&str] = &["annuler_journal", "cle_api"];

impl Fichier {
    /// Les tables de données du fichier, dans l'ordre alphabétique.
    pub fn tables_pour_export(&self) -> ResultatStockage<Vec<Table>> {
        let noms: Vec<String> = {
            let mut req = self.connexion.prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table'
                 AND name NOT LIKE 'sqlite_%' ORDER BY name",
            )?;
            let n = req.query_map([], |r| r.get(0))?;
            n.collect::<Result<_, _>>()?
        };
        let mut tables = Vec::new();
        for nom in noms
            .into_iter()
            .filter(|n| !TABLES_INTERNES.contains(&n.as_str()))
        {
            let filtre = if nom == "parametre" {
                " WHERE cle NOT LIKE '\\_%' ESCAPE '\\'"
            } else {
                ""
            };
            let mut req = self
                .connexion
                .prepare(&format!("SELECT * FROM \"{nom}\"{filtre}"))?;
            let colonnes: Vec<String> = req.column_names().map(str::to_owned).collect();
            let n = colonnes.len();
            let lignes = req.query_map([], |r| {
                (0..n)
                    .map(|i| {
                        Ok(match r.get_ref(i)? {
                            ValueRef::Null => Valeur::Nul,
                            ValueRef::Integer(x) => Valeur::Entier(x),
                            ValueRef::Real(x) => Valeur::Reel(x),
                            ValueRef::Text(t) => {
                                Valeur::Texte(String::from_utf8_lossy(t).into_owned())
                            }
                            ValueRef::Blob(b) => Valeur::Octets(b.to_vec()),
                        })
                    })
                    .collect::<rusqlite::Result<Vec<_>>>()
            })?;
            tables.push(Table {
                nom,
                colonnes,
                lignes: lignes.collect::<Result<_, _>>()?,
            });
        }
        Ok(tables)
    }

    /// L'archive ZIP de l'export complet.
    pub fn exporter_archive(&self) -> ResultatStockage<Vec<u8>> {
        let lisez_moi = format!(
            "Export complet d'un fichier Pointo (format {}).\r\n\r\n\
             - tables/ : un fichier CSV par table (séparateur « ; », UTF-8). Les montants sont en\r\n\
               centimes (entiers), les dates au format AAAA-MM-JJ.\r\n\
             - donnees.json : les mêmes données en JSON.\r\n\
             - pieces/ : les photos des pièces jointes ; la colonne « contenu » donne leur chemin.\r\n\r\n\
             Le format des tables est décrit dans docs/FORMAT_FICHIER.md du dépôt Pointo.\r\n",
            self.version_format()?
        );
        Ok(archive_complete(&self.tables_pour_export()?, &lisez_moi))
    }
}

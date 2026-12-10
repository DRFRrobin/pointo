//! Langue des réponses de l'IA : celle choisie dans Pointo (Paramètres › Apparence › Langue).
//! Les consignes restent écrites en français ; seule la langue demandée pour les textes destinés
//! à l'utilisateur (réponses de l'assistant, titres des discussions) change.

use std::sync::RwLock;

static LANGUE: RwLock<&'static str> = RwLock::new("fr");

/// Codes reconnus, avec le nom de la langue tel qu'il figure dans une consigne en français.
const LANGUES: [(&str, &str); 8] = [
    ("fr", "français"),
    ("en", "anglais (English)"),
    ("es", "espagnol (español)"),
    ("pt", "portugais (português)"),
    ("ro", "roumain (română)"),
    ("de", "allemand (Deutsch)"),
    ("it", "italien (italiano)"),
    ("nl", "néerlandais (Nederlands)"),
];

/// Retient la langue de l'interface (code « en », « es »…) ; un code inconnu revient au français.
pub fn definir_langue(code: &str) {
    let code = LANGUES
        .iter()
        .find(|(c, _)| *c == code.trim())
        .map_or("fr", |(c, _)| *c);
    if let Ok(mut l) = LANGUE.write() {
        *l = code;
    }
}

/// Code de la langue en cours.
pub fn langue() -> &'static str {
    LANGUE.read().map_or("fr", |l| *l)
}

/// Nom de la langue en cours, pour une consigne (« anglais (English) »).
pub fn nom_langue() -> &'static str {
    let code = langue();
    LANGUES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or("français", |(_, n)| *n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn langue_inconnue_revient_au_francais() {
        definir_langue("en");
        assert_eq!(nom_langue(), "anglais (English)");
        definir_langue("xx");
        assert_eq!(langue(), "fr");
        assert_eq!(nom_langue(), "français");
    }
}

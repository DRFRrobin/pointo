//! Conversion des énumérations de `pointo-core` vers / depuis le texte stocké en base.
//! On réutilise la sérialisation serde (`snake_case`) pour garantir un seul vocabulaire.

use serde::{de::DeserializeOwned, Serialize};

use crate::{ErreurStockage, ResultatStockage};

pub(crate) fn vers_texte<T: Serialize>(valeur: &T) -> ResultatStockage<String> {
    match serde_json::to_value(valeur) {
        Ok(serde_json::Value::String(s)) => Ok(s),
        Ok(autre) => Ok(autre.to_string()),
        Err(e) => Err(ErreurStockage::DonneeInvalide(e.to_string())),
    }
}

pub(crate) fn depuis_texte<T: DeserializeOwned>(texte: &str) -> ResultatStockage<T> {
    // Chemin rapide sans allocation (énumérations lues à chaque ligne du registre) ; le
    // chemin serde_json reste la référence en cas de refus.
    let rapide: Result<T, serde::de::value::Error> =
        T::deserialize(serde::de::value::StrDeserializer::new(texte));
    if let Ok(v) = rapide {
        return Ok(v);
    }
    serde_json::from_value(serde_json::Value::String(texte.to_owned()))
        .map_err(|_| ErreurStockage::DonneeInvalide(format!("valeur inconnue « {texte} »")))
}

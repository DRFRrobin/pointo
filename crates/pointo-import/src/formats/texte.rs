//! Décodage du texte des relevés : UTF-8, sinon Windows-1252 (cas fréquent des banques françaises).

/// Décode des octets en texte : UTF-8 (avec ou sans BOM), UTF-16 (avec BOM), sinon Windows-1252,
/// l'encodage des exports de nombreuses banques françaises.
pub fn decoder(octets: &[u8]) -> String {
    if let Some(reste) = octets.strip_prefix(b"\xFF\xFE") {
        return encoding_rs::UTF_16LE
            .decode_without_bom_handling(reste)
            .0
            .into_owned();
    }
    if let Some(reste) = octets.strip_prefix(b"\xFE\xFF") {
        return encoding_rs::UTF_16BE
            .decode_without_bom_handling(reste)
            .0
            .into_owned();
    }
    let octets = octets.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(octets);
    match std::str::from_utf8(octets) {
        Ok(texte) => texte.to_owned(),
        Err(_) => encoding_rs::WINDOWS_1252
            .decode_without_bom_handling(octets)
            .0
            .into_owned(),
    }
}

/// Lit un montant tel qu'écrit dans un relevé : `-1234.56`, `1 234,56`, `1,234.56`, `1.234,56`.
/// Quand les deux séparateurs sont présents, le dernier est le séparateur décimal.
pub fn montant(texte: &str, devise: pointo_core::Devise) -> Option<pointo_core::Montant> {
    let propre: String = texte
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{a0}' && *c != '\u{202f}')
        .collect();
    let propre = match (propre.rfind(','), propre.rfind('.')) {
        (Some(v), Some(p)) if v > p => propre.replace('.', ""),
        (Some(_), Some(_)) => propre.replace(',', ""),
        _ => propre,
    };
    pointo_core::Montant::analyser(&propre, devise).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Devise, Montant};

    #[test]
    fn utf8_et_windows_1252() {
        assert_eq!(decoder("Café".as_bytes()), "Café");
        assert_eq!(decoder(b"Caf\xE9 \x80"), "Café €");
        assert_eq!(decoder(b"\xEF\xBB\xBFabc"), "abc");
        assert_eq!(decoder(b"\xFF\xFEC\x00a\x00f\x00\xE9\x00"), "Café");
        assert_eq!(decoder(b"\x8A\x86"), "Š†", "caractères Windows-1252 rares");
    }

    #[test]
    fn montants_aux_formats_varies() {
        let e = Devise::EUR;
        assert_eq!(montant("-1234.56", e), Some(Montant::centimes(-123_456)));
        assert_eq!(montant("1 234,56", e), Some(Montant::centimes(123_456)));
        assert_eq!(montant("1,234.56", e), Some(Montant::centimes(123_456)));
        assert_eq!(montant("1.234,56", e), Some(Montant::centimes(123_456)));
        assert_eq!(montant("abc", e), None);
    }
}

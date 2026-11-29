//! Décodage du texte des relevés : UTF-8, sinon Windows-1252 (cas fréquent des banques françaises).

/// Décode des octets en texte. Les octets non UTF-8 sont lus comme du Windows-1252.
pub fn decoder(octets: &[u8]) -> String {
    let octets = octets.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(octets);
    match std::str::from_utf8(octets) {
        Ok(texte) => texte.to_owned(),
        Err(_) => octets.iter().map(|&o| cp1252(o)).collect(),
    }
}

fn cp1252(octet: u8) -> char {
    match octet {
        0x80 => '€',
        0x82 => '‚',
        0x83 => 'ƒ',
        0x84 => '„',
        0x85 => '…',
        0x8B => '‹',
        0x8C => 'Œ',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x96 => '–',
        0x97 => '—',
        0x9B => '›',
        0x9C => 'œ',
        autre => char::from(autre),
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

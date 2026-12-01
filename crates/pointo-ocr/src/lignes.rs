//! Remise en lignes : les morceaux lus (souvent un mot ou une colonne) sont regroupés par ligne
//! du ticket, de haut en bas, puis de gauche à droite. Un grand écart entre deux morceaux
//! (libellé à gauche, prix à droite) devient deux espaces.

use crate::detection::Zone;

/// Un morceau de texte lu et sa place sur la photo.
#[derive(Debug, Clone, PartialEq)]
pub struct Morceau {
    pub zone: Zone,
    pub texte: String,
}

fn centre_y(z: &Zone) -> u32 {
    (z.y0 + z.y1) / 2
}

/// Deux morceaux sont sur la même ligne si leurs hauteurs se recouvrent sur au moins la moitié
/// de la plus petite.
fn meme_ligne(a: &Zone, b: &Zone) -> bool {
    let recouvrement = a.y1.min(b.y1).saturating_sub(a.y0.max(b.y0));
    recouvrement * 2 >= a.hauteur().min(b.hauteur())
}

pub fn regrouper(mut morceaux: Vec<Morceau>) -> Vec<String> {
    morceaux.retain(|m| !m.texte.trim().is_empty());
    morceaux.sort_by_key(|m| (centre_y(&m.zone), m.zone.x0));
    let mut lignes: Vec<Vec<Morceau>> = Vec::new();
    for m in morceaux {
        match lignes.last_mut() {
            Some(l) if l.iter().any(|x| meme_ligne(&x.zone, &m.zone)) => l.push(m),
            _ => lignes.push(vec![m]),
        }
    }
    lignes
        .into_iter()
        .map(|mut l| {
            l.sort_by_key(|m| m.zone.x0);
            let mut texte = String::new();
            let mut fin_precedente: Option<u32> = None;
            for m in &l {
                if let Some(fin) = fin_precedente {
                    let ecart = m.zone.x0.saturating_sub(fin);
                    texte.push_str(if ecart > m.zone.hauteur() * 2 {
                        "  "
                    } else {
                        " "
                    });
                }
                texte.push_str(m.texte.trim());
                fin_precedente = Some(m.zone.x1);
            }
            texte
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(x0: u32, y0: u32, x1: u32, y1: u32, texte: &str) -> Morceau {
        Morceau {
            zone: Zone {
                x0,
                y0,
                x1,
                y1,
                score: 1.0,
                pente: 0.0,
            },
            texte: texte.into(),
        }
    }

    #[test]
    fn morceaux_remis_en_lignes() {
        let lignes = regrouper(vec![
            m(300, 52, 360, 70, "4,20"),
            m(10, 10, 200, 30, "CARREFOUR"),
            m(10, 50, 80, 68, "PAIN"),
            m(90, 50, 160, 68, "COMPLET"),
            m(10, 90, 100, 110, "TOTAL"),
            m(300, 93, 360, 112, "12,50"),
            m(10, 130, 50, 140, "  "),
        ]);
        assert_eq!(
            lignes,
            vec!["CARREFOUR", "PAIN COMPLET  4,20", "TOTAL  12,50"]
        );
    }
}

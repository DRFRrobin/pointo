//! Lecture des pièces justificatives (photo ou PDF jointe à une opération, F-17) pour l'IA :
//! l'assistant intégré et le serveur MCP peuvent répondre à « que dit la facture de
//! l'opération du 3 mars ? » ou vérifier un montant.
//!
//! - un **PDF** : son texte est extrait ici, sur le PC, page par page, au plus
//!   [`TEXTE_MAX`] caractères par appel (le modèle demande la suite avec `page`) ; les pages
//!   scannées (sans texte) dont l'image est un JPEG sont rendues en image ;
//! - une **photo** : rendue en image (déjà réduite à l'ajout, ≈ 300 Ko).
//!
//! Les images sont rendues à part ([`LecturePiece::images`]) : le serveur MCP les envoie
//! telles quelles au client (Claude Desktop les lit), l'assistant intégré les fait recopier
//! par l'IA. Lecture seule : rien n'est modifié.

use pointo_core::OperationId;
use pointo_store::pieces::PieceJointe;
use pointo_store::Fichier;
use serde_json::{json, Map, Value};

use crate::{entier, montant, ErreurOutil};

/// Texte d'un PDF rendu au plus par appel, en caractères (la suite se demande avec `page`).
pub const TEXTE_MAX: usize = 20_000;
/// Images rendues au plus par appel (photo, pages scannées).
pub const IMAGES_MAX: usize = 3;
/// En dessous de ce nombre de caractères, une page de PDF est considérée comme scannée.
const TEXTE_MIN_PAGE: usize = 15;

/// Une image de la pièce, en JPEG, avec ce qu'elle montre (« page 2 », « photo »).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagePiece {
    pub legende: String,
    pub jpeg: Vec<u8>,
}

/// Ce qu'on a lu d'une pièce : le résultat pour le modèle et ses images éventuelles.
#[derive(Debug, Clone, PartialEq)]
pub struct LecturePiece {
    pub resultat: Value,
    pub images: Vec<ImagePiece>,
}

fn genre(p: &PieceJointe) -> &'static str {
    if p.type_mime == "application/pdf" {
        "pdf"
    } else if p.type_mime.starts_with("image/") {
        "photo"
    } else {
        "autre"
    }
}

fn decrire(p: &PieceJointe) -> Value {
    json!({
        "id": p.id,
        "nom": p.nom,
        "type": genre(p),
        "taille_ko": (p.taille + 1023) / 1024,
    })
}

/// L'opération, au même format que dans chercher_operations (pour qu'elle soit citée).
fn operation(f: &Fichier, id: OperationId) -> Result<Value, ErreurOutil> {
    let o = f
        .obtenir_operation(id)
        .map_err(|_| ErreurOutil(format!("opération {} introuvable", id.0)))?;
    let c = f.obtenir_compte(o.compte_id)?;
    let tiers = match o.tiers_id {
        Some(t) => f
            .lister_tiers()?
            .into_iter()
            .find(|x| x.id == t)
            .map(|x| x.nom),
        None => None,
    };
    let categorie = if o.est_ventilee() {
        Some("Ventilation".to_owned())
    } else {
        match o.categorie_id {
            Some(cat) => f.libelles_categories()?.get(&cat.0).cloned(),
            None => None,
        }
    };
    Ok(json!({
        "id": o.id.0,
        "compte": c.nom,
        "compte_id": c.id.0,
        "date": o.date.to_string(),
        "tiers": tiers,
        "categorie": categorie,
        "memo": o.memo,
        "montant": montant(o.montant, c.devise),
    }))
}

/// Retire les espaces en fin de ligne et les lignes vides répétées.
fn nettoyer(texte: &str) -> String {
    let mut sortie = String::new();
    let mut vides = 0;
    for ligne in texte.lines().map(str::trim_end) {
        if ligne.trim().is_empty() {
            vides += 1;
            if vides > 1 || sortie.is_empty() {
                continue;
            }
        } else {
            vides = 0;
        }
        sortie.push_str(ligne);
        sortie.push('\n');
    }
    sortie.trim_end().to_owned()
}

/// Coupe `texte` à `max` caractères au plus, sur une limite de caractère.
fn couper(texte: &str, max: usize) -> (&str, bool) {
    match texte.char_indices().nth(max) {
        Some((i, _)) => (&texte[..i], true),
        None => (texte, false),
    }
}

/// Texte de chaque page d'un PDF. La bibliothèque peut paniquer sur un PDF mal formé : la
/// panique devient une erreur.
fn pages_pdf(octets: &[u8]) -> Result<Vec<String>, String> {
    let octets = octets.to_vec();
    match std::panic::catch_unwind(move || pdf_extract::extract_text_from_mem_by_pages(&octets)) {
        Ok(Ok(pages)) => Ok(pages.iter().map(|p| nettoyer(p)).collect()),
        Ok(Err(e)) => {
            let e = e.to_string();
            if e.to_lowercase().contains("decrypt") || e.to_lowercase().contains("password") {
                Err("ce PDF est protégé par un mot de passe : Pointo ne peut pas le lire".into())
            } else {
                Err(format!("PDF illisible : {e}"))
            }
        }
        Err(_) => Err("PDF illisible : sa structure n'a pas pu être lue".into()),
    }
}

/// Image JPEG des pages scannées demandées (la plus grande image de chaque page), si le PDF
/// les contient en JPEG. Les autres formats d'image ne sont pas décodés.
fn images_jpeg(octets: &[u8], pages: &[u32]) -> Vec<(u32, Vec<u8>)> {
    if pages.is_empty() {
        return Vec::new();
    }
    let octets = octets.to_vec();
    let pages = pages.to_vec();
    std::panic::catch_unwind(move || {
        let Ok(doc) = lopdf::Document::load_mem(&octets) else {
            return Vec::new();
        };
        let ids = doc.get_pages();
        let mut sortie = Vec::new();
        for n in pages {
            let Some(id) = ids.get(&n) else { continue };
            let Ok(images) = doc.get_page_images(*id) else {
                continue;
            };
            let meilleure = images
                .into_iter()
                .filter(|i| {
                    i.filters
                        .as_ref()
                        .is_some_and(|f| f.len() == 1 && f[0] == "DCTDecode")
                })
                .max_by_key(|i| i.width.saturating_mul(i.height));
            if let Some(i) = meilleure {
                if i.content.starts_with(&[0xFF, 0xD8]) {
                    sortie.push((n, i.content.to_vec()));
                }
            }
        }
        sortie
    })
    .unwrap_or_default()
}

fn lire_pdf(octets: &[u8], page: usize, resultat: &mut Map<String, Value>) -> Vec<ImagePiece> {
    let pages = match pages_pdf(octets) {
        Ok(p) => p,
        Err(e) => {
            resultat.insert("erreur_lecture".into(), json!(e));
            return Vec::new();
        }
    };
    let total = pages.len();
    resultat.insert("pages".into(), json!(total));
    if total == 0 {
        resultat.insert("texte".into(), json!(""));
        return Vec::new();
    }
    let debut = page.clamp(1, total);
    let mut texte = String::new();
    let mut fin = debut;
    let mut scannees = Vec::new();
    let mut remarques: Vec<String> = Vec::new();
    for (i, contenu) in pages.iter().enumerate().skip(debut - 1) {
        let n = i + 1;
        let morceau = format!("--- Page {n} ---\n{contenu}\n\n");
        let longueur = morceau.chars().count();
        let deja = texte.chars().count();
        if n > debut && deja + longueur > TEXTE_MAX {
            break;
        }
        if contenu.chars().count() < TEXTE_MIN_PAGE {
            scannees.push(n as u32);
        }
        if n == debut && longueur > TEXTE_MAX {
            let (debut_page, _) = couper(&morceau, TEXTE_MAX);
            texte.push_str(debut_page);
            remarques.push(format!(
                "la page {n} est trop longue : seul son début ({TEXTE_MAX} caractères) est rendu"
            ));
        } else {
            texte.push_str(&morceau);
        }
        fin = n;
    }
    resultat.insert(
        "pages_lues".into(),
        json!(if debut == fin {
            format!("{debut}")
        } else {
            format!("{debut} à {fin}")
        }),
    );
    resultat.insert("texte".into(), json!(texte.trim_end()));
    if fin < total {
        resultat.insert("page_suivante".into(), json!(fin + 1));
        remarques.push(format!(
            "document long : pages {} à {total} non rendues, rappelez lire_piece_jointe avec \
             page = {} pour la suite",
            fin + 1,
            fin + 1
        ));
    }
    let mut images = Vec::new();
    if !scannees.is_empty() {
        resultat.insert("pages_scannees".into(), json!(scannees));
        let trouvees = images_jpeg(octets, &scannees);
        let rendues: Vec<u32> = trouvees.iter().take(IMAGES_MAX).map(|(n, _)| *n).collect();
        let sans_image: Vec<String> = scannees
            .iter()
            .filter(|n| !rendues.contains(n))
            .map(u32::to_string)
            .collect();
        if !sans_image.is_empty() {
            remarques.push(format!(
                "pages sans texte que Pointo n'a pas pu rendre en image : {} (l'utilisateur \
                 peut ouvrir la pièce dans Pointo)",
                sans_image.join(", ")
            ));
        }
        images = trouvees
            .into_iter()
            .take(IMAGES_MAX)
            .map(|(n, jpeg)| ImagePiece {
                legende: format!("page {n}"),
                jpeg,
            })
            .collect();
    }
    if !remarques.is_empty() {
        resultat.insert("remarques".into(), json!(remarques));
    }
    images
}

/// Lit une pièce jointe d'une opération (outil `lire_piece_jointe`) : `operation_id`, et
/// `piece_id` (sinon la première pièce) et `page` (PDF, à partir de 1) facultatifs.
pub(crate) fn lire_piece_jointe(
    f: &Fichier,
    args: &Map<String, Value>,
) -> Result<LecturePiece, ErreurOutil> {
    let op = entier(args, "operation_id")?
        .ok_or_else(|| ErreurOutil("« operation_id » est obligatoire".into()))?;
    let op = OperationId(op);
    let operation = operation(f, op)?;
    let pieces = f.pieces_jointes(op)?;
    if pieces.is_empty() {
        return Err(ErreurOutil(format!(
            "l'opération {} n'a pas de pièce jointe",
            op.0
        )));
    }
    let piece = match entier(args, "piece_id")? {
        Some(id) => pieces.iter().find(|p| p.id == id).ok_or_else(|| {
            ErreurOutil(format!(
                "la pièce {id} n'est pas jointe à l'opération {} (pièces : {})",
                op.0,
                pieces
                    .iter()
                    .map(|p| p.id.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })?,
        None => &pieces[0],
    };
    let page = entier(args, "page")?.map_or(1, |p| p.max(1) as usize);
    let (_, octets) = f.contenu_piece(piece.id)?;
    let mut resultat = Map::new();
    resultat.insert("operations".into(), json!([operation]));
    resultat.insert(
        "pieces_jointes".into(),
        json!(pieces.iter().map(decrire).collect::<Vec<_>>()),
    );
    resultat.insert("piece".into(), decrire(piece));
    let images = match genre(piece) {
        "pdf" => lire_pdf(&octets, page, &mut resultat),
        "photo" => vec![ImagePiece {
            legende: "photo".into(),
            jpeg: octets,
        }],
        _ => {
            resultat.insert(
                "erreur_lecture".into(),
                json!("type de pièce que Pointo ne sait pas lire"),
            );
            Vec::new()
        }
    };
    if !images.is_empty() {
        resultat.insert(
            "images".into(),
            json!(images.iter().map(|i| i.legende.clone()).collect::<Vec<_>>()),
        );
    }
    Ok(LecturePiece {
        resultat: Value::Object(resultat),
        images,
    })
}

/// Lecture pour l'assistant intégré, qui fait ensuite recopier les images par l'IA. Le
/// message d'erreur est à renvoyer au modèle.
pub fn lire(f: &Fichier, args: &Value) -> Result<LecturePiece, String> {
    let vide = Map::new();
    lire_piece_jointe(f, args.as_object().unwrap_or(&vide)).map_err(|ErreurOutil(m)| m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nettoyage_et_coupure() {
        assert_eq!(nettoyer("\n\n a  \n\n\n\nb\n\n"), " a\n\nb");
        assert_eq!(couper("éàü", 2), ("éà", true));
        assert_eq!(couper("éà", 2), ("éà", false));
    }

    #[test]
    fn pdf_mal_forme_sans_panique() {
        let e = pages_pdf(b"%PDF-1.7\nn'importe quoi").unwrap_err();
        assert!(e.contains("PDF illisible"), "{e}");
        assert!(images_jpeg(b"%PDF-1.7", &[1]).is_empty());
    }
}

//! Gros fichier de démonstration pour les essais de charge : cinq comptes, un an d'opérations
//! par défaut, plus si demandé (plus de 400 dépenses par an), des virements, des ventilations, des chèques et environ
//! 150 justificatifs volontairement lourds (photos de 12 Mpx à réduire, PDF de 1 à 2 Mio).
//! Toutes les données sont inventées.
//!
//! `cargo run -p pointo-store --release --example grosse_demo -- <chemin.pointo> [années]`

use std::path::PathBuf;

use image::{ImageBuffer, Rgb};
use pointo_core::date;
use pointo_core::{
    Compte, CompteId, Devise, EtatPointage, LigneVentilation, Montant, MoyenPaiement, Operation,
    OperationId, TypeCompte,
};
use pointo_store::virements::DemandeVirement;
use pointo_store::Fichier;

/// Générateur pseudo-aléatoire déterministe (même fichier à chaque lancement).
struct Alea(u64);

impl Alea {
    fn suivant(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    fn entre(&mut self, min: i64, max: i64) -> i64 {
        min + (self.suivant() % (max - min + 1) as u64) as i64
    }
}

const DEPENSES: &[(&str, &str, i64, i64, MoyenPaiement)] = &[
    (
        "Supermarché Démo",
        "Supermarché",
        2_000,
        16_000,
        MoyenPaiement::Carte,
    ),
    (
        "Hypermarché Fictif",
        "Supermarché",
        4_000,
        22_000,
        MoyenPaiement::Carte,
    ),
    (
        "Boulangerie du Coin",
        "Boulangerie",
        150,
        1_800,
        MoyenPaiement::Carte,
    ),
    (
        "Le Petit Bistrot",
        "Restaurant",
        1_500,
        9_000,
        MoyenPaiement::Carte,
    ),
    (
        "Pizzeria Imaginaire",
        "Restaurant",
        1_200,
        5_500,
        MoyenPaiement::Carte,
    ),
    (
        "Station Service Démo",
        "Carburant",
        3_000,
        9_500,
        MoyenPaiement::Carte,
    ),
    (
        "Pharmacie de la Place",
        "Pharmacie",
        500,
        4_500,
        MoyenPaiement::Carte,
    ),
    (
        "Librairie Exemple",
        "Loisirs",
        800,
        6_000,
        MoyenPaiement::Carte,
    ),
    ("Cinéma Fictif", "Loisirs", 900, 3_200, MoyenPaiement::Carte),
    (
        "Bricolage Démo",
        "Divers",
        1_000,
        25_000,
        MoyenPaiement::Carte,
    ),
    (
        "Garage Imaginaire",
        "Divers",
        5_000,
        60_000,
        MoyenPaiement::Cheque,
    ),
    (
        "Énergie Fictive",
        "Électricité",
        5_000,
        12_000,
        MoyenPaiement::Prelevement,
    ),
    (
        "Opérateur Imaginaire",
        "Internet",
        2_999,
        2_999,
        MoyenPaiement::Prelevement,
    ),
];

/// Photo factice de 4000 × 3000 (bruit + dégradé) : lourde à décoder et à réduire, comme une
/// photo de téléphone.
fn photo(alea: &mut Alea) -> Vec<u8> {
    let graine = alea.suivant() as u32;
    let img = ImageBuffer::from_fn(4000, 3000, |x, y| {
        let h = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503) ^ graine) >> 24;
        Rgb([(x / 16) as u8 ^ h as u8, (y / 12) as u8, h as u8])
    });
    let mut sortie = std::io::Cursor::new(Vec::new());
    img.write_to(&mut sortie, image::ImageFormat::Png)
        .expect("encodage PNG");
    sortie.into_inner()
}

/// PDF factice valide d'une page, alourdi par un flux incompressible de `taille` octets.
fn pdf(alea: &mut Alea, titre: &str, taille: usize) -> Vec<u8> {
    let mut lest = Vec::with_capacity(taille);
    while lest.len() < taille {
        lest.extend_from_slice(&alea.suivant().to_le_bytes());
    }
    let texte = format!("BT /F1 18 Tf 50 750 Td ({titre}) Tj ET");
    let mut doc = Vec::new();
    let mut positions = Vec::new();
    doc.extend_from_slice(b"%PDF-1.4\n");
    let objets: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        [format!("<< /Length {} >>\nstream\n{texte}\nendstream", texte.len()).as_bytes()].concat(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        [format!("<< /Length {} >>\nstream\n", lest.len()).as_bytes(), &lest, b"\nendstream"].concat(),
    ];
    for (i, corps) in objets.iter().enumerate() {
        positions.push(doc.len());
        doc.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        doc.extend_from_slice(corps);
        doc.extend_from_slice(b"\nendobj\n");
    }
    let xref = doc.len();
    doc.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objets.len() + 1).as_bytes(),
    );
    for p in positions {
        doc.extend_from_slice(format!("{p:010} 00000 n \n").as_bytes());
    }
    doc.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objets.len() + 1
        )
        .as_bytes(),
    );
    doc
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let chemin: PathBuf = std::env::args()
        .nth(1)
        .ok_or("usage : grosse_demo <chemin.pointo>")?
        .into();
    let annees: i64 = match std::env::args().nth(2) {
        Some(a) => a
            .parse()
            .ok()
            .filter(|n| (1..=30).contains(n))
            .ok_or("années : de 1 à 30")?,
        None => 1,
    };
    if chemin.exists() {
        return Err(format!("{} existe déjà : rien n'est écrasé", chemin.display()).into());
    }
    let aujourd_hui = date::aujourd_hui();
    let debut = date::ajouter_jours(aujourd_hui, -365 * annees).ok_or("date")?;
    let ouverture = date::ajouter_jours(debut, -1).ok_or("date")?;
    let mut alea = Alea(0x5eed_2026);
    let mut f = Fichier::creer(&chemin)?;

    let compte = |nom: &str, t: TypeCompte, c: i64, devise: Devise| {
        Compte::nouveau(CompteId(0), nom, t, devise, Montant::centimes(c), ouverture)
    };
    let courant = f.creer_compte(&compte(
        "Compte courant",
        TypeCompte::CompteCourant,
        210_000,
        Devise::EUR,
    ))?;
    let joint = f.creer_compte(&compte(
        "Compte joint",
        TypeCompte::CompteCourant,
        80_000,
        Devise::EUR,
    ))?;
    let carte = f.creer_compte(&compte(
        "Carte à débit différé",
        TypeCompte::CarteDebitDiffere,
        0,
        Devise::EUR,
    ))?;
    let livret = f.creer_compte(&compte(
        "Livret A",
        TypeCompte::LivretA,
        1_200_000,
        Devise::EUR,
    ))?;
    let especes = f.creer_compte(&compte(
        "Porte-monnaie",
        TypeCompte::Especes,
        6_000,
        Devise::EUR,
    ))?;
    let divers = f.categorie_par_nom("Divers")?;

    let (mut nb_depenses, mut nb_pieces, mut cheque) = (0, 0, 1_000_000i64);
    let mut jour = debut;
    while jour <= aujourd_hui {
        let anciennete = date::jours_entre(jour, aujourd_hui);
        // Pointé au-delà de 45 jours, une fois sur deux entre 7 et 45 jours.
        let etat = if anciennete > 45 || (anciennete > 7 && alea.entre(0, 1) == 0) {
            EtatPointage::Pointe
        } else {
            EtatPointage::NonPointe
        };
        if date::jour(jour) == 1 {
            let mut salaire =
                Operation::nouvelle(OperationId(0), courant, jour, Montant::centimes(285_000));
            salaire.tiers_id = Some(f.tiers_ou_creer("Société Exemple SA")?);
            salaire.categorie_id = f.categorie_par_nom("Salaire")?;
            salaire.moyen_paiement = Some(MoyenPaiement::Virement);
            salaire.etat = etat;
            f.ajouter_operation(&salaire)?;
            for (dest, c, memo) in [
                (livret, 30_000, "Épargne"),
                (joint, 60_000, "Participation au compte joint"),
            ] {
                f.creer_virement(&DemandeVirement {
                    date: jour,
                    compte_source: courant,
                    compte_destination: dest,
                    montant_debite: Montant::centimes(c),
                    montant_credite: Montant::centimes(c),
                    memo: memo.into(),
                })?;
            }
        }
        // 1 à 2 dépenses par jour en moyenne, réparties sur les comptes.
        for _ in 0..alea.entre(0, 2) {
            let (tiers, cat, min, max, moyen) =
                DEPENSES[alea.entre(0, DEPENSES.len() as i64 - 1) as usize];
            let compte_id = match alea.entre(0, 9) {
                0..=4 => courant,
                5..=6 => carte,
                7..=8 => joint,
                _ => especes,
            };
            let montant = -alea.entre(min, max);
            let mut op =
                Operation::nouvelle(OperationId(0), compte_id, jour, Montant::centimes(montant));
            op.tiers_id = Some(f.tiers_ou_creer(tiers)?);
            op.moyen_paiement = Some(if compte_id == especes {
                MoyenPaiement::Especes
            } else {
                moyen
            });
            op.etat = etat;
            if op.moyen_paiement == Some(MoyenPaiement::Cheque) {
                cheque += 1;
                op.numero = Some(cheque.to_string());
            }
            // Une dépense sur dix est ventilée (deux catégories).
            if alea.entre(0, 9) == 0 {
                if let (Some(a), Some(b)) = (f.categorie_par_nom(cat)?, divers) {
                    let part = montant / 3;
                    op.ventilation = vec![
                        LigneVentilation::categorie(
                            a,
                            Montant::centimes(montant - part),
                            "Principal",
                        ),
                        LigneVentilation::categorie(b, Montant::centimes(part), "Le reste"),
                    ];
                }
            } else {
                op.categorie_id = f.categorie_par_nom(cat)?;
            }
            op.memo = format!("Achat n° {}", nb_depenses + 1);
            let id = f.ajouter_operation(&op)?;
            nb_depenses += 1;
            // Un tiers des dépenses a son justificatif ; une photo sur trois, sinon un PDF.
            if alea.entre(0, 2) == 0 {
                if alea.entre(0, 2) == 0 {
                    f.ajouter_piece_jointe(id, &format!("ticket-{id}.png"), &photo(&mut alea))?;
                } else {
                    let taille = alea.entre(1_000_000, 2_000_000) as usize;
                    f.ajouter_piece_jointe(
                        id,
                        &format!("facture-{id}.pdf"),
                        &pdf(&mut alea, &format!("Facture {tiers}"), taille),
                    )?;
                }
                nb_pieces += 1;
            }
        }
        jour = date::ajouter_jours(jour, 1).ok_or("date")?;
    }
    f.enregistrer()?;
    println!(
        "{} : 5 comptes, {nb_depenses} dépenses, {nb_pieces} justificatifs, {} Mo",
        chemin.display(),
        std::fs::metadata(&chemin)?.len() / 1_000_000
    );
    Ok(())
}

//! Commandes d'import de relevés (étape 1b) : aperçu et profil CSV, analyse en trois groupes,
//! validation en un lot annulable.

use std::path::Path;

use pointo_core::{CompteId, OperationId};
use pointo_import::formats::csv::{detecter_separateur, deviner_profil, lire_cellules, ProfilCsv};
use pointo_import::formats::ofx::lire_comptes;
use pointo_import::formats::{self, Format};
use pointo_import::{lire_releve, LigneImportee, OptionsLecture};
use pointo_store::importation::{DecisionFinale, Groupe, InfosFichier};
use pointo_store::Fichier;
use serde::{Deserialize, Serialize};

use crate::session::{Etat, Resultat};

fn msg<E: ToString>(e: E) -> String {
    e.to_string()
}

fn etiquette(format: Format) -> &'static str {
    match format {
        Format::Ofx => "OFX",
        Format::Qif => "QIF",
        Format::Csv => "CSV",
        Format::Xlsx => "XLSX",
    }
}

fn lire(chemin: &str) -> Resultat<(String, Vec<u8>)> {
    let octets = std::fs::read(chemin).map_err(|e| format!("Lecture impossible : {e}"))?;
    if let Some(message) = message_money(&octets) {
        return Err(message);
    }
    let nom = Path::new(chemin)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("releve")
        .to_owned();
    Ok((nom, octets))
}

/// Fichier Money (.mny) choisi comme relevé : il ne s'importe pas dans un compte, il se reprend
/// en entier (2.7, voir `money.rs`). On le reconnaît et on renvoie vers la reprise.
fn message_money(octets: &[u8]) -> Option<String> {
    let entete = octets.get(..octets.len().min(4096))?;
    let d = pointo_money::diagnostiquer(entete, u64::try_from(octets.len()).ok()?).ok()?;
    Some(if d.est_money() {
        format!(
            "C'est un fichier Microsoft Money ({d}) : il se reprend en entier (comptes, \
             catégories, tiers, opérations) avec « Reprendre un fichier Money », en haut de cet \
             écran."
        )
    } else {
        format!("C'est une base Access ({d}), pas un relevé bancaire.")
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct OptionsImportForm {
    pub profil: Option<ProfilCsv>,
    pub qif_mois_en_premier: bool,
    /// OFX à plusieurs comptes : `ACCTID` du compte à lire.
    pub compte_ofx: Option<String>,
    /// Reprendre le solde initial du relevé (export Money) comme solde d'ouverture du compte.
    pub appliquer_solde_initial: bool,
}

impl OptionsImportForm {
    fn vers_options(&self) -> OptionsLecture {
        OptionsLecture {
            profil: self.profil.clone(),
            qif_mois_en_premier: self.qif_mois_en_premier,
            compte_ofx: self.compte_ofx.clone(),
        }
    }
}

/// Premier contact avec un fichier : format, aperçu des cellules et profil deviné (F-30).
#[derive(Debug, Serialize)]
pub struct ApercuDto {
    pub nom: String,
    pub separateur: u8,
    pub format: &'static str,
    /// CSV ou tableur : l'assistant de colonnes est nécessaire.
    pub besoin_profil: bool,
    pub cellules: Vec<Vec<String>>,
    pub profil_devine: Option<ProfilCsv>,
    pub profils_memorises: Vec<ProfilCsv>,
    /// OFX : les comptes du fichier (un export « tous les comptes » en contient plusieurs).
    pub comptes_ofx: Vec<CompteOfxDto>,
}

#[derive(Debug, Serialize)]
pub struct CompteOfxDto {
    /// `ACCTID`, à renvoyer dans `compte_ofx`.
    pub id: String,
    pub nb_lignes: usize,
    pub debut: Option<String>,
    pub fin: Option<String>,
    /// Solde comptable final et sa date, tels que la banque les donne.
    pub solde: Option<String>,
    pub date_solde: Option<String>,
}

pub fn apercu_dans(f: &Fichier, chemin: &str, separateur: Option<u8>) -> Resultat<ApercuDto> {
    let (nom, octets) = lire(chemin)?;
    let format = formats::detecter(&nom, &octets)
        .ok_or("Format de fichier non reconnu (OFX, QIF, CSV ou XLSX attendus).")?;
    let (cellules, separateur_utilise) = match format {
        Format::Csv => {
            let texte = formats::texte::decoder(&octets);
            let sep = separateur.unwrap_or_else(|| detecter_separateur(&texte));
            (lire_cellules(&octets, sep).map_err(msg)?, sep)
        }
        Format::Xlsx => (formats::xlsx::lire_cellules(&octets).map_err(msg)?, b';'),
        _ => (Vec::new(), b';'),
    };
    let separateur = if format == Format::Csv {
        separateur_utilise
    } else {
        b';'
    };
    let profil_devine = deviner_profil(&cellules, separateur).map(|mut p| {
        if format == Format::Xlsx {
            p.format_date = "%d/%m/%Y".into();
        }
        p
    });
    let comptes_ofx = if format == Format::Ofx {
        lire_comptes(&octets)
            .map_err(msg)?
            .into_iter()
            .map(|c| CompteOfxDto {
                nb_lignes: c.lignes.len(),
                debut: c.debut.map(|d| d.to_string()),
                fin: c.fin.map(|d| d.to_string()),
                solde: c.solde.map(|m| m.formater_nombre(c.devise)),
                date_solde: c.date_solde.map(|d| d.to_string()),
                id: c.id,
            })
            .collect()
    } else {
        Vec::new()
    };
    Ok(ApercuDto {
        comptes_ofx,
        separateur,
        nom,
        format: etiquette(format),
        besoin_profil: matches!(format, Format::Csv | Format::Xlsx),
        cellules: cellules.into_iter().take(25).collect(),
        profil_devine,
        profils_memorises: f.lister_profils().map_err(msg)?,
    })
}

#[derive(Debug, Serialize)]
pub struct ExistanteDto {
    pub id: i64,
    pub date: String,
    pub libelle: String,
    pub montant: String,
}

#[derive(Debug, Serialize)]
pub struct LigneImportDto {
    pub index: usize,
    pub date: String,
    pub libelle: String,
    pub montant: String,
    pub centimes: i64,
    pub groupe: Groupe,
    pub existante: Option<ExistanteDto>,
    pub confiance: u8,
    pub categorie_id: Option<i64>,
    pub origine_categorie: Option<&'static str>,
    pub tiers: Option<String>,
    /// Échéance attendue reconnue dans cette ligne (1b.9) : libellé et date prévue.
    pub echeance: Option<String>,
}

/// Solde initial lu dans le relevé, proposé quand le compte est encore vide.
#[derive(Debug, Serialize)]
pub struct SoldeInitialDto {
    pub date: String,
    pub montant: String,
}

#[derive(Debug, Serialize)]
pub struct AnalyseDto {
    pub nom: String,
    pub format: &'static str,
    pub empreinte: String,
    /// Avertissement : ce fichier a déjà été importé (§ 4.2).
    pub avertissement_reimport: Option<String>,
    pub lignes: Vec<LigneImportDto>,
    /// Opérations saisies à la main et pas encore liées, pour déplacer une ligne vers « Déjà saisies ».
    pub non_liees: Vec<ExistanteDto>,
    pub solde_initial: Option<SoldeInitialDto>,
}

fn existante(
    f: &Fichier,
    o: &pointo_core::Operation,
    devise: pointo_core::Devise,
) -> Resultat<ExistanteDto> {
    let tiers = match o.tiers_id {
        Some(t) => f
            .lister_tiers()
            .map_err(msg)?
            .into_iter()
            .find(|x| x.id == t)
            .map(|x| x.nom),
        None => None,
    };
    Ok(ExistanteDto {
        id: o.id.0,
        date: o.date.to_string(),
        libelle: tiers.unwrap_or_else(|| o.memo.clone()),
        montant: o.montant.formater_nombre(devise),
    })
}

pub fn analyser_dans(
    f: &Fichier,
    compte: CompteId,
    chemin: &str,
    options: &OptionsImportForm,
) -> Resultat<AnalyseDto> {
    let (nom, octets) = lire(chemin)?;
    let releve = lire_releve(&nom, &octets, &options.vers_options()).map_err(msg)?;
    let devise = f.obtenir_compte(compte).map_err(msg)?.devise;
    let analyse = f
        .analyser_import(compte, &octets, releve.lignes)
        .map_err(msg)?;
    let mut lignes = Vec::new();
    for (index, l) in analyse.lignes.iter().enumerate() {
        let existante = match l.operation_existante {
            Some(id) => Some(existante(
                f,
                &f.obtenir_operation(id).map_err(msg)?,
                devise,
            )?),
            None => None,
        };
        lignes.push(LigneImportDto {
            index,
            date: l.ligne.date.to_string(),
            libelle: l.ligne.libelle.clone(),
            montant: l.ligne.montant.formater_nombre(devise),
            centimes: l.ligne.montant.en_centimes(),
            groupe: l.groupe,
            existante,
            confiance: l.confiance,
            categorie_id: l.categorie.map(|c| c.0),
            origine_categorie: l.origine_categorie,
            tiers: l.tiers.clone(),
            echeance: l
                .echeance
                .as_ref()
                .map(|e| format!("{} prévue le {}", e.libelle, e.date)),
        });
    }
    let operations = f.operations_du_compte(compte).map_err(msg)?;
    let solde_initial = match releve.solde_initial {
        Some(s) if operations.is_empty() => Some(SoldeInitialDto {
            date: s.date.to_string(),
            montant: s.montant.formater_nombre(devise),
        }),
        _ => None,
    };
    let mut non_liees = Vec::new();
    for o in operations {
        if o.id_bancaire.is_none() && !o.est_virement() {
            non_liees.push(existante(f, &o, devise)?);
        }
    }
    Ok(AnalyseDto {
        nom,
        format: etiquette(releve.format),
        empreinte: analyse.empreinte,
        avertissement_reimport: analyse.deja_importe.map(|a| {
            format!(
                "Ce fichier a déjà été importé le {} (« {} »).",
                a.date, a.fichier
            )
        }),
        lignes,
        non_liees,
        solde_initial,
    })
}

#[derive(Debug, Clone, Deserialize)]
pub struct DecisionDto {
    pub index: usize,
    /// `creer`, `fusionner` ou `ignorer`.
    pub action: String,
    pub operation: Option<i64>,
    /// Ligne à créer : catégorie choisie à l'écran (proposition de l'IA gardée ou corrigée).
    #[serde(default)]
    pub categorie_id: Option<i64>,
    /// Ligne à créer : tiers choisi à l'écran.
    #[serde(default)]
    pub tiers: Option<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ResumeDto {
    pub creees: u32,
    pub fusionnees: u32,
    pub ignorees: u32,
}

pub fn valider_dans(
    f: &mut Fichier,
    compte: CompteId,
    chemin: &str,
    options: &OptionsImportForm,
    decisions: &[DecisionDto],
    pointer: bool,
) -> Resultat<ResumeDto> {
    let (nom, octets) = lire(chemin)?;
    let releve = lire_releve(&nom, &octets, &options.vers_options()).map_err(msg)?;
    let libelles = f.libelles_categories().map_err(msg)?;
    let mut lignes: Vec<(LigneImportee, DecisionFinale)> = Vec::new();
    for (i, mut ligne) in releve.lignes.into_iter().enumerate() {
        let d = decisions
            .iter()
            .find(|d| d.index == i)
            .ok_or_else(|| format!("Aucune décision pour la ligne {}.", i + 1))?;
        let decision = match (d.action.as_str(), d.operation) {
            ("creer", _) => DecisionFinale::Creer,
            ("ignorer", _) => DecisionFinale::Ignorer,
            ("fusionner", Some(op)) => DecisionFinale::Fusionner {
                operation: OperationId(op),
            },
            _ => return Err(format!("Décision invalide pour la ligne {}.", i + 1)),
        };
        // Choix fait à l'écran : il passe avant les règles, comme une catégorie du fichier.
        if decision == DecisionFinale::Creer {
            if let (Some(id), true) = (d.categorie_id, ligne.ventilation.is_empty()) {
                let chemin = libelles
                    .get(&id)
                    .ok_or_else(|| format!("Catégorie introuvable pour la ligne {}.", i + 1))?;
                ligne.categorie = Some(chemin.clone());
            }
            if let Some(t) = d.tiers.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                ligne.tiers = Some(t.to_owned());
            }
        }
        lignes.push((ligne, decision));
    }
    if let (true, Some(s)) = (options.appliquer_solde_initial, releve.solde_initial) {
        let mut c = f.obtenir_compte(compte).map_err(msg)?;
        if f.operations_du_compte(compte).map_err(msg)?.is_empty() {
            c.solde_ouverture = s.montant;
            c.date_ouverture = s.date;
            f.modifier_compte(&c).map_err(msg)?;
        }
    }
    let infos = InfosFichier {
        nom,
        empreinte: pointo_store::pieces::empreinte(&octets),
        format: etiquette(releve.format).to_owned(),
        profil: options.profil.as_ref().map(|p| p.nom.clone()),
    };
    let format = releve.format;
    let r = f
        .valider_import(
            compte,
            &infos,
            lignes,
            pointer,
            pointo_core::date::aujourd_hui(),
        )
        .map_err(msg)?;
    if format == Format::Ofx {
        memoriser_solde_ofx(f, compte, &octets, options.compte_ofx.as_deref());
    }
    Ok(ResumeDto {
        creees: r.creees,
        fusionnees: r.fusionnees,
        ignorees: r.ignorees,
    })
}

#[tauri::command(async)]
pub fn apercu_fichier(
    etat: tauri::State<'_, Etat>,
    chemin: String,
    separateur: Option<u8>,
) -> Resultat<ApercuDto> {
    etat.avec(|s| apercu_dans(s.fichier()?, &chemin, separateur))
}

#[tauri::command(async)]
pub fn analyser_import(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    chemin: String,
    options: OptionsImportForm,
) -> Resultat<AnalyseDto> {
    etat.avec(|s| analyser_dans(s.fichier()?, CompteId(compte_id), &chemin, &options))
}

/// Solde final du relevé OFX (`LEDGERBAL`) : gardé pour pré-remplir le prochain
/// rapprochement de ce compte. Sans incidence sur l'import s'il manque ou ne se lit pas.
fn memoriser_solde_ofx(f: &mut Fichier, compte: CompteId, octets: &[u8], compte_ofx: Option<&str>) {
    let Ok(comptes) = lire_comptes(octets) else {
        return;
    };
    let choisi = match compte_ofx {
        Some(id) => comptes.iter().find(|c| c.id == id),
        None if comptes.len() == 1 => comptes.first(),
        None => None,
    };
    let Some(c) = choisi else { return };
    let Ok(infos) = f.obtenir_compte(compte) else {
        return;
    };
    if let (Some(solde), Some(date), true) =
        (c.solde, c.date_solde.or(c.fin), c.devise == infos.devise)
    {
        let _ =
            f.memoriser_solde_releve(compte, pointo_store::releves::SoldeReleve { date, solde });
    }
}

#[tauri::command(async)]
pub fn valider_import(
    etat: tauri::State<'_, Etat>,
    compte_id: i64,
    chemin: String,
    options: OptionsImportForm,
    decisions: Vec<DecisionDto>,
    pointer: bool,
) -> Resultat<ResumeDto> {
    etat.avec(|s| {
        valider_dans(
            s.fichier_mut()?,
            CompteId(compte_id),
            &chemin,
            &options,
            &decisions,
            pointer,
        )
    })
}

#[tauri::command(async)]
pub fn enregistrer_profil_import(etat: tauri::State<'_, Etat>, profil: ProfilCsv) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.enregistrer_profil(&profil).map_err(msg))
}

#[tauri::command(async)]
pub fn supprimer_profil_import(etat: tauri::State<'_, Etat>, nom: String) -> Resultat<()> {
    etat.avec(|s| s.fichier_mut()?.supprimer_profil(&nom).map_err(msg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::{Compte, Devise, Montant, TypeCompte};

    fn fichier_avec_compte() -> (Fichier, CompteId) {
        let mut f = Fichier::en_memoire().unwrap();
        let c = f
            .creer_compte(&Compte::nouveau(
                CompteId(0),
                "Courant",
                TypeCompte::CompteCourant,
                Devise::EUR,
                Montant::ZERO,
                pointo_core::date::nouvelle(2026, 1, 1).unwrap(),
            ))
            .unwrap();
        (f, c)
    }

    const CSV: &str = "Date;Date de valeur;Débit;Crédit;Libellé;Solde\n\
                       27/11/2026;27/11/2026;-19,99;;CB CARREF MKT;0\n\
                       28/11/2026;28/11/2026;;2 500,00;VIR SALAIRE;0\n";

    #[test]
    fn le_solde_du_releve_ofx_preremplit_le_rapprochement() {
        let chemin = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/pointo-import/tests/donnees/cm_compte.ofx"
        );
        let (mut f, c) = fichier_avec_compte();
        let options = OptionsImportForm::default();
        let analyse = analyser_dans(&f, c, chemin, &options).unwrap();
        let decisions: Vec<DecisionDto> = (0..analyse.lignes.len())
            .map(|index| DecisionDto {
                index,
                action: "creer".into(),
                operation: None,
                categorie_id: None,
                tiers: None,
            })
            .collect();
        valider_dans(&mut f, c, chemin, &options, &decisions, false).unwrap();
        let r = f.dernier_solde_releve(c).unwrap().unwrap();
        assert_eq!(r.solde, pointo_core::Montant::centimes(470_009));
        assert_eq!(r.date.to_string(), "2025-05-28");
        let vue = crate::rapprochement::construire_vue(&f, c).unwrap();
        let p = vue.releve_propose.unwrap();
        assert_eq!(
            (p.date.as_str(), p.solde.as_str()),
            ("2025-05-28", "4\u{202f}700,09")
        );
    }

    #[test]
    fn de_l_apercu_a_la_validation_puis_annulation() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("cm.csv");
        std::fs::write(&chemin, CSV.as_bytes()).unwrap();
        let chemin = chemin.to_str().unwrap();
        let (mut f, c) = fichier_avec_compte();

        let apercu = apercu_dans(&f, chemin, None).unwrap();
        assert_eq!((apercu.format, apercu.besoin_profil), ("CSV", true));
        let profil = apercu.profil_devine.unwrap();
        let options = OptionsImportForm {
            profil: Some(profil),
            ..Default::default()
        };

        let analyse = analyser_dans(&f, c, chemin, &options).unwrap();
        assert_eq!(analyse.lignes.len(), 2);
        assert!(analyse.lignes.iter().all(|l| l.groupe == Groupe::Nouvelle));
        assert!(analyse.avertissement_reimport.is_none());

        let decisions: Vec<DecisionDto> = (0..2)
            .map(|index| DecisionDto {
                index,
                action: "creer".into(),
                operation: None,
                categorie_id: None,
                tiers: None,
            })
            .collect();
        let r = valider_dans(&mut f, c, chemin, &options, &decisions, false).unwrap();
        assert_eq!(
            r,
            ResumeDto {
                creees: 2,
                fusionnees: 0,
                ignorees: 0
            }
        );

        let analyse = analyser_dans(&f, c, chemin, &options).unwrap();
        assert!(analyse.avertissement_reimport.is_some());
        assert!(analyse.lignes.iter().all(|l| l.groupe == Groupe::Ignoree));

        assert!(f.annuler().unwrap());
        assert!(f.operations_du_compte(c).unwrap().is_empty());
    }

    #[test]
    fn solde_initial_de_money_propose_puis_applique() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("money.qif");
        std::fs::write(
            &chemin,
            "!Type:Bank\r\nD04/01'2024\r\nT12.50\r\nCX\r\nPSolde initial\r\nL[Courant]\r\n^\r\n\
             D05/01'2024\r\nT-3.20\r\nPBoulangerie\r\n^\r\n",
        )
        .unwrap();
        let chemin = chemin.to_str().unwrap();
        let (mut f, c) = fichier_avec_compte();
        let mut options = OptionsImportForm::default();

        let analyse = analyser_dans(&f, c, chemin, &options).unwrap();
        assert_eq!(analyse.lignes.len(), 1);
        let s = analyse.solde_initial.unwrap();
        assert_eq!(
            (s.date.as_str(), s.montant.as_str()),
            ("2024-01-04", "12,50")
        );

        options.appliquer_solde_initial = true;
        let decisions = [DecisionDto {
            index: 0,
            action: "creer".into(),
            operation: None,
            categorie_id: None,
            tiers: None,
        }];
        valider_dans(&mut f, c, chemin, &options, &decisions, false).unwrap();
        let compte = f.obtenir_compte(c).unwrap();
        assert_eq!(compte.solde_ouverture, Montant::centimes(1250));
        assert_eq!(compte.date_ouverture.to_string(), "2024-01-04");
        // Le compte n'est plus vide : le solde initial n'est plus proposé.
        assert!(analyser_dans(&f, c, chemin, &options)
            .unwrap()
            .solde_initial
            .is_none());
    }

    #[test]
    fn categorie_et_tiers_choisis_a_l_ecran_appliques() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("cm.csv");
        std::fs::write(&chemin, CSV.as_bytes()).unwrap();
        let chemin = chemin.to_str().unwrap();
        let (mut f, c) = fichier_avec_compte();
        let options = OptionsImportForm {
            profil: apercu_dans(&f, chemin, None).unwrap().profil_devine,
            ..Default::default()
        };
        let courses = f
            .categorie_par_chemin("Alimentation")
            .unwrap()
            .expect("catégorie par défaut");
        let decisions = [
            DecisionDto {
                index: 0,
                action: "creer".into(),
                operation: None,
                categorie_id: Some(courses.0),
                tiers: Some(" Carrefour Market ".into()),
            },
            DecisionDto {
                index: 1,
                action: "creer".into(),
                operation: None,
                categorie_id: None,
                tiers: None,
            },
        ];
        valider_dans(&mut f, c, chemin, &options, &decisions, false).unwrap();
        let ops = f.operations_du_compte(c).unwrap();
        let carrefour = ops
            .iter()
            .find(|o| o.libelle_bancaire.as_deref() == Some("CB CARREF MKT"))
            .unwrap();
        assert_eq!(carrefour.categorie_id, Some(courses));
        let tiers = f.lister_tiers().unwrap();
        let nom = tiers
            .iter()
            .find(|t| Some(t.id) == carrefour.tiers_id)
            .map(|t| t.nom.as_str());
        assert_eq!(nom, Some("Carrefour Market"));
        // L'import sert ensuite d'exemple à l'IA.
        let exemples = f.exemples_classement(10).unwrap();
        assert_eq!(exemples[0].0, "CB CARREF MKT");
        assert_eq!(exemples[0].1.as_deref(), Some("Carrefour Market"));
        // Catégorie inconnue : refus clair.
        let (mut f2, c2) = fichier_avec_compte();
        let mauvaises = [
            DecisionDto {
                categorie_id: Some(999_999),
                ..decisions[0].clone()
            },
            decisions[1].clone(),
        ];
        let erreur = valider_dans(&mut f2, c2, chemin, &options, &mauvaises, false).unwrap_err();
        assert!(erreur.contains("Catégorie introuvable"), "{erreur}");
    }

    #[test]
    fn fichier_money_reconnu_avec_un_message_clair() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Mes comptes.mny");
        let mut octets = vec![0u8; 4096 * 3];
        octets[..4].copy_from_slice(&[0, 1, 0, 0]);
        octets[4..20].copy_from_slice(b"MSISAM Database\0");
        octets[0x14] = 1;
        std::fs::write(&chemin, &octets).unwrap();
        let (f, _) = fichier_avec_compte();
        let erreur = apercu_dans(&f, chemin.to_str().unwrap(), None).unwrap_err();
        assert!(erreur.contains("Microsoft Money"), "{erreur}");
        assert!(
            erreur.contains("3 pages") && erreur.contains("Reprendre un fichier Money"),
            "{erreur}"
        );
    }

    #[test]
    fn csv_sans_profil_refuse_avec_un_message_clair() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("cm.csv");
        std::fs::write(&chemin, CSV.as_bytes()).unwrap();
        let (f, c) = fichier_avec_compte();
        let erreur = analyser_dans(
            &f,
            c,
            chemin.to_str().unwrap(),
            &OptionsImportForm::default(),
        )
        .unwrap_err();
        assert!(erreur.contains("profil d'import"));
    }
}

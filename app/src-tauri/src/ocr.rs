//! Module de lecture locale des tickets (facultatif) : téléchargement depuis les Paramètres,
//! avec reprise et vérification d'empreinte, activation par un interrupteur, suppression.
//! Une fois activé, il lit les tickets sur le PC : la photo ne quitte jamais l'ordinateur.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pointo_ocr::commerce::Genre;
use pointo_ocr::module::{self, EtatModule, FichierModule, ReglagesOcr};
use pointo_ocr::moteur::Moteur;
use pointo_ocr::ErreurOcr;
use pointo_store::Fichier;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::session::Resultat;

/// Essais par fichier quand la connexion coupe (attente doublée à chaque fois).
const ESSAIS: u32 = 4;
const PREMIERE_ATTENTE: Duration = Duration::from_secs(2);
/// Intervalle minimal entre deux avancements envoyés à l'écran.
const PAS_PROGRESSION: u64 = 256 * 1024;

pub struct EtatOcr {
    donnees: Option<PathBuf>,
    moteur: Mutex<Option<Arc<Moteur>>>,
    en_cours: AtomicBool,
    annuler: AtomicBool,
}

impl EtatOcr {
    pub fn nouveau(donnees: Option<PathBuf>) -> Self {
        if let Some(d) = &donnees {
            module::nettoyer(&module::dossier(d));
        }
        EtatOcr {
            donnees,
            moteur: Mutex::new(None),
            en_cours: AtomicBool::new(false),
            annuler: AtomicBool::new(false),
        }
    }

    fn dossier(&self) -> Resultat<PathBuf> {
        self.donnees
            .as_deref()
            .map(module::dossier)
            .ok_or_else(|| "dossier de données introuvable".into())
    }

    fn reglages_chemin(&self) -> Option<PathBuf> {
        self.donnees.as_ref().map(|d| d.join("ocr.json"))
    }

    fn reglages(&self) -> ReglagesOcr {
        self.reglages_chemin()
            .map(|c| module::lire_reglages(&c))
            .unwrap_or_default()
    }

    fn etat_module(&self) -> EtatModule {
        self.dossier()
            .map(|d| module::etat(&d))
            .unwrap_or(EtatModule::Absent)
    }

    /// Le module est installé et activé : c'est lui qui lit les tickets.
    pub fn actif(&self) -> bool {
        self.reglages().actif && self.etat_module() == EtatModule::Installe
    }

    fn vue(&self) -> VueOcr {
        VueOcr {
            module: self.etat_module(),
            actif: self.actif(),
            taille: module::taille_totale(),
            en_cours: self.en_cours.load(Ordering::SeqCst),
        }
    }

    /// Moteur chargé une fois pour toutes (environ une demi-seconde), après vérification.
    fn moteur(&self) -> Resultat<Arc<Moteur>> {
        let mut garde = self.moteur.lock().map_err(|_| "moteur bloqué".to_owned())?;
        if let Some(m) = garde.as_ref() {
            return Ok(Arc::clone(m));
        }
        let dossier = self.dossier()?;
        module::verifier(&dossier).map_err(texte)?;
        let m = Arc::new(
            Moteur::charger(&dossier, &dossier.join(module::BIBLIOTHEQUE)).map_err(texte)?,
        );
        *garde = Some(Arc::clone(&m));
        Ok(m)
    }
}

fn texte(e: ErreurOcr) -> String {
    let t = e.to_string();
    let mut c = t.chars();
    c.next()
        .map(|p| p.to_uppercase().chain(c).collect())
        .unwrap_or(t)
}

#[derive(Serialize)]
pub struct VueOcr {
    module: EtatModule,
    actif: bool,
    /// Taille à télécharger, en octets.
    taille: u64,
    en_cours: bool,
}

#[derive(Clone, Serialize)]
struct Progression {
    recus: u64,
    total: u64,
}

#[tauri::command]
pub fn etat_module_ocr(etat: tauri::State<'_, EtatOcr>) -> VueOcr {
    etat.vue()
}

fn client() -> Resultat<reqwest::Client> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .user_agent(concat!("Pointo/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())
}

/// Ce qui peut arrêter le téléchargement d'un fichier.
enum Echec {
    /// Coupure ou serveur indisponible : on réessaie en reprenant où l'on en était.
    Reseau(String),
    /// Fichier reçu mais abîmé : on le reprend du début, une fois.
    Abime(String),
    /// Erreur définitive (disque plein, annulation…).
    Arret(String),
}

/// Télécharge un fichier dans `<nom>.part` en reprenant ce qui est déjà là, le vérifie, puis
/// le met à sa place. `avance` reçoit le nombre d'octets ajoutés.
async fn telecharger_fichier(
    client: &reqwest::Client,
    f: &FichierModule,
    dossier: &Path,
    annuler: &AtomicBool,
    avance: &mut impl FnMut(i64),
) -> Result<(), Echec> {
    let final_ = dossier.join(f.nom);
    let partiel = dossier.join(format!("{}{}", f.nom, module::SUFFIXE_PARTIEL));
    let mut deja = std::fs::metadata(&partiel).map(|m| m.len()).unwrap_or(0);
    if deja > f.taille {
        let _ = std::fs::remove_file(&partiel);
        deja = 0;
    }
    if deja < f.taille {
        let mut requete = client.get(f.adresse());
        if deja > 0 {
            requete = requete.header(reqwest::header::RANGE, format!("bytes={deja}-"));
        }
        let mut reponse = requete
            .send()
            .await
            .map_err(|e| Echec::Reseau(e.to_string()))?;
        let statut = reponse.status().as_u16();
        let reprise = match statut {
            206 => true,
            // Le serveur renvoie tout le fichier : on repart de zéro.
            200 => false,
            s if s >= 500 || s == 429 => {
                return Err(Echec::Reseau(format!("serveur indisponible ({s})")))
            }
            s => return Err(Echec::Arret(format!("fichier introuvable ({s})"))),
        };
        if !reprise && deja > 0 {
            avance(-(deja as i64));
            deja = 0;
        }
        let mut sortie = std::fs::OpenOptions::new()
            .create(true)
            .append(reprise)
            .write(true)
            .truncate(!reprise)
            .open(&partiel)
            .map_err(|e| Echec::Arret(e.to_string()))?;
        while let Some(morceau) = reponse
            .chunk()
            .await
            .map_err(|e| Echec::Reseau(e.to_string()))?
        {
            if annuler.load(Ordering::SeqCst) {
                return Err(Echec::Arret("Téléchargement interrompu.".into()));
            }
            deja += morceau.len() as u64;
            if deja > f.taille {
                return Err(Echec::Abime(format!("{} est plus gros que prévu", f.nom)));
            }
            sortie
                .write_all(&morceau)
                .map_err(|e| Echec::Arret(e.to_string()))?;
            avance(morceau.len() as i64);
        }
        sortie.flush().map_err(|e| Echec::Arret(e.to_string()))?;
        if deja < f.taille {
            return Err(Echec::Reseau("connexion coupée".into()));
        }
    }
    let chemin = partiel.clone();
    let attendu = *f;
    let verification =
        tauri::async_runtime::spawn_blocking(move || module::verifier_fichier(&chemin, &attendu))
            .await
            .map_err(|e| Echec::Arret(e.to_string()))?;
    if let Err(e) = verification {
        let _ = std::fs::remove_file(&partiel);
        return Err(Echec::Abime(e.to_string()));
    }
    std::fs::rename(&partiel, &final_).map_err(|e| Echec::Arret(e.to_string()))
}

async fn telecharger_tout(app: &AppHandle, etat: &EtatOcr) -> Resultat<()> {
    let dossier = etat.dossier()?;
    // Une suppression restée en attente : on repart d'un dossier propre.
    module::nettoyer(&dossier);
    std::fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let client = client()?;
    let total = module::taille_totale();
    let mut recus: u64 = module::FICHIERS
        .iter()
        .map(|f| module::octets_presents(&dossier, f))
        .sum();
    let mut dernier_envoi = 0u64;
    let _ = app.emit("module-ocr-progression", Progression { recus, total });
    for f in module::FICHIERS {
        // Déjà là et intact : rien à faire.
        let complet = dossier.join(f.nom);
        if complet.is_file() && module::verifier_fichier(&complet, f).is_ok() {
            continue;
        }
        let _ = std::fs::remove_file(&complet);
        let mut attente = PREMIERE_ATTENTE;
        let mut deja_abime = false;
        let mut essai = 1;
        loop {
            let mut avance = |n: i64| {
                recus = recus.saturating_add_signed(n);
                if recus.abs_diff(dernier_envoi) >= PAS_PROGRESSION || recus >= total {
                    dernier_envoi = recus;
                    let _ = app.emit("module-ocr-progression", Progression { recus, total });
                }
            };
            match telecharger_fichier(&client, f, &dossier, &etat.annuler, &mut avance).await {
                Ok(()) => break,
                Err(Echec::Arret(e)) => return Err(e),
                Err(Echec::Abime(e)) if deja_abime => {
                    return Err(format!(
                        "Le fichier reçu est abîmé ({e}). Réessayez plus tard."
                    ))
                }
                Err(Echec::Abime(_)) => {
                    deja_abime = true;
                    recus = module::FICHIERS
                        .iter()
                        .map(|f| module::octets_presents(&dossier, f))
                        .sum();
                }
                Err(Echec::Reseau(e)) if essai >= ESSAIS => {
                    return Err(format!(
                        "Le téléchargement n'a pas abouti ({e}). Vérifiez la connexion à Internet ; \
                         en cliquant de nouveau sur « Télécharger », il reprendra où il s'est arrêté."
                    ))
                }
                Err(Echec::Reseau(_)) => {
                    tokio_sleep(attente).await;
                    attente *= 2;
                    essai += 1;
                }
            }
        }
    }
    let _ = app.emit(
        "module-ocr-progression",
        Progression {
            recus: total,
            total,
        },
    );
    Ok(())
}

async fn tokio_sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

/// Télécharge le module (bouton « Télécharger » des Paramètres). L'avancement arrive par
/// l'évènement `module-ocr-progression`.
#[tauri::command]
pub async fn telecharger_module_ocr(
    app: AppHandle,
    etat: tauri::State<'_, EtatOcr>,
) -> Resultat<VueOcr> {
    if etat.en_cours.swap(true, Ordering::SeqCst) {
        return Err("Le téléchargement est déjà en cours.".into());
    }
    etat.annuler.store(false, Ordering::SeqCst);
    let resultat = telecharger_tout(&app, &etat).await;
    etat.en_cours.store(false, Ordering::SeqCst);
    resultat.map(|()| etat.vue())
}

#[tauri::command]
pub fn annuler_module_ocr(etat: tauri::State<'_, EtatOcr>) {
    etat.annuler.store(true, Ordering::SeqCst);
}

/// Interrupteur « Lire les tickets avec le module local ». À l'activation, le module est
/// vérifié et le moteur démarré, pour signaler tout de suite un problème.
#[tauri::command]
pub async fn activer_module_ocr(etat: tauri::State<'_, EtatOcr>, actif: bool) -> Resultat<VueOcr> {
    let chemin = etat
        .reglages_chemin()
        .ok_or("dossier de données introuvable")?;
    if actif {
        if etat.etat_module() != EtatModule::Installe {
            return Err("Téléchargez d'abord le module.".into());
        }
        // Vérifie les fichiers et démarre le moteur (moins d'une seconde), hors de la fenêtre.
        etat.moteur()?;
    }
    module::ecrire_reglages(&chemin, ReglagesOcr { actif }).map_err(|e| e.to_string())?;
    Ok(etat.vue())
}

/// Supprime le module du PC. Si le moteur a servi depuis le lancement, Windows garde sa
/// bibliothèque ouverte : elle est effacée au prochain démarrage.
#[tauri::command]
pub fn supprimer_module_ocr(etat: tauri::State<'_, EtatOcr>) -> Resultat<VueOcr> {
    if etat.en_cours.load(Ordering::SeqCst) {
        return Err("Attendez la fin du téléchargement, ou interrompez-le.".into());
    }
    if let Some(c) = etat.reglages_chemin() {
        module::ecrire_reglages(&c, ReglagesOcr { actif: false }).map_err(|e| e.to_string())?;
    }
    if let Ok(mut m) = etat.moteur.lock() {
        *m = None;
    }
    module::supprimer(&etat.dossier()?).map_err(|e| e.to_string())?;
    Ok(etat.vue())
}

/// Noms déjà connus du fichier : tiers, et commerçants des tickets déjà corrigés.
fn noms_connus(f: &Fichier) -> Vec<String> {
    let mut noms: Vec<String> = f
        .lister_tiers()
        .unwrap_or_default()
        .into_iter()
        .map(|t| t.nom)
        .collect();
    noms.extend(
        crate::ticket::exemples_dans(f, 50)
            .into_iter()
            .filter_map(|t| t.commercant),
    );
    noms.sort();
    noms.dedup();
    noms
}

/// Catégorie choisie la dernière fois qu'un ticket de ce commerçant a été corrigé (celle des
/// articles qui pèsent le plus).
fn categorie_des_corrections(f: &Fichier, commercant: &str) -> Option<i64> {
    let cle = |s: &str| s.trim().to_lowercase();
    let exemple = crate::ticket::exemples_dans(f, 50)
        .into_iter()
        .find(|t| t.commercant.as_deref().map(cle) == Some(cle(commercant)))?;
    let mut totaux: Vec<(String, i64)> = Vec::new();
    for a in &exemple.articles {
        if let Some(c) = &a.categorie_proposee {
            match totaux.iter_mut().find(|(n, _)| n == c) {
                Some((_, t)) => *t += a.prix.en_centimes(),
                None => totaux.push((c.clone(), a.prix.en_centimes())),
            }
        }
    }
    totaux.sort_by_key(|(_, t)| -t);
    totaux
        .iter()
        .find_map(|(n, _)| f.categorie_par_chemin(n).ok().flatten())
        .map(|c| c.0)
}

/// Catégorie du fichier qui correspond au genre de commerce : la sous-catégorie (ou catégorie)
/// dont le nom est le premier de la liste du genre (« Carburant », sinon « Essence »…).
pub fn categorie_du_genre(f: &Fichier, genre: Genre) -> Option<i64> {
    let cle = |s: &str| pointo_ocr::extraction::normaliser(s.trim());
    let categories = f.lister_categories().ok()?;
    genre.categories().iter().find_map(|nom| {
        let nom = cle(nom);
        // Une sous-catégorie d'abord (« Alimentation : Supermarché »), puis une catégorie.
        categories
            .iter()
            .filter(|c| cle(&c.nom) == nom)
            .min_by_key(|c| c.parent_id.is_none())
            .map(|c| c.id.0)
    })
}

/// Catégorie proposée sans IA, du plus sûr au plus large :
/// 1. vos règles (« si le libellé contient X »), sur le nom du commerçant puis sur chaque ligne ;
/// 2. la catégorie de la dernière opération chez ce tiers (ou sa catégorie par défaut) ;
/// 3. celle de votre dernière correction d'un ticket de ce commerçant ;
/// 4. le genre de commerce (enseigne, métier ou produits lus) : carburant, pharmacie…
pub fn categorie_dans(
    f: &Fichier,
    commercant: Option<&str>,
    lignes: &[String],
    genre: Option<Genre>,
) -> Option<i64> {
    let regle = |texte: &str| {
        f.appliquer_regles(texte, "")
            .ok()
            .flatten()
            .and_then(|a| a.categorie)
            .map(|c| c.0)
    };
    if let Some(c) = commercant.and_then(regle) {
        return Some(c);
    }
    if let Some(c) = lignes.iter().find_map(|l| regle(l)) {
        return Some(c);
    }
    if let Some(nom) = commercant {
        let cle = |s: &str| s.trim().to_lowercase();
        let suggestion = f
            .suggerer_tiers(nom)
            .unwrap_or_default()
            .into_iter()
            .find(|s| cle(&s.tiers.nom) == cle(nom));
        if let Some(c) = suggestion.and_then(|s| s.derniere_categorie) {
            return Some(c.0);
        }
        if let Some(c) = categorie_des_corrections(f, nom) {
            return Some(c);
        }
    }
    genre.and_then(|g| categorie_du_genre(f, g))
}

/// Lecture par le module local, si l'utilisateur l'a activé. `None` : module inactif.
pub async fn lire_si_actif(
    etat: &EtatOcr,
    comptes: &crate::session::Etat,
    octets: Vec<u8>,
) -> Resultat<Option<crate::ia::LectureTicketDto>> {
    if !etat.actif() {
        return Ok(None);
    }
    let moteur = etat.moteur()?;
    let aujourd_hui = pointo_core::date::aujourd_hui();
    let debut = std::time::Instant::now();
    let lecture =
        tauri::async_runtime::spawn_blocking(move || moteur.lire_ticket(&octets, aujourd_hui))
            .await
            .map_err(|e| e.to_string())?
            .map_err(texte)?;
    let mut ticket = lecture.ticket;
    // Noms et catégories déjà appris par Pointo (fichier ouvert seulement).
    let categorie = comptes
        .avec(|s| {
            let f = s.fichier()?;
            let connus = noms_connus(f);
            if let Some(n) = pointo_ocr::extraction::nom_connu(
                ticket.commercant.as_deref(),
                &lecture.lignes,
                &connus,
            ) {
                ticket.commercant = Some(n);
                for c in &mut ticket.confiance {
                    if c.0 == "commercant" {
                        c.1 = 90;
                    }
                }
            }
            Ok(categorie_dans(
                f,
                ticket.commercant.as_deref(),
                &lecture.lignes,
                lecture.genre,
            ))
        })
        .unwrap_or(None);
    let mut dto = crate::ia::vers_dto(&ticket, aujourd_hui);
    dto.categorie_id = categorie;
    dto.source = "local";
    dto.texte = lecture.lignes;
    dto.duree_ms = u64::try_from(debut.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(Some(dto))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pointo_core::regle::{ChampRegle, OperateurRegle, Regle};
    use pointo_core::{CategorieId, RegleId};

    fn categorie(f: &Fichier, chemin: &str) -> i64 {
        f.categorie_par_chemin(chemin).unwrap().unwrap().0
    }

    #[test]
    fn categorie_par_regle_puis_par_tiers_puis_par_genre() {
        let mut f = Fichier::en_memoire().unwrap();
        let courses = categorie(&f, "Alimentation:Supermarché");
        let boulangerie = categorie(&f, "Alimentation:Boulangerie");
        let carburant = categorie(&f, "Transport:Carburant");
        f.creer_regle(&Regle {
            id: RegleId(0),
            champ: ChampRegle::Libelle,
            operateur: OperateurRegle::Contient,
            valeur: "lidl".into(),
            categorie: Some(CategorieId(courses)),
            tiers: None,
            priorite: 10,
        })
        .unwrap();
        // Règle sur le nom, ou sur une ligne du ticket (site web en pied).
        assert_eq!(categorie_dans(&f, Some("Lidl"), &[], None), Some(courses));
        let lignes = vec!["TOTAL 3,00".to_owned(), "www.lidl.fr".into()];
        assert_eq!(
            categorie_dans(&f, Some("Inconnu"), &lignes, None),
            Some(courses)
        );
        // Catégorie du tiers.
        let t = f.tiers_ou_creer("Boulangerie Ange").unwrap();
        f.definir_categorie_du_tiers(t, Some(CategorieId(boulangerie)))
            .unwrap();
        assert_eq!(
            categorie_dans(&f, Some("boulangerie ange"), &[], None),
            Some(boulangerie)
        );
        // Commerçant inconnu : le genre de commerce décide.
        assert_eq!(
            categorie_dans(&f, Some("Station du Pont"), &[], Some(Genre::Carburant)),
            Some(carburant)
        );
        assert_eq!(categorie_dans(&f, Some("Inconnu"), &[], None), None);
    }

    #[test]
    fn genre_vers_categorie_du_fichier() {
        let f = Fichier::en_memoire().unwrap();
        assert_eq!(
            categorie_du_genre(&f, Genre::Pharmacie),
            Some(categorie(&f, "Santé:Pharmacie"))
        );
        assert_eq!(
            categorie_du_genre(&f, Genre::Restaurant),
            Some(categorie(&f, "Alimentation:Restaurant"))
        );
        // Pas de « Vêtements » dans les catégories par défaut.
        assert_eq!(categorie_du_genre(&f, Genre::Habillement), None);
    }

    #[test]
    fn module_absent_donc_inactif() {
        let d = tempfile::tempdir().unwrap();
        let etat = EtatOcr::nouveau(Some(d.path().to_path_buf()));
        module::ecrire_reglages(&d.path().join("ocr.json"), ReglagesOcr { actif: true }).unwrap();
        // Activé dans les réglages, mais fichiers absents : les tickets passent par l'IA.
        assert!(!etat.actif());
        assert_eq!(etat.vue().module, EtatModule::Absent);
    }
}

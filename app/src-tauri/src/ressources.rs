//! Ressources du PC : Pointo adapte sa consommation à la machine. Sur un PC bien doté, il garde
//! l'agent ACP et le moteur des tickets prêts plus longtemps (réponses plus rapides) ; sur un
//! PC modeste, il les arrête vite, calcule avec moins de fils et allège l'affichage. Et quel
//! que soit le PC, quand la mémoire libre devient rare (un autre programme en a besoin), il
//! rend tout ce qui peut l'être, tout de suite.
//!
//! Profil choisi dans Paramètres › Mémoire et processeur : « Automatique » (par défaut, d'après
//! la mémoire et le nombre de cœurs), ou forcé.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Comment Pointo use des ressources du PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profil {
    /// PC modeste (8 Go ou moins, 2 cœurs) : le moins de mémoire possible.
    Econome,
    /// PC courant : outils arrêtés après quelques minutes.
    Equilibre,
    /// PC bien doté (24 Go et plus) : outils gardés prêts pour répondre plus vite.
    Confortable,
}

/// Réglage de l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Choix {
    #[default]
    Automatique,
    Econome,
    Equilibre,
    Confortable,
}

/// Mémoire et processeur du PC, lus au moment de la mesure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Machine {
    pub ram_totale_mo: u64,
    pub ram_libre_mo: u64,
    pub coeurs: u32,
}

/// Seuils du profil automatique, en Mo de mémoire totale. Un PC « 8 Go » en annonce un peu
/// moins (mémoire réservée à la carte graphique) : la marge le range bien en économe.
const ECONOME_JUSQUA_MO: u64 = 10 * 1024;
const CONFORTABLE_DES_MO: u64 = 24 * 1024;

/// Profil choisi automatiquement pour `m`.
pub fn profil_auto(m: &Machine) -> Profil {
    if m.ram_totale_mo <= ECONOME_JUSQUA_MO || m.coeurs <= 2 {
        Profil::Econome
    } else if m.ram_totale_mo < CONFORTABLE_DES_MO {
        Profil::Equilibre
    } else {
        Profil::Confortable
    }
}

/// Profil réglé : forcé, ou automatique d'après la machine (équilibré si elle est inconnue).
pub fn profil_regle(choix: Choix, m: Option<&Machine>) -> Profil {
    match choix {
        Choix::Econome => Profil::Econome,
        Choix::Equilibre => Profil::Equilibre,
        Choix::Confortable => Profil::Confortable,
        Choix::Automatique => m.map_or(Profil::Equilibre, profil_auto),
    }
}

/// Mémoire libre devenue rare : moins de 12 % de la mémoire totale, ou moins de 1 Go.
pub fn memoire_rare(m: &Machine) -> bool {
    m.ram_libre_mo < (m.ram_totale_mo * 12 / 100).max(1024)
}

/// Fin de la pénurie, avec une marge pour ne pas osciller : 20 % libres, et 1,5 Go au moins.
pub fn memoire_revenue(m: &Machine) -> bool {
    m.ram_libre_mo >= (m.ram_totale_mo * 20 / 100).max(1536)
}

/// Ce que chaque profil autorise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limites {
    /// L'agent ACP inutilisé est arrêté après ce délai.
    pub agent_inactif: Duration,
    /// Le moteur des tickets inutilisé quitte la mémoire après ce délai.
    pub ocr_inactif: Duration,
    /// Fils de calcul du moteur des tickets, au plus.
    pub fils_ocr: usize,
    /// Fenêtre réduite : agent, moteur et cache du fichier rendus, affichage prié de réduire.
    pub liberer_si_reduite: bool,
    /// Affichage allégé (animations et flous coupés) pour soulager le processeur graphique.
    pub affichage_leger: bool,
}

pub fn limites(p: Profil) -> Limites {
    match p {
        Profil::Econome => Limites {
            agent_inactif: Duration::from_secs(60),
            ocr_inactif: Duration::from_secs(60),
            fils_ocr: 2,
            liberer_si_reduite: true,
            affichage_leger: true,
        },
        Profil::Equilibre => Limites {
            agent_inactif: Duration::from_secs(3 * 60),
            ocr_inactif: crate::ocr::INACTIVITE_MOTEUR,
            fils_ocr: pointo_ocr::moteur::FILS_MAX,
            liberer_si_reduite: true,
            affichage_leger: false,
        },
        Profil::Confortable => Limites {
            agent_inactif: Duration::from_secs(20 * 60),
            ocr_inactif: Duration::from_secs(20 * 60),
            fils_ocr: pointo_ocr::moteur::FILS_MAX,
            liberer_si_reduite: false,
            affichage_leger: false,
        },
    }
}

// --- Lecture de la mémoire du PC ----------------------------------------------------------------

/// Mémoire totale et disponible du PC (ce que Windows peut donner sans rien retirer à
/// personne), et nombre de cœurs.
pub fn mesurer() -> Option<Machine> {
    let mut systeme = sysinfo::System::new();
    systeme.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
    let mo = |octets: u64| octets / (1024 * 1024);
    let totale = mo(systeme.total_memory());
    (totale > 0).then(|| Machine {
        ram_totale_mo: totale,
        ram_libre_mo: mo(systeme.available_memory()),
        coeurs: std::thread::available_parallelism()
            .map(|n| u32::try_from(n.get()).unwrap_or(u32::MAX))
            .unwrap_or(2),
    })
}

// --- État partagé -------------------------------------------------------------------------------

const ECONOME: u8 = 0;
const EQUILIBRE: u8 = 1;
const CONFORTABLE: u8 = 2;

fn code(p: Profil) -> u8 {
    match p {
        Profil::Econome => ECONOME,
        Profil::Equilibre => EQUILIBRE,
        Profil::Confortable => CONFORTABLE,
    }
}

fn de_code(c: u8) -> Profil {
    match c {
        ECONOME => Profil::Econome,
        CONFORTABLE => Profil::Confortable,
        _ => Profil::Equilibre,
    }
}

/// Réglage et situation actuelle, lus par les autres modules (délais, fils de calcul).
pub struct EtatRessources {
    chemin: Option<PathBuf>,
    choix: Mutex<Choix>,
    /// Profil réglé (sans tenir compte d'une pénurie passagère).
    regle: AtomicU8,
    /// Mémoire libre rare en ce moment : on se comporte en économe.
    penurie: AtomicBool,
    derniere: Mutex<Option<Machine>>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Fichier {
    #[serde(default)]
    choix: Choix,
}

fn lire_choix(chemin: Option<&Path>) -> Choix {
    chemin
        .and_then(|c| std::fs::read_to_string(c).ok())
        .and_then(|t| serde_json::from_str::<Fichier>(&t).ok())
        .map(|f| f.choix)
        .unwrap_or_default()
}

impl EtatRessources {
    pub fn nouveau(chemin: Option<PathBuf>) -> Self {
        let choix = lire_choix(chemin.as_deref());
        let machine = mesurer();
        Self {
            chemin,
            choix: Mutex::new(choix),
            regle: AtomicU8::new(code(profil_regle(choix, machine.as_ref()))),
            penurie: AtomicBool::new(machine.as_ref().is_some_and(memoire_rare)),
            derniere: Mutex::new(machine),
        }
    }

    pub fn choix(&self) -> Choix {
        self.choix.lock().map(|c| *c).unwrap_or_default()
    }

    pub fn penurie(&self) -> bool {
        self.penurie.load(Ordering::Relaxed)
    }

    /// Profil en vigueur : économe pendant une pénurie de mémoire, sinon le profil réglé.
    pub fn profil(&self) -> Profil {
        if self.penurie() {
            Profil::Econome
        } else {
            de_code(self.regle.load(Ordering::Relaxed))
        }
    }

    pub fn limites(&self) -> Limites {
        limites(self.profil())
    }

    /// Nouvelle mesure ; renvoie la machine et vrai si la pénurie commence.
    pub fn actualiser(&self) -> (Option<Machine>, bool) {
        let machine = mesurer();
        let mut debut = false;
        if let Some(m) = machine.as_ref() {
            let avant = self.penurie();
            let apres = if avant {
                !memoire_revenue(m)
            } else {
                memoire_rare(m)
            };
            self.penurie.store(apres, Ordering::Relaxed);
            debut = apres && !avant;
            self.regle
                .store(code(profil_regle(self.choix(), Some(m))), Ordering::Relaxed);
        }
        if let Ok(mut d) = self.derniere.lock() {
            if machine.is_some() {
                *d = machine;
            }
        }
        (machine, debut)
    }

    fn definir(&self, choix: Choix) -> Result<(), String> {
        if let Some(c) = &self.chemin {
            if let Some(d) = c.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            let texte =
                serde_json::to_string_pretty(&Fichier { choix }).map_err(|e| e.to_string())?;
            std::fs::write(c, texte).map_err(|e| e.to_string())?;
        }
        if let Ok(mut c) = self.choix.lock() {
            *c = choix;
        }
        self.actualiser();
        Ok(())
    }

    pub fn vue(&self) -> VueRessources {
        let machine = self.derniere.lock().ok().and_then(|d| *d);
        VueRessources {
            choix: self.choix(),
            profil: self.profil(),
            auto: machine.as_ref().map_or(Profil::Equilibre, profil_auto),
            penurie: self.penurie(),
            affichage_leger: self.limites().affichage_leger,
            machine,
        }
    }
}

/// Ce que l'écran affiche (Paramètres › Mémoire et processeur) et applique (affichage léger).
#[derive(Debug, Clone, Serialize)]
pub struct VueRessources {
    pub choix: Choix,
    /// Profil en vigueur.
    pub profil: Profil,
    /// Profil que choisirait « Automatique » sur ce PC.
    pub auto: Profil,
    pub penurie: bool,
    pub affichage_leger: bool,
    pub machine: Option<Machine>,
}

#[tauri::command]
pub fn etat_ressources(etat: tauri::State<'_, EtatRessources>) -> VueRessources {
    etat.actualiser();
    etat.vue()
}

#[tauri::command(async)]
pub fn regler_ressources(
    app: tauri::AppHandle,
    etat: tauri::State<'_, EtatRessources>,
    choix: Choix,
) -> Result<VueRessources, String> {
    etat.definir(choix)?;
    // Passé à un profil plus économe : ce qui dépasse ses délais part tout de suite.
    crate::memoire::appliquer_delais(&app);
    Ok(etat.vue())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(totale_go: u64, libre_go: u64, coeurs: u32) -> Machine {
        Machine {
            ram_totale_mo: totale_go * 1024,
            ram_libre_mo: libre_go * 1024,
            coeurs,
        }
    }

    #[test]
    fn profil_selon_la_memoire_et_les_coeurs() {
        // Un PC « 8 Go » en annonce environ 7,8.
        let huit = Machine {
            ram_totale_mo: 7_900,
            ram_libre_mo: 3_000,
            coeurs: 8,
        };
        assert_eq!(profil_auto(&huit), Profil::Econome);
        assert_eq!(profil_auto(&pc(16, 8, 8)), Profil::Equilibre);
        assert_eq!(profil_auto(&pc(32, 20, 12)), Profil::Confortable);
        // Deux cœurs : économe, même avec de la mémoire.
        assert_eq!(profil_auto(&pc(32, 20, 2)), Profil::Econome);
    }

    #[test]
    fn profil_force_ou_automatique() {
        let m = pc(32, 20, 12);
        assert_eq!(profil_regle(Choix::Econome, Some(&m)), Profil::Econome);
        assert_eq!(
            profil_regle(Choix::Automatique, Some(&m)),
            Profil::Confortable
        );
        assert_eq!(profil_regle(Choix::Automatique, None), Profil::Equilibre);
    }

    #[test]
    fn penurie_avec_marge() {
        // 32 Go : rare sous 3,84 Go libres, revenue à partir de 6,4 Go.
        assert!(memoire_rare(&pc(32, 3, 8)));
        assert!(!memoire_rare(&pc(32, 4, 8)));
        assert!(!memoire_revenue(&pc(32, 5, 8)));
        assert!(memoire_revenue(&pc(32, 7, 8)));
        // 8 Go : plancher de 1 Go libre.
        assert!(memoire_rare(&Machine {
            ram_totale_mo: 8 * 1024,
            ram_libre_mo: 900,
            coeurs: 4
        }));
    }

    #[test]
    fn plus_le_profil_est_econome_plus_les_delais_sont_courts() {
        let (e, q, c) = (
            limites(Profil::Econome),
            limites(Profil::Equilibre),
            limites(Profil::Confortable),
        );
        assert!(e.agent_inactif < q.agent_inactif && q.agent_inactif < c.agent_inactif);
        assert!(e.ocr_inactif < c.ocr_inactif);
        assert!(e.fils_ocr <= q.fils_ocr);
        assert!(e.liberer_si_reduite && !c.liberer_si_reduite);
        assert!(e.affichage_leger && !q.affichage_leger);
    }

    #[test]
    fn memoire_du_pc_lue() {
        let m = mesurer().expect("mémoire lue");
        assert!(m.ram_totale_mo > 0 && m.ram_libre_mo <= m.ram_totale_mo);
        assert!(m.coeurs >= 1);
    }

    #[test]
    fn choix_enregistre_et_relu() {
        let d = std::env::temp_dir().join(format!("pointo-ressources-{}", std::process::id()));
        let chemin = d.join("ressources.json");
        let e = EtatRessources::nouveau(Some(chemin.clone()));
        assert_eq!(e.choix(), Choix::Automatique);
        e.definir(Choix::Econome).unwrap();
        assert_eq!(lire_choix(Some(&chemin)), Choix::Econome);
        if !e.penurie() {
            assert_eq!(e.profil(), Profil::Econome);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}

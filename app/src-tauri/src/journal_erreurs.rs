//! Journal d'erreurs local (audit F1) : plantages, erreurs de l'interface et commandes en échec,
//! dans un petit fichier texte sur ce PC. Rien n'est envoyé ; l'utilisateur peut copier le
//! diagnostic (Paramètres › Diagnostic) pour le joindre à un signalement de bug.
//!
//! **Règle de confidentialité** : un message d'erreur peut citer un tiers, un montant ou un
//! chemin. Aucun message n'est donc recopié : on n'écrit que ce que ce module reconnaît (cause
//! technique d'une liste fixe, nom de commande, fichier et ligne du code de Pointo).

use std::io::Write as _;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::session::Resultat;

const NOM: &str = "journal-erreurs.txt";
/// Au-delà, seule la moitié la plus récente du journal est gardée.
const TAILLE_MAX: usize = 128 * 1024;
/// Une erreur qui se répète en boucle ne remplit pas le disque.
const ENTREES_MAX: usize = 200;
/// Lignes reprises dans le diagnostic.
const LIGNES_DIAGNOSTIC: usize = 100;
const ETAPES_MAX: usize = 8;

const DEMARRAGE: &str = "démarrage";
const ARRET: &str = "arrêt normal";
const MASQUE: &str = "message masqué";

/// Causes reconnues dans un message (en minuscules) et ce qui est écrit à la place.
const CAUSES: &[(&str, &str)] = &[
    ("database is locked", "SQLite : base occupée"),
    ("not a database", "SQLite : fichier illisible"),
    ("malformed", "SQLite : base endommagée"),
    ("constraint failed", "SQLite : contrainte refusée"),
    ("disk i/o error", "SQLite : erreur de disque"),
    ("no such table", "SQLite : table absente"),
    ("no such column", "SQLite : colonne absente"),
    ("readonly database", "SQLite : lecture seule"),
    ("missing required key", "paramètre de commande manquant"),
    ("invalid args", "paramètre de commande invalide"),
    ("dns error", "réseau : nom introuvable"),
    ("timed out", "réseau : délai dépassé"),
    ("connection refused", "réseau : connexion refusée"),
    ("error sending request", "réseau : envoi impossible"),
    ("erreur au lancement de pointo", "lancement impossible"),
    ("webview2", "WebView2"),
    ("index out of bounds", "indice hors limites"),
    ("out of range", "hors limites"),
    ("char boundary", "découpe de texte au milieu d'un caractère"),
    ("`option::unwrap()` on a `none`", "valeur absente (unwrap)"),
    (
        "`result::unwrap()` on an `err`",
        "erreur non gérée (unwrap)",
    ),
    ("overflow", "dépassement de capacité"),
    ("divide by zero", "division par zéro"),
    (
        "cannot read propert",
        "propriété lue sur une valeur absente",
    ),
    (
        "cannot set propert",
        "propriété écrite sur une valeur absente",
    ),
    (
        "is not a function",
        "appel d'une valeur qui n'est pas une fonction",
    ),
    ("is not defined", "nom inconnu"),
    ("before initialization", "valeur utilisée trop tôt"),
    ("is not iterable", "valeur non parcourable"),
    ("maximum call stack", "appels sans fin"),
    ("is not valid json", "JSON invalide"),
    (
        "dynamically imported module",
        "morceau de l'interface introuvable",
    ),
];

struct Journal {
    chemin: Option<PathBuf>,
    entrees: usize,
    derniere: String,
}

static JOURNAL: Mutex<Journal> = Mutex::new(Journal {
    chemin: None,
    entrees: 0,
    derniere: String::new(),
});

fn journal() -> MutexGuard<'static, Journal> {
    JOURNAL.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Journal {
    /// Écrit une ligne datée (UTC, sans fuseau). Un journal impossible à écrire ne gêne jamais Pointo.
    fn ecrire(&mut self, texte: &str) {
        let Some(chemin) = &self.chemin else { return };
        let _ = ajouter(chemin, &maintenant(), texte);
    }

    fn noter(&mut self, texte: &str) {
        if self.entrees >= ENTREES_MAX || self.derniere == texte {
            return;
        }
        self.entrees += 1;
        self.derniere = texte.to_owned();
        self.ecrire(texte);
        if self.entrees == ENTREES_MAX {
            self.ecrire("trop d'erreurs : la suite de cette session n'est pas notée");
        }
    }
}

fn maintenant() -> String {
    jiff::Timestamp::now()
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

fn ajouter(chemin: &Path, date: &str, texte: &str) -> std::io::Result<()> {
    if let Some(dossier) = chemin.parent() {
        std::fs::create_dir_all(dossier)?;
    }
    let taille = std::fs::metadata(chemin).map_or(0, |m| m.len());
    if usize::try_from(taille).unwrap_or(usize::MAX) > TAILLE_MAX {
        let ancien = lire(chemin);
        let gardees: Vec<&str> = ancien.lines().collect();
        let recentes = &gardees[gardees.len() / 2..];
        std::fs::write(chemin, format!("{}\n", recentes.join("\n")))?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(chemin)?;
    f.write_all(format!("{date}  {texte}\n").as_bytes())
}

fn lire(chemin: &Path) -> String {
    std::fs::read(chemin)
        .map(|o| String::from_utf8_lossy(&o).into_owned())
        .unwrap_or_default()
}

/// À appeler en tout premier : note les plantages (panics) de tous les fils, puis laisse le
/// traitement habituel se faire.
pub fn installer(dossier: Option<PathBuf>) {
    journal().chemin = dossier.map(|d| d.join(NOM));
    let habituel = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |infos| {
        // `try_lock` : un plantage pendant l'écriture du journal ne doit pas bloquer Pointo.
        let garde = match JOURNAL.try_lock() {
            Ok(j) => Some(j),
            Err(std::sync::TryLockError::Poisoned(p)) => Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        };
        if let Some(mut j) = garde {
            j.noter(&texte_plantage(infos));
        }
        habituel(infos);
    }));
}

/// Dossier des données de Pointo avant que Tauri ne soit lancé (un échec au lancement est alors
/// noté aussi). `None` hors de Windows : le dossier est donné par [`demarrer`].
pub fn dossier_windows(identifiant: &str) -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(identifiant))
}

/// Note le début de la session, et la fin anormale de la précédente (arrêt brutal).
pub fn demarrer(dossier: Option<&Path>) {
    let mut j = journal();
    if let Some(d) = dossier {
        j.chemin = Some(d.join(NOM));
    }
    let Some(chemin) = j.chemin.clone() else {
        return;
    };
    let debut = format!("{DEMARRAGE} {}", env!("CARGO_PKG_VERSION"));
    if interrompue(&lire(&chemin), &debut) {
        j.ecrire(
            "la session précédente s'est arrêtée sans se fermer (plantage, arrêt forcé ou coupure)",
        );
    }
    j.ecrire(&debut);
}

/// Note une fermeture normale.
pub fn arreter() {
    journal().ecrire(ARRET);
}

/// La dernière session du journal n'a pas été fermée. Une mise à jour arrête Pointo sans passer
/// par la fermeture : une session d'une autre version n'est pas comptée.
fn interrompue(contenu: &str, debut: &str) -> bool {
    contenu
        .lines()
        .rev()
        .filter_map(|l| l.split_once("  ").map(|(_, t)| t))
        .find(|t| *t == ARRET || t.starts_with(DEMARRAGE))
        .is_some_and(|t| t == debut)
}

fn texte_plantage(infos: &PanicHookInfo<'_>) -> String {
    let message = infos
        .payload()
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| infos.payload().downcast_ref::<&str>().copied())
        .unwrap_or_default();
    let lieu = infos.location().map_or_else(
        || "lieu inconnu".to_owned(),
        |l| format!("{}:{}", chemin_du_code(l.file()), l.line()),
    );
    format!("PLANTAGE à {lieu} : {}", cause(message))
}

/// Les quatre derniers morceaux du chemin : ceux d'avant peuvent nommer le PC de construction.
fn chemin_du_code(chemin: &str) -> String {
    let morceaux: Vec<&str> = chemin.split(['/', '\\']).collect();
    morceaux[morceaux.len().saturating_sub(4)..].join("/")
}

/// Cause technique reconnue dans un message ; tout le reste est masqué.
fn cause(message: &str) -> String {
    let m = message.to_lowercase();
    let mut trouvees: Vec<String> = CAUSES
        .iter()
        .filter(|(motif, _)| m.contains(motif))
        .map(|(_, texte)| (*texte).to_owned())
        .collect();
    if let Some((_, suite)) = m.split_once("os error ") {
        let code: String = suite.chars().take_while(char::is_ascii_digit).collect();
        if (1..=5).contains(&code.len()) {
            trouvees.push(format!("erreur système {code}"));
        }
    }
    // Erreurs de Svelte : seul leur code compte (« svelte.dev/e/each_key_duplicate »).
    if let Some((_, suite)) = m.split_once("svelte.dev/e/") {
        let code: String = suite
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || *c == '_')
            .take(60)
            .collect();
        trouvees.push(format!("Svelte {code}"));
    }
    if trouvees.is_empty() {
        MASQUE.to_owned()
    } else {
        trouvees.join(", ")
    }
}

/// « index-Ab12.js:1:2345 » de chaque ligne d'une pile d'appels JavaScript, sans adresse ni texte.
fn etapes(pile: &str) -> Vec<String> {
    pile.lines()
        .filter_map(|ligne| {
            let fin = ligne.trim().trim_end_matches(')');
            let bout = fin.rsplit(['/', ' ', '(', '@']).next()?;
            let mut morceaux = bout.rsplitn(3, ':');
            let (colonne, rang, fichier) = (morceaux.next()?, morceaux.next()?, morceaux.next()?);
            let nombre =
                |t: &str| !t.is_empty() && t.len() < 9 && t.bytes().all(|c| c.is_ascii_digit());
            // Les paramètres d'adresse (« ?v=… ») ne sont pas gardés.
            let fichier = fichier.split('?').next()?;
            let extension = Path::new(fichier).extension()?;
            let du_code = ["js", "mjs", "svelte"].iter().any(|e| extension == *e)
                && fichier.len() <= 60
                && fichier
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
            (du_code && nombre(rang) && nombre(colonne))
                .then(|| format!("{fichier}:{rang}:{colonne}"))
        })
        .take(ETAPES_MAX)
        .collect()
}

fn texte_interface(nature: &str, message: &str, pile: &str) -> String {
    const NATURES: &[&str] = &[
        "TypeError",
        "ReferenceError",
        "RangeError",
        "SyntaxError",
        "NotAllowedError",
        "QuotaExceededError",
        "NotFoundError",
        "AbortError",
        "InvalidStateError",
    ];
    let nature = NATURES.iter().find(|n| **n == nature).unwrap_or(&"Error");
    let etapes = etapes(pile);
    let ou = if etapes.is_empty() {
        String::new()
    } else {
        format!(" ({})", etapes.join(" < "))
    };
    format!("INTERFACE {nature} : {}{ou}", cause(message))
}

/// `None` si le nom n'a pas la forme d'une commande.
fn texte_commande(commande: &str, message: &str) -> Option<String> {
    let valable = (1..=60).contains(&commande.len())
        && commande
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_');
    valable.then(|| format!("COMMANDE {commande} : {}", cause(message)))
}

/// Erreur JavaScript que personne n'a traitée dans l'interface.
#[tauri::command(async)]
pub fn noter_erreur_interface(nature: String, message: String, pile: String) {
    journal().noter(&texte_interface(&nature, &message, &pile));
}

/// Commande qui a renvoyé une erreur à l'interface.
#[tauri::command(async)]
pub fn noter_erreur_commande(commande: String, message: String) {
    if let Some(t) = texte_commande(&commande, &message) {
        journal().noter(&t);
    }
}

/// Texte à joindre à un signalement de bug : versions, mémoire du PC et fin du journal.
#[tauri::command(async)]
pub fn diagnostic() -> Resultat<String> {
    let contenu = journal().chemin.as_deref().map(lire).unwrap_or_default();
    let mut systeme = sysinfo::System::new();
    systeme.refresh_memory();
    let entete = format!(
        "Pointo {}\nSystème : {} ({})\nWebView : {}\nMémoire : {} Mo, dont {} Mo libres",
        env!("CARGO_PKG_VERSION"),
        sysinfo::System::long_os_version().unwrap_or_else(|| std::env::consts::OS.to_owned()),
        std::env::consts::ARCH,
        tauri::webview_version().unwrap_or_else(|_| "inconnue".to_owned()),
        systeme.total_memory() / 1_048_576,
        systeme.available_memory() / 1_048_576,
    );
    Ok(assembler(&entete, &contenu))
}

fn assembler(entete: &str, contenu: &str) -> String {
    let lignes: Vec<&str> = contenu.lines().collect();
    let fin = &lignes[lignes.len().saturating_sub(LIGNES_DIAGNOSTIC)..];
    let journal = if fin.is_empty() {
        "(vide)".to_owned()
    } else {
        fin.join("\n")
    };
    format!("{entete}\n\nJournal (heures UTC) :\n{journal}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aucune_donnee_personnelle_dans_le_journal() {
        let sensibles = [
            "Le tiers « Garage Martin » existe déjà (-1 234,56 €).",
            "C:\\Users\\Damien\\Mes comptes.pointo : Accès refusé (os error 5)",
            "byte index 5 is not a char boundary; it is inside 'é' of `Café Martin 1234,56`",
            "Unexpected token 'G', \"Garage Martin\" is not valid JSON",
            "UNIQUE constraint failed: tiers.nom Martin FR7612345678901",
            "missing required key Martin",
            "https://svelte.dev/e/each_key_duplicate Martin 1234",
            "os error 123456789012",
        ];
        for s in sensibles {
            let pile = format!("Error: {s}\n    at Martin (C:\\Users\\Damien\\1234.txt:1:2)");
            for t in [
                texte_commande("enregistrer_operation", s).unwrap(),
                texte_interface(s, s, &pile),
            ] {
                for interdit in [
                    "Martin", "Damien", "martin", "1234", "234,56", "FR76", "Café",
                ] {
                    assert!(!t.contains(interdit), "« {interdit} » dans « {t} »");
                }
            }
        }
        assert_eq!(texte_commande("Garage Martin", ""), None);
        assert_eq!(texte_commande("", ""), None);
    }

    #[test]
    fn la_cause_technique_reste_lisible() {
        assert_eq!(
            texte_commande("ouvrir_fichier", "x (os error 32)").unwrap(),
            "COMMANDE ouvrir_fichier : erreur système 32"
        );
        assert_eq!(
            texte_interface(
                "TypeError",
                "Cannot read properties of undefined (reading 'nom')",
                "TypeError: x\n    at a (http://tauri.localhost/assets/index-Ab_1.js:1:2345)\n    at http://localhost/src/App.svelte?t=12:30:4",
            ),
            "INTERFACE TypeError : propriété lue sur une valeur absente (index-Ab_1.js:1:2345 < App.svelte:30:4)"
        );
        assert_eq!(
            chemin_du_code("C:\\Users\\moi\\pointo\\app\\src-tauri\\src\\main.rs"),
            "app/src-tauri/src/main.rs"
        );
    }

    #[test]
    fn session_interrompue() {
        let debut = "démarrage 1.0.0";
        assert!(!interrompue("", debut));
        assert!(interrompue(
            "d  démarrage 1.0.0\nd  COMMANDE x : y\n",
            debut
        ));
        assert!(!interrompue("d  démarrage 1.0.0\nd  arrêt normal\n", debut));
        // Arrêt pour installer une mise à jour.
        assert!(!interrompue("d  démarrage 0.9.0\n", debut));
    }

    #[test]
    fn journal_borne_et_diagnostic() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("sous").join(NOM);
        let mut j = Journal {
            chemin: Some(chemin.clone()),
            entrees: 0,
            derniere: String::new(),
        };
        j.noter("a");
        j.noter("a");
        assert_eq!(lire(&chemin).lines().count(), 1, "répétition ignorée");
        for i in 0..ENTREES_MAX * 2 {
            j.noter(&format!("e{i}"));
        }
        assert_eq!(lire(&chemin).lines().count(), ENTREES_MAX + 1);

        std::fs::write(&chemin, "ancienne ligne\n".repeat(TAILLE_MAX / 10)).unwrap();
        ajouter(&chemin, "d", "récente").unwrap();
        let contenu = lire(&chemin);
        assert!(contenu.len() < TAILLE_MAX);
        assert!(contenu.ends_with("ancienne ligne\nd  récente\n"));

        let d = assembler("Pointo", &contenu);
        assert!(d.ends_with("d  récente\n"));
        assert_eq!(d.lines().count(), LIGNES_DIAGNOSTIC + 3);
        assert!(assembler("Pointo", "").contains("(vide)"));
    }

    #[test]
    fn un_plantage_est_note_sans_son_message() {
        let dossier = tempfile::tempdir().unwrap();
        installer(Some(dossier.path().to_path_buf()));
        let _ = std::thread::spawn(|| {
            let nom = String::from("Garage Martin");
            panic!("tiers {nom} introuvable (os error 2)");
        })
        .join();
        let contenu = lire(&dossier.path().join(NOM));
        assert!(contenu.contains("PLANTAGE à "), "{contenu}");
        assert!(contenu.contains("journal_erreurs.rs:"), "{contenu}");
        assert!(contenu.contains("erreur système 2"), "{contenu}");
        assert!(!contenu.contains("Martin"), "{contenu}");
        journal().chemin = None;
    }
}

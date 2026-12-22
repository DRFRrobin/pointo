//! Node.js, dont l'agent ACP a besoin (il se lance avec `npx`) : détection, page officielle de
//! téléchargement et installation guidée par winget (Windows), toujours après confirmation.
//!
//! **Sécurité**
//! - Les commandes sont fixes ([`commande_version`], [`commande_winget`]) : aucun texte venu de
//!   l'utilisateur n'y est ajouté, rien ne passe par un shell.
//! - Pointo ne télécharge ni n'exécute lui-même d'installateur : la voie conseillée est la page
//!   officielle ([`PAGE_TELECHARGEMENT`]) ; winget, le gestionnaire de paquets de Windows,
//!   installe le paquet officiel `OpenJS.NodeJS.LTS` seulement si l'utilisateur le confirme,
//!   et Windows demande alors lui-même l'autorisation d'administrateur.
//!
//! Juste après une installation, le PATH de Pointo (hérité au lancement) ne contient pas encore
//! le dossier de Node.js : [`path_complete`] l'ajoute pour les processus lancés par Pointo, ce
//! qui évite de redémarrer l'application.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Page officielle de téléchargement de Node.js (version LTS proposée en premier).
pub const PAGE_TELECHARGEMENT: &str = "https://nodejs.org/fr/download";
/// Paquet winget officiel de Node.js LTS (éditeur : OpenJS Foundation).
pub const PAQUET_WINGET: &str = "OpenJS.NodeJS.LTS";

/// Ce que Pointo sait de Node.js sur ce PC.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct EtatNode {
    /// Version trouvée (« 22.11.0 »), `None` si Node.js est introuvable.
    pub version: Option<String>,
    /// winget est disponible : l'installation guidée peut être proposée.
    pub winget: bool,
}

/// `node --version`.
pub fn commande_version() -> (&'static str, &'static [&'static str]) {
    ("node", &["--version"])
}

/// Installation de Node.js LTS par winget : paquet exact, source officielle de winget,
/// conditions acceptées (l'utilisateur vient de confirmer), sans fenêtre de l'installateur.
pub fn commande_winget() -> (&'static str, &'static [&'static str]) {
    (
        "winget",
        &[
            "install",
            "--id",
            PAQUET_WINGET,
            "--exact",
            "--source",
            "winget",
            "--silent",
            "--accept-source-agreements",
            "--accept-package-agreements",
            "--disable-interactivity",
        ],
    )
}

/// Lit la sortie de `node --version` (« v22.11.0 ») ; `None` si elle n'a pas cette forme.
pub fn lire_version(sortie: &str) -> Option<String> {
    let v = sortie.trim().strip_prefix('v')?;
    let morceaux: Vec<&str> = v.split('.').collect();
    let valide = morceaux.len() == 3
        && morceaux
            .iter()
            .all(|m| !m.is_empty() && m.chars().all(|c| c.is_ascii_digit()));
    valide.then(|| v.to_owned())
}

/// Dossiers où l'installateur officiel met Node.js sous Windows.
pub fn dossiers_habituels() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return Vec::new();
    }
    ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|d| PathBuf::from(d).join("nodejs"))
        .collect()
}

/// PATH à donner aux processus lancés par Pointo : le PATH actuel, complété des dossiers
/// `dossiers` qui contiennent Node.js (`contient_node`) et n'y sont pas déjà. `None` : rien à
/// ajouter, le PATH hérité convient.
pub fn path_complete(
    actuel: Option<&OsStr>,
    dossiers: &[PathBuf],
    contient_node: impl Fn(&Path) -> bool,
) -> Option<OsString> {
    let existants: Vec<PathBuf> = actuel
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    let meme = |a: &Path, b: &Path| {
        let n = |p: &Path| {
            p.to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_lowercase()
        };
        n(a) == n(b)
    };
    let mut ajouts: Vec<PathBuf> = Vec::new();
    for d in dossiers {
        let deja = existants.iter().chain(&ajouts).any(|e| meme(e, d));
        if !deja && contient_node(d) {
            ajouts.push(d.clone());
        }
    }
    if ajouts.is_empty() {
        return None;
    }
    std::env::join_paths(existants.into_iter().chain(ajouts)).ok()
}

/// [`path_complete`] avec le PATH du processus et les dossiers habituels de ce PC.
pub fn path_pour_processus() -> Option<OsString> {
    let fichier = if cfg!(windows) { "node.exe" } else { "node" };
    path_complete(
        std::env::var_os("PATH").as_deref(),
        &dossiers_habituels(),
        |d| d.join(fichier).is_file(),
    )
}

/// Chemin complet du programme à lancer. Sous Windows, un nom seul (« node ») ferait d'abord
/// chercher `node.exe` à côté de Pointo : voir [`pointo_core::programmes`]. Ailleurs, seul le
/// PATH est consulté, le nom suffit. `None` : introuvable.
pub fn programme_complet(programme: &OsStr) -> Option<OsString> {
    if !cfg!(windows) || Path::new(programme).is_absolute() {
        return Some(programme.to_owned());
    }
    let nom = programme.to_str()?;
    if nom == "cmd" {
        return Some(pointo_core::programmes::outil_windows("cmd.exe").into());
    }
    let path = path_pour_processus().or_else(|| std::env::var_os("PATH"))?;
    let exe = std::env::current_exe().ok();
    pointo_core::programmes::chercher(
        &format!("{nom}.exe"),
        &path,
        exe.as_deref().and_then(Path::parent),
    )
    .map(Into::into)
}

/// Commande sans fenêtre de console, avec le PATH complété.
fn commande(programme: &str, arguments: &[&str]) -> std::io::Result<Command> {
    let programme = programme_complet(OsStr::new(programme)).ok_or(std::io::ErrorKind::NotFound)?;
    let mut c = Command::new(programme);
    c.args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = path_pour_processus() {
        c.env("PATH", path);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const SANS_FENETRE: u32 = 0x0800_0000;
        c.creation_flags(SANS_FENETRE);
    }
    Ok(c)
}

/// Version de Node.js installée, ou `None`.
pub fn version_installee() -> Option<String> {
    let (programme, arguments) = commande_version();
    let sortie = commande(programme, arguments).ok()?.output().ok()?;
    if !sortie.status.success() {
        return None;
    }
    lire_version(&String::from_utf8_lossy(&sortie.stdout))
}

/// winget est-il disponible (Windows 10 récent, Windows 11) ?
pub fn winget_disponible() -> bool {
    cfg!(windows)
        && commande("winget", &["--version"])
            .and_then(|mut c| c.output())
            .is_ok_and(|s| s.status.success())
}

/// Version de Node.js et disponibilité de winget.
pub fn etat() -> EtatNode {
    EtatNode {
        version: version_installee(),
        winget: winget_disponible(),
    }
}

/// Explique un code de sortie de winget ; `None` : réussite.
pub fn erreur_winget(code: Option<i32>) -> Option<String> {
    // Codes winget (APPINSTALLER_CLI_ERROR_*), lus en entiers signés.
    const DEJA_INSTALLE: i32 = 0x8A15_002B_u32 as i32;
    const ANNULE: i32 = 0x8A15_0005_u32 as i32;
    const INTROUVABLE: i32 = 0x8A15_0014_u32 as i32;
    const AUTORISATION_REFUSEE: i32 = 1602;
    match code {
        Some(0) | Some(DEJA_INSTALLE) => None,
        Some(ANNULE) | Some(AUTORISATION_REFUSEE) => {
            Some("Installation annulée : rien n'a été modifié.".into())
        }
        Some(INTROUVABLE) => Some(
            "winget ne trouve pas le paquet Node.js : installez-le depuis la page officielle."
                .into(),
        ),
        Some(c) => Some(format!(
            "winget n'a pas pu installer Node.js (code {c}). Installez-le depuis la page \
             officielle."
        )),
        None => {
            Some("winget a été interrompu. Installez Node.js depuis la page officielle.".into())
        }
    }
}

/// Installe Node.js LTS par winget (à appeler seulement après confirmation de l'utilisateur,
/// hors du fil de l'interface : cela prend une à quelques minutes). Renvoie la version
/// installée.
pub fn installer_par_winget() -> Result<String, String> {
    if !cfg!(windows) {
        return Err("L'installation guidée n'existe que sous Windows.".into());
    }
    let (programme, arguments) = commande_winget();
    let sortie = commande(programme, arguments)
        .and_then(|mut c| c.output())
        .map_err(|e| {
            format!("winget est introuvable ({e}). Installez Node.js depuis la page officielle.")
        })?;
    let erreur = erreur_winget(sortie.status.code());
    match (version_installee(), erreur) {
        (Some(v), _) => Ok(v),
        (None, Some(e)) => Err(e),
        (None, None) => Err(
            "winget a terminé, mais Node.js reste introuvable. Redémarrez Pointo, ou installez \
             Node.js depuis la page officielle."
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_lue() {
        assert_eq!(lire_version("v22.11.0\r\n").as_deref(), Some("22.11.0"));
        assert_eq!(lire_version("v24.1.0").as_deref(), Some("24.1.0"));
        assert_eq!(lire_version(""), None);
        assert_eq!(lire_version("22.11.0"), None);
        assert_eq!(lire_version("v22.x.0"), None);
        assert_eq!(lire_version("'node' n'est pas reconnu"), None);
    }

    #[test]
    fn commandes_fixes() {
        assert_eq!(commande_version(), ("node", &["--version"][..]));
        let (programme, arguments) = commande_winget();
        assert_eq!(programme, "winget");
        assert!(arguments.windows(2).any(|a| a == ["--id", PAQUET_WINGET]));
        assert!(arguments.contains(&"--exact"));
        assert!(arguments.windows(2).any(|a| a == ["--source", "winget"]));
    }

    #[test]
    fn page_officielle() {
        assert!(PAGE_TELECHARGEMENT.starts_with("https://nodejs.org/"));
    }

    #[test]
    fn path_complete_ajoute_le_dossier_de_node() {
        let actuel = std::env::join_paths([PathBuf::from("/usr/bin")]).unwrap();
        let node = PathBuf::from("/opt/nodejs");
        let vide = PathBuf::from("/opt/vide");
        let p = path_complete(Some(&actuel), &[vide.clone(), node.clone()], |d| d == node)
            .expect("dossier à ajouter");
        let dossiers: Vec<PathBuf> = std::env::split_paths(&p).collect();
        assert_eq!(dossiers, [PathBuf::from("/usr/bin"), node]);
    }

    #[test]
    fn path_complete_sans_doublon() {
        let node = PathBuf::from("/opt/nodejs");
        let actuel =
            std::env::join_paths([PathBuf::from("/usr/bin"), PathBuf::from("/opt/nodejs/")])
                .unwrap();
        assert_eq!(
            path_complete(Some(&actuel), std::slice::from_ref(&node), |_| true),
            None
        );
        // Même dossier cité deux fois : ajouté une seule fois.
        let p = path_complete(None, &[node.clone(), node], |_| true).unwrap();
        assert_eq!(std::env::split_paths(&p).count(), 1);
        // Aucun dossier ne contient Node.js : PATH inchangé.
        assert_eq!(
            path_complete(Some(&actuel), &[PathBuf::from("/x")], |_| false),
            None
        );
    }

    #[test]
    fn codes_winget() {
        assert_eq!(erreur_winget(Some(0)), None);
        assert_eq!(erreur_winget(Some(0x8A15_002B_u32 as i32)), None);
        assert!(erreur_winget(Some(1602)).unwrap().contains("annulée"));
        assert!(erreur_winget(Some(0x8A15_0014_u32 as i32))
            .unwrap()
            .contains("page officielle"));
        assert!(erreur_winget(Some(5)).unwrap().contains("code 5"));
        assert!(erreur_winget(None).is_some());
    }
}

# Carte du projet Pointo (point d'entrée)

**But** : logiciel libre Windows de comptes personnels façon Microsoft Money (registre, pointage, rapprochement), entièrement local ; IA optionnelle (tickets, assistant, MCP).
**Stack** : Rust (workspace, 9 crates) + Tauri 2 ; interface Svelte 5 + Vite (`app/`) ; même moteur en WebAssembly pour Pointo en ligne (`app/web`) ; SQLite / SQLCipher (fichier `.pointo`). Version : `Cargo.toml` › `workspace.package.version` (= `app/package.json`).

**Commandes** : `cargo test` (bibliothèques seules) · `cargo clippy --workspace --all-targets -- -D warnings` · `cargo fmt --all` · `cd app && npm ci && npm test` (tests JS + CHANGELOG) · `npm run verifier` (paramètres des commandes Tauri) · `npm run lint` (ESLint) · `npm run types` (svelte-check) · `npm run build` (avant `-p pointo-app`) · `cargo tauri dev` / `cargo tauri build` (depuis `app/src-tauri`) · Pointo en ligne : `npm run moteur:web`, `npm run dev:web` (port 1421), `npm run build:web` (prérequis : `app/web/README.md`).

| Fichier | Contenu |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | Crates, couches, flux (interface → commandes → store), IA, MCP, téléphone |
| [FILES.md](FILES.md) | Arborescence commentée : crates Rust, `app/src-tauri`, `site/`, CI |
| [UI.md](UI.md) | Interface Svelte : écrans (`app/src/*.svelte`) et modules `app/src/lib` |
| [DATA.md](DATA.md) | Modèle métier, tables, migrations, formats d'import/export, API internes et externes |
| [CONVENTIONS.md](CONVENTIONS.md) | Règles de code, version + CHANGELOG à chaque PR, pièges connus |
| [CHANGELOG-DEV.md](CHANGELOG-DEV.md) | 30 dernières modifications notables (dev) |

Docs existantes : `README.md`, `CONTRIBUTING.md`, `docs/FORMAT_FICHIER.md` (schéma détaillé), `app/web/README.md` (version navigateur), `docs/MISE_A_JOUR.md`, `docs/REGLAGES_DEPOT.md` (réglages GitHub : protection de `main`, sécurité, description), `docs/PLAN_DE_DEVELOPPEMENT.md` (exigences F-xx).

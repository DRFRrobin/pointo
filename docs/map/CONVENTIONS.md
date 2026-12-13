# Conventions et pièges

## Code
- Tout en français : noms, commentaires (`//!` en tête de chaque module), messages d'erreur pour l'utilisateur final.
- Jamais de `f32`/`f64` pour un montant : `Montant` (centimes). `unsafe` interdit.
- Logique métier dans `pointo-core` (testée sans base) ; `pointo-app` relaie seulement ; logique app testable sans fenêtre (`session.rs`, `comptes.rs`).
- Toute écriture du fichier en transaction ; une action utilisateur = un lot (`Fichier::en_un_lot`) = un Ctrl+Z.
- Migration publiée jamais modifiée : en ajouter une (voir DATA.md).
- Chaque fonction se rattache à une exigence F-xx (`docs/PLAN_DE_DEVELOPPEMENT.md`) ; la citer dans la PR.
- Aucune donnée bancaire réelle dans le dépôt : jeux de test anonymisés.

## Chaque PR
- Incrémenter la version de patch (sauf PR de documentation seule : un changement de version déclenche une release) dans `Cargo.toml` (workspace), `app/package.json`, `app/package-lock.json`, `app/src-tauri/tauri.conf.json` (et `Cargo.lock`).
- Ajouter `## [x.y.z] - AAAA-MM-JJ` dans `CHANGELOG.md`, rédigé pour l'utilisateur (Ajouté / Modifié / Corrigé) ; `npm test` le vérifie.
- Avant envoi : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test`, `cd app && npm test && npm run verifier`.
- Suivre `.github/pull_request_template.md`.

## Interface
- Nouvelle commande Tauri : fonction dans le module du domaine + l'ajouter à `generate_handler!` (`main.rs`) + wrapper dans `api.js`. Paramètres en camelCase côté JS (`echeance_id` → `echeanceId`) : `npm run verifier` contrôle.
- Nouveau `src/lib/*.test.js` : l'ajouter à la liste du script `test` de `app/package.json` (pas de glob).
- Textes : écrits en français dans les composants ; traductions dans `src/lib/langues/*.json` (clé = texte français, variables `{0}`) ; `node scripts/extraire-textes.mjs --manquants en` liste les manques. Données utilisateur : `translate="no"`.
- Libellés et boutons non sélectionnables ; données (tableaux, montants, champs) sélectionnables.
- Le bandeau bleu du haut doit rester visible et utilisable même avec une modale (`bandeauModal.js`). Fenêtre minimale 640 px de large.
- Menus contextuels maison (le menu du navigateur est remplacé) : actions identiques à celles des menus.
- Aperçu navigateur (`npx vite`, hors Tauri) : `api.js` sert des données factices ; `window.__photosFactices = [chemin]` fait répondre « 📷 Tickets… » (un chemin contenant `cheque` donne le chèque factice). Réglages IA factices : `localStorage['pointo.apercu.ia']` (ex. `{"ocr_actif":true}`).
- Vérification visuelle : captures avant/après en clair, sombre, Noël et fenêtre étroite (dossier partagé `captures/<sujet>/` du projet).

## Pièges connus
- Aperçu navigateur (`npm run dev`, sans Tauri) : `api.js` répond avec des données factices (`factice`) ; toute nouvelle commande utile à l'écran doit y avoir sa réponse factice pour les captures. Visite guidée à passer (« Passer »), navigateur en `fr-FR`.
- Windows/WebView2 réserve le glisser-déposer HTML5 aux fichiers : déplacer des éléments à la souris doit se faire avec des événements pointeur, pas `draggable`.
- `cargo test` sans `-p` ne compile pas l'app ; `-p pointo-app` exige `app/dist` (`npm run build`) et WebView2/WebKit.
- Erreurs Rust renvoyées en `String` ; `api.js` les traduit (`messageErreur`) : garder des messages lisibles.
- Verrou de fichier : un fichier d'ancien format ouvert avec un verrou présent s'ouvre en lecture seule sur une copie temporaire migrée ; l'original n'est jamais modifié (`tests_migration_verrou.rs`).
- Les clés d'API sont dans le fichier (`cle_api`), hors annuler/rétablir et hors export complet (commentaire ancien de `pointo-ia/src/lib.rs` parle du gestionnaire Windows : obsolète).

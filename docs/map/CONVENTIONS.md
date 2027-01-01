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
- Incrémenter la version de patch (sauf PR de documentation seule : un changement de version déclenche une release) dans `Cargo.toml` (workspace), `app/package.json`, `app/package-lock.json`, `app/src-tauri/tauri.conf.json` (et `Cargo.lock`, `app/web/Cargo.lock`).
- Ajouter `## [x.y.z] - AAAA-MM-JJ` dans `CHANGELOG.md`, rédigé pour l'utilisateur (Ajouté / Modifié / Corrigé) ; `npm test` le vérifie.
- Avant envoi : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test`, `cd app && npm test && npm run verifier && npm run lint && npm run types` (`types` : svelte-check ; les familles d'erreurs déjà présentes sont tolérées, liste dans `scripts/verifier-types.mjs`).
- Suivre `.github/pull_request_template.md`.
- Écran de saisie, d'import ou de rapprochement modifié : lancer les parcours Playwright (`app/parcours/README.md`).

## Interface
- Nouvelle commande Tauri (`#[tauri::command(async)]`) : fonction dans le module du domaine + l'ajouter à `generate_handler!` (`main.rs`) + wrapper dans `api.js`. Paramètres en camelCase côté JS (`echeance_id` → `echeanceId`) : `npm run verifier` contrôle.
- Nouveau module d'écran à reprendre dans Pointo en ligne : l'ajouter à `MODULES` (`app/web/build.rs`) **et** à `app/web/src/lib.rs`. Une commande ajoutée à un module déjà repris y arrive seule ; elle ne doit donc pas dépendre de Windows ni du réseau.
- Confirmer une action réussie avec `annoncerAnnulable` (ou `annoncer`), pas avec un texte dans la page qui la décale ; les erreurs d'un formulaire restent à côté de lui.
- Nouvel écran : l'ajouter à `CHARGEURS` (`lib/ecrans.js`), jamais en `import` direct dans `App.svelte` ; `.entete-page` (titre = libellé de la barre latérale, aide « ? », actions), formulaires en `.champs-ligne`, état vide en `.ecran-vide`, tableau large dans `.defile-x` (`app.css`).
- Fenêtre (`<dialog>`) : `.tete-dialogue` (titre, croix) et `.pied-dialogue` (Supprimer à gauche, Fermer et Enregistrer à droite, toujours visibles). Elle renvoie son message par `onmodifie(message)` : une annonce ne se clique pas sous une fenêtre ouverte.
- Devise affichée : `symbole(code)` ou `montantDevise` (`lib/format.js`), jamais le code brut.
- Nouvelle fonction : la rendre trouvable dans Ctrl+K (`entreesPalette` d'`App.svelte`, avec `cle`, `icone`, `mots`), et dans « Nouveau » (`creations`) si elle crée quelque chose.
- Animations : durées à partir de `--vitesse` (CSS) ou `duree()` (Svelte), pour respecter le réglage, Windows et l'affichage léger.
- Téléphone et tablette (en ligne) : règles dans `web.css`, préfixées `:root:root:root body` pour passer devant les composants ; cibles de 2,5 rem au doigt, champs d'au moins 16 px (zoom d'iPhone). Tableau large : `{@attach enFiches}`.
- Fonction impossible dans Pointo en ligne : l'ajouter à `lib/enLigne.js` (écran, page, rubrique) ou la masquer avec `versionWeb` ; jamais de bouton qui échoue.
- Enregistrement d'un formulaire : l'envelopper dans `sansDoublon` (`lib/garde.js`).
- Nouveau `src/lib/*.test.js` : l'ajouter à la liste du script `test` de `app/package.json` (pas de glob).
- Textes : écrits en français dans les composants ; traductions dans `src/lib/langues/*.json` (clé = texte français, variables `{0}`) ; `npm run verifier` (donc la CI) échoue si un texte n'est pas traduit dans les 7 langues, `node scripts/extraire-textes.mjs --manquants en` liste les manques. Pluriel : deux phrases entières (`n > 1 ? `${n} opérations…` : `${n} opération…``), jamais « (s) ». Mots-clés de Ctrl+K (`mots`) : à traduire aussi. Données utilisateur : `translate="no"`.
- Libellés et boutons non sélectionnables ; données (tableaux, montants, champs) sélectionnables.
- Le bandeau bleu du haut doit rester visible et utilisable même avec une modale (`bandeauModal.js`). Fenêtre minimale 640 px de large.
- Menus contextuels maison (le menu du navigateur est remplacé) : actions identiques à celles des menus.
- Aperçu navigateur (`npx vite`, hors Tauri) : `api.js` sert des données factices ; `window.__photosFactices = [chemin]` fait répondre « 📷 Tickets… » (un chemin contenant `cheque` donne le chèque factice). Réglages IA factices : `localStorage['pointo.apercu.ia']` (ex. `{"ocr_actif":true}`).
- Vérification visuelle : captures avant/après en clair, sombre, Noël et fenêtre étroite (dossier partagé `captures/<sujet>/` du projet).

## Sécurité
- Un `.pointo` peut venir d'un inconnu : rien de ce qu'il contient n'est exécuté ni ouvert tel quel (déclencheurs remis par `migrations::assainir`, rejeu limité dans `journal.rs`, chemins réseau oubliés dans `assistant.rs`).
- Journal d'erreurs (`journal_erreurs.rs`) : jamais un message recopié, seulement une cause de la liste `CAUSES`, un nom de commande ou un fichier:ligne du code.
- Fichier choisi par l'utilisateur : `crate::lecture::lire(chemin, MAX)`, pas `std::fs::read`.
- Programme de Windows : `pointo_core::programmes::outil_windows`, jamais un nom seul (Windows cherche d'abord à côté de `pointo.exe`).
- Réponse HTTP : `ia::lire_corps` (taille limitée) ; pas de redirection quand une clé part avec la requête.
- Action GitHub : épinglée par SHA avec l'étiquette en commentaire ; `persist-credentials: false`.

## Pièges connus
- `echeances_dues` rend une occurrence par date passée : des dizaines de milliers pour de vieux rappels. Ne jamais l'envoyer telle quelle à un écran : une ligne par échéance, avec `nombre` (`traiter_dans`).
- Fichiers en CRLF sur le poste Windows : un remplacement multi-lignes par `sed`/`perl` échoue sans rien dire ; normaliser les fins de ligne.
- Instance unique (`fr.pointo.app`) : lancer une autre version pendant que Pointo est ouvert lui transmet le fichier et se ferme. Les réglages du PC sont communs aux deux.
- `app/web` est hors du workspace : `cargo test` et `clippy` ne le compilent pas. Dans `ci.yml`, le job « Pointo en ligne » le construit en WebAssembly et le job `parcours` en natif (feature `parcours`) ; `site.yml` le publie. `wasm-bindgen-cli` doit avoir la version du `Cargo.lock` de `app/web`.
- Pointo en ligne : la date du jour est en UTC ; la taille du fichier est limitée par la mémoire de l'onglet.
- Aperçu navigateur (`npm run dev`, sans Tauri) : `api.js` répond avec des données factices (`factice`) ; toute nouvelle commande utile à l'écran doit y avoir sa réponse factice pour les captures. Visite guidée à passer (« Passer »), navigateur en `fr-FR`.
- Windows/WebView2 réserve le glisser-déposer HTML5 aux fichiers : déplacer des éléments à la souris doit se faire avec des événements pointeur, pas `draggable`.
- `cargo test` sans `-p` ne compile pas l'app ; `-p pointo-app` exige `app/dist` (`npm run build`) et WebView2/WebKit.
- Erreurs Rust renvoyées en `String` ; `api.js` les traduit (`messageErreur`) : garder des messages lisibles.
- Verrou de fichier : un fichier d'ancien format ouvert avec un verrou présent s'ouvre en lecture seule sur une copie temporaire migrée ; l'original n'est jamais modifié (`tests_migration_verrou.rs`).
- Les clés d'API sont dans le fichier (`cle_api`), hors annuler/rétablir et hors export complet (commentaire ancien de `pointo-ia/src/lib.rs` parle du gestionnaire Windows : obsolète).

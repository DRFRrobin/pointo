# Architecture

## Couches
1. **`pointo-core`** : modèle et règles métier purs (sans base ni interface), testés seuls. Montants en centimes (`Montant`), dates `jiff::civil`, identifiants typés (`ids.rs`).
2. **`pointo-store`** : le fichier `.pointo` (SQLite / SQLCipher). Type central `Fichier` (`crates/pointo-store/src/lib.rs`) : ouvrir/créer (mot de passe), migrations, verrou multi-PC, transactions, `en_un_lot` (un Ctrl+Z), sauvegardes, journal d'audit. Traduit les tables en types de `pointo-core`.
3. **Crates satellites** (dépendent de core, parfois de store) : `pointo-import` (relevés), `pointo-export`, `pointo-ia` (requêtes IA sans réseau : l'app les envoie), `pointo-mcp` (outils/actions JSON-RPC sur un `Fichier`), `pointo-ocr` (PaddleOCR via ONNX, module téléchargé), `pointo-money` (lecture .mny), `pointo-telephone` (crypto + file des photos reçues).
4. **`app/src-tauri`** (crate `pointo-app`, binaire `pointo`) : commandes Tauri, un module par écran/domaine ; relaie seulement. État partagé `session::Etat` (un seul fichier ouvert, `Etat::avec`).
5. **`app/src`** (Svelte 5) : écrans ; tous les appels Rust passent par `app/src/lib/api.js` (`appeler` → `invoke`, données factices hors Tauri). Voir UI.md.
6. **`app/web`** (crate `pointo-web`, son propre workspace) : Pointo en ligne. Reprend tels quels 17 modules de `app/src-tauri/src` (`#[path]`), compilés en WebAssembly ; `build.rs` génère l'aiguillage depuis leurs `#[tauri::command]`.

Dépendances : core ← store ← (mcp, import utilise core) ← app. `cargo test` sans `-p` exclut l'app (lourde).

## Flux principaux
- **Commande** : composant Svelte → `api.js` (messages d'erreur traduits, barre de chargement pour `LENTES`) → `#[tauri::command]` dans `app/src-tauri/src/<domaine>.rs` (enregistrée dans `main.rs`, `generate_handler!`) → `Etat::avec(|session| …)` → `pointo_store::Fichier` → `pointo_core`.
- **Commande, version web** : `api.js` → `lib/web.js` (`appelerWeb`) → moteur WebAssembly (`app/web/src/lib.rs`, `appeler`) → mêmes modules. Le fichier est chargé en mémoire (SQLite memvfs, SQLCipher compris), puis réécrit sur le disque (Chrome/Edge, enregistrement automatique) ou téléchargé. Aucune donnée ne quitte le navigateur.
- **Graphiques** : `rapports.rs` (parts par catégorie racine, plus grosses dépenses) → `lib/graphiques.js` (`regrouper` : parts sous 20 % dans « Autres ») → `Repartition.svelte`, `Barres.svelte`, `Courbe.svelte`.
- **Import** : `pointo-import` lit OFX/QIF/CSV/XLSX → `doublons.rs` → `pointo-store/importation.rs` (Nouvelles / Doublons / À vérifier) → lot annulable, sauvegarde avant.
- **Ticket** : photo (fichier, glisser, téléphone) → `pointo-ia/photo.rs` → IA (`client.rs`/`acp.rs`) ou OCR local (`pointo-ocr`) → `TicketExtrait` + `verifier_coherence` → écran `TicketValidation.svelte` (`app/src-tauri/src/ticket.rs`). Un chèque suit le même chemin (consigne IA dédiée, `pointo-ocr/cheque.rs` en local) ; l'écran propose « émis » / « reçu ».
- **Assistant « Questions »** : `app/src-tauri/src/assistant.rs` boucle modèle ↔ outils `pointo_mcp::appeler` (lecture) et `pointo_mcp::actions` (écriture : manuel / automatique / désactivé → brouillon « À valider »). Discussions stockées (table `discussion` : `historique` du modèle + `messages` affichés ; chaque `Message.historique_avant` permet de reprendre à ce point : « Régénérer » la dernière réponse, « Modifier » un message envoyé, refusés si la suite a des actions appliquées). Bascule sur l'IA de secours si la première échoue (`ia.rs`).
- **IA fournisseurs** (`pointo-ia/client.rs`) : LM Studio, Ollama, compatibles OpenAI (Gemini, Groq, OpenRouter…), Claude API, **agent ACP** (`acp.rs` : `npx claude-agent-acp`, JSON-RPC stdio, abonnement Claude sans clé ; `node.rs` détecte Node). Appels texte balisés : `balisage.rs`.
- **MCP externe** (`app/src-tauri/src/mcp.rs`) : HTTP local `127.0.0.1:7311 POST /mcp` avec jeton Bearer du fichier, ou pont stdio `pointo.exe --mcp` (Claude Desktop, configuré par `claude_desktop.rs`).
- **Téléphone** : QR/code 80 bits → HKDF (clé AES-GCM + id PeerJS) ; la fenêtre ouvre la liaison WebRTC (`app/src/lib/telephone.svelte.js`) ; page d'envoi `site/envoi/` (GitHub Pages) ; Rust déchiffre/vérifie (`pointo-telephone`, `app/src-tauri/src/telephone.rs`).
- **Mise à jour** : plugin updater Tauri, releases signées (`maj.rs`, `docs/MISE_A_JOUR.md`) ; la portable se remplace elle-même.
- **Démarrage** : petite fenêtre `app/public/demarrage.*` (`demarrage.rs`), puis fenêtre principale sans barre Windows (bandeau bleu maison, `BoutonsFenetre.svelte`, `fenetre.rs` mémorise taille/position).

## Décisions techniques
- Tauri 2 + WebView2 ; fenêtre sans décoration native.
- SQLite embarqué, SQLCipher 4 si protégé (mot de passe, mot de passe mémorisé dans le Gestionnaire d'identification Windows, fichier-clé).
- Jamais de flottant pour un montant (lint `clippy::float_arithmetic`), `unsafe_code = forbid`.
- IA optionnelle : elle propose, l'utilisateur valide ; toute modification IA = sauvegarde + journal + annulable.
- Traduction de l'interface à l'affichage (MutationObserver, `app/src/lib/traduction.js`), clés = texte français.
- Ressources adaptées au PC (`ressources.rs`, `memoire.rs`).
- Commandes Tauri en `#[tauri::command(async)]` : les traitements longs ne figent pas la fenêtre.
- Pointo en ligne sans serveur : moteur dans le navigateur, service worker « cache d'abord » (hors connexion ; une nouvelle version s'applique au 2e chargement). Sans IA, OCR, import, Money, téléphone, MCP, fichier-clé ni sauvegardes.
- Site et Pointo en ligne publiés par `site.yml` à chaque changement de `site/`, `app/` ou `crates/` sur `main`.
- Releases auto, en bêta, quand la version de `Cargo.toml` change sur `main` (`.github/workflows/release.yml`) ; passage en stable à la main (`promouvoir.yml`).

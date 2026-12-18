# Pointo dans le navigateur (prototype)

Pointo complet dans un onglet de Chrome, Edge ou Firefox, sans rien installer : le moteur Rust de
l'application est compilé en WebAssembly et ouvre les vrais fichiers `.pointo`, protégés par mot
de passe compris. Rien ne quitte l'ordinateur : le fichier est lu en mémoire et réécrit sur le
disque à l'enregistrement.

## Comment ça marche

- **Moteur** (`app/web`, crate `pointo-web`) : il reprend tels quels les modules des écrans de
  l'application (`app/src-tauri/src` : comptes, registre, rapports, budgets, échéances, prêts,
  placements, rapprochement…). `build.rs` lit leurs `#[tauri::command]` et génère l'aiguillage :
  une commande ajoutée à l'application est disponible ici sans rien écrire. Le petit crate
  `tauri/` fournit `tauri::command` (sans effet) et `tauri::State` (une simple référence).
- **SQLite** : `rusqlite` en WebAssembly (`sqlite-wasm-rs`) avec SQLCipher, le même chiffrement
  que l'application de bureau. Le fichier est chargé dans le système de fichiers en mémoire de
  SQLite, en journal classique (pas de WAL dans le navigateur).
- **Interface** : la même que l'application (`app/src`). En mode `web`, `lib/api.js` envoie les
  commandes à `lib/web.js`, qui parle au moteur et gère l'ouverture et l'enregistrement des fichiers
  (API d'accès aux fichiers de Chrome et Edge : « Enregistrer » réécrit le fichier choisi, et
  chaque modification est enregistrée automatiquement ; ailleurs, le fichier est téléchargé ou partagé,
  et une copie de reprise est gardée dans le navigateur, `lib/reprise.js`).

## Construire et lancer

Il faut, en plus de l'environnement habituel : la cible Rust `wasm32-unknown-unknown`, `clang`
(LLVM) pour compiler SQLite, et `wasm-bindgen-cli` à la version de `wasm-bindgen` du `Cargo.lock`.

```powershell
rustup target add wasm32-unknown-unknown
winget install LLVM.LLVM
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

Puis, dans `app` :

```powershell
npm run moteur:web   # moteur WebAssembly dans app/web/pkg
npm run dev:web      # http://localhost:1421
npm run build:web    # site statique dans app/dist-web
```

`app/dist-web` se sert tel quel par n'importe quel serveur de fichiers (ou `npx vite preview --mode web`).
L'accès aux fichiers du disque demande une page en `https` ou sur `localhost`.

## Ce qui marche, ce qui manque

Marche : démonstration, nouveau fichier (avec ou sans mot de passe), ouverture d'un fichier de
l'application (chiffré ou non), Accueil, registre (saisie, pointage, annuler/rétablir), pièces
jointes (affichage, ajout), échéancier, rapports, budgets, placements, prêts, rapprochement,
gestion des comptes, catégories, tiers et règles. Un fichier enregistré dans le navigateur s'ouvre
dans l'application de bureau, et inversement.

Pas dans le navigateur (fonctions propres au PC) : assistant IA, lecture des tickets (OCR),
import de relevés, reprise Money, envoi depuis le téléphone, Claude Desktop (MCP), exports,
sauvegardes automatiques, fichier-clé et changement de protection, taux BCE, mises à jour. Ces
fonctions n'apparaissent pas : la liste est dans `app/src/lib/enLigne.js`, et Paramètres ›
Application Windows la présente à l'utilisateur.

Limites du prototype : un fichier très lourd (au-delà de quelques centaines de Mo) est limité par
la mémoire de l'onglet ; la date du jour est celle d'UTC.

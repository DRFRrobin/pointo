<p align="center"><img src="app/public/logo.svg" alt="Logo Pointo" width="96"></p>

# Pointo

**Tenir ses comptes, pointer, rapprocher.** Pointo est un logiciel libre pour Windows, écrit en
Rust, qui reprend la logique de Microsoft Money (comptes, opérations, pointage, rapprochement)
dans un outil moderne, rapide et **entièrement local**. Une IA optionnelle pourra lire les
tickets de caisse photographiés ; le logiciel reste complet sans elle.

> 🚧 **État : étapes 1a, 1b et 1c codées, 1d presque terminée, étape 2 commencée (v0.1.49).** On peut créer un fichier de comptes, saisir au
> clavier un registre (catégories, ventilation, virements, devises, pièces jointes), annuler avec
> Ctrl+Z et importer des relevés OFX, QIF, CSV ou XLSX sans doublon. Ces fonctions sont testées
> automatiquement, **mais pas encore sur de vrais relevés ni lancées sur un Windows réel** : la
> suite (échéances, pointage, rapprochement…) se code étape par étape selon le
> [plan de développement](docs/PLAN_DE_DEVELOPPEMENT.md).

## Principes

- **Local d'abord** : un fichier `.pointo` sur votre PC, aucun compte en ligne, aucune télémétrie.
- **IA optionnelle** : elle propose, vous validez. Tout se fait aussi sans elle.
- **Données ouvertes** : tout s'exporte en CSV, JSON, QIF, OFX.
- **Montants exacts** : stockés en centimes (entiers), jamais en nombres à virgule.

## Architecture

La logique métier est une bibliothèque Rust indépendante de l'interface. L'application Tauri et
le serveur MCP n'en sont que deux clients.

```
pointo/
├── crates/
│   ├── pointo-core     Modèle et règles métier : montants, comptes, opérations, catégories,
│   │                   ventilation, échéances, virements, soldes, pointage, rapprochement
│   ├── pointo-store    Fichier .pointo (SQLite) : schéma, migrations, transactions, sauvegardes
│   ├── pointo-import   Relevés OFX / QIF / CSV, profils de banque, détection des doublons
│   ├── pointo-export   CSV, XLSX, QIF, OFX, JSON, archive ZIP, PDF du récapitulatif
│   ├── pointo-ia       Lecture de tickets via LM Studio (local) ou Claude (lot 2)
│   ├── pointo-mcp      Serveur MCP : outils en lecture + brouillons (lot 2)
│   ├── pointo-ocr      Lecture locale des tickets, sans IA (module téléchargeable)
│   └── pointo-telephone  Tickets envoyés depuis le téléphone : code, photos chiffrées,
│                       vérification, file d'attente, QR code
├── app/
│   ├── src-tauri       Application de bureau Tauri 2 (binaire `pointo`)
│   └── (racine)        Interface web Svelte 5 + Vite : src/, public/, package.json
├── site/               Site GitHub Pages : présentation et page « Envoyer des tickets »
└── docs/               Plan de développement
```

| Crate | Ce qui est déjà là | Étape qui le complète |
|---|---|---|
| `pointo-core` | Montants en centimes et format français, devises ISO, 19 types de comptes, états non pointé / pointé (C) / rapproché (R), ventilation, règles d'affectation, échéances (fréquences, dernier jour du mois, « 2e mardi », jours fériés), virements liés, soldes actuel / pointé / à venir, rapprochement et aide à l'écart | 1a, 1c |
| `pointo-store` | Schéma SQLite (§ 10.2), migrations, verrou de fichier, comptes, registre filtré, catégories, tiers, règles, taux de change, virements, pièces jointes, annuler / rétablir, import en un lot, sauvegardes | 1c, 1d |
| `pointo-import` | Lecteurs OFX, QIF, CSV (profil deviné) et XLSX, encodages, moteur de doublons (montant, ± 3 jours, libellé, un pour un) | profil du vrai relevé |
| `pointo-export` | Format CSV pour Excel français | 1d |
| `pointo-ia` | Réglages, requêtes LM Studio et Claude (sans réseau), préparation de la photo (redressement, contraste, réduction), schéma d'un ticket extrait, contrôles de cohérence | 2 |
| `pointo-mcp` | Protocole MCP (JSON-RPC) et 5 outils : comptes, catégories, recherche, récapitulatif en lecture ; propositions déposées en brouillon dans la boîte « À valider » | 2 |
| `pointo-ocr` | Module facultatif téléchargé depuis les Paramètres (~30 Mo, empreintes SHA-256 dans le code) : PaddleOCR (détection + lecture latine) exécuté par ONNX Runtime chargé à l'activation, remise en lignes, extraction par règles du total, de la date, du commerçant et du moyen de paiement. Les fichiers du module sont construits par le workflow « Module OCR » | 2 |
| `pointo-telephone` | Tickets envoyés depuis le téléphone (4G comprise) : code de 80 bits, clé AES-256-GCM et identifiant de mise en relation PeerJS dérivés par HKDF, déchiffrement et vérification des photos (JPEG/PNG lisibles), file `tickets-recus`, QR code SVG. La liaison WebRTC est ouverte par la fenêtre (`app/src/lib/telephone.svelte.js`) ; la page du téléphone est dans `site/envoi` | 2 |
| `pointo-app` | Fenêtre Tauri : Accueil, Registre, Importer, Catégories, Règles, Taux de change, Comptes | 1c, 1d |

## Développer

### Prérequis (Windows 10 / 11)

1. [Rust](https://rustup.rs) (version stable, 1.90 ou plus récente).
2. Les [outils de compilation C++ de Visual Studio](https://visualstudio.microsoft.com/fr/visual-cpp-build-tools/)
   (charge de travail « Développement Desktop en C++ »).
3. WebView2 (déjà présent sur Windows 10 à jour et Windows 11).
4. [Node.js](https://nodejs.org) 22 ou plus récent (interface Svelte).
5. Pour lancer l'application en mode développement : `cargo install tauri-cli --version "^2" --locked`.

### Commandes

```powershell
cargo test                      # tests des bibliothèques (rapide)
cargo clippy --workspace --all-targets
cargo fmt --all
cd app && npm ci                # une seule fois : dépendances de l'interface
cd app && npm run build         # construit app/dist, requis avant de compiler pointo-app
cargo tauri dev                 # lance l'application avec rechargement (depuis app/src-tauri)
cargo tauri build               # installateurs MSI et NSIS (depuis app/src-tauri)
```

`cargo test` et `cargo build` sans `-p` ne compilent que les bibliothèques, pour rester rapides ;
l'application se construit avec `-p pointo-app`.

## Choix techniques retenus

Ce sont les propositions par défaut du cahier des charges (§ 11.3), appliquées en attendant
une décision contraire :

- **Interface : Tauri 2** (cœur Rust + interface web dans WebView2). L'interface est en Svelte 5 + Vite (proposition par défaut, à confirmer).
- **Stockage : SQLite** embarqué, un fichier `.pointo` par dossier de comptes.
- **Licence : GPL-3.0** ou ultérieure.
- **Lecture locale des tickets : PaddleOCR + ONNX Runtime** (Apache-2.0 et MIT), plutôt que
  Tesseract : bien meilleur sur des photos de tickets, et assez rapide sur un petit PC
  (1 à 3 s par ticket). Hors de l'installateur : on le télécharge dans les Paramètres.
- **Langue** : interface, documentation et code en français (vocabulaire métier repris du
  cahier des charges : `Compte`, `Operation`, `EtatPointage`…).

## Contribuer

Voir [CONTRIBUTING.md](CONTRIBUTING.md). Ne publiez jamais de relevé bancaire réel : les jeux
de test sont anonymisés.

## Licence

Pointo est un logiciel libre distribué sous la licence publique générale GNU, version 3 ou
ultérieure ([GPL-3.0-or-later](LICENSE)). Toute version dérivée doit rester libre.

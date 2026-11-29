<p align="center"><img src="app/public/logo.svg" alt="Logo Pointo" width="96"></p>

# Pointo

**Tenir ses comptes, pointer, rapprocher.** Pointo est un logiciel libre pour Windows, écrit en
Rust, qui reprend la logique de Microsoft Money (comptes, opérations, pointage, rapprochement)
dans un outil moderne, rapide et **entièrement local**. Une IA optionnelle pourra lire les
tickets de caisse photographiés ; le logiciel reste complet sans elle.

> 🚧 **État : squelette (v0.1.0).** Les structures de données et les règles métier de base
> sont en place et testées ; l'interface n'est qu'une page de démonstration. La suite se code
> étape par étape en suivant le [plan de développement](docs/PLAN_DE_DEVELOPPEMENT.md).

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
│   └── pointo-mcp      Serveur MCP : outils en lecture + brouillons (lot 2)
├── app/
│   ├── src-tauri       Application de bureau Tauri 2 (binaire `pointo`)
│   └── (racine)        Interface web Svelte 5 + Vite : src/, public/, package.json
└── docs/               Plan de développement
```

| Crate | Ce qui est déjà là | Étape qui le complète |
|---|---|---|
| `pointo-core` | Montants en centimes et format français, devises ISO, 19 types de comptes, états non pointé / pointé (C) / rapproché (R), ventilation, règles d'affectation, échéances (fréquences, dernier jour du mois, « 2e mardi », jours fériés), virements liés, soldes actuel / pointé / à venir, rapprochement et aide à l'écart | 1a, 1c |
| `pointo-store` | Schéma SQLite complet (§ 10.2), migrations versionnées, catégories par défaut, comptes et opérations | 1a, 1d |
| `pointo-import` | Lecteur CSV par profil, détection du format, moteur de doublons (montant, ± 3 jours, libellé, un pour un) | 1b |
| `pointo-export` | Format CSV pour Excel français | 1d |
| `pointo-ia` | Réglages, schéma d'un ticket extrait, contrôles de cohérence | 2 |
| `pointo-mcp` | Liste des outils et règle « lecture + brouillons seulement » | 2 |
| `pointo-app` | Fenêtre Tauri, commandes `version` et `accueil`, icônes du logo | 1a |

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
- **Langue** : interface, documentation et code en français (vocabulaire métier repris du
  cahier des charges : `Compte`, `Operation`, `EtatPointage`…).

## Contribuer

Voir [CONTRIBUTING.md](CONTRIBUTING.md). Ne publiez jamais de relevé bancaire réel : les jeux
de test sont anonymisés.

## Licence

Pointo est un logiciel libre distribué sous la licence publique générale GNU, version 3 ou
ultérieure ([GPL-3.0-or-later](LICENSE)). Toute version dérivée doit rester libre.

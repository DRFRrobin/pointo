<p align="center"><img src="app/public/logo.svg" alt="Logo Pointo" width="96"></p>

# Pointo

**Tenir ses comptes, pointer, rapprocher.** Pointo est un logiciel libre pour Windows, écrit en
Rust, qui reprend la logique de Microsoft Money (comptes, opérations, pointage, rapprochement)
dans un outil moderne, rapide et **entièrement local**. Une IA optionnelle peut lire les
tickets de caisse photographiés et répondre à vos questions ; le logiciel reste complet sans elle.

<p align="center">
  🌐 <strong>Site de Pointo : <a href="https://drfrrobin.github.io/pointo/">drfrrobin.github.io/pointo</a></strong>
  &nbsp;·&nbsp;
  ⬇️ <a href="https://github.com/DRFRrobin/pointo/releases/latest">Télécharger la dernière version</a>
</p>

> **État : version 0.2, étapes 1 à 3 du [plan de développement](docs/PLAN_DE_DEVELOPPEMENT.md) codées.**
> Le registre, l'import des relevés, le pointage, le rapprochement, les échéances, les rapports,
> les budgets, les prêts, les placements, la lecture des tickets et la reprise des fichiers
> Microsoft Money sont en place et testés automatiquement (Linux et Windows en CI). Pointo est
> encore jeune (versions **0.2**) : gardez une sauvegarde de vos données. Restent notamment la
> signature de code Windows et les canaux de mise à jour Stable / Bêta.

## Installer

Chaque version est publiée sur la [page des releases](https://github.com/DRFRrobin/pointo/releases/latest)
(Windows 10 ou 11, 64 bits) sous trois formes :

| Fichier | Pour qui |
|---|---|
| `Pointo_<version>_x64-setup.exe` | Installateur classique (NSIS), conseillé |
| `Pointo_<version>_x64_fr-FR.msi` | Installateur MSI, pour un déploiement géré |
| `Pointo_<version>_x64_portable.exe` | Version portable : un seul fichier, sans installation (clé USB) |

Les fichiers ne sont **pas encore signés** par un certificat de code (la publication est prête à
le faire : [docs/SIGNATURE_WINDOWS.md](docs/SIGNATURE_WINDOWS.md)) : Windows SmartScreen peut
afficher « Windows a protégé votre ordinateur » ; cliquez sur « Informations complémentaires »
puis « Exécuter quand même ». WebView2 est requis (déjà présent sur Windows 10 à jour et
Windows 11).

**Mise à jour automatique** : au démarrage (et avec le bouton ⟳), Pointo vérifie s'il existe une
version plus récente et propose de l'installer. Les mises à jour sont signées et vérifiées avant
d'être lancées ; la version portable se remplace elle-même. Détails dans
[docs/MISE_A_JOUR.md](docs/MISE_A_JOUR.md).

## Ce que fait Pointo

**Comptes et registre**
- Un fichier `.pointo` par dossier de comptes, créé avec un **assistant** (emplacement et devise,
  protection, premiers comptes avec leur solde d'ouverture). 19 types de comptes, devises ISO.
- Registre au clavier façon Money : formulaire de saisie ancré (Dépense, Recette, Virement,
  Ventilée), raccourcis de date, petits calculs dans le montant,
  catégorie choisie en tapant, ventilation (y compris vers un autre compte), virements liés,
  pièces jointes. Ctrl+Z annule, et un journal garde l'historique des modifications.
- Vues rapides et filtres mémorisés par compte, solde actuel, pointé et prévu en fin de mois,
  courbe du solde prévu sur 60 jours.
- Barre latérale avec tous les comptes et le patrimoine, Précédent / Suivant, recherche
  universelle (Ctrl+K).

**Import, pointage, rapprochement**
- Import des relevés **OFX, QIF, CSV et XLSX** (profil de banque deviné, encodages) sans doublon,
  catégorisation par règles ou par l'IA.
- **Reprise directe d'un fichier Microsoft Money (.mny)** (bêta), mot de passe compris : comptes,
  opérations, ventilations, virements et échéances. Le fichier Money n'est jamais modifié.
- Pointage (C) et rapprochement (R) depuis le registre, pré-rempli d'après le dernier relevé
  importé, avec aide à la recherche d'écart.

**Échéances, budgets, rapports**
- Échéancier (fréquences, dernier jour du mois, « 2e mardi », jours fériés) avec vue calendrier,
  abonnements détectés.
- Budgets mensuels ou annuels par catégorie, avec report et alertes.
- Rapports : où va mon argent, évolution mois par mois, revenus et dépenses, qui je paie,
  évolution du patrimoine, prévision de trésorerie jusqu'à 12 mois. Accueil en modules
  personnalisables, avec les points à vérifier (montants inhabituels, frais nouveaux…).
- **Prêts** : tableau d'amortissement, mensualités inscrites automatiquement et ventilées
  (intérêts, assurance, capital). **Placements** titre par titre : PRU, plus-values, dividendes.

**Tickets de caisse et IA (facultatifs)**
- Lecture d'un ticket photographié, puis écran de validation : par l'IA (LM Studio sur le PC,
  Claude, ou l'agent ACP de Claude lancé sur le PC avec Node.js) ou par un **module local sans IA** (PaddleOCR, téléchargé à la demande depuis les
  Paramètres).
- **IA par défaut et IA de secours** : on range les IA dans l'ordre (Paramètres › Intelligence artificielle) ;
  si la première ne répond pas (logiciel fermé, délai, quota, clé refusée), Pointo bascule sur la suivante et le dit.
- **Photos envoyées depuis le téléphone** : Pointo affiche un QR code, le téléphone (même en 4G)
  envoie les photos chiffrées de bout en bout par une liaison directe, sans rien stocker en chemin
  et sans ouvrir de port sur le PC. Page d'envoi : [drfrrobin.github.io/pointo/envoi](https://drfrrobin.github.io/pointo/envoi/).
- **Discussion avec l'assistant** en français (« Combien ai-je dépensé en restaurants cette
  année ? », « Classe mes achats Picard en Alimentation », un ticket en photo) : Pointo calcule,
  cite les opérations, et modifie les comptes si vous l'avez permis (à confirmer, automatique ou
  désactivé ; chaque modification s'annule). Il lit aussi les justificatifs joints aux
  opérations (factures PDF, photos de tickets). Les discussions sont enregistrées dans le fichier.
- **Claude Desktop branché sur Pointo** (serveur **MCP**, bouton « Connecter Claude Desktop ») :
  Claude consulte les comptes et leurs justificatifs (PDF, photos) et, si vous l'avez permis, catégorise, ajoute une opération (un
  ticket en photo) ou crée une catégorie, avec votre confirmation ou tout de suite (sauvegarde,
  journal, annulation). En lecture seule, ses propositions vont dans la boîte « À valider ».

**Sécurité et données**
- **Chiffrement du fichier** (AES-256, SQLCipher), sauvegardes comprises : mot de passe, mot de
  passe mémorisé sur ce PC (Gestionnaire d'identification de Windows), fichier-clé, ou les deux.
- Sauvegardes automatiques, et exports CSV (Excel), XLSX, QIF, OFX, archive ZIP complète
  (CSV et JSON) et PDF du récapitulatif.

## Principes

- **Local d'abord** : un fichier `.pointo` sur votre PC, aucun compte en ligne, aucune télémétrie.
- **IA optionnelle** : elle propose, vous validez. Tout se fait aussi sans elle.
- **Données ouvertes** : tout s'exporte en CSV, XLSX, JSON, QIF, OFX. Le format du fichier est
  décrit dans [docs/FORMAT_FICHIER.md](docs/FORMAT_FICHIER.md).
- **Montants exacts** : stockés en centimes (entiers), jamais en nombres à virgule.

## Architecture

La logique métier est une bibliothèque Rust indépendante de l'interface. L'application Tauri et
le serveur MCP n'en sont que deux clients.

```
pointo/
├── crates/
│   ├── pointo-core       Modèle et règles métier : montants, comptes, opérations, catégories,
│   │                     ventilation, échéances, virements, soldes, pointage, rapprochement,
│   │                     budgets, prévision, prêts, placements, anomalies, abonnements
│   ├── pointo-store      Fichier .pointo (SQLite / SQLCipher) : schéma, migrations, journal,
│   │                     annuler / rétablir, sauvegardes, reprise Money
│   ├── pointo-import     Relevés OFX / QIF / CSV / XLSX, profils de banque, doublons
│   ├── pointo-export     CSV, XLSX, QIF, OFX, JSON, archive ZIP, PDF du récapitulatif
│   ├── pointo-ia         Tickets, catégorisation et questions via LM Studio (local) ou Claude
│   ├── pointo-mcp        Serveur MCP : outils en lecture, brouillons, actions vérifiées
│   ├── pointo-ocr        Lecture locale des tickets, sans IA (module téléchargeable)
│   ├── pointo-money      Lecture des fichiers Microsoft Money (.mny), en lecture seule
│   └── pointo-telephone  Tickets envoyés depuis le téléphone : code, photos chiffrées,
│                         vérification, file d'attente, QR code
├── app/
│   ├── src-tauri         Application de bureau Tauri 2 (binaire `pointo`)
│   └── (racine)          Interface web Svelte 5 + Vite : src/, public/, package.json
├── site/                 Site GitHub Pages : présentation et page « Envoyer des tickets »
├── outils/               Construction du module OCR, signature Windows
└── docs/                 Plan de développement, format du fichier, mise à jour automatique
```

| Crate | Contenu |
|---|---|
| `pointo-core` | Montants en centimes et format français, devises ISO, 19 types de comptes, états non pointé / pointé (C) / rapproché (R), ventilation, règles d'affectation, échéances, virements liés, soldes, rapprochement et aide à l'écart, budgets, prévision de trésorerie, amortissement des prêts (au centime, sans virgule flottante), placements (PRU, plus-values), anomalies et abonnements, taux BCE |
| `pointo-store` | Schéma SQLite et migrations, chiffrement SQLCipher, verrou de fichier, registre filtré, catégories, tiers, règles, taux de change, virements, pièces jointes, journal des modifications, annuler / rétablir, import en un lot, sauvegardes, reprise d'un fichier Money |
| `pointo-import` | Lecteurs OFX, QIF, CSV (profil deviné) et XLSX, encodages, moteur de doublons (montant, ± 3 jours, libellé, un pour un) |
| `pointo-export` | CSV pour Excel français, XLSX, QIF, OFX, archive ZIP (CSV et JSON), PDF du récapitulatif |
| `pointo-ia` | Réglages, requêtes LM Studio et Claude, agent ACP (adaptateur `claude-agent-acp` lancé par npx, JSON-RPC sur l'entrée et la sortie, outils de l'agent refusés), préparation de la photo (redressement, contraste, réduction), extraction d'un ticket et contrôles de cohérence, catégorisation des imports, assistant de questions |
| `pointo-mcp` | Protocole MCP (JSON-RPC) et ses outils : comptes, catégories, recherche, total, récapitulatif et lecture des justificatifs (texte des PDF extrait sur le PC, images) en lecture ; propositions déposées en brouillon dans la boîte « À valider » (lecture seule) ou actions vérifiées (catégoriser, ajouter une opération, créer ou renommer une catégorie) selon le réglage |
| `pointo-ocr` | Module facultatif téléchargé depuis les Paramètres (~30 Mo, empreintes SHA-256 dans le code) : PaddleOCR exécuté par ONNX Runtime, extraction par règles du total, de la date, du commerçant et du moyen de paiement. Les fichiers du module sont construits par le workflow « Module OCR » |
| `pointo-money` | Déchiffrement des bases MSISAM (MD5 ou SHA-1, RC4) et lecteur Jet 4 en lecture seule, vérifié sur un vrai fichier Money |
| `pointo-telephone` | Code de 80 bits, clé AES-256-GCM et identifiant de mise en relation PeerJS dérivés par HKDF, déchiffrement et vérification des photos (JPEG/PNG), file `tickets-recus`, QR code SVG. La liaison WebRTC est ouverte par la fenêtre (`app/src/lib/telephone.svelte.js`) ; la page du téléphone est dans `site/envoi` |
| `pointo-app` | Fenêtre Tauri : Accueil, registre, échéancier, rapports, budgets, import, rapprochements, placements, prêts, questions, catégories et tiers, règles, devises, exports, chiffrement, paramètres |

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
(cd app && npm ci)              # une seule fois : dépendances de l'interface
(cd app && npm test)            # tests de l'interface et vérification du CHANGELOG
(cd app && npm run build)       # construit app/dist, requis avant de compiler pointo-app
cargo tauri dev                 # lance l'application avec rechargement (depuis app/src-tauri)
cargo tauri build               # installateurs MSI et NSIS (depuis app/src-tauri)
```

`cargo test` et `cargo build` sans `-p` ne compilent que les bibliothèques, pour rester rapides ;
l'application se construit avec `-p pointo-app`.

### Versions et publication

Chaque pull request incrémente la version de patch et ajoute sa section datée au
[CHANGELOG](CHANGELOG.md), qui s'affiche aussi dans Paramètres › Journal des modifications.
Quand la version de `Cargo.toml` change dans `main`, le workflow **Release** construit les
installateurs et la version portable, les signe pour la mise à jour automatique et publie la
release. Le site est publié par le workflow **Site**.

## Choix techniques retenus

- **Interface : Tauri 2** (cœur Rust + interface web dans WebView2), en Svelte 5 + Vite.
- **Stockage : SQLite** embarqué (SQLCipher quand le fichier est protégé), un fichier `.pointo`
  par dossier de comptes.
- **Licence : GPL-3.0** ou ultérieure.
- **Lecture locale des tickets : PaddleOCR + ONNX Runtime** (Apache-2.0 et MIT), plutôt que
  Tesseract : bien meilleur sur des photos de tickets, et assez rapide sur un petit PC
  (1 à 3 s par ticket). Hors de l'installateur : on le télécharge dans les Paramètres.
- **Langue** : interface, documentation et code en français (vocabulaire métier repris du
  cahier des charges : `Compte`, `Operation`, `EtatPointage`…).

## Contribuer

Voir [CONTRIBUTING.md](CONTRIBUTING.md). Pour une faille de sécurité, suivez
[SECURITY.md](SECURITY.md) plutôt que d'ouvrir un ticket public. Ne publiez jamais de relevé bancaire réel : les jeux
de test sont anonymisés.

## Licence

Pointo est un logiciel libre distribué sous la licence publique générale GNU, version 3 ou
ultérieure ([GPL-3.0-or-later](LICENSE)). Toute version dérivée doit rester libre.

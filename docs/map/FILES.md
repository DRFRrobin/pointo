# Fichiers (arborescence commentée)

Interface Svelte (`app/src`) : voir UI.md. Schéma de base : DATA.md.

## Racine
- `Cargo.toml` : workspace, version unique, dépendances partagées, lints (`unsafe` interdit, flottants signalés).
- `CHANGELOG.md` : notes utilisateur par version (release + Paramètres › Journal). `README.md`, `CONTRIBUTING.md`, `SECURITY.md` (signaler une faille), `deny.toml` (cargo-deny), `rustfmt.toml`.
- `docs/` : `FORMAT_FICHIER.md`, `MISE_A_JOUR.md`, `SIGNATURE_WINDOWS.md` (certificat de code et secrets), `PLAN_DE_DEVELOPPEMENT.md` (étapes, exigences F-xx), `map/` (cette carte).
- `.github/workflows/` : `ci.yml` (format, bibliothèques, application, Pointo en ligne, dépendances), `build.yml` (installateur Windows), `release.yml` (publication auto en bêta), `promouvoir.yml` (bêta → stable, à la main ; scripts dans `outils/versions/`), `module-ocr.yml` (construit le module OCR), `site.yml` (GitHub Pages : site + Pointo en ligne sous `app/`). `dependabot.yml` (actions, Cargo, Cargo de `app/web`, npm ; mensuel). `protection-main.json` (règles de `main` à importer dans GitHub, voir `docs/REGLAGES_DEPOT.md`). `pull_request_template.md`, `ISSUE_TEMPLATE/`.
- `outils/module-ocr/` : scripts Python de construction du module OCR (dictionnaire, ticket d'essai).
- `outils/versions/` : `canal-beta.sh` (fichiers du canal Bêta), `notes.mjs` (notes regroupées à la promotion).
- `outils/signature/` : scripts PowerShell de signature Windows, appelés par `release.yml` seulement si les secrets existent.
- `site/` : site GitHub Pages (`index.html`, `style.css`, `images/` captures claires et sombres, `polices/`) ; `site/envoi/` page téléphone (`envoi.js`, `protocole.js` + tests, `peerjs.min.js`).

## crates/pointo-core/src (métier pur)
- `lib.rs` réexports · `montant.rs` `Montant`, `Devise`, format FR · `date.rs` habillage `jiff` · `ids.rs` identifiants typés · `erreur.rs`.
- `compte.rs` 19 types de comptes · `carte.rs` débit différé · `operation.rs` opérations, `EtatPointage` · `ventilation.rs` (lignes catégorie ou virement) · `virement.rs`.
- `categorie.rs` 2 niveaux · `tiers.rs` + saisie semi-auto · `regle.rs` affectation sans IA.
- `solde.rs` soldes et totaux · `rapprochement.rs` pointage, aide à l'écart · `recapitulatif.rs` · `analyse.rs` calculs des rapports.
- `echeance.rs` échéancier (fréquences, fériés) · `prevision.rs` solde prévu jour par jour · `budget.rs` · `objectif.rs` progression d'un objectif d'épargne · `pret.rs` amortissement au centime · `placement.rs` PRU, plus-values.
- `anomalie.rs` alertes Accueil · `abonnement.rs` détection · `programmes.rs` chemin complet des programmes lancés · `change.rs` conversions · `bce.rs` taux BCE.

## crates/pointo-store/src (fichier .pointo)
- `lib.rs` : `Fichier` (créer/ouvrir, mot de passe, verrou, `en_un_lot`, `enregistrer`, comptes, catégories…). `migrations.rs` + `../migrations/*.sql`. `conversion.rs` énumérations ↔ texte.
- `operations.rs` registre, filtres · `virements.rs` · `referentiel.rs` catégories/tiers/règles · `regles_historique.rs` règles appliquées aux opérations déjà enregistrées (`tests_regles.rs`) · `taux.rs` · `pieces.rs` pièces jointes (photo/PDF).
- `importation.rs` profils CSV, analyse, lot · `releves.rs` dernier solde OFX · `rapprochements.rs` · `audit.rs` journal d'audit · `journal.rs` annuler/rétablir.
- `echeances.rs` · `budgets.rs` · `objectifs.rs` · `prets.rs` · `placements.rs` · `abonnements.rs` propositions écartées · `rangement.rs` rubriques de comptes, tri, compte par défaut.
- `brouillons.rs` boîte « À valider » · `discussions.rs` assistant · `exemples_ia.rs` · `cles_api.rs` clés IA et jeton MCP.
- `sauvegarde.rs` sauvegardes horodatées, paliers (`elaguer`), limite de place (`hors_limite`) · `verrou.rs` (F-03) · `recents.rs` · `export.rs` export complet · `demo.rs` fichier de démo · `reprise_money.rs` import .mny.
- `../examples/grosse_demo.rs` : génère un gros fichier fictif (`<chemin.pointo> [années]`) pour les essais de charge.
- `tests_*.rs` : tests par étape (1a…1d), perf/bancs, risques de corruption, optimisations.

## Autres crates
- `pointo-import/src` : `lib.rs` (entrée, détection format) · `formats/{csv,ofx,qif,xlsx,texte}.rs` · `doublons.rs`. Tests : `tests/` + jeux anonymisés `tests/donnees/`.
- `pointo-export/src` : `operations.rs` CSV/XLSX/QIF/OFX d'un compte · `archive.rs` ZIP complet · `zip.rs` ZIP sans dépendance · `pdf.rs` PDF du récapitulatif.
- `pointo-ia/src` : `lib.rs` `ReglagesIa`, `TicketExtrait`, `verifier_coherence` · `client.rs` requêtes fournisseurs · `acp.rs` agent ACP · `node.rs` · `assistant.rs` prompt/outils de l'assistant · `balisage.rs` appels d'outils en texte · `categorisation.rs` · `photo.rs` · `langue.rs`. Tests ACP : `tests/agent_acp.rs` (faux adaptateur).
- `pointo-mcp/src` : `lib.rs` protocole + outils de lecture (`appeler`) · `actions.rs` actions d'écriture vérifiées · `pieces.rs` lecture des justificatifs pour l'IA · `guide.rs` outil `consulter_guide` · `tests.rs`.
- `pointo-ocr/src` : `module.rs` fichiers téléchargeables + SHA-256 · `moteur.rs` ONNX Runtime · `detection.rs`, `reconnaissance.rs`, `lignes.rs` · `extraction.rs` total/date/commerçant (bascule sur `cheque.rs` si mentions de chèque) · `cheque.rs` chèque (montant en chiffres et en lettres, bénéficiaire, date, n° imprimé ou bande CMC7, titulaire) · `commerce.rs` genre de commerce.
- `pointo-money/src` : `chiffrement.rs` MSISAM (RC4) · `jet.rs` lecteur Jet 4 · `money.rs` tables utiles. Tests : `tests/lecture.rs`, `tests/donnees/exemple.mny`.
- `pointo-telephone/src` : `lib.rs` code, HKDF · `chiffrement.rs` AES-GCM · `photo.rs` vérification JPEG/PNG · `file.rs` file `tickets-recus` · `qr.rs` QR SVG.

## app/src-tauri (crate pointo-app)
- `tauri.conf.json` (id `fr.pointo.app`, associations de fichiers, bundles), `capabilities/` (`default.json` fenêtre principale, `demarrage.json` écran de démarrage), `build.rs`, `installateur/` (NSIS `hooks.nsh`, `French.nsh` et `English.nsh` (mêmes chaînes ; l'anglais sert aux autres langues de Windows), images BMP + générateur).
- `src/main.rs` : modules, `generate_handler!` (toutes les commandes), démarrage, `--mcp`.
- `lecture.rs` : lecture d'un fichier choisi avec taille maximale, `chemin_reseau`.
- Session et fichier : `session.rs` (`Etat`, `Session`) · `nouveau_fichier.rs` assistant de création · `chiffrement.rs` protection · `association.rs`, `icone_fichiers.rs` .pointo dans Windows.
- Fenêtre : `fenetre.rs` taille/position · `demarrage.rs` écran de démarrage · `ressources.rs`, `memoire.rs` profil PC · `maj.rs` mise à jour et canal (`maj.json`) · `journal_erreurs.rs` journal d'erreurs local et diagnostic · `rappels.rs` échéances annoncées par Windows (notifications programmées, un groupe par fichier).
- Registre et comptes : `commandes.rs` Accueil et comptes (partagé avec la version web) · `registre.rs` opérations, référentiels · `comptes.rs` formulaire · `navigation.rs` barre latérale, recherche · `rangement.rs` · `fiches.rs` catégories et tiers · `prevision.rs`.
- Écrans métier : `import.rs` · `rapprochement.rs` · `echeances.rs` · `recapitulatif.rs` · `rapports.rs` · `budgets.rs` · `objectifs.rs` · `prets.rs` · `placements.rs` · `abonnements.rs` · `anomalies.rs` · `exports.rs` · `bce.rs` · `money.rs` reprise .mny.
- IA : `ia.rs` réglages, ordre/secours · `assistant.rs` onglet Questions · `ticket.rs` validation ticket · `ocr.rs` module local · `brouillons.rs` « À valider » · `partage.rs` PDF d'une discussion · `mcp.rs` serveur MCP · `claude_desktop.rs` · `telephone.rs`.

## app/web (Pointo en ligne, crate pointo-web)
- `build.rs` liste `MODULES` et aiguillage généré, `POINTO_VERSION` · `src/lib.rs` fonctions exposées au navigateur (`appeler`, `charger`, `nouveau`, `exporter`, `piece`…) · `src/session.rs` équivalent de `Etat`.
- `tauri/` et `macros/` : remplaçants vides de `tauri::command` et `tauri::State` · `construire.mjs` (`npm run moteur:web`, sortie `app/web/pkg`, non versionnée).
- `src/bin/moteur_parcours.rs` (feature `parcours`) : moteur natif des parcours automatiques ; `app/parcours/` : parcours Playwright (`pointo.js`, `*.parcours.js`), voir son README.

## app (outillage)
- `package.json` (scripts `dev`, `build`, `test`, `verifier`, `moteur:web`, `dev:web`, `build:web`), `eslint.config.js`, `jsconfig.json` et `types/` (svelte-check), `vite.config.js` (mode `web` : service worker, manifeste), `index.html`.
- `scripts/verifier-commandes.mjs` : contrôle noms/paramètres `api.js` ↔ commandes Rust. `scripts/extraire-textes.mjs` : textes non traduits.
- `public/` : `demarrage.{html,css,js}`, logo.

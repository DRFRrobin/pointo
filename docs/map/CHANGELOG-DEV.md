# Journal de développement (30 dernières entrées)

Format : `AAAA-MM-JJ` · quoi · fichiers principaux. Notes utilisateur : `CHANGELOG.md`.

- 2027-01-01 · 0.2.32 : améliorations de l'audit réunies : objectifs d'épargne (migration 0019), règles sur montant et compte, historique (0018), modification groupée, rappels Windows, verrouillage, canal Bêta, signature prête, diagnostic, limite des sauvegardes, usage de l'IA, grille ARIA du registre, écrans à la demande, ESLint et svelte-check, parcours Playwright, traductions contrôlées · `objectifs.rs`, `regles_historique.rs`, `rappels.rs`, `journal_erreurs.rs`, `maj.rs`, `lib/ecrans.js`, `lib/verrouillage.js`, `app/parcours/`, `outils/`
- 2027-01-01 · 0.2.31 : notes de version sans « non utilisable au quotidien », `zbus`, `zvariant` et `field-offset` à jour · `release.yml`, `Cargo.lock`
- 2026-12-22 · 0.2.30 : audit de sécurité : déclencheurs du fichier remis d'origine et rejeu limité, chemins réseau des discussions oubliés, programmes par chemin complet, adresses IA, limites de taille, MCP, CSP, actions épinglées · `migrations.rs` (`assainir`), `journal.rs`, `lecture.rs`, `programmes.rs`, `client.rs`, `xlsx.rs`, `mcp.rs`, `vite.config.js`, `.github/`
- 2026-12-22 · 0.2.29 : virements vers des bénéficiaires externes (une opération, tiers `beneficiaire`, moyen `virement` ; `externe` dans les DTO, `marquer_beneficiaire` à la saisie) · migration 0017, `referentiel.rs`, `registre.rs`, `fiches.rs`, `FormulaireSaisie.svelte`, `CategoriesTiers.svelte`
- 2026-12-19 · 0.2.28 : reprise Money : échéances à partir du jour de la reprise (`dates_passees`) · `reprise_money.rs`, `RepriseMoney.svelte`
- 2026-12-19 · 0.2.27 : rappels en retard réunis par échéance (mémoire de la fenêtre) · `echeances.rs`, `anomalies.rs`, `rapports.rs`, `Echeances.svelte`, `Accueil.svelte`
- 2026-12-19 · 0.2.26 : reprise Money : virements (`grftt` 2/4, annulée = 0x100), séries d'échéances, titres, types et banques · `pointo-money/src/money.rs`, `pointo-store/src/{reprise_money,placements}.rs`, `RepriseMoney.svelte`
- 2026-12-19 · 0.2.25 : champs de l'étape Comptes sans chevauchement · `NouveauFichier.svelte`
- 2026-12-18 · 0.2.24 : enregistrements en file dans Pointo en ligne, « dernière version » selon le numéro · `lib/web.js`, `release.yml`
- 2026-12-18 · 0.2.23 : en ligne sur téléphone et tablette, installation, copies de reprise · `web.css`, `BarreBas.svelte`, `Installation.svelte`, `lib/{appareil.svelte,installer,reprise,fiches,web}.js`, `vite.config.js`, `app/web/images/`
- 2026-12-18 · 0.2.22 : Pointo en ligne sans les fonctions propres au PC · `lib/enLigne.js`, `lib/{parametres,guide,web}.js`, `App.svelte`, `Parametres.svelte`
- 2026-12-18 · 0.2.21 : ergonomie (bouton « Nouveau », Ctrl+K élargi, annonces, en-têtes harmonisés, animations, glisser un relevé) · `App.svelte`, `lib/{recherche,annonces.svelte,maconnerie}.js`, `app.css`, écrans `app/src/*.svelte`
- 2026-12-18 · Carte mise à jour (Pointo en ligne, graphiques, audit) · `docs/map/*`
- 2026-12-18 · 0.2.20 : publication de Pointo en ligne (PR 130, moteur WebAssembly, nouveau site) et des graphiques de dépenses (PR 129) · `app/web/`, `app/src-tauri/src/{commandes,rapports}.rs`, `lib/{web,graphiques}.js`, `Repartition.svelte`, `site/`
- 2026-12-18 · 0.2.19 : publication de l'audit (PR 128) : commandes asynchrones, transactions, bornes, QIF multi-comptes refusé, CSV sans formules, ACP épinglé en 0.116.0 · `Cargo.toml`, `CHANGELOG.md`
- 2026-12-13 · 0.2.18 : chèques lus (IA + OCR local : montant chiffres/lettres, bénéficiaire, date, numéro), chèque émis/reçu, `numero` dans les actions de l'assistant · `pointo-ocr/src/cheque.rs`, `pointo-ia/src/{lib,client,assistant}.rs`, `pointo-mcp/src/actions.rs`, `TicketValidation.svelte`, `lib/carteAction.js`
- 2026-12-13 · 0.2.17 : modifier un message envoyé à l'assistant (commande `modifier_question`, `Demande::Modifier`) · `app/src-tauri/src/assistant.rs`, `app/src/Assistant.svelte`, `lib/discussion.svelte.js`, `lib/assistant.js`
- 2026-12-13 · Création de la carte du projet · `docs/map/*`
- 2026-12-10 · Discussion : saisie pleine largeur, bouton « Aller en bas » · `app/src/Assistant.svelte`
- 2026-12-10 · 0.2.16 : compte par défaut, échéances par l'assistant, guide pour l'IA, cartes de propositions, glisser au pointeur · `pointo-mcp/src/{actions,guide}.rs`, `pointo-store/src/rangement.rs`, `app/src/{Comptes,Assistant}.svelte`, `lib/carteAction.js`
- 2026-12-10 · 0.2.15 : envoi de PDF depuis le téléphone · `crates/pointo-telephone`, `site/envoi`, `lib/telephone.svelte.js`
- 2026-12-10 · 0.2.14 : tickets de commandes en ligne (total payé), écart articles/total · `pointo-ia`, `pointo-ocr/src/extraction.rs`
- 2026-12-10 · 0.2.13 : partager une discussion en PDF · `app/src-tauri/src/partage.rs`, `lib/pdfDiscussion.js`
- 2026-12-10 · 0.2.11 : virement natif par l'IA ; bandeau du haut toujours utilisable · `pointo-mcp/src/actions.rs`, `lib/bandeauModal.js`
- 2026-12-10 · 0.2.10 : barre de titre intégrée à la barre bleue · `BoutonsFenetre.svelte`, `fenetre.rs`, `lib/fenetre.js`

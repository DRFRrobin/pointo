# Données, formats et API

Détail des tables et de la clé SQLCipher : `docs/FORMAT_FICHIER.md` (à tenir à jour en même temps).

## Conventions de stockage
- Montants : entiers dans la plus petite unité (centimes) ; `pointo_core::Montant`. Taux de change : `taux_micro` (millionièmes). Taux de prêt : points de base. Quantités de titres : dix-millièmes.
- Dates : texte `AAAA-MM-JJ`. États de pointage : `non_pointe`, `pointe`, `rapproche`.
- Version du format : `PRAGMA user_version` = nombre de migrations appliquées.

## Migrations (`crates/pointo-store/migrations/`, jamais modifiées une fois publiées)
0001 initial (compte, operation, ligne_ventilation, categorie, tiers, regle, echeance, rapprochement, journal, piece_jointe, import, taux_change…) · 0002 profils_import · 0003 annuler_journal · 0004 exemple_ia · 0005 brouillon · 0006-0007 budget (mensuel/annuel) · 0008 pret · 0009 ventilation vers virement · 0010 pret.compte_payeur · 0011 titre/cours_titre/mouvement_titre · 0012 index · 0013 discussion · 0014 rubrique_compte/compte_rangement · 0015 cle_api · 0016 moyen de paiement du brouillon · 0017 `tiers.beneficiaire` (virements externes) · 0018 `regle.montant_min/montant_max/compte` · 0019 objectif_epargne.
Ajouter une migration : nouveau fichier `00NN_nom.sql` + l'enregistrer dans `migrations.rs` + mettre à jour `docs/FORMAT_FICHIER.md` et cette liste.

## Paramètres
- Dans le fichier : table `parametre` (ex. `tri_comptes`, `compte_par_defaut`) ; clés IA et jeton MCP dans `cle_api`.
- Sur le PC : réglages d'affichage en `localStorage` (`app/src/lib/reglages.svelte.js`) ; filtres du registre par compte (`filtresRegistre.js`) ; réglages IA/OCR/fenêtre/récents dans le dossier de données de l'app (modules Rust `ia.rs`, `ocr.rs`, `fenetre.rs`, `session.rs`). Mots de passe mémorisés : Gestionnaire d'identification Windows.

## Fichiers à côté du .pointo
`Sauvegardes/` (copies horodatées : 10 plus récentes + 1 par jour sur 14 jours + 1 par mois sur 6 mois ; limite de place facultative, `sauvegardes.json` dans les données de l'app ; même chose dans le dossier de secours du PC) · `<nom>.pointo.lock` (verrou) · copies de conflit détectées (`copies_de_conflit`).

## Formats d'entrée / sortie
- Import : OFX/QFX, QIF, CSV (profil deviné/mémorisé), XLSX ; encodage UTF-8 sinon Windows-1252 (`pointo-import/src/formats/`). Money `.mny` (MSISAM/Jet 4, lecture seule).
- Export : CSV (Excel FR, `;`), XLSX, QIF, OFX d'un compte ; ZIP complet `tables/*.csv` + `donnees.json` + `pieces/` ; PDF récapitulatif ; PDF discussion (composé côté JS, `pdfDiscussion.js`).
- Ticket : `pointo_ia::TicketExtrait` (JSON structuré demandé à l'IA, aussi produit par l'OCR local). Chèque : mêmes champs (`commercant` = bénéficiaire, `total_ttc` = montant, `date` = émission) + `numero_cheque`, `emetteur_cheque` (serde default) ; `est_un_cheque()`. DTO `LectureTicketDto` : `cheque`, `numero_cheque`, `emetteur_cheque`.
- Actions IA `ajouter_operation` / `modifier_operation` : argument `numero` (n° de chèque ; vide = effacer) ; chèque émis sans numéro → `Fichier::prochain_numero_cheque`. `Carte.numero` pour l'écran.

## API internes
- Interface ↔ Rust : commandes Tauri (`app/src-tauri/src/*.rs`), appelées via `appeler("nom", { paramCamelCase })` dans `app/src/lib/api.js`. Événements Tauri pour les actions longues / assistant.
- Assistant ↔ fichier : `pointo_mcp::appeler` (outils lecture), `pointo_mcp::actions` (écriture), `ModeEcriture` (manuel/automatique/désactivé).

## API externes
- MCP : HTTP `127.0.0.1:7311/mcp`, `Authorization: Bearer <jeton du fichier>`, contrôle `Origin` ; pont stdio `pointo.exe --mcp` (`POINTO_JETON_MCP`).
- IA : LM Studio / Ollama (local), API compatibles OpenAI, API Anthropic, agent ACP (`npx` + JSON-RPC stdio).
- Téléphone : PeerJS/WebRTC, AES-256-GCM (nonce 12 octets en tête), protocole dans `site/envoi/protocole.js`.
- Taux BCE (une fois par jour max) ; mise à jour : manifeste signé des releases GitHub (`docs/MISE_A_JOUR.md`).

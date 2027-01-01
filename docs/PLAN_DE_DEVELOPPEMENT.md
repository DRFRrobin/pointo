# Plan de développement de Pointo

## Frise chronologique

Ordre relatif des étapes. Les durées sont des **estimations** pour une personne qui code à temps partiel, à réviser après l'étape 1a ; ce ne sont pas des engagements et aucune date calendaire n'est fixée.

```mermaid
gantt
    title Pointo : étapes dans l'ordre (durées estimées, sans dates)
    dateFormat  X
    axisFormat  %s
    section Fondations
    0 Squelette (fait)                  :done,   e0, 0, 1
    section Lot 1 (MVP)
    1a Comptes, registre, virements (code fait) :done, e1a, 1, 9
    1b Import et doublons (code fait, reste les vrais relevés) :active, e1b, 9, 14
    1c Échéances, pointage, rapprochement :      e1c, 14, 19
    1d Récap, export, guide, installateur :      e1d, 19, 25
    section Lot 2
    2 IA tickets, MCP, .mny             :        e2, 25, 33
    section Lot 3
    3 Budgets, assistant, placements    :        e3, 33, 40
```

(Unité du graphique : environ une semaine de travail à temps partiel.)

| Ordre | Étape | Durée estimée | Jalon de fin (condition de passage) |
|---|---|---|---|
| 1 | **0** Squelette | fait | Dépôt GitHub créé, CI verte, nom « Pointo » vérifié |
| 2 | **1a** Fichier, comptes, registre, catégories, ventilation, virements | ≈ 8 semaines | Un mois réel de compte courant + Livret A tenu à la main |
| 3 | **1b** Import OFX / QIF / CSV et doublons | ≈ 5 semaines | Réimport d'un mois déjà saisi sans aucun doublon |
| 4 | **1c** Échéances, pointage, rapprochement | ≈ 5 semaines | Un mois réel rapproché à 0,00 € d'écart |
| 5 | **1d** Récapitulatif, export, sauvegarde, guide, installateur | ≈ 6 semaines | Installation sur un PC vierge, usage avec le seul guide : **MVP** |
| 6 | **2** IA tickets, serveur MCP, catégorisation IA, lecture .mny | ≈ 8 semaines | 20 tickets réels lus, total juste dans au moins 18 cas |
| 7 | **3** Budgets, assistant, autres idées d'IA, placements | ≈ 7 semaines | Selon les retours d'usage des lots 1 et 2 |

Total estimé : environ 39 semaines à temps partiel, dont 24 pour atteindre le MVP (fin de l'étape 1d). Chaque étape ne démarre que lorsque la condition de passage de la précédente est remplie.

**Jalons à surveiller**
- Avant 1b : fournir un relevé Crédit Mutuel (CSV et OFX) et un export QIF de Money, anonymisés.
- Avant toute publication : vérifier la disponibilité du nom « Pointo » et obtenir une signature de code Windows.
- Étape 2 : valider la lecture du .mny sur un fichier réel (risque le plus élevé).

---

Ce plan découpe le cahier des charges en **petites tâches codables une par une**, dans l'ordre.
Chaque tâche cite les exigences (F-xx) qu'elle couvre, les fichiers concernés et sa
**définition de « fini »**. Une tâche n'est finie que si ses tests passent et que
`cargo clippy --workspace --all-targets -- -D warnings` ne dit rien.

**Versions :** la pré-release de l'étape 0 est `v0.1.0` ; les suivantes sont `v0.1.1` (squelette terminé) puis `v0.1.2` (étapes 1a et 1b), `v0.1.3` (version portable, brouillon sans l'exe), `v0.1.4` (correction de la version portable), `v0.1.5` (mise à jour automatique), `v0.1.6` (relevés Crédit Mutuel), `v0.1.7` (échéances), `v0.1.8` (mise à jour de la version portable), `v0.1.9` (pointage et rapprochement), `v0.1.10` (récapitulatif), `v0.1.11` (installateur : réinstaller ou réparer), `v0.1.12` (exports et sauvegardes), `v0.1.13` (interface et paramètres), `v0.1.14` (menu compact, vrais boutons, fichiers .pointo reconnus par Windows), `v0.1.15` (taux BCE, guide, démonstration, performance), `v0.1.16` (connexion à l'IA, mise à jour en notification), `v0.1.17` (étape 1b terminée : export Money, échéances reconnues à l'import), `v0.1.18` (écran de démarrage animé), `v0.1.19` (lecture d'un ticket photographié), `v0.1.20` (écran de validation d'un ticket), `v0.1.21` (corrections apprises, tickets par lot), `v0.1.22` (interface compacte, réglage de densité), `v0.1.23` (serveur MCP, boîte « À valider »), `v0.1.24` (choix du modèle LM Studio dans une liste), `v0.1.25` (ouverture rapide d'un fichier .pointo, icône des fichiers, fenêtre rouverte comme à la fermeture), `v0.1.26` (catégorisation IA des imports), `v0.1.28` (ergonomie : contour clavier visible, thème sombre lisible), `v0.1.29` (registre au clavier, catégorie choisie en tapant), `v0.1.30` (fichiers Money reconnus à l'import, lecture en préparation) et chaque pull request suivante incrémente le numéro de patch, avant `v0.2.0`. Un tag `v*` lance le workflow Release ; la version est lue dans `Cargo.toml` et `app/src-tauri/tauri.conf.json`, à tenir synchronisées avec le tag.

Les étapes et leurs conditions de passage reprennent le § 11.1 du cahier des charges.

Légende : ✅ fait et testé · 🟡 fait en partie (le reste est précisé dans la tâche) · ⬜ à faire

**État (v0.1.7) :** le code des étapes 1a et 1b est écrit et testé automatiquement (Linux et Windows en CI, interface vérifiée avec un faux serveur). **Les conditions de passage restent à vérifier par Damien** : tenir un mois réel à la main (1a) et réimporter un mois déjà saisi (1b), avec les vrais relevés.

---

## Étape 0 — Squelette (fait)

- ✅ **0.1** Workspace Cargo, 6 bibliothèques + application Tauri, lints communs.
- ✅ **0.2** Types de base dans `pointo-core` : `Montant`, `Devise`, `Compte`, `TypeCompte`,
  `Operation`, `EtatPointage`, `Categorie`, `LigneVentilation`, `Regle`, `Tiers`, `Echeance`,
  `Virement`, `Rapprochement`, `Soldes`.
- ✅ **0.3** Schéma SQLite complet (§ 10.2) et migrations par `PRAGMA user_version`.
- ✅ **0.4** Moteur de doublons, lecteur CSV par profil.
- ✅ **0.5** CI (fmt, clippy, tests Linux + Windows, build Tauri Windows, cargo deny), licence GPL-3.0.
- ✅ **0.6** Dépôt GitHub public créé, squelette poussé (PR n°1), CI verte sur Linux et Windows, build de l'application Tauri validé sous Windows.
- 🟡 **0.7** Nom « Pointo » : aucun dépôt GitHub ni crate crates.io du même nom, aucun logiciel de comptes homonyme trouvé. **Reste à faire par Damien** : recherche de marque sur data.inpi.fr (classes 9 et 42) avant toute publication.
  toute publication (§ 11.3).
- ✅ **0.9** Squelette terminé : lecteurs OFX et QIF, interface Svelte, page d'accueil reliée à `pointo-core` (fichier de démonstration), CI adaptée au build web.
- ✅ **0.8** `chrono` (non maintenu, RUSTSEC-2026-0543) remplacé par `jiff` ; toutes les dates passent par `pointo-core::date`.

---

## Étape 1a — Fichier, comptes, registre, catégories, ventilation, virements

**Condition de passage : tenir un mois réel de compte courant + Livret A à la main.**

| # | Tâche | Exigences | Où | Fini quand |
|---|---|---|---|---|
| ✅ 1a.1 | Cadriciel web : **Svelte 5 + Vite choisi** (proposition par défaut, à confirmer) et branché sur Tauri. Polices Archivo et Inter embarquées (`@fontsource-variable`). | § 9 bis | `app/` | `cargo tauri dev` affiche l'Accueil avec les polices |
| ✅ 1a.2 | Créer / ouvrir / fermer un fichier `.pointo`, fichiers récents, un seul ouvert à la fois. | F-01 | `pointo-store`, `pointo-app` | Test : créer, fermer, rouvrir, retrouver les données |
| ✅ 1a.3 | Verrou de fichier (fichier `.lock` avec nom du PC + horodatage) ; ouverture en lecture seule si déjà ouvert ailleurs. | F-03 | `pointo-store` | Test : deux ouvertures → la seconde est en lecture seule |
| ✅ 1a.4 | CRUD complet des comptes (tous les champs F-05), y compris fermeture d'un compte. | F-04, F-05 | `pointo-store`, écran Comptes | Tests d'aller-retour pour chaque type |
| ✅ 1a.5 | Carte à débit différé : rattachement et génération du prélèvement mensuel en virement (calcul et enregistrement du virement, sans doublon si on relance). | F-06 | `pointo-core::compte`, `virement` | Test : 3 paiements CB → 1 prélèvement du total à la bonne date |
| ✅ 1a.6 | Vue Accueil : comptes groupés, 3 soldes, totaux par devise, patrimoine converti dans la devise de référence quand les taux sont saisis. | F-07 | `pointo-core::solde`, `app/src` | Les soldes du critère § 11.2 sont justes au centime |
| ✅ 1a.7 | Taux de change saisis à la main ; conversion en devise de référence ; opération en devise étrangère (montant d'origine + taux). | F-09, F-10, F-11 (sans BCE) | `pointo-core::montant` (nouveau `change.rs`), `pointo-store` | Test : 100 USD à 0,92 → 92,00 € ; arrondi bancaire documenté |
| ✅ 1a.8 | Registre d'un compte : chargement complet des opérations (ventilation incluse), solde courant ligne à ligne. | F-12 | `pointo-store`, `app/ui` | Test : solde courant = solde d'ouverture + cumul |
| ✅ 1a.9 | Saisie rapide au clavier (ligne vierge, Tab, Entrée) ; modification et suppression. | F-13 | `app/ui` | Saisir 20 opérations sans souris |
| ✅ 1a.10 | Tiers : création à la volée, saisie semi-automatique avec dernière catégorie et dernier montant. | F-14 | `pointo-core::tiers`, `pointo-store` | « Carr » propose « Carrefour » et pré-remplit |
| ✅ 1a.11 | Moyens de paiement, n° de chèque. | F-15 | registre | — |
| ✅ 1a.12 | Tri, filtre, recherche (texte, montant exact ou plage, période, catégorie, état). | F-16 | `pointo-store` (requêtes), `app/ui` | Tests des filtres SQL |
| ✅ 1a.13 | Catégories : arbre sur 2 niveaux, ajout, renommage, fusion de deux catégories. | F-18 | `pointo-store` | Test : fusion → toutes les opérations et lignes basculent |
| ✅ 1a.14 | Ventilation : écran de saisie, reste non affecté signalé en direct. | F-19 | `app/ui` (règle déjà dans `pointo-core::ventilation`) | Ticket 42,10 + 12,90 + 6,50 = 61,50 € accepté |
| ✅ 1a.15 | Règles d'affectation : écran de gestion, application à la saisie. | F-20 | `pointo-core::regle`, `pointo-store` | — |
| ✅ 1a.16 | Virements : création, modification et suppression synchronisées des deux opérations (transaction). Virement entre devises. | F-26, F-27, F-28 | `pointo-store` | Test : supprimer la sortie supprime l'entrée ; virement absent des dépenses |
| ✅ 1a.17 | Annuler / rétablir sur la session (Ctrl+Z / Ctrl+Y), enregistrement immédiat. | F-02 | `pointo-store` (journal de commandes) | Test : 3 modifications, 3 annulations → état initial |
| ✅ 1a.18 | Pièces jointes : photo ou PDF par opération, stockée dans le fichier, miniature. | F-17 | `pointo-store::piece_jointe`, `app/ui` | Une photo de 4 Mo est réduite à ~300 Ko |

---

## Étape 1b — Import des relevés et doublons

**Condition de passage : réimporter un mois déjà saisi sans aucun doublon.**

Prérequis : un relevé Crédit Mutuel (CSV **et** OFX) et un export QIF de Money, anonymisés,
fournis par Damien (§ 11.3), à placer dans `crates/pointo-import/tests/donnees/`.
**Reçus (v0.1.6)** : CSV et OFX Crédit Mutuel (1 compte et 4 comptes), remplacés dans le dépôt par des fichiers synthétiques de même structure (le dépôt est public). **Reçu ensuite (v0.1.17)** : l'export QIF de Money (870 opérations sur trois ans), lui aussi remplacé dans le dépôt par un fichier synthétique de même structure (`money_export_fictif.qif`).

| # | Tâche | Exigences | Où | Fini quand |
|---|---|---|---|---|
| ✅ 1b.1 | Lecteur OFX 1.x (SGML) et 2.x (XML) avec FITID, **plusieurs comptes par fichier**, solde final (`LEDGERBAL`). Validé sur un export Crédit Mutuel réel (4 comptes, 896 opérations, FITID à `@ $ % #`, opérations à 0,00), puis sur des fixtures synthétiques. | § 4.1 | `pointo-import::formats::ofx` | Test sur relevé réel : fait |
| ✅ 1b.2 | Lecteur QIF (dates JJ/MM/AA et JJ/MM'AAAA, montants avec séparateur de milliers, N° de chèque, ventilations `S`/`$`, catégories `L`, états `C`). **Validé (v0.1.17) sur l'export Money réel** : 870 lignes lues, premier import de 870 opérations, réimport sans aucun doublon. L'enregistrement « Solde initial » de Money n'est plus importé comme une opération : il est proposé comme solde d'ouverture d'un compte vide. | F-31 | `formats::qif` | Test sur l'export Money anonymisé |
| ✅ 1b.3 | Encodages (UTF-8, Windows-1252) avec `encoding_rs` ; lecteur XLSX avec `calamine`. | F-30 | `formats::csv` | — |
| ✅ 1b.4 | Profil Crédit Mutuel / CIC définitif (`ProfilCsv::credit_mutuel`), validé sur un relevé réel ; la devinette le retrouve seule. | F-32 | `formats::csv` | Remplace `credit_mutuel_provisoire` : fait |
| ✅ 1b.5 | Assistant CSV : séparateur, encodage, format de date, colonnes, aperçu, profil mémorisé. | F-30 | `app/ui`, `pointo-store` (table profils, nouvelle migration) | — |
| ✅ 1b.6 | Empreinte de fichier (SHA-256) et avertissement de réimport. | § 4.2 | `pointo-store` (table `import`) | Test : même fichier → avertissement |
| ✅ 1b.7 | Écran de validation : Nouvelles / Déjà saisies / Ignorées, déplacement entre groupes. | F-33 | `app/ui` (moteur déjà dans `doublons.rs`) | — |
| ✅ 1b.8 | Fusion : l'opération manuelle garde catégorie, ventilation, mémo, photo et reçoit libellé, date de valeur, FITID. | F-34 | `pointo-store` | Critère § 11.2 n° 2 |
| ✅ 1b.9 | Catégorisation des nouvelles opérations par règles puis par historique du tiers. **Fait (v0.1.17)** : reconnaissance des échéances attendues (même compte, même sens, ±7 jours, montant à 10 % ou 1 € près) ; la ligne reprend catégorie et tiers de l'échéance, y est rattachée, et l'échéance avance. | F-35 | `pointo-core::regle` | — |
| ✅ 1b.10 | Option « pointer les opérations importées » (désactivée par défaut). | F-36 | — | — |
| ✅ 1b.11 | Import = lot annulable en une fois ; sauvegarde avant import. | F-37 | `pointo-store` | Test : annuler l'import restaure l'état d'avant |

---

## Étape 1c — Échéances, pointage, rapprochement

**Condition de passage : rapprocher un mois réel à 0,00 € d'écart.**

| # | Tâche | Exigences | Où | Fini quand |
|---|---|---|---|---|
| ✅ 1c.1 | Persistance des échéances : aller-retour de chaque variante de `JourEcheance` et de `Duree` (testé). | F-21 à F-23 | `pointo-store` | Aller-retour de chaque variante de `JourEcheance` |
| ✅ 1c.2 | Génération au démarrage : saisie automatique ou rappel à valider (montant ajustable). Testé : Pointo fermé 2 mois → 2 loyers générés, pas 3 ; une seule commande annulable. | F-24 | `pointo-core`, `app/ui` | Test : Pointo fermé 2 mois → 2 loyers générés, pas 3 |
| ✅ 1c.3 | Échéances à 30 jours sur l'Accueil et solde prévu à 30 jours. | F-25 | `solde.rs` | — |
| ✅ 1c.4 | Virements récurrents (même devise ; les deux jambes liées à l'échéance). | F-29 | `echeance.rs` (`compte_destination`) | — |
| ✅ 1c.5 | Pointage dans le registre : clic ou barre d'espace. Fait (v0.1.9) : un clic ou la barre d'espace sur la colonne d'état bascule non pointé ↔ pointé (annulable) ; une opération rapprochée ne bascule pas. | F-38 | `app/ui` (règle déjà dans `EtatPointage::basculer`) | — |
| ✅ 1c.6 | Protection des opérations rapprochées + journal des modifications. Fait (v0.1.9) : modification ou suppression d'une opération rapprochée refusée sans confirmation ; avec confirmation, tracée dans la table `journal` (avant / après). | F-39 | `pointo-store` (table `journal`) | Test : modification sans confirmation refusée, avec confirmation tracée |
| ✅ 1c.7 | Écran de rapprochement : bandeau solde relevé / total pointé / écart, deux colonnes, pause, ajustement « Écart de rapprochement ». Fait (v0.1.9) : écran Rapprochement (bandeau début / relevé / total pointé / écart, colonnes débits et crédits, pause qui survit à la fermeture du fichier, ajustement « Écart de rapprochement »). | § 5.2 | `app/ui`, `pointo-store` | Critère § 11.2 n° 6 |
| ✅ 1c.8 | Historique des rapprochements, annulation du dernier. Fait (v0.1.9) : historique et annulation du dernier rapprochement (opérations de nouveau pointées, ajustement supprimé). | F-40 | `pointo-store` | — |
| ✅ 1c.9 | Aide à l'écart : montant = écart, moitié de l'écart, doublons probables. Fait (v0.1.9) : opérations de montant égal à l'écart ou à sa moitié, et doublons probables (même montant, même tiers, 3 jours). | F-41 | `rapprochement.rs` (2 cas faits, ajouter les doublons) | — |
| ✅ 1c.10 | Rapprochement des comptes espèces et cartes à débit différé. Fait (v0.1.9) : mêmes règles pour la caisse (comptage) et les cartes à débit différé (relevé de carte) ; testé. | F-42 | — | — |

---

## Étape 1d — Récapitulatif, export, sauvegarde, guide, installateur

**Condition de passage : installer sur un PC vierge et utiliser le logiciel avec le seul guide.**

| # | Tâche | Exigences | Où |
|---|---|---|---|
| ✅ 1d.1 | Récapitulatif mensuel par catégorie (virements exclus, ventilation au prorata — déjà dans `solde::totaux_par_categorie`), comparaisons M-1 et moyenne 12 mois. **Fait (v0.1.10)** : `pointo-core::recapitulatif`, testé (janvier ↔ décembre, fenêtre de 12 mois, virements exclus). | F-43, F-44 | `pointo-core` |
| ✅ 1d.2 | Graphiques, clic sur un total → opérations, période libre, PDF. **Fait (v0.1.10)** : onglet Récapitulatif (barres par catégorie, mois ou période libre, clic → opérations, export PDF écrit sans dépendance). | F-45 à F-47 | `app/ui`, `pointo-export` |
| ✅ 1d.3 | Export complet ZIP (CSV par table + JSON + photos). **Fait (v0.1.12)** : `pointo-export::archive`, ZIP écrit sans dépendance ; format décrit dans `docs/FORMAT_FICHIER.md`. | F-48, F-50 | `pointo-export` |
| ✅ 1d.4 | Exports partiels CSV, XLSX, QIF, OFX. **Fait (v0.1.12)** : `pointo-export::operations`, chaque format relu par l'import de Pointo dans les tests. | F-49 | `pointo-export` |
| ✅ 1d.5 | Sauvegarde à la fermeture et avant import / migration, conservation par paliers (les 10 plus récentes, la dernière de chaque jour sur 14 jours et la dernière de chaque mois sur 6 mois), restauration en 2 clics. **Fait (v0.1.12)** : sauvegarde à la fermeture d'un fichier modifié (et à la sortie de l'application), avant import et avant migration ; restauration vérifiée (intégrité) qui sauvegarde d'abord l'état actuel. | § 9 | `pointo-store::sauvegarde` |
| ✅ 1d.6 | Chiffrement optionnel par mot de passe (SQLCipher). **Fait (v0.1.55)** : `rusqlite` compilé avec SQLCipher ; `Fichier::creer_avec_mot_de_passe`, `ouvrir_avec_mot_de_passe`, `definir_mot_de_passe` (protéger, changer par `rekey`, retirer par `sqlcipher_export`), sauvegardes et restauration chiffrées. Quatre méthodes dans Gérer › Chiffrement : mot de passe, mot de passe mémorisé sur ce PC (Gestionnaire d'identification de Windows), fichier-clé, mot de passe et fichier-clé. Assistant de nouveau fichier en quatre écrans (devise, protection, premiers comptes, récapitulatif). Demandé par Damien. | § 2 | `pointo-store`, `app/src-tauri/src/chiffrement.rs` |
| ✅ 1d.7 | Taux BCE automatiques (désactivables). **Fait (v0.1.15)** : `pointo-core::bce` lit le fichier quotidien de la BCE (taux croisés vers la devise de référence, entiers) ; à l'ouverture d'un fichier, une fois par jour, seules les devises utilisées sont enregistrées, sans jamais remplacer un taux saisi à la main ; réglage par fichier et bouton « Actualiser » dans l'onglet Devises. | F-11 | `pointo-core` + client HTTP |
| ✅ 1d.8 | Guide intégré (F1, bouton « ? », recherche hors ligne), format des fichiers documenté. **Fait (v0.1.15)** : panneau latéral, rubriques de l'écran en cours en tête, recherche sans accents ni majuscules (`app/src/lib/guide.js`) ; format dans `docs/FORMAT_FICHIER.md`. | F-51 à F-54 | `docs/guide`, `app/ui` |
| ✅ 1d.9 | Fichier de démonstration (3 mois fictifs), visite guidée. **Fait (v0.1.15)** : `Fichier::demonstration(aujourd_hui)` (salaire, courses, factures, loyer en échéance automatique, virements vers le Livret A et le prêt, mois passés rapprochés) ; visite guidée en 6 étapes, proposée à la première démonstration et depuis le guide. | F-55, F-56 | `pointo-store` |
| ✅ 1d.10 | Performance : 100 000 opérations ouvertes en < 2 s, import de 1 000 lignes en < 5 s (bancs d'essai). **Fait (v0.1.15)** : `pointo-store/src/tests_perf.rs`, lancés en release par la CI (mesuré : ~0,14 s et ~0,8 s). | § 9 | `pointo-store` |
| 🟡 1d.11 | Publication : étiquette `v*` → installateur signé + GitHub Release ; mise à jour automatique Tauri signée, canaux Stable / Bêta. **Fait (v0.1.5)** : release automatique, version portable, mise à jour signée (à activer avec les clés, `docs/MISE_A_JOUR.md`). **Reste** : canaux Stable / Bêta, signature de code Windows. | F-77 à F-83 | `.github/workflows/publication.yml` |
| ✅ 1d.12 | Version portable : alerte de nouvelle version et mise à jour. **Fait (v0.1.8)** : au démarrage, la portable lit `latest-portable.json` (joint à la release, exe signé avec la même clé que les installateurs), propose « Télécharger et remplacer pointo.exe », vérifie la signature, renomme l'ancien exe en `pointo.exe.ancien`, pose le nouveau dans le même dossier et se relance. Demandé par Damien. | F-77 à F-83 | `app/src-tauri/src/maj.rs`, `docs/MISE_A_JOUR.md` |

---

## Étape 2 — IA tickets, catégorisation IA, lecture .mny

**Condition de passage : 20 tickets réels lus avec un total juste dans au moins 18 cas.**

| # | Tâche | Exigences | Où |
|---|---|---|---|
| ✅ 2.1 | Client LM Studio (API OpenAI locale) et client Anthropic ; clé dans le gestionnaire d'identifiants Windows ; « Tester la connexion ». **Fait (v0.1.16)** : `pointo-ia::client` construit les requêtes et lit les réponses sans réseau (schéma JSON imposé, montants en centimes entiers, repli serveur sur refus côté Claude), l'application les envoie ; réglages sur le PC (`ia.json`), clé via `keyring` dans le gestionnaire d'identifiants ; carte « Intelligence artificielle » des Paramètres. **Complété (v0.1.94)** : ordre d'utilisation des IA (IA par défaut dans `ia.json`, IA de secours dans `ia-secours.json`, `pointo-ia::ReglagesSecours`) et bascule automatique sur la suivante en cas de panne, pour les tickets, la catégorisation et l'assistant (avant sa première réponse seulement) ; Paramètres réorganisés en pages avec recherche. | F-57 à F-59 | `pointo-ia` |
| ✅ 2.2 | Prétraitement d'image (redressement, réduction), extraction structurée, contrôles (déjà dans `verifier_coherence`). **Fait (v0.1.19)** : `pointo-ia::photo` remet la photo à l'endroit d'après l'orientation EXIF du téléphone, passe en niveaux de gris avec contraste étiré (papier thermique pâle), réduit à 2 000 px de côté long et 2,4 Mpx au plus, en JPEG ; commande `lire_ticket` (photo → requête → ticket structuré → alertes de cohérence en clair) ; bouton d'essai « Essayer sur une photo de ticket » dans les Paramètres. Pas de correction de perspective ni de recadrage automatique pour l'instant. **Reste** pour la condition de passage : l'essai sur 20 tickets réels. | § 7.2 | `pointo-ia` |
| ✅ 2.3 | Écran de validation photo / opération, rattachement à une opération existante. **Fait (v0.1.20)** : bouton « 📷 Ticket… » du registre ; photo (à l'endroit) à gauche, champs lus à droite, douteux en orange (confiance < 70 % ou alerte de cohérence) ; catégorie proposée d'après le tiers puis les articles ; opérations candidates (même montant à ±10 j, ou à 1 € près à ±3 j), la plus évidente présélectionnée ; création ou rattachement + photo jointe en une seule étape annulable. Sans IA ou en cas d'échec, l'écran s'ouvre vide avec la photo (F-63). | F-60, F-63 | `app/ui` |
| ✅ 2.4 | Mémorisation des corrections comme exemples ; traitement par lot de 20. **Fait (v0.1.21)** : une lecture corrigée (tiers, date, montant ou catégorie) est gardée dans le fichier (table `exemple_ia`, 50 au plus, migration 0004) et les 5 plus récentes accompagnent chaque nouvelle lecture ; « 📷 Tickets… » accepte jusqu'à 20 photos, lues à l'avance une par une pendant la validation, avec « Passer ce ticket » et un bilan à la fin. | F-61, F-62 | `pointo-ia`, `pointo-store` |
| ✅ 2.5 | Serveur MCP (`rmcp`) avec les 5 outils, boîte « À valider ». **Fait (v0.1.23)**, sans `rmcp` : le protocole (JSON-RPC `initialize`, `tools/list`, `tools/call`) tient en un module testé de `pointo-mcp`, sans dépendance. Transport HTTP local (`127.0.0.1:7311/mcp`, en-tête `Origin` contrôlé, jeton d'accès propre à chaque fichier exigé depuis la v0.1.84) pour LM Studio, et pont stdio `Pointo.exe --mcp` pour Claude Desktop. Option désactivée par défaut (Paramètres › Assistants), avec la configuration à copier. `proposer_operation` dépose un brouillon (table `brouillon`, migration 0005) ; la boîte « À valider » 📥 de la barre du haut permet de corriger, valider (l'opération est créée) ou rejeter, chaque décision s'annulant par Ctrl+Z. **Complété (v0.1.67)** : bouton « Connecter Claude Desktop » (écrit `claude_desktop_config.json` sans toucher aux autres serveurs), pont qui répond seul quand Pointo est fermé et l'ouvre au premier outil appelé, outil `fichier_ouvert`, et réglage lecture seule / à confirmer / automatique : hors lecture seule, Claude Desktop peut catégoriser, ajouter une opération, créer ou renommer une catégorie avec les actions vérifiées de l'assistant (3.8), confirmées dans la fenêtre de Pointo si besoin, précédées d'une sauvegarde, tracées au journal et annulables. | F-64, F-65 | `pointo-mcp` |
| ✅ 2.6 | Catégorisation IA des imports et libellés lisibles. **Fait (v0.1.26)** : à l'écran d'import, « ✨ Proposer tiers et catégories » envoie, par lots de 40, le libellé et le montant des lignes à créer sans catégorie (ni règle, ni historique, ni fichier) ; le modèle propose un tiers lisible et une catégorie choisie dans la liste de l'utilisateur (une catégorie inventée est écartée), avec en exemples ses 30 derniers classements issus d'un relevé. Chaque proposition se garde, se corrige ou s'écarte avant de valider ; le choix fait à l'écran passe avant les règles. | § 8.4 | `pointo-ia`, `pointo-import` |
| ✅ 2.7 | Lecture directe des fichiers Money `.mny` (v0.1.49). Le crate `pointo-money` déchiffre la base MSISAM (mot de passe demandé s'il y en a un) et lit les tables Jet 4 ; l'écran Import propose « Reprendre un fichier Microsoft Money » : choix des comptes, puis reprise des comptes, catégories, tiers, opérations (pointage, ventilations, virements) et échéances en un lot annulable. Validé sur un vrai fichier (lecture identique à Jackcess) ; ventilations, virements et échéances validés sur le faux fichier de test seulement, le fichier réel n'en contenant pas. Les opérations de placement (titres, quantités) sont reprises comme de simples opérations, en attendant les placements de l'étape 3. | F-31 | crate `pointo-money`, `reprise_money.rs` |

---

## Étape 3 — Budgets, assistant, autres idées d'IA, placements

**Condition de passage : selon les retours d'usage des lots 1 et 2.** Proposition : tenir un
budget mensuel réel pendant deux mois avec les écrans Budgets et Accueil, sans tableur à côté.

Ordre proposé : d'abord les budgets (calcul local, utile tout de suite), puis les aides qui
s'appuient sur l'historique (abonnements, anomalies, prévisionnel), puis l'assistant de
questions, enfin les placements et les prêts. Chaque tâche reste une petite PR.

| # | Tâche | Exigences | Où | Fini quand |
|---|---|---|---|---|
| ✅ 3.1 | Budgets mensuels par catégorie de dépense : montant par catégorie et par devise, sous-catégories comptées dans le budget de leur catégorie parente, réalisé du mois (virements exclus, ventilation au prorata, remboursements déduits), reste, pourcentage, état « dans le budget / bientôt atteint (80 %) / dépassé ». Annulable par Ctrl+Z ; suivi d'une fusion de catégories. **Fait (v0.1.44)** : `pointo-core::budget`, table `budget` (migration 0006). | F-69, F-70 | `pointo-core::budget`, `pointo-store::budgets` | Test : 3 courses sous « Alimentation : Supermarché » comptent dans le budget « Alimentation » ; dépassement signalé |
| ✅ 3.2 | Écran Budgets : choix du mois et de la devise, barre de progression par catégorie (couleur selon l'état), total budgété / dépensé / hors budget, saisie du montant en ligne, proposition d'après la moyenne des 12 derniers mois, clic → opérations du mois. **Fait (v0.1.44).** | F-70, F-71 | `app/src/Budgets.svelte` | Définir 5 budgets et suivre le mois sans quitter l'écran |
| ✅ 3.3 | Budgets sur l'Accueil : carte des budgets dépassés ou bientôt atteints, et rythme du mois (dépensé par rapport à la part du mois écoulée). **Fait (v0.1.46)** : `budget::alertes` signale les budgets dépassés, bientôt atteints, ou en avance de 15 points sur la part du mois écoulée ; section « Budgets à surveiller ce mois-ci » sur l'Accueil (devise de référence), clic → écran Budgets. | F-71 | `Accueil.svelte`, `pointo-core::budget` | Un budget à 85 % le 10 du mois apparaît sur l'Accueil |
| ✅ 3.4 | Budget annuel et report : budget annuel (vacances, impôts) suivi sur l'année ; option de report du reste (ou du dépassement) d'un mois sur l'autre ; bilan des 12 mois. **Fait (v0.1.46)** : période « par mois / par an » et case « reporter » par budget (migration 0007) ; report cumulé depuis janvier, remis à zéro chaque année ; budget annuel suivi de janvier à la fin du mois affiché, rythme comparé à la part de l'année écoulée ; bouton « Bilan » (mois par mois : reporté, disponible, dépensé, reste). | F-72 | `pointo-core::budget`, écran Budgets | Test : report de -30 € de janvier sur février |
| ✅ 3.5 | Détection des abonnements : paiements au même tiers, de montant proche, à intervalle régulier (mensuel, annuel), sans échéance existante ; proposition de créer l'échéance en un clic ; total annuel des abonnements. **Fait (v0.1.47)** : `pointo-core::abonnement` (au moins 3 paiements, 2 pour l'annuel ; tous les écarts mensuels 26 à 35 j, trimestriels 85 à 97 j ou annuels 350 à 380 j ; montants à 10 % ou 1 € du dernier ; toujours en cours) ; section « Abonnements détectés » de l'écran Échéances : coût sur un an, « Créer l'échéance » (mode rappel, à partir du prochain paiement), « Écarter » (gardé dans le fichier) et « Proposer de nouveau ». | § 8 | `pointo-core` (nouveau `abonnement.rs`) | Test : 4 prélèvements Netflix mensuels → 1 abonnement proposé |
| ✅ 3.6 | Alertes d'anomalies : montant inhabituel pour un tiers, frais bancaires nouveaux, prélèvement en double, échéance attendue non venue. Liste sur l'Accueil, chaque alerte écartable. **Fait (v0.1.48)** : `pointo-core::anomalie` sur les 30 derniers jours (montant ≥ 3 fois la médiane des paiements précédents au tiers et 20 € de plus, au moins 3 paiements d'historique ; frais bancaires d'une origine absente des 12 mois précédents ; même compte, tiers et montant de 20 € ou plus à 3 jours ; rappel d'échéance en attente depuis plus de 7 jours) ; section « Points à vérifier » de l'Accueil, clic → registre du compte ou échéances, « Écarter » gardé dans le fichier. | § 8 | `pointo-core` (nouveau `anomalie.rs`) | Test : un EDF à 3 fois la moyenne est signalé |
| ✅ 3.7 | Prévisionnel : solde projeté de chaque compte sur 3, 6 ou 12 mois d'après les échéances et les budgets ; graphique. **Fait (v0.1.50, v0.1.51)** : courbe du solde prévu sur 60 jours dans le registre de chaque compte (échéances, rappels en retard et opérations futures, point le plus bas), module « Prévision de solde » de l'Accueil et rapport « Prévision de trésorerie » (30 jours à 6 mois, comptes courants) ; `pointo-core::prevision`. En v0.1.51 : horizons 30 jours, 3, 6 et 12 mois, case « Compter les budgets » (ce qui reste à dépenser de chaque budget, moins le déjà dépensé et les échéances prévues de la catégorie, réparti jour par jour sur la période du budget et imputé au compte courant où la catégorie est le plus dépensée ; le report n'est pas projeté), tableau des budgets prévus. | § 8 | `pointo-core::prevision`, `app/src` | Test : loyer + salaire sur 3 mois → solde prévu juste |
| ✅ 3.8 | Assistant de questions : « Combien ai-je dépensé en restaurants cette année ? » posé en français ; le modèle (LM Studio ou Claude) choisit un outil de calcul local (les outils du serveur MCP), Pointo calcule et cite les opérations ; rien n'est modifié sans validation (boîte « À valider »). **Fait (v0.1.53)** : `pointo-ia::assistant` (appels d'outils au format OpenAI pour LM Studio et `tool_use` pour Claude, sans réseau), `pointo_mcp::appeler` et nouvel outil `total_operations` (nombre, total, dépenses, recettes, virements exclus) ; écran « Questions » (exemples, conversation suivie, outils utilisés, opérations consultées cliquables, 8 allers-retours au plus). Testé avec un modèle factice ; **reste** l'essai des 10 questions types avec un vrai modèle. | F-66 à F-68 | `pointo-ia`, `pointo-mcp`, `app/src` | 10 questions types répondues juste avec les opérations citées |
| ✅ 3.9 | Tableau d'amortissement d'un prêt : capital, taux, durée, assurance ; échéancier, capital restant dû, échéances générées sur le compte de prêt. **Fait en partie (v0.1.52)** : `pointo-core::pret` (mensualité en virgule fixe sur entiers, arrondie au centime ; intérêts du mois sur le capital restant dû ; dernière échéance qui solde ; assurance en % du capital par an ou montant par mois ; taux ≤ 20 %, durée ≤ 480 mois), table `pret` (migration 0008, annulable), écran « Tableau d'amortissement » ouvert depuis le registre d'un compte de prêt (aperçu à la saisie, résumé, courbe du capital restant dû, tableau par année dépliable, écart avec le solde du compte). En v0.1.53 : ventilation avec virement façon Money (une ligne de ventilation peut envoyer sa part vers un autre compte, qui reçoit une opération miroir synchronisée), préalable à l'inscription des mensualités. Toujours en v0.1.53 : « Payé depuis » ; chaque mensualité est inscrite à sa date (à l'ouverture du fichier) sur le compte qui paie, en une ligne ventilée (intérêts « Intérêts d'emprunt », assurance « Assurance emprunteur », capital → compte de prêt), choix de Damien ; échéances passées inscrites d'un coup ou déclarées déjà saisies (rien à décider si le solde du prêt correspond déjà au capital restant dû) ; migration 0010. | § 8 | `pointo-core` (nouveau `pret.rs`) | Test : prêt de 100 000 € à 3 % sur 20 ans, mensualité au centime près |
| ✅ 3.10 | Placements titre par titre : titres (ISIN, nom), achats, ventes, dividendes, cours saisis à la main ; quantité, prix de revient moyen, valorisation et plus-value latente par titre ; total du compte titres dans le patrimoine. **Fait (v0.1.53)** : `pointo-core::placement` (quantités en dix-millièmes de part, PRU pondéré frais compris, plus-values latente et réalisée, dividendes, sans flottant), tables `titre`, `cours_titre`, `mouvement_titre` (migration 0011, annulables) ; chaque mouvement passe par une opération du compte (achat et vente ni dépense ni revenu, dividende en « Dividendes ») ; écran « Placements » (bouton « Titres… » du registre) ; le compte vaut son argent plus ses titres sur l'Accueil, dans la barre latérale et le rapport de patrimoine. | § 8 | `pointo-core` (nouveau `placement.rs`), `pointo-store` | Test : 2 achats + 1 vente → PRU et plus-value justes |

## Ergonomie façon Money (v0.1.50)

Refonte de l'interface sur le principe de Microsoft Money, en une seule PR à la demande de Damien (suite de l'analyse « Pointo, un Money moderne ») :

| # | Lot | Fait |
|---|---|---|
| ✅ E.1 | Navigation | Barre latérale (zones, comptes groupés avec solde, patrimoine, « Gérer » repliable, réduite en icônes ou en tiroir), Précédent / Suivant (Alt+← / Alt+→, boutons de la souris), recherche universelle Ctrl+K (comptes, écrans, actions, rapports, opérations de tous les comptes : `rechercher_operations`). `lib/historique.js` testé. |
| ✅ E.2 | Registre | En-tête du compte (soldes actuel, pointé, prévu fin de mois ; Rapprocher…, Tickets, Importer), vues rapides, colonnes Débit / Crédit et mémo en seconde ligne (réglages), commande `resume_comptes`. |
| ✅ E.3 | Saisie | Formulaire ancré à onglets Dépense / Recette / Virement / Ventilée (Alt+D/R/V/E), ligne choisie chargée pour correction, Échap = nouvelle saisie, raccourcis de date (+ − T, Page préc./suiv.), champ N° et « + » = chèque suivant retirés en v0.1.88 (numéros existants conservés), calculs dans le montant (`lib/saisie.js` testé). |
| ✅ E.4 | Prévision et Accueil | Échéances à venir en lignes hachurées dans le registre (Saisir / Ignorer), courbe 60 jours (`prevision_compte`, `pointo-core::prevision`), Accueil en modules réordonnables et masquables. |
| ✅ E.5 | Échéancier | Regroupement par urgence avec Payer / Déposer / Virer (montant ajustable) et Ignorer, vue calendrier du mois, pastille dans la barre latérale. |
| ✅ E.6 | Rapprochement | Lancé depuis le registre, solde pré-rempli d'après le dernier relevé OFX (`releves.rs`), registre limité aux opérations du relevé avec bandeau Relevé / Pointé / Écart, Terminer / Ajuster / Pause / Abandonner. |
| ✅ E.7 | Catégories, tiers, rapports | Écran à deux volets avec fiche (totaux, 12 mois, dernières opérations, budget) ; tiers renommés, fusionnés, catégorie par défaut, supprimés (`pointo-store::referentiel`) ; galerie de six rapports (`pointo-core::analyse`) avec favoris et clic jusqu'à l'opération. |

## Comment travailler une tâche

1. Créer une branche `tache/1a-2-ouvrir-fichier`.
2. Écrire d'abord le test qui décrit le comportement attendu (dans le module concerné).
3. Coder jusqu'à ce que le test passe ; garder la logique dans `pointo-core` autant que possible.
4. `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test`.
5. Cocher la tâche ici, compléter le CHANGELOG, ouvrir une demande de fusion.

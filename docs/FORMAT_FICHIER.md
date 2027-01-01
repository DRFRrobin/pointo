# Format des fichiers Pointo

Un fichier de comptes `.pointo` est une base **SQLite** ordinaire : on peut l'ouvrir avec
n'importe quel outil SQLite (DB Browser for SQLite, `sqlite3`…) pour lire ses données.
Le schéma est décrit par les migrations de `crates/pointo-store/migrations/` ; la version du
format est dans `PRAGMA user_version`.

## Fichier protégé (chiffré)

Un fichier protégé depuis Gérer › Chiffrement est une base **SQLCipher 4** (AES-256, réglages
par défaut de SQLCipher 4) : tout le fichier est chiffré, en-tête compris. Pour l'ouvrir avec
un outil SQLCipher (DB Browser for SQLite en mode SQLCipher, `sqlcipher`), la clé
(`PRAGMA key`) est :

- **Mot de passe** ou **mot de passe mémorisé sur ce PC** : le mot de passe tel quel.
- **Fichier-clé** : `fichier-cle:` suivi de l'empreinte SHA-256 du fichier-clé en hexadécimal
  minuscule (le fichier-clé fait 64 octets aléatoires).
- **Mot de passe et fichier-clé** : le mot de passe, le caractère U+001F, puis
  `fichier-cle:` et l'empreinte.

Le mot de passe mémorisé est rangé dans le Gestionnaire d'identification de Windows
(« Pointo », `fichier:<chemin du fichier en minuscules>`). Les sauvegardes (`Sauvegardes/`)
sont chiffrées avec la même clé que le fichier au moment de la sauvegarde.

## Conventions

- **Montants** : nombres entiers dans la plus petite unité de la devise (centimes pour l'euro).
  `-1250` = −12,50 €. Jamais de nombre à virgule.
- **Dates** : texte `AAAA-MM-JJ`.
- **Taux de change** : `taux_micro`, en millionièmes (1 USD = 0,921350 EUR → `921350`).
- **États de pointage** : `non_pointe`, `pointe`, `rapproche`.

## Tables principales

| Table | Contenu |
|---|---|
| `compte` | Comptes : type, devise, solde d'ouverture, carte à débit différé (`compte_lie`, `jour_prelevement`). |
| `operation` | Opérations du registre ; `virement_id` relie les deux jambes d'un virement ; `ventilation_source` désigne, sur l'opération miroir d'une ligne de ventilation-virement, l'opération ventilée d'origine. |
| `ligne_ventilation` | Parts d'une opération ventilée (somme = montant de l'opération). Chaque part a soit une catégorie (`categorie_id`), soit un compte de destination (`compte_virement`, virement façon Money) ; dans ce cas `operation_liee` est l'opération miroir créée sur ce compte (montant opposé, même date). |
| `categorie`, `tiers`, `tiers_libelle`, `regle` | Référentiels et règles de catégorisation. `regle.montant_min`, `montant_max` (centimes, sans signe) et `compte` : conditions facultatives. `tiers.beneficiaire` (1 : bénéficiaire externe, proposé dans l'onglet Virement ; le virement est alors une seule opération, `moyen_paiement` = `virement`, sans `virement_id`). |
| `echeance` | Échéances ; `jour` est un JSON (`{"fixe":5}`, `"dernier_du_mois"`…). |
| `rapprochement` | Rapprochements ; `date_cloture` vide = en cours. |
| `journal` | Journal d'audit des modifications d'opérations rapprochées (avant / après en JSON). |
| `piece_jointe` | Photos des justificatifs, stockées dans le fichier (`contenu`). |
| `import`, `profil_import` | Historique des imports et profils de colonnes CSV. |
| `taux_change` | Taux par devise et par date. |
| `brouillon` | Boîte « À valider » : opérations proposées par un assistant (serveur MCP), en attente ; `ventilation` en JSON. |
| `exemple_ia` | Lectures de tickets corrigées par l'utilisateur (JSON), renvoyées à l'IA comme exemples ; 50 au plus. |
| `budget` | Budgets par catégorie de dépense et par devise : `montant` en centimes positifs, `periode` (`mensuel` ou `annuel`), `report` (1 : reste d'un mois reporté sur le suivant, depuis janvier). |
| `objectif_epargne` | Objectifs d'épargne : `nom`, `compte_id` (un seul objectif par compte, supprimé avec lui), `montant` à atteindre en centimes, `date_cible`. La progression est le solde actuel du compte. |
| `pret` | Tableau d'amortissement d'un compte de prêt (`compte_id`) : `capital` en centimes, `taux_pb` en points de base (3 % = 300), `duree_mois`, `assurance_mode` (`aucune`, `taux` en points de base par an sur le capital, `mensuelle` en centimes par mois) et `assurance_valeur`, `premiere_echeance`, `compte_payeur` (compte d'où partent les mensualités, ou NULL), `inscription_auto` (1 : Pointo inscrit chaque échéance à sa date, en une opération ventilée sur `compte_payeur` : intérêts, assurance, capital vers le compte de prêt), `generees` (échéances déjà inscrites ou déjà dans les comptes). |
| `titre` | Titre de placement : `nom`, `isin` (facultatif, 12 caractères). |
| `cours_titre` | Cours saisis à la main : `titre_id`, `date`, `prix` (centimes pour une part), un par jour. |
| `mouvement_titre` | Achat, vente ou dividende d'un compte de placement : `compte_id`, `titre_id`, `date`, `nature` (`achat`, `vente`, `dividende`), `quantite` en dix-millièmes de part (0 pour un dividende), `montant` en centimes positifs (payé frais compris, ou reçu net), `operation_id` (l'opération du compte qui porte l'argent). |
| `rubrique_compte` | Catégories de comptes de la barre latérale : `nom`, `position` (ordre d'affichage), `groupe` (groupe d'origine, `courants`, `epargne`…, où sont rangés les nouveaux comptes de ce groupe ; vide pour une catégorie créée par l'utilisateur). |
| `compte_rangement` | Place de chaque compte : `compte_id`, `rubrique_id`, `position` dans la catégorie (ordre personnalisé). Le tri de la barre latérale est dans `parametre` (`tri_comptes` : `manuel`, `nom`, `solde`, `type`, `activite`) ; le compte par défaut (où l'assistant ajoute une opération sans compte nommé) aussi (`compte_par_defaut` : numéro du compte). |
| `cle_api` | Clés d'API des fournisseurs d'IA : `nom` (`cle-api-claude`, `cle-api-gemini`, `cle-api-groq`, `cle-api-openrouter`, `cle-api-autre`), `valeur`. Chiffrées avec le fichier s'il est protégé, en clair sinon. Hors de « annuler / rétablir » et jamais dans l'export complet. |
| `annuler_journal` | Interne (annuler / rétablir de la session), vidé à chaque ouverture. Seuls des ajouts, modifications et suppressions de lignes y sont rejoués. |

Les déclencheurs SQL du fichier sont ceux des migrations de Pointo : tout autre déclencheur, ou vue,
est retiré à l'ouverture (un fichier peut venir d'un inconnu), et un déclencheur manquant est remis.

Les index (dont ceux ajoutés par la migration 12 pour la rapidité : tiers, catégorie, import,
virement, échéance, ventilation des opérations, chèques…) ne changent aucune donnée.

## Fichiers à côté du fichier de comptes

- `Sauvegardes/` : copies horodatées `NomDuFichier_AAAA-MM-JJ_HH-MM-SS.pointo`, faites à la
  fermeture d'un fichier modifié, avant un import, avant la première modification d'un assistant
  et avant une migration du format. Chacune est une copie complète, pièces jointes comprises.
  Sont gardées : les 10 plus récentes, la dernière de chaque jour sur 14 jours et la dernière de
  chaque mois sur 6 mois. Les copies de fermeture et d'import vont aussi dans un
  dossier de secours sur le PC (données de Pointo, `Sauvegardes/Nom-empreinte/`), avec la même
  conservation.
- Limite de place facultative (aucune au départ), réglée par PC et valable pour chaque dossier :
  après une sauvegarde réussie, les plus anciennes en trop sont supprimées, jamais les 5 plus
  récentes ni la plus récente d'un jour précédent.
- `NomDuFichier.pointo.lock` : présent tant que le fichier est ouvert (un seul PC à la fois).

## Export complet

« Exports et sauvegardes » → « Exporter tout le fichier » produit une archive ZIP :
`tables/*.csv` (une table par fichier, `;`, UTF-8), `donnees.json` (les mêmes données) et
`pieces/` (les photos). Les tables internes et les paramètres techniques n'y figurent pas.

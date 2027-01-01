# Journal des modifications

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/), numérotation
[SemVer](https://semver.org/lang/fr/).

## [Non publié]

_Chaque pull request incrémente la version de patch (depuis la 0.2.0, qui a suivi la 0.1.100 : 0.2.1, 0.2.2…) et ajoute ici sa section datée (`## [x.y.z] - AAAA-MM-JJ`) : elle sert de description à la release et s'affiche dans Paramètres › Journal des modifications. `npm test` (lancé par la CI) le vérifie._

## [0.2.32] - 2027-01-01

### Ajouté

- **Objectifs d'épargne** : dans Budgets, « Nouvel objectif » fixe un montant à atteindre sur un compte, à une date. Pointo suit la progression sur le solde du compte et calcule combien mettre de côté chaque mois. L'Accueil la rappelle.
- **Règles sur le montant et le compte** : une règle peut porter sur un montant (de, à) et sur un seul compte, avec ou sans texte.
- **Appliquer les règles à l'historique** : une règle, ou toutes, peut classer les opérations déjà enregistrées. Vous voyez et cochez d'abord ce qui change ; un seul Ctrl+Z annule le tout.
- **Modifier plusieurs opérations à la fois** : sélectionnez des lignes du registre, puis « Catégorie ou tiers… », dans le bandeau ou au clic droit. Les virements ne changent pas et les opérations ventilées gardent leurs catégories.
- **Rappels d'échéances dans Windows** : une notification vous prévient avant une échéance, même si Pointo est fermé. Paramètres › Rappels règle les jours d'avance, l'heure et ce qui est affiché. Le tiers et le montant ne sont jamais montrés pour un fichier protégé par mot de passe.
- **Verrouillage automatique** : un fichier protégé par mot de passe se verrouille après un moment sans activité, 15 minutes au départ. Le délai se règle dans Gérer › Chiffrement. Sans effet si le mot de passe est mémorisé sur ce PC.
- **Canal Bêta** : Paramètres › Mises à jour propose de recevoir les nouvelles versions en avance. Sans ce choix, vous recevez les versions stables, moins fréquentes et avec leurs notes regroupées.
- **Diagnostic** : Pointo note ses plantages et ses erreurs dans un journal gardé sur ce PC. Paramètres › Diagnostic le montre et le copie pour le joindre à un signalement de bug. Il ne contient ni compte, ni montant, ni tiers, ni nom de fichier, et rien n'est envoyé.
- **Place des sauvegardes** : Exports et sauvegardes affiche la place occupée dans le dossier « Sauvegardes » et dans les copies de ce PC. Vous pouvez fixer une limite par dossier (aucune au départ). Pointo annonce combien de sauvegardes seraient supprimées et demande confirmation ; les 5 plus récentes et la dernière d'un jour précédent sont toujours gardées.
- **Usage de l'IA** : chaque réponse de l'assistant affiche les jetons utilisés, et le coût estimé avec une clé Claude, avec le total de la discussion.

### Modifié

- **Registre sur petit écran** : quand la fenêtre est basse, la courbe de prévision et les échéances à venir sont repliées pour laisser la place aux opérations. Chacune se déplie d'un clic et Pointo s'en souvient.
- **Accessibilité** : un lecteur d'écran annonce la ligne active du registre, le sens du tri, débit ou crédit, et l'état après un pointage. Les textes trop pâles sont plus lisibles et les thèmes de contraste élevé de Windows sont pris en charge.
- **Démarrage** : les écrans sont chargés à leur première ouverture, et non plus tous au lancement.
- **Assistant** : seuls les derniers échanges d'une longue discussion sont renvoyés en entier au service d'IA ; les plus anciens sont résumés. La discussion enregistrée reste complète. « Tester la connexion » liste les modèles Claude de votre clé, et le modèle proposé par défaut est à jour.
- **Textes et langues** : pluriels accordés au lieu de « (s) », traductions complétées dans les sept langues et installateur en anglais.
- **Format du fichier** : un fichier ouvert avec cette version ne s'ouvre plus avec une version plus ancienne. Mettez Pointo à jour sur tous vos PC. Une sauvegarde est faite avant la conversion.

## [0.2.31] - 2027-01-01

### Modifié

- **Notes de version** : elles n'indiquent plus que Pointo est « non utilisable au quotidien ». Elles rappellent de garder une sauvegarde de vos données, comme la page d'accueil du projet.
- **Composants** : mise à jour de composants internes signalés par les contrôles de sécurité. Ils ne servent pas dans Pointo pour Windows, qui n'était pas exposé.

## [0.2.30] - 2026-12-22

### Sécurité

- **Fichier `.pointo` reçu de quelqu'un d'autre** : un fichier fabriqué exprès ne peut plus écrire ailleurs sur votre PC quand vous annulez une opération (Ctrl+Z), modifier vos comptes en cachette, ni faire contacter un serveur inconnu en affichant une discussion de l'assistant.
- **Version portable** : Pointo ne lance plus par erreur un faux programme de Windows placé dans le même dossier que lui, par exemple dans Téléchargements.
- **Services d'IA** : une adresse Internet qui commence par `http://` est refusée, car votre clé et vos données partiraient en clair. Les adresses de votre PC et de votre réseau local restent acceptées. La clé n'est plus jamais renvoyée vers une autre adresse que celle du service.
- **Serveur MCP** : l'accès est vérifié sur le fichier ouvert au moment de la réponse, et un programme trop lent ne bloque plus le serveur.
- **Fichiers piégés** : les images, relevés Excel et fichiers Money conçus pour saturer la mémoire sont refusés. Une pièce jointe fait 100 Mio au plus.
- **Pointo en ligne** : le navigateur empêche la page d'envoyer quoi que ce soit ailleurs que sur le site de Pointo et le relais du téléphone.
- **Enregistrer une pièce jointe** : elle est toujours proposée en PDF ou en image, quel que soit le nom inscrit dans le fichier.

## [0.2.29] - 2026-12-22

### Ajouté

- **Virement vers une personne externe** : dans l'onglet Virement, la liste propose vos comptes et vos **bénéficiaires**, c'est-à-dire les personnes dont le compte n'est pas dans Pointo. « + Nouveau bénéficiaire… » en ajoute un pendant la saisie. L'argent sort du compte et la ligne affiche « Compte courant → Nom de la personne ». Le virement compte comme une dépense, dans la catégorie de votre choix ; « Depuis » inscrit un virement reçu.
- **Catégories et tiers, onglet Bénéficiaires** : la liste de vos bénéficiaires, pour en ajouter, en renommer ou en retirer. Un tiers existant peut le devenir : cochez « Bénéficiaire de virements » sur sa fiche.

### Modifié

- **Correction d'une opération** : une dépense ou une recette déjà saisie peut devenir un virement vers un bénéficiaire, par l'onglet Virement.
- **Format du fichier** : un fichier ouvert avec cette version ne s'ouvre plus avec une version plus ancienne. Mettez Pointo à jour sur tous vos PC. Une sauvegarde est faite avant la conversion.

## [0.2.28] - 2026-12-19

### Modifié

- **Reprise Microsoft Money** : elle porte la mention « bêta ». Comparez vos soldes avec ceux de Money après la reprise.
- **Échéances reprises de Money** : elles repartent du jour de la reprise. Les dates déjà passées ne deviennent plus des rappels en retard, et les échéances terminées depuis ne sont pas reprises. Le bilan indique combien de dates ont été laissées de côté.

## [0.2.27] - 2026-12-19

### Corrigé

- **Mémoire** : un fichier avec beaucoup de rappels jamais validés (échéances reprises de Microsoft Money, par exemple) pouvait occuper plusieurs gigaoctets, dès l'Accueil. Pointo affichait une ligne par date passée, soit des dizaines de milliers.

### Modifié

- **Échéances en retard** : une seule ligne par échéance, sur sa plus ancienne date en attente, avec le nombre de dates en attente. La suivante apparaît quand celle-ci est payée ou ignorée. Le calendrier ne montre donc que la plus ancienne.
- **Accueil, « Points à vérifier »** : une seule alerte par échéance en retard, et les dix premiers points d'abord.
- **Rapport de prévision** : les dates en retard d'une même échéance sont réunies, montants cumulés.

## [0.2.26] - 2026-12-19

Reprise d'un fichier Microsoft Money corrigée. Si vous avez déjà repris un fichier Money, les virements entre vos comptes manquent et les soldes sont faux : refaites la reprise dans un nouveau fichier Pointo.

### Corrigé

- **Virements** : ils étaient pris pour des opérations annulées et ignorés. Ils sont maintenant repris, reliés des deux côtés, et les soldes sont justes.
- **Échéances** : chaque modification d'une échéance dans Money en créait une de plus, et les échéances terminées revenaient. Il n'y en a plus qu'une par série en cours, à la bonne prochaine date et avec le nombre de fois restant.
- **Opérations sans date** : elles disparaissaient. Elles prennent la date de la saisie précédente, avec une note dans le mémo.

### Ajouté

- **Titres** : les achats d'un compte de placement sont repris avec leur quantité, leur prix et l'historique des cours. Un compte qui a aussi des ventes ou des dividendes garde de simples opérations.
- **Comptes** : le type est reconnu d'après le nom (Livret A ou bleu, LDDS, LEP, CEL, PEL, PEA, assurance-vie…), la banque et le numéro sont repris. Les comptes vides sont décochés au départ.

## [0.2.25] - 2026-12-19

### Corrigé

- **Nouveau fichier, étape Comptes** : les champs se chevauchaient et dépassaient du cadre. Ils sont maintenant alignés sur trois colonnes, deux sur téléphone.

## [0.2.24] - 2026-12-18

Pointo en ligne garde toujours la dernière saisie. L'application Windows ne change pas.

### Corrigé

- **Pointo en ligne, copie de reprise** : une copie plus ancienne pouvait remplacer la plus récente quand le navigateur était lent.
- **Pointo en ligne** : une modification faite pendant un enregistrement était considérée comme enregistrée sans l'être. Elle est maintenant enregistrée juste après.
- **Pointo en ligne, téléphone** : une action qui se termine après le passage à une autre application est gardée tout de suite.

## [0.2.23] - 2026-12-18

Pointo en ligne s'adapte au téléphone, à la tablette et à l'ordinateur, et s'installe comme une application. L'application Windows ne change pas.

### Ajouté

- **Installer Pointo en ligne** : sur l'écran d'accueil d'un téléphone ou d'une tablette, et sur un ordinateur. Le bouton est sur l'écran de démarrage et dans Paramètres › Installer Pointo, avec la marche à suivre quand le navigateur ne propose rien (iPhone : Partager, puis « Sur l'écran d'accueil »).
- **Téléphone et tablette** : une barre en bas de l'écran (Accueil, Registre, Nouveau, Échéancier, Menu) ; la saisie d'une opération s'ouvre dans un volet ; le geste « retour » ferme ce qui est ouvert, puis revient à l'écran précédent.
- **Reprendre** : quand le navigateur ne peut pas écrire dans le fichier (iPhone, Firefox…), une copie est gardée sur l'appareil et proposée à l'ouverture. Un point jaune sur « Fichier » signale des modifications à enregistrer. Une copie protégée par mot de passe reste chiffrée.

### Modifié

- **Téléphone** : les opérations, les budgets, les échéances et les règles s'affichent en fiches ; les fenêtres occupent la largeur de l'écran.
- **Au doigt** : boutons et champs plus grands, clavier à chiffres pour les montants, plus de zoom involontaire dans les champs sur iPhone.

### Corrigé

- **Pointo en ligne** : les boutons Réduire, Agrandir et Fermer de Windows s'affichaient sur la barre bleue quand une fenêtre était ouverte.
- **Pointo en ligne** : une modification faite juste avant de fermer le fichier pouvait ne pas être enregistrée.

## [0.2.22] - 2026-12-18

Pointo en ligne ne montre plus que ce qui y fonctionne. L'application Windows ne change pas.

### Modifié

- **Pointo en ligne** : l'IA (Questions, assistants, lecture des tickets), l'import de relevés, les exports et sauvegardes automatiques, le changement de protection et les taux de change automatiques n'y apparaissent plus : ils ont besoin de l'application. Les menus, la recherche, les Paramètres, le guide et les raccourcis suivent.
- **Pointo en ligne** : Paramètres › Application Windows liste ce que l'application fait en plus, avec le lien de téléchargement.

### Ajouté

- **Pointo en ligne** : « Enregistrer » une pièce jointe la télécharge.

### Corrigé

- **Pointo en ligne** : l'écran Devises affichait une erreur au lieu des taux saisis, la demande de mot de passe un nom de fichier interne, et le logo manquait dans la barre bleue.

## [0.2.21] - 2026-12-18

Pointo plus facile à prendre en main : tout se crée et se retrouve depuis la barre bleue, chaque action répond, et les écrans se ressemblent.

### Ajouté

- **Bouton « Nouveau »** dans la barre bleue, sur tous les écrans : dépense, recette, virement, ticket ou facture à lire, relevé à importer, échéance, compte. Ctrl+N ouvre une nouvelle opération où que vous soyez.
- **Recherche élargie (Ctrl+K)** : elle trouve maintenant aussi les réglages, les rubriques du guide et les commandes du menu Fichier. Les meilleurs résultats passent en premier, et les derniers éléments ouverts sont proposés d'office.
- **Accueil : l'essentiel en tête** : patrimoine, ce qu'il reste du mois, point bas prévu, et les trois actions les plus courantes.
- **Raccourcis clavier** : la touche « ? » en affiche la liste.
- **Importer en glissant un fichier** : déposez le relevé sur l'écran « Importer un relevé ».
- **Rapports** : on passe de l'un à l'autre sans revenir à la galerie.

### Modifié

- **Confirmations** : payer une échéance, supprimer, fusionner ou annuler affiche un message bref en haut de l'écran, avec un bouton « Annuler » quand c'est possible ; la page ne bouge plus.
- **Barre latérale** : les écrans suivent l'ordre de leurs raccourcis (Ctrl+1 à Ctrl+7), la barre garde toute sa hauteur quand un bandeau s'affiche, et « Gérer » se déplie en entier à l'écran.
- **Registre** : la courbe de prévision prend moins de place, la ligne qu'on vient de saisir s'éclaire un instant, et le bouton du formulaire s'appelle « Ajouter ».
- **Échéancier** : le formulaire s'ouvre sous le titre, prêt à remplir, au lieu du milieu de la page.
- **Budgets, Rapprochements, Règles, Devises, Exports, Importer, écran de démarrage** : titre, aide (« ? ») et champs nommés à la même place partout ; la question avant de restaurer une sauvegarde s'affiche sous la sauvegarde choisie.
- **Fiche d'une opération** : elle prévient avant de se fermer avec des changements non enregistrés, une pièce jointe retirée par erreur se remet d'un clic, et Ctrl+Entrée enregistre. Les boutons restent visibles en bas de la fenêtre.
- **Virement** : un bouton inverse les deux comptes, et la confirmation « opération rapprochée » n'apparaît que si elle est nécessaire.
- **Placements et prêts** : les chiffres clés en tête, la saisie à la demande ; plus-values réalisées et dividendes ont leur colonne, et une jauge montre l'avancement du prêt.
- **Montants** : « € » au lieu de « EUR » dans l'Accueil, les budgets, les rapports et les graphiques.
- **Nouveau compte** : quatre champs suffisent, le reste est replié.
- **Animations** : changements d'écran, graphiques, jauges, soldes, listes et boutons. Elles s'arrêtent avec le réglage « Animations », avec celui de Windows et en affichage léger.

### Corrigé

- **Budgets** : un salaire était retiré du « Hors budget », qui pouvait devenir négatif ; seules les dépenses comptent.
- **Registre** : une échéance du jour s'affichait « En retard » ; elle ne l'est qu'à partir du lendemain.
- Une erreur pendant « Annuler » ou « Rétablir » ne s'affichait nulle part.
- Fenêtre étroite : les tableaux de Budgets et de l'Échéancier étaient coupés à droite ; ils défilent.

## [0.2.20] - 2026-12-18

Pointo s'utilise maintenant aussi dans un navigateur, sans rien installer, et l'Accueil comme les Rapports ont des graphiques de dépenses plus lisibles.

### Ajouté

- **Pointo en ligne** : l'application complète dans un onglet de navigateur, sans installation. Elle ouvre vos vrais fichiers `.pointo`, protégés par mot de passe compris, et rien ne quitte l'ordinateur : tout est calculé dans le navigateur. Dans Chrome et Edge, les modifications s'enregistrent directement dans le fichier ; ailleurs, le fichier se télécharge. Elle fonctionne aussi hors connexion et peut s'installer comme une application. L'assistant IA, la lecture des tickets, l'import de relevés, la reprise Money, l'envoi depuis le téléphone, les sauvegardes automatiques et les mises à jour restent réservés à la version Windows.
- **Nouveau site** : une page d'accueil avec « Télécharger » et « Pointo en ligne », des captures de l'application en clair et en sombre, et une comparaison entre la version en ligne et la version Windows.
- **Accueil, Plus grosses dépenses du mois** : les 5 plus grosses opérations du mois avec une barre proportionnelle ; un clic ouvre l'opération dans son registre.
- **Accueil, Ce mois-ci et d'habitude** : pour les 5 plus grosses catégories, la dépense du mois comparée à la moyenne des 12 derniers mois, avec l'écart en %.

### Modifié

- **Accueil, Dépenses du mois** : un anneau (ou une barre, au choix) avec le total au centre. Les catégories qui pèsent 20 % ou plus sont nommées, le reste est regroupé en « Autres » (détail au survol) ; un clic ouvre « Où va mon argent ».
- **Rapports, Évolution mois par mois** : colonnes empilées par catégorie, ligne de moyenne en pointillé et bulle de détail au survol. « Revenus et dépenses » et « Patrimoine et prévision » ont aussi des graduations plus claires.
- **Couleurs des graphiques** : une palette commune, lisible par les daltoniens et adaptée au mode sombre. Les montants et pourcentages restent toujours écrits.

## [0.2.19] - 2026-12-18

Une version de fiabilité : environ 70 corrections de bugs, de sécurité et de performances. Vos fichiers `.pointo` s'ouvrent tels quels, sans conversion.

### Modifié

- **Fenêtre plus réactive** : les traitements longs (ouverture d'un gros fichier, imports, rapports, exports…) se font en arrière-plan ; la fenêtre ne se fige plus pendant qu'ils tournent.
- **Échéances mensuelles comptées à partir de la date de début** : une échéance « le 5 du mois » qui commence le 20 novembre a sa première date le 5 décembre, et « 12 mensualités » en donne bien 12 (il en manquait une quand le jour choisi tombait avant la date de début dans le premier mois).
- **Import QIF de plusieurs comptes refusé** : un fichier QIF qui contient les opérations de plusieurs comptes (export « tous les comptes » de Money) est refusé avec un message, au lieu de tout mélanger dans un seul compte. Exportez chaque compte séparément. Les sections de placements (achats et ventes de titres) d'un QIF sont ignorées.
- **Export CSV protégé** : un texte qui commence par `=`, `+`, `-` ou `@` (un libellé de virement, par exemple) est précédé d'une apostrophe, pour qu'Excel ne le prenne pas pour une formule. Les montants ne changent pas.
- **Devise d'un compte** : elle ne peut plus être changée quand le compte a déjà des opérations (leurs montants deviendraient faux). Un compte ne peut plus non plus être lié à lui-même.
- **Assistant (abonnement Claude)** : l'adaptateur qui relie Pointo à Claude est figé en version 0.116.0, au lieu de prendre la dernière version publiée ; une mise à jour de l'adaptateur ne peut plus casser l'assistant d'un jour à l'autre.
- **Montants et dates bornés** : les dates hors de 1900–2100 (une « année 26 » mal saisie, par exemple) et les montants démesurés sont refusés, à la saisie comme à l'import.

### Corrigé

- **Pas de modification à moitié** : chaque action s'enregistre en entier ou pas du tout, même en cas d'erreur ; une annulation (Ctrl+Z) défait toujours tout le lot.
- **Opérations en double** : un double appui sur Entrée dans un formulaire ne crée plus deux opérations.
- **Virements** : supprimer une moitié d'un virement, ou une opération dont le miroir est rapproché, demande maintenant confirmation au lieu de laisser l'autre moitié fausse sans prévenir.
- **Import de relevés** : les opérations et le solde initial s'enregistrent ensemble, après une sauvegarde ; deux opérations d'un même relevé qui ont le même identifiant ne sont plus perdues ; une ventilation illisible est classée « Non classé ».
- **Fusion de catégories** : des sous-catégories de même nom sont fusionnées au lieu d'être en double.
- **Ouverture des fichiers** : un fichier vide ou une base qui n'est pas un fichier Pointo est refusée avec un message clair ; le bandeau d'erreur disparaît une fois un fichier protégé ouvert ; un fichier Money tronqué ne fait plus planter la lecture.
- **Exports** : les très grosses archives ZIP (plus de 4 Go) sont correctes ; les PDF affichent tous les caractères accentués et typographiques.
- **Registre** : la recherche attend la fin de la frappe avant de filtrer ; les raccourcis clavier ne passent plus sous une fenêtre ouverte par-dessus.
- **Envoi depuis le téléphone** : une photo refusée pour une raison passagère reste sur le téléphone et repart plus tard.
- **Lecture des tickets** : un commerçant connu est reconnu par mots entiers (un tiers « Total » ne se reconnaît plus dans la ligne « TOTAL TTC » d'un ticket) ; les copies temporaires des justificatifs sont effacées.
- **Mise à jour de la version portable** : la nouvelle version attend que l'ancienne soit fermée avant de la remplacer.

### Sécurité

- **Assistant** : il ignore les consignes cachées dans un document ou un relevé qu'on lui fait lire ; les clés d'accès ne figurent plus dans les journaux.
- **Pont MCP** : les requêtes trop longues et celles qui ne viennent pas de l'ordinateur lui-même sont refusées.
- **Publication** : une release n'est construite qu'après la réussite de tous les tests sur la branche principale, avec des outils de construction figés.

## [0.2.18] - 2026-12-13

Les chèques sont lus et saisis par l'IA : photo ou PDF d'un chèque, ou simple demande à l'assistant.

### Ajouté

- **Lecture des chèques** (bouton « Tickets… », téléphone, ou chèque joint à une discussion) : Pointo reconnaît un chèque et y lit le montant, le bénéficiaire (« à l'ordre de »), la date d'émission et le numéro du chèque, ainsi que le titulaire imprimé. L'IA comme le module de lecture locale (sans IA) savent le faire ; le module local compare le montant en chiffres au montant en lettres et met le montant en orange s'ils ne s'accordent pas (c'est le montant en lettres qui fait foi).
- **Chèque émis ou reçu** : l'écran de validation d'un chèque propose « Chèque émis (dépense) », avec le bénéficiaire pour tiers, ou « Chèque reçu (à encaisser) », entrée d'argent avec l'émetteur pour tiers. Le mode de paiement « Chèque » et le numéro sont remplis d'avance.
- **Numéro de chèque** : un champ « N° de chèque » apparaît dans l'écran de validation des tickets dès que le mode de paiement est « Chèque ».
- **Chèques par l'assistant** : « inscris le chèque n° 8123456 de 125,50 € au garage Martin » ; l'assistant ajoute l'opération avec le mode « Chèque » et son numéro (montré sur sa carte), ou propose le numéro suivant de votre chéquier si vous n'en donnez pas. Il peut aussi corriger ou effacer le numéro d'une opération.

## [0.2.17] - 2026-12-13

Vous pouvez maintenant corriger un message déjà envoyé à l'assistant.

### Ajouté

- **Modifier un message envoyé** (onglet Questions) : survolez une de vos questions et cliquez sur le crayon. Corrigez le texte, puis Envoyer (ou Entrée ; Échap pour annuler) : la question est remplacée, la réponse et la suite de la discussion sont retirées, et l'assistant répond à nouveau. La pièce jointe de la question est gardée. Si la suite de la discussion a modifié vos comptes, annulez d'abord ces modifications : le crayon reste grisé en attendant. En cas d'échec ou d'arrêt, la discussion reste comme avant et votre texte modifié n'est pas perdu.

## [0.2.16] - 2026-12-10

L'assistant présente ses propositions plus lisiblement, crée des opérations récurrentes, répond aux questions sur Pointo et propose des réponses toutes prêtes ; les comptes ont un compte par défaut et se déplacent enfin à la souris.

### Ajouté

- **Compte par défaut** (Gérer › Comptes) : l'étoile devant un compte en fait le compte par défaut (aussi par clic droit). C'est là que l'assistant ajoute une opération quand vous ne nommez pas de compte, et le compte proposé pour un ticket. Un compte fermé ne peut pas l'être.
- **Opérations récurrentes par l'assistant** : « ajoute Netflix 13,99 € tous les mois », « vire 100 € sur mon livret chaque mois » : l'assistant prépare une échéance (dépense, entrée d'argent ou virement récurrent ; fréquence, fin ou nombre de fois, rappel à valider ou inscription automatique), à confirmer comme ses autres modifications, et annulable. Elle apparaît ensuite dans l'Échéancier.
- **L'assistant connaît le guide** : pour une question sur l'utilisation de Pointo (« comment rapprocher mon compte ? »), il consulte le guide intégré (F1) et répond en citant le chemin dans l'interface. Dans le guide, un nouveau bouton « Demander de l'aide à l'IA », à côté de « Visite guidée », ouvre une discussion avec votre recherche déjà écrite.
- **Réponses toutes prêtes** : quand l'assistant vous pose une question (« Sur quel compte ? »), il propose des boutons de réponse (vos comptes, Oui / Non…) ; un clic suffit, et vous pouvez toujours répondre librement.

### Modifié

- **Carte des propositions de l'assistant** : une opération à ajouter n'est plus une longue phrase. Le tiers est en titre, le montant en grand (rouge pour une dépense, vert pour une entrée d'argent, bleu pour un virement), puis le compte, la catégorie, le mode de paiement et le mémo chacun dans sa case ; un virement montre « Depuis → Vers », une échéance sa fréquence et ses trois prochaines dates.
- **Petites aides « ? »** (Paramètres et ailleurs) : l'explication s'ouvre dans une bulle centrée sous le « ? », par-dessus la page, sans plus décaler la ligne ; Échap, un clic ailleurs ou un nouveau clic la ferme.
- **Textes de l'interface non sélectionnables** : les libellés, boutons, titres et menus ne se sélectionnent plus au glisser de la souris, comme dans une application Windows. Les données (tableaux, montants, champs, réponses de l'assistant, noms de comptes et de tiers) restent sélectionnables.
- **Barre du haut plus souple** : quand la fenêtre rétrécit, le mot « Pointo » s'efface d'abord (le logo reste), puis Ctrl+K et la version, puis la recherche se réduit à une loupe, puis Annuler/Rétablir et le mot « Fichier », enfin Précédent/Suivant et le nom du fichier. La fenêtre peut maintenant descendre à 640 pixels de large (900 auparavant).

### Corrigé

- **Glisser-déposer des comptes et des catégories** (Gérer › Comptes) : la poignée ne déplaçait rien dans l'application, car Windows réserve le glisser-déposer de la fenêtre aux fichiers (tickets, relevés). Le déplacement se fait maintenant directement à la souris, au stylet ou au doigt, avec un repère bleu à l'endroit du dépôt ; Échap annule.

## [0.2.15] - 2026-12-10

La page d'envoi depuis le téléphone envoie aussi des PDF (factures, relevés…), qui arrivent dans Pointo comme les photos.

### Ajouté

- **Envoyer un PDF depuis le téléphone** : sur la page ouverte par le QR code (drfrrobin.github.io/pointo/envoi), un nouveau bouton « 📄 Choisir des PDF » permet de choisir un ou plusieurs PDF sur le téléphone (25 Mo au plus chacun). Ils partent comme les photos : chiffrés avec le code, directement vers le PC, gardés sur le téléphone tant que Pointo ne les a pas reçus. Dans Pointo, le PDF arrive dans « Tickets reçus » et s'ouvre dans l'écran de validation (première page affichée et lue, PDF joint tel quel à l'opération) ; envoyé depuis la discussion avec l'assistant, il se joint au message sous le nom « PDF du téléphone, 10 déc. à 19:45 ». Pointo vérifie que le fichier est bien un PDF complet : un PDF coupé en route est refusé et le téléphone affiche la raison.

### Corrigé

- **Vignette vide sur la page d'envoi** : la petite image d'une photo envoyée depuis le téléphone restait blanche ; elle s'affiche maintenant dès que la photo est prête.

## [0.2.14] - 2026-12-10

La lecture d'une commande en ligne retient le total payé, frais d'expédition compris, et non plus le sous-total.

### Corrigé

- **Commande en ligne lue au sous-total** : sur une capture de commande (sous-total 31,92 €, expédition 3,90 €, total payé 35,82 €), la lecture du ticket pouvait retenir 31,92 €. L'IA reçoit maintenant une consigne précise pour les commandes en ligne : le montant est le « Total » ou le « Payé » qui suit le sous-total et ajoute la livraison et les frais, les taxes « incluses » étant déjà comptées ; si le sous-total et le total diffèrent, c'est le total. Les frais d'expédition sont ajoutés comme une ligne de plus pour que la somme des lignes tombe juste. Si l'IA recopie quand même la ligne du sous-total, des frais ou de la TVA comme ligne du total, Pointo l'écarte, et un total qui reste égal au sous-total s'affiche en orange pour être vérifié. L'assistant suit la même règle pour une photo jointe.
- **Alerte « La somme des articles ne correspond pas au total » plus claire** (lecture d'un ticket et bouton « Réanalyser » d'une pièce jointe) : elle donne l'écart et sa cause probable, par exemple « Les articles font 31,92 €, soit 3,90 € de moins que le total payé (35,82 €) : frais de livraison ou de service non détaillés ? Le total payé est gardé. » Elle laissait croire que le montant retenu était faux alors que c'est bien le total payé qui est gardé.
- **Lecture locale (sans IA)** : « Payé » et « Montant débité » sont reconnus comme le montant final, et un total dont le montant est sur la ligne suivante (« Total » puis « EUR 35,82 € ») est bien retenu.

## [0.2.13] - 2026-12-10

Une discussion avec l'assistant se partage en PDF, pièces jointes comprises, et une photo que Pointo ne sait pas lire comme un ticket n'aveugle plus l'assistant.

### Ajouté

- **Partager une discussion en PDF** : bouton « Partager en PDF » en haut de la discussion. Pointo demande où enregistrer le fichier (boîte « Enregistrer sous » de Windows), puis compose un PDF aux couleurs de Pointo : bandeau bleu et logo, titre de la discussion, vos questions dans des bulles, les réponses de l'assistant (titres, listes, tableaux mis en forme), les modifications qu'il a faites et les opérations consultées. Les photos et PDF joints y figurent en petit, mais en pleine définition : la photo est reprise telle quelle, sans réduction, et les pages d'un PDF joint restent nettes à tout zoom (12 premières pages). Un bandeau « PDF enregistré » propose ensuite de l'ouvrir. Les textes du PDF suivent la langue de l'interface.

### Corrigé

- **Photo envoyée depuis le téléphone que l'assistant « ne voyait pas »** : quand Pointo ne parvient pas à lire une image comme un ticket de caisse (capture d'écran d'une commande en ligne, facture photographiée, réponse de l'IA hors du format attendu…), l'IA en recopie maintenant tout le texte, et l'assistant s'en sert comme s'il voyait l'image au lieu de redemander le montant et la date. Si l'image reste illisible, la vraie raison s'affiche sous la photo dans la discussion (« Pointo n'a pas pu lire cette image : … »), au lieu d'un vague « le service d'IA a échoué ».
- Le titre d'une discussion (liste et en-tête) n'est plus traduit mot à mot quand l'interface est dans une autre langue : c'est votre texte.

## [0.2.12] - 2026-12-10

L'assistant fait de vrais virements entre vos comptes, le registre montre d'où part et où arrive chaque virement, et un double clic ouvre la fenêtre d'une opération.

### Ajouté

- **Virements par l'assistant** : « verse 100 € sur mon livret A » crée maintenant un vrai virement de Pointo (le même que le bouton Virement du registre) : une sortie sur le compte source et une entrée sur le compte destination, liées, modifiées et supprimées ensemble, ni dépense ni revenu. Avant, l'assistant inscrivait deux opérations séparées. Le virement se confirme comme les autres modifications (ou s'applique tout de suite en mode automatique), et « Annuler cette modification » retire les deux opérations d'un coup, tant qu'elles n'ont pas été changées depuis. Entre deux devises, l'assistant indique aussi le montant reçu. Disponible aussi pour un assistant externe branché par MCP (Claude Desktop…).
- **Double clic sur une opération du registre** : sa fenêtre s'ouvre (la même que « Plus… » : détails, pièces jointes, ventilation), au lieu de seulement la sélectionner pour la corriger dans le formulaire du bas.

### Modifié

- **Virements dans le registre** : la colonne Tiers affiche le trajet, « Compte courant → Livret A », dans le registre des deux comptes (avec le tiers à la suite s'il y en a un). Une bulle d'aide le redit en toutes lettres.
- Les outils utilisés par l'assistant sous chaque réponse s'appellent « recherche de tiers » et « virement entre comptes » au lieu de leur nom technique.

## [0.2.11] - 2026-12-10

Le bandeau bleu du haut reste visible en toute situation, et les boutons Réduire, Agrandir et Fermer restent toujours utilisables.

### Corrigé

- **Fenêtres et boîtes de dialogue** (recherche Ctrl+K, saisie d'une opération, virement, ticket, confirmations, « Chargement… »…) : le fond assombri et flouté commence sous le bandeau, qui reste net. Pendant qu'une de ces fenêtres est ouverte, on peut toujours réduire, agrandir, fermer ou déplacer Pointo par le bandeau (double-clic et clic droit compris).
- **Visionneuses de pièces jointes** (photo et PDF) : elles s'ouvrent sous le bandeau au lieu de le recouvrir.
- **Plein écran du PDF** (bouton ⛶ ou touche F) : il agrandissait le document au point de faire disparaître le bandeau et les boutons de la fenêtre. Il agrandit maintenant la fenêtre de Pointo à tout l'écran, bandeau compris, et lui rend sa taille en sortant.
- **Guide (F1)** : le panneau et son voile commencent sous le bandeau. **Visite guidée** : les boutons de la fenêtre restent nets et cliquables.
- **Grande taille de texte** : à 150 % ou 175 % dans une fenêtre peu large, le bandeau poussait le bouton Fermer hors de l'écran. Les éléments secondaires (flèches Précédent / Suivant, Annuler / Rétablir, mot « Fichier », nom du fichier) s'effacent maintenant à temps, selon la place réelle, et les boutons de la fenêtre restent toujours dans le coin.
- Les listes de catégories et de tiers qui s'ouvrent vers le haut s'arrêtent sous le bandeau.
- Si l'interface ne pouvait pas s'afficher (erreur au démarrage), la fenêtre gardait un écran vide sans aucun moyen de la fermer à la souris : un bandeau de secours avec Réduire, Agrandir et Fermer s'affiche maintenant, avec le message d'erreur.

## [0.2.10] - 2026-12-10

La barre de titre de Windows disparaît : la barre bleue de Pointo la remplace, avec les boutons Réduire, Agrandir et Fermer dans son coin.

### Modifié

- **Une seule barre en haut** : la fine barre blanche de Windows (petit logo et « Pointo », déjà écrit dans la barre bleue) est retirée. Les boutons **Réduire**, **Agrandir / Niveau inférieur** et **Fermer** sont dans le coin droit de la barre bleue, aux tailles et icônes de Windows 11 (Fermer rougit au survol).
- Ils se comportent comme ceux de Windows : sous Windows 11, le **survol d'Agrandir ouvre les dispositions d'ancrage** (Snap Layouts) ; un **double-clic** sur une zone libre de la barre agrandit ou restaure la fenêtre ; on la **déplace en faisant glisser** la barre (et l'ancrage aux bords de l'écran fonctionne) ; le **clic droit** sur une zone libre ouvre le menu de la fenêtre (Restaurer, Réduire, Agrandir, Fermer) ; Alt+F4, Win+↑ et Win+↓ restent valables.
- Le **redimensionnement** se fait toujours par les bords et les coins de la fenêtre, qui garde l'ombre et les coins arrondis de Windows 11.
- La barre bleue ne défile plus avec la page : l'ascenseur commence juste dessous, pour que les boutons de la fenêtre restent dans le coin.
- Fenêtre étroite : le nom « Pointo » et celui du fichier s'effacent plus tôt pour laisser la place aux boutons.

## [0.2.9] - 2026-12-10

Pointo parle maintenant anglais, espagnol, portugais, roumain, allemand, italien et néerlandais, et l'IA répond dans la langue choisie.

### Ajouté

- **Langue de l'interface** (Paramètres › Apparence › Langue) : français, English, Español, Português, Română, Deutsch, Italiano ou Nederlands. Le changement s'applique tout de suite, sans redémarrer. Au premier lancement, Pointo prend la langue de Windows si elle est proposée, sinon le français.
- Menus, écrans, boutons, messages, bulles d'aide, visite guidée et guide (F1) sont traduits, ainsi que les noms des mois et des jours.
- **L'IA suit la langue choisie** : l'assistant (onglet Questions) répond dans cette langue, et les titres automatiques des discussions y sont rédigés.
- La recherche des Paramètres trouve aussi un réglage par son nom traduit.

### À savoir

- Vos données ne sont jamais traduites : noms de comptes, catégories, tiers, mémos et réponses déjà enregistrées restent tels que vous les avez saisis.
- Restent en français pour l'instant : le détail du journal des modifications, certains messages d'erreur venus du moteur de Pointo, les fenêtres Windows (choix de fichier, installateur) et les nombres, toujours écrits à la française (1 234,56).

## [0.2.8] - 2026-12-10

L'IA connaît maintenant les modes de paiement : elle les voit sur vos opérations, sait les choisir et les reprend de vos tickets.

### Ajouté

- **L'IA voit le mode de paiement de chaque opération** (carte, prélèvement, virement, chèque, espèces, TIP), et le n° de chèque quand il y en a un. Vous pouvez lui demander « combien ai-je payé en espèces ce mois-ci ? » ou « quels chèques n'ont pas encore été débités ? » : elle filtre directement sur le mode de paiement. Cela vaut pour l'assistant de Pointo comme pour Claude Desktop ou LM Studio branchés sur Pointo.
- **L'IA renseigne le mode de paiement** quand elle ajoute une opération, en propose une (boîte « À valider ») ou en corrige une (« passe-la en chèque », « retire le mode de paiement »). Elle ne peut choisir que parmi les six modes de Pointo ; un mode inconnu est refusé.
- **Tickets de caisse** : le mode imprimé sur le ticket est repris tout seul (« CB », « Carte bancaire », « Sans contact » ou « Visa » donnent Carte ; « Espèces » et « Chèque » aussi).
- **Boîte « À valider »** : une colonne « Moyen » montre le mode proposé par l'assistant, modifiable avant de valider.

Le fichier de comptes passe au format 16 (une colonne de plus pour les propositions « À valider ») : une sauvegarde est faite automatiquement à la première ouverture, et une version plus ancienne de Pointo ne pourra plus l'ouvrir.

## [0.2.7] - 2026-12-09

Le chat IA n'affiche plus le « langage technique » de l'IA avant sa réponse, et n'oblige plus à la relancer.

### Corrigé

- **Plus de JSON ni de balises dans les réponses** : avec l'Agent ACP, une réponse pouvait commencer par des restes de balises (`<stringify>`, `er>`…) puis une demande d'outil écrite en JSON (`{"appels": […]}`), et la discussion s'arrêtait là : il fallait envoyer « ? » pour obtenir la vraie réponse. Pointo ne reconnaissait une demande d'outil que si la réponse ne contenait rien d'autre. Il la reconnaît maintenant où qu'elle soit (seule, après une phrase, dans un bloc de code, entourée de balises, même coupée), l'exécute et enchaîne tout seul jusqu'à la vraie réponse.
- **Un filtre général plutôt qu'un format après l'autre** : tout ce qui ressemble à un appel d'outil (JSON « appels », `tool_calls`, `{"name": …, "arguments": …}`, balises `<invoke>`, `<tool_call>`…) est exécuté, et les balises inconnues ou coupées sont retirées du texte. Le texte normal, les accolades et les exemples de code ne sont pas touchés.
- **Discussions déjà enregistrées** : les réponses qui affichaient ce texte technique sont nettoyées à l'ouverture, et il n'est plus renvoyé à l'IA (qui avait tendance à le recopier).

## [0.2.6] - 2026-12-09

Pointo adapte sa mémoire à votre PC et en prend beaucoup moins avec l'Agent ACP.

### Amélioré

- **Agent ACP : environ 100 Mo de moins.** Une fois l'adaptateur téléchargé, Pointo le lance directement avec Node.js, sans `npx` qui restait en mémoire pour rien (un Node.js de plus, environ 100 Mo). S'il n'y arrive pas, il repasse par `npx` comme avant. À l'arrêt, l'agent est fermé avec tous les programmes qu'il a lancés : sous Windows, des Node.js pouvaient rester en mémoire après lui.
- **Mémoire et processeur selon votre PC** (Paramètres › Mémoire et processeur) : « Automatique » par défaut. Sur un PC de 8 Go ou moins (ou à 2 cœurs), Pointo est économe : l'agent IA et la lecture des tickets s'arrêtent après 1 minute sans usage, la lecture des tickets calcule sur 2 fils, et les animations et flous sont coupés. Sur un PC courant, l'agent s'arrête après 3 minutes et la lecture des tickets après 5. Sur un PC de 24 Go et plus, les deux restent prêts 20 minutes pour répondre plus vite. Vous pouvez aussi forcer Économe, Équilibré ou Confortable.
- **Plus discret quand la mémoire manque** : Pointo regarde toutes les 15 secondes la mémoire libre du PC. Sous 12 % (ou 1 Go), il rend aussitôt ce qu'il peut (agent IA inutilisé, lecture des tickets, cache du fichier) et passe en mode économe, jusqu'à ce que la mémoire revienne.

L'affichage (WebView2, le moteur d'Edge que Windows range sous Pointo dans le Gestionnaire des tâches) garde un socle de quelques centaines de Mo, que Pointo ne peut pas réduire. Le programme Pointo lui-même occupe toujours une quinzaine de Mo.

## [0.2.5] - 2026-12-09

Le pincement à deux doigts sur le pavé tactile zoome enfin dans les visionneuses de photo et de PDF.

### Corrigé

- **Zoom au pavé tactile** : écarter ou rapprocher deux doigts sur le pavé tactile d'un PC portable Windows ne faisait rien dans la visionneuse de photo ni dans celle des PDF. Windows ne transmettait pas ce geste à Pointo ; c'est réglé, et le zoom suit maintenant le geste en continu, centré sur le curseur.
- Dans la visionneuse PDF, Ctrl+molette et le pincement zooment autour du curseur (ou des doigts) au lieu du centre de l'écran, et une page très agrandie se fait défiler jusqu'à son bord gauche (il restait coupé).
- Ailleurs dans Pointo, le pincement, Ctrl+molette et Ctrl++ / Ctrl+− ne grossissent pas toute la fenêtre : pour agrandir le texte, utilisez Paramètres › Apparence › Taille du texte.

## [0.2.4] - 2026-12-09

L'assistant et Claude Desktop peuvent maintenant lire les pièces justificatives jointes aux opérations.

### Ajouté

- **Justificatifs lisibles par l'IA** : demandez « Que contient la facture de l'opération EDF de novembre ? » ou « Le montant du ticket Carrefour correspond-il à l'opération ? ». L'assistant intégré et Claude Desktop (serveur MCP) trouvent les opérations qui ont une pièce jointe (photo ou PDF) et en lisent le contenu.
- **Factures PDF** : leur texte est extrait sur le PC, page par page, sans rien envoyer d'autre. Un long document est lu par morceaux (20 000 caractères à la fois), pour ne pas saturer l'IA.
- **Photos de tickets et pages scannées** : l'assistant intégré les fait recopier par l'IA (une seule fois par image pendant la session) ; Claude Desktop les reçoit en image et les lit lui-même.
- La recherche d'opérations de l'IA indique combien de pièces chaque opération a, et peut ne garder que celles qui en ont (ou n'en ont pas).
- Simple lecture : disponible quel que soit le réglage des modifications (lecture seule, à confirmer, automatique) ; pour Claude Desktop, le jeton de connexion reste exigé.

## [0.2.3] - 2026-12-09

Les réponses de l'assistant n'affichent plus de balises techniques comme `<invoke name="chercher_operations">`.

### Corrigé

- **Balises d'appel d'outil affichées dans la réponse** : il arrivait que l'IA (surtout avec l'Agent ACP, Claude par l'abonnement) écrive ses recherches dans le texte de sa réponse, sous forme de balises `<invoke>` et `<parameter>`, au lieu de les demander à Pointo. Ces balises s'affichaient telles quelles et la vraie réponse n'arrivait qu'à la question suivante. Pointo les retire maintenant toujours du texte, exécute les recherches demandées (chercher un tiers, des opérations…) et laisse l'IA terminer sa réponse dans la foulée. Les anciennes discussions enregistrées avec ces balises s'affichent aussi sans elles.
- Une réponse vide de l'IA est redemandée une fois avant d'afficher « Le modèle n'a rien répondu ».

## [0.2.2] - 2026-12-09

Les pièces jointes changent de visage : dans la discussion avec l'assistant, un clic sur une photo ou un PDF envoyé l'ouvre en grand, et chaque nouvelle discussion se donne un titre toute seule. Dans le registre, le trombone ouvre aussi les photos en grand, le zoom se fait aux doigts, les photos s'affichent dans le bon sens et peuvent être relues par l'IA, qui prend maintenant le total final d'une facture.

### Ajouté

- **Voir en grand ce qu'on a envoyé à l'IA** (onglet Questions) : la photo du ticket ou le PDF joint à un message s'affiche maintenant en vignette dans la discussion. Un clic l'ouvre en grand, dans la même visionneuse que les pièces jointes du registre : zoom, rotation et « Ajuster » pour une photo, toutes les pages avec zoom et plein écran pour un PDF. Échap ou « Fermer » pour revenir à la discussion. La pièce prête à partir, au-dessus de la zone de saisie, s'ouvre aussi d'un clic, pour vérifier avant d'envoyer. Si le fichier a été déplacé ou supprimé depuis, la pièce reste affichée par son nom, avec la mention « (introuvable) ».
- **Titre automatique des discussions** : au premier message, dès que l'assistant a répondu, l'IA réglée dans les Paramètres résume la discussion en quelques mots (« Ticket Carrefour du 28 novembre », « Facture EDF de novembre »…) et ce titre remplace la question recopiée, dans l'en-tête et dans la liste. Rien à faire : c'est automatique. Si l'IA ne répond pas, le titre tiré de votre question reste. Une discussion que vous avez renommée vous-même garde votre titre, même si vous la renommez pendant que l'IA cherche.
- **Zoom aux doigts dans les visionneuses** (photo et PDF) : sur un écran tactile, écartez ou rapprochez deux doigts pour zoomer autour d'eux ; sur le pavé tactile, le pincement zoome en douceur, au rythme du geste, au lieu de sauter d'un cran à chaque mouvement. Dans un PDF, un seul doigt fait toujours défiler les pages. La molette de la souris (photo) et Ctrl+molette (PDF) fonctionnent comme avant.
- **Bouton « Réanalyser »** sous chaque pièce jointe, dans la fenêtre « Modifier l'opération » (et au clic droit sur la pièce) : l'IA relit la photo ou le PDF comme un nouveau ticket et vous montre ce qui diffère de l'opération (date, tiers, montant, moyen de paiement), avec l'ancienne valeur barrée. Cochez ce que vous voulez reprendre, « Appliquer à l'opération », puis « Enregistrer » : rien ne change sans votre accord. Le sens de l'opération est gardé (une dépense reste une dépense).
- **Tourner une photo jointe pour de bon** : le bouton ⟳ sous la miniature (ou « Tourner à droite » au clic droit) la tourne d'un quart de tour et l'enregistre ainsi. Dans la visionneuse, après l'avoir tournée avec ⟲ ou ⟳, le bouton « Garder ce sens » fait de même. La miniature, la visionneuse et une nouvelle lecture par l'IA la voient ensuite droite.

### Corrigé

- **Le trombone d'une opération ouvre la photo en grand** : il n'ouvrait directement que les PDF ; pour une photo, il affichait seulement la fenêtre de modification de la dépense. La photo s'ouvre maintenant dans la visionneuse, comme un PDF (zoom, rotation, Échap pour fermer). La fenêtre de modification reste accessible par « Plus… » ou le clic droit.
- **Photos prises au téléphone affichées dans le bon sens** : une photo prise en portrait est souvent enregistrée « couchée » avec une simple étiquette indiquant comment la tourner. Pointo perdait cette étiquette en réduisant la photo à l'ajout, d'où des tickets affichés sur le côté. Les nouvelles photos jointes sont maintenant enregistrées droites. Pour celles déjà jointes, utilisez ⟳ ou « Garder ce sens » une fois.
- **L'IA prend le total final d'un ticket ou d'une facture**, et non la somme des lignes d'articles : la consigne lui demande le montant réellement payé ou à payer tel qu'il est imprimé (« Total TTC », « Net à payer », « Montant payé », total CB), après remises, bons et acomptes, jamais un sous-total, le HT ou une addition faite par elle. Elle doit aussi recopier la ligne imprimée du total : si le montant de cette ligne diffère de celui qu'elle a annoncé, c'est le montant imprimé qui est retenu. L'assistant (onglet Questions) suit la même règle quand il inscrit un ticket ou une facture.

## [0.2.1] - 2026-12-09

Cliquer sur une opération du registre ne renvoie plus tout en bas de la liste.

### Corrigé

- **Saut tout en bas de la liste au premier clic** : quand les opérations les plus récentes sont en haut, le premier clic sur une opération (après l'ouverture de Pointo ou en revenant d'un autre compte) faisait défiler la liste jusqu'à la plus ancienne et la chargeait dans le formulaire, au lieu de celle cliquée. Le clic choisit maintenant directement la bonne opération, sans bouger la liste.
- Au clavier, entrer dans la liste avec Tab active l'opération la plus récente (en haut ou en bas selon le tri), et non plus toujours la dernière ligne.

## [0.1.99] - 2026-12-09

Les Paramètres ont enfin un bouton Retour, même sans fichier ouvert, et l'interface perd quelques doublons.

### Corrigé

- **Plus de blocage dans les Paramètres sans fichier ouvert** : ouverts depuis l'écran de démarrage, ils n'offraient aucun moyen d'y revenir. Un bouton « Retour au démarrage » est maintenant en haut de la colonne des Paramètres ; avec un fichier ouvert, il ramène à l'écran d'où vous veniez (« Retour : Registre », « Retour : Accueil »…). La touche Échap fait de même (hors d'un champ de saisie, d'un menu ou d'une fenêtre ouverte), et un nouveau clic sur ⚙ referme aussi les Paramètres.
- **Données et sauvegardes sans fichier ouvert** : « Ouvrir Exports et sauvegardes » et « Ouvrir Chiffrement » sont grisés avec la raison (« Ouvrez d'abord un fichier de comptes ») au lieu de mener à un écran vide.

### Modifié

- **Journal des modifications** : le titre n'apparaît plus deux fois (titre de la page puis titre de la carte) ; la carte commence directement par la recherche dans le journal.
- **Barre du haut** : le bouton ⟳ « Rechercher une mise à jour » faisait doublon avec Paramètres › Mises à jour et le numéro de version affiché juste à côté. Il disparaît ; cliquez sur le numéro de version (v0.1.99) pour ouvrir Paramètres › Mises à jour (version installée, recherche, nouveautés). Pointo cherche toujours une mise à jour à chaque lancement.

## [0.1.98] - 2026-12-09

Donnez un PDF à l'assistant (facture, relevé, avis d'impôt, contrat…) : il le lit et répond à vos questions dessus.

### Ajouté

- **Joindre un PDF dans la discussion avec l'assistant** (onglet Questions) : le trombone accepte maintenant les PDF en plus des photos de tickets, et vous pouvez aussi glisser un PDF ou une photo depuis l'Explorateur directement dans la discussion. Posez votre question (« Quelle est la date d'échéance ? », « Ce montant correspond-il au prélèvement de novembre ? », « Ajoute cette facture à mes comptes ») ou envoyez le PDF seul : l'assistant en fait le résumé utile pour vos comptes.
- **Le texte du PDF est lu sur le PC** : Pointo en extrait le texte page par page, puis le transmet à l'IA avec votre question, comme pour un ticket. Cela marche avec toutes les IA réglées (Claude, agent ACP, LM Studio, Ollama, Gemini, Groq, OpenRouter…). Jusqu'à 40 pages sont lues ; l'assistant est prévenu si la suite a été laissée de côté.
- **PDF scanné** : les pages sans texte sélectionnable (un courrier scanné, par exemple) sont envoyées en image à l'IA, qui en recopie le texte (5 pages au plus). Il faut pour cela une IA qui lit les images, comme pour les photos de tickets.
- Si l'assistant inscrit l'opération (« Ajoute cette facture à mes comptes »), le PDF est joint à l'opération, comme la photo d'un ticket.

## [0.1.97] - 2026-12-09

Envoyez la photo d'un ticket à l'assistant directement depuis votre téléphone, comme pour les relevés.

### Ajouté

- **Bouton « téléphone » dans la discussion avec l'assistant** (onglet Questions, à côté du trombone) : il affiche le même QR code et le même code à taper que « Depuis le téléphone… » dans le registre. Prenez la photo sur le téléphone : elle arrive jointe à votre message, la fenêtre se ferme d'elle-même et il ne reste qu'à appuyer sur Envoyer (ou à préciser le compte, la catégorie…). Le téléphone peut être en 4G, les photos passent chiffrées, directement jusqu'au PC.
- **Plusieurs photos à la suite** : tant que la réception tourne (un point vert sur le bouton), chaque photo envoyée depuis le téléphone se joint à la discussion ; s'il y a déjà un ticket joint, la suivante attend (« +1 ensuite ») et se joint au message d'après.
- Une photo envoyée à l'assistant n'apparaît pas en plus dans « Tickets reçus » du registre, et elle s'affiche « Photo du téléphone, 9 déc. à 13:45 » au lieu d'un nom de fichier. Rouvrir « Depuis le téléphone… » dans le registre y renvoie les photos suivantes, avec le même code.

## [0.1.96] - 2026-12-08

L'assistant inscrit un ticket avec le bon magasin, sa catégorie et le compte courant, au lieu de proposer une opération « sans tiers, sans catégorie ».

### Modifié

- **« Carte Bancaire » n'est plus pris pour le nom du magasin** : les mentions de paiement ou de document (« Carte Bancaire », « CB sans contact », « Visa », « Ticket client »…) sont écartées, à la lecture par l'IA comme par le module de lecture sur le PC. Pointo cherche l'enseigne ailleurs sur le ticket (en-tête, ligne du SIRET, adresse, site web) ; s'il n'en trouve pas, le champ reste vide avec un avertissement au lieu d'afficher « Carte Bancaire ».
- **Le magasin lu est rapproché de vos tiers** : « BOULANGERIE DU COIN » devient « Boulangerie du Coin » comme dans vos comptes, et la catégorie proposée est celle de vos dernières opérations chez ce tiers (ou de vos règles). Cela vaut maintenant aussi quand c'est l'IA qui lit le ticket, dans l'écran de validation comme dans l'assistant.
- **L'assistant connaît vos catégories, vos tiers et votre compte courant** quand vous lui joignez un ticket : il reçoit la liste complète des catégories et sous-catégories du fichier, les tiers connus proches du magasin lu avec leur catégorie habituelle, et le compte courant à utiliser par défaut. Il propose donc l'opération avec un tiers et une catégorie existants, sur le compte courant, et ne vous pose une question que si une information est vraiment impossible à déduire. Seuls des noms lui sont transmis, jamais votre registre.
- **Nouvel outil « chercher_tiers »** pour l'assistant et pour Claude Desktop (MCP) : il retrouve un tiers connu à partir d'un nom approximatif et donne sa catégorie habituelle. « lister_categories » indique aussi si une catégorie est une dépense ou un revenu.

## [0.1.95] - 2026-12-07

Pointo propose d'installer Node.js pour l'agent ACP, qui peut maintenant fonctionner avec votre abonnement Claude, sans clé d'API.

### Ajouté

- **Agent ACP sans clé d'API, avec votre abonnement Claude** (Paramètres › Intelligence artificielle › Agent ACP) : la clé devient facultative. Sans clé, l'agent utilise la connexion Claude Code de ce PC : installez Claude Code (bouton « Installer Claude Code… »), tapez `claude` dans un terminal et connectez-vous une fois avec votre compte Claude (Pro, Max). Pointo ne voit ni ne garde vos identifiants, et une clé `ANTHROPIC_API_KEY` présente dans Windows n'est pas utilisée en douce. Si Claude Code n'est pas connecté, le test le dit et explique quoi faire. Avec une clé enregistrée, c'est elle qui sert, comme avant. Réservé à un usage personnel : les conditions d'Anthropic ne permettent pas de faire passer par un abonnement les demandes d'autres personnes.
- **Node.js manquant ? Pointo le dit et propose de l'installer** (Paramètres › Intelligence artificielle › Agent ACP). En ouvrant les réglages de l'agent ACP, ou quand le test échoue faute de Node.js, un encadré l'explique avec trois boutons : « Télécharger Node.js (site officiel) » ouvre nodejs.org dans le navigateur ; « Installer avec winget… » (Windows 10 et 11) installe le paquet officiel Node.js LTS après votre confirmation, Windows demandant l'autorisation d'administrateur ; « Réessayer » cherche Node.js à nouveau et relance le test. Quand Node.js est là, sa version s'affiche.
- **Où trouver la clé d'API Claude** : une ligne visible sous la clé et un bouton « Créer une clé… » qui ouvre la page des clés d'API de platform.claude.com. La clé se paie à l'usage, à part de l'abonnement Claude (Pro, Max).

### Modifié

- **Plus besoin de redémarrer Pointo après avoir installé Node.js** : Pointo le trouve dans son dossier d'installation même si Windows n'a pas encore mis à jour le chemin des programmes.

## [0.1.94] - 2026-12-07

Des Paramètres rangés en pages, et une IA de secours si la première ne répond pas.

### Ajouté

- **IA par défaut et IA de secours** (Paramètres › Intelligence artificielle › Ordre d'utilisation) : rangez vos IA dans l'ordre (↑ ↓) ; la première sert par défaut. Avec « Si une IA ne répond pas, basculer tout de suite sur la suivante », Pointo essaie l'IA suivante quand celle en cours est injoignable, trop lente, refuse la clé, a atteint son quota, n'a pas le modèle ou renvoie une réponse illisible. Cela vaut pour la lecture des tickets, le classement des imports et l'onglet Questions. Pointo dit alors quelle IA a répondu et pourquoi (« Réponse de Google Gemini : LM Studio n'a pas répondu… »). Il ne bascule jamais si vous annulez, et l'assistant ne change d'IA qu'avant sa première réponse, pour ne pas refaire deux fois une modification.
- **L'agent ACP (Claude)** peut lui aussi servir d'IA par défaut ou de secours.
- **Avertissement** quand une IA de secours est en ligne alors que la première est sur le PC : si celle-ci ne répond pas, les données peuvent partir sur Internet.
- **« Tester toutes les IA »** vérifie la liste d'un coup ; chaque IA affiche « Répond » ou « Ne répond pas ».
- **Recherche dans les Paramètres** : « Chercher un réglage » trouve un réglage par son nom ou un mot proche (« thème », « clé », « port », « secours »…), ouvre sa page et l'entoure quelques secondes.

### Modifié

- **Paramètres en pages**, avec une colonne de catégories à gauche : Apparence, Registre, Intelligence artificielle, Assistants (Claude Desktop, MCP), Lecture des tickets, Mises à jour, Journal, Données et sauvegardes. Quand la fenêtre est étroite, les catégories passent en onglets au-dessus de la page.
- **État visible à côté des catégories** : IA choisie (et nombre d'IA de secours), Claude Desktop connecté ou serveur en marche, module de lecture des tickets installé, nombre de nouvelles versions dans le journal.
- **Explications repliées** derrière un « ? » à côté de chaque réglage ; les avertissements importants restent visibles, en plus court.
- **« Rétablir par défaut » par page** (Apparence, Registre), avec confirmation : il ne remet que les réglages de la page. Les modules de l'Accueil ne sont plus remis à zéro.
- **Données et sauvegardes** : raccourcis vers Exports et sauvegardes et vers Chiffrement, à côté de l'ouverture des fichiers .pointo.
- Les réglages déjà enregistrés sont repris tels quels : rien à refaire après la mise à jour. Les IA de secours sont rangées à part (`ia-secours.json`) ; une version précédente de Pointo continue d'utiliser l'IA par défaut.

## [0.1.93] - 2026-12-07

Un nouveau fournisseur d'IA : l'agent Claude par l'Agent Client Protocol.

### Ajouté

- **Paramètres › Intelligence artificielle › « Agent ACP (Claude) »** : Pointo lance sur le PC l'adaptateur Claude de l'Agent Client Protocol (commande `npx`, Node.js requis) et lui transmet la lecture des tickets, la proposition de catégories à l'import et les questions de l'écran Questions. Il utilise la même clé d'API que le fournisseur Claude (payant à l'usage).
- **« Tester la connexion »** démarre l'adaptateur, vérifie qu'il répond et que la clé est acceptée, puis propose la liste de ses modèles.
- **Sécurité** : la clé n'est passée qu'à l'adaptateur, par son environnement, jamais dans une ligne de commande, un message ou un export. L'agent n'a accès ni à vos fichiers ni au terminal : Pointo refuse toute demande d'outil, et les calculs sur vos comptes restent faits par Pointo, avec les mêmes confirmations qu'avant.
- **Pannes expliquées** : Node.js absent, adaptateur arrêté, pas de réponse ou délai dépassé donnent un message clair ; l'application n'est jamais bloquée et « Arrêter » interrompt la demande. L'adaptateur s'arrête seul après 5 minutes sans demande.

## [0.1.92] - 2026-12-07

Mise à jour : les notifications restent nettes pendant le téléchargement.

### Corrigé

- **Notifications en bas à droite pendant une mise à jour** : quand on lance « Installer et redémarrer », la fenêtre « Téléchargement de la mise à jour… » floute l'arrière-plan, et les notifications (« Mise à jour disponible », messages d'information) étaient floutées avec lui. Elles restent maintenant nettes, par-dessus le flou, tant que la fenêtre de chargement est affichée. Le flou du reste de l'écran ne change pas.

## [0.1.91] - 2026-12-07

Un installateur aux couleurs de Pointo.

### Modifié

- **Assistant d'installation (Setup.exe) habillé aux couleurs de Pointo** : grande image bleue avec le logo sur les pages d'accueil et de fin, bandeau au logo en haut des autres pages (et de la désinstallation), comme l'écran de démarrage.
- **Textes de l'assistant réécrits** : l'accueil explique ce qu'est Pointo, qu'il s'installe pour votre session sans droits administrateur et que vos fichiers de comptes ne sont jamais touchés. La page de fin propose « Lancer Pointo maintenant », « Ajouter un raccourci sur le Bureau » et un lien vers le site de Pointo.
- **Confirmation avant d'abandonner** l'installation avec « Annuler ».
- **Installateur MSI** : même bandeau et même image d'accueil.

## [0.1.90] - 2026-12-07

Version portable : les fichiers `.pointo` peuvent s'ouvrir d'un double-clic avec elle.

### Ajouté

- **Paramètres › Fichiers .pointo** (version portable) : le bouton « Ouvrir les fichiers .pointo avec cette application » déclare ce `pointo.exe` à Windows pour les fichiers `.pointo`, pour votre compte seulement et sans droits d'administrateur. Jusqu'ici, choisir la version portable dans « Ouvrir avec » ne proposait que « Une seule fois ».
- Si Windows garde une autre application choisie auparavant, Pointo ouvre la page « Applications par défaut » de Windows sur « Pointo (version portable) » : il reste à choisir Pointo pour `.pointo`.
- **Dossier de Pointo déplacé** ou clé USB qui change de lettre : au lancement suivant depuis le nouvel emplacement, l'association suit le nouveau `pointo.exe`.
- **Retirer l'association** à tout moment depuis la même carte. Si Pointo est aussi installé, les fichiers `.pointo` s'ouvrent de nouveau avec la version installée.

### Inchangé

- La version installée (Setup.exe ou MSI) ouvrait déjà les fichiers `.pointo` : rien ne change pour elle, et la version portable ne modifie jamais son association.

## [0.1.89] - 2026-12-07

Accueil : les cartes ne se chevauchent plus.

### Corrigé

- **Carte « Budgets à surveiller » de l'accueil** : quand l'accueil s'affiche sur deux colonnes, les alertes de budget débordaient de leur carte et passaient par-dessus « Points à vérifier » et « Mes comptes ». Elles s'adaptent maintenant à la largeur de leur carte : nom et jauge sur une ligne, montants et message juste en dessous. Sur une carte large (une seule colonne), la présentation sur une ligne ne change pas.

## [0.1.88] - 2026-12-06

Formulaire de saisie allégé : le champ « N° » disparaît.

### Retiré

- **Champ « N° » du formulaire de saisie** (et la touche « + » qui y mettait le numéro de chèque suivant), pour tous les types d'opération. Le champ « N° de chèque » de la fiche « Plus… » n'est plus modifiable non plus.

### Inchangé

- Les numéros déjà présents (opérations importées de Money, QIF ou OFX, ou saisies avant cette version) restent dans le fichier : ils s'affichent toujours dans le registre (« n° 1234 » à côté du tiers), dans la fiche « Plus… » en lecture seule, sont trouvés par la recherche et repartent dans les exports. Corriger une opération ne les efface pas.

## [0.1.87] - 2026-12-06

Un bouton « Fichier » remplace « Enregistrer » et « Fermer le fichier », avec « Enregistrer sous… » et « Enregistrer et quitter ».

### Ajouté

- **Menu « Fichier »** dans la barre du haut, à la place des boutons « Enregistrer » et « Fermer le fichier » : Enregistrer (**Ctrl+S**), Enregistrer sous… (**Ctrl+Maj+S**), Fermer le fichier, Enregistrer et quitter. Le bouton affiche toujours « Enregistré ✓ » une fois l'enregistrement fini.
- **Enregistrer sous…** : enregistre une copie complète du fichier ailleurs (clé USB, autre dossier, autre nom), avec le même mot de passe ou le même fichier-clé. Pointo reste sur le fichier ouvert : vos saisies suivantes continuent d'aller dans celui-ci. La copie ne peut pas remplacer le fichier ouvert ni un fichier de comptes ouvert en ce moment, ici ou sur un autre PC.
- **Enregistrer et quitter** : enregistre le fichier, le ferme (sauvegarde de fermeture faite, verrou libéré), puis ferme Pointo. Si l'enregistrement échoue, Pointo reste ouvert et le dit. Pas de « Quitter sans enregistrer » : chaque saisie est déjà écrite dans le fichier.

## [0.1.86] - 2026-12-05

Fichier de comptes plus sûr : le `.pointo` est toujours complet, les sauvegardes ne se perdent plus, et deux PC ne peuvent plus écrire en même temps sans le savoir.

### Corrigé

- **Fichier protégé repris sur un second PC** : « Reprendre la main » réutilise le mot de passe déjà saisi (et le demande s'il manque) au lieu d'échouer et de fermer le fichier. Si la reprise échoue quand même, le fichier reste ouvert en lecture seule.
- **Sauvegardes de deux fichiers aux noms proches** (« Comptes » et « Comptes_Pro » dans le même dossier) : les sauvegardes de l'un supprimaient celles de l'autre, au point de n'en laisser aucune. Chaque fichier ne compte plus que les siennes.
- **Restaurer la plus ancienne sauvegarde** après avoir modifié le fichier la supprimait (la sauvegarde de fermeture faite juste avant prenait sa place) et la restauration échouait. Elle est maintenant mise de côté d'abord.
- **« Reprendre la main » sur un autre PC** : quand le premier PC fermait Pointo, il effaçait le verrou du second, et un troisième pouvait alors écrire en même temps. Un verrou repris ailleurs n'est plus jamais effacé, et le premier PC passe aussitôt en lecture seule (bandeau « Un autre PC a repris la main »), sans rien perdre de ce qui était déjà saisi.
- **Fichier toujours complet, même sans « Enregistrer »** : chaque modification est recopiée tout de suite dans le `.pointo` lui-même. Un plantage, une coupure de courant ou un arrêt de Windows ne laissent plus un fichier à moitié à jour sur OneDrive ou sur la clé USB.
- **Fichier d'un ancien format ouvert sur un autre PC** : il n'est plus jamais modifié depuis ce PC (cela créait des conflits OneDrive). Une copie mise à jour est lue en lecture seule à la place.
- **Restauration après un plantage** : les dernières saisies restées dans le journal du fichier sont gardées dans la copie « avant restauration » au lieu d'être effacées, et le fichier est remplacé d'un coup (plus de fichier à moitié copié en cas de coupure).
- **Restaurer une sauvegarde garde la protection du fichier** : une sauvegarde d'avant le mot de passe ne rend plus le fichier lisible sans mot de passe. Une sauvegarde faite avec un ancien mot de passe se restaure : Pointo demande celui qu'avait le fichier à cette date.
- **Mot de passe mémorisé sur ce PC** : il suit le fichier quand celui-ci est déplacé, renommé, ou que la clé USB change de lettre.
- Une erreur interne inattendue ne bloque plus toutes les commandes suivantes (dont la fermeture et sa sauvegarde).

### Ajouté

- **Contrôle du fichier à l'ouverture** : un fichier abîmé est signalé (bandeau rouge, lien vers les sauvegardes) et ne produit plus de sauvegardes qui remplaceraient les bonnes.
- **Copies en conflit OneDrive, Google Drive ou Dropbox** signalées à l'ouverture (« Comptes-NOMDUPC.pointo », « Comptes (1).pointo ») : elles peuvent contenir des saisies faites sur l'autre PC.
- **Verrou qui donne signe de vie** : sur l'autre PC, « ouvert ailleurs » précise quand Pointo ne répond plus depuis plus d'une demi-heure (sans doute mal fermé), pour reprendre la main en confiance.
- **Copie de secours des sauvegardes sur ce PC**, en plus du dossier « Sauvegardes » à côté du fichier : une clé USB perdue ou un dossier OneDrive supprimé n'emportent plus tout. Elles apparaissent dans la liste (« copie de ce PC »).
- **Historique plus long** : en plus des 10 sauvegardes les plus récentes, la dernière de chaque jour sur deux semaines et celle de chaque mois sur six mois.
- **Copie de secours du fichier-clé** proposée juste après sa création, vérifiée octet par octet.

### Sécurité

- **Protéger, changer ou retirer le mot de passe convertit aussi les sauvegardes** : plus aucune copie lisible sans mot de passe ne reste dans « Sauvegardes » (ni sur OneDrive) à côté d'un fichier protégé.
- Une copie provisoire laissée par un changement de protection interrompu est supprimée à l'ouverture suivante, et les sauvegardes inachevées ne sont jamais prises pour des bonnes.

## [0.1.85] - 2026-12-05

Un vrai bouton « Enregistrer », et le fichier est enregistré puis fermé avant chaque mise à jour.

### Ajouté

- **Bouton « Enregistrer »** dans la barre du haut, à côté de « Fermer le fichier » (aussi **Ctrl+S**, et dans le menu du clic droit). Vos saisies étaient déjà écrites sur le disque à chaque modification, mais une partie restait dans un petit fichier voisin (`.pointo-wal`) jusqu'à la fermeture. « Enregistrer » recopie tout dans le fichier `.pointo` lui-même : vous pouvez alors le copier seul sur une clé USB ou un autre PC, chiffré ou non, sans rien perdre, même avec Pointo ouvert. Le bouton affiche « Enregistré » une fois fini.

### Corrigé

- **Mise à jour de Pointo** : le fichier ouvert est maintenant enregistré puis fermé proprement (sauvegarde de fermeture faite, verrou libéré) juste avant l'installation, après le téléchargement. Auparavant, l'installateur arrêtait Pointo sans lui laisser le temps de fermer le fichier. Si l'enregistrement échoue, la mise à jour n'est pas lancée ; si l'installation échoue, le fichier est rouvert.

## [0.1.84] - 2026-12-05

Le serveur MCP exige un jeton d'accès, propre à chaque fichier de comptes.

### Sécurité

- **Jeton d'accès sur le serveur MCP** : une fois le serveur activé (Paramètres › Claude Desktop et autres assistants), chaque requête doit porter le jeton secret du fichier de comptes ouvert. Un programme du PC qui ne le connaît pas est refusé : il ne peut plus lire vos comptes simplement en appelant l'adresse `127.0.0.1:7311`.
- **Un jeton par fichier**, tiré au hasard et rangé dans le fichier lui-même : chiffré avec lui s'il est protégé, jamais dans l'export ni dans « annuler ». Sans fichier ouvert, tout est refusé.
- La carte affiche le jeton du fichier ouvert (masqué par défaut, bouton « Afficher »), le copie et le **régénère** : l'ancien est alors refusé tout de suite. Elle signale aussi les connexions refusées depuis l'ouverture de Pointo.
- **Claude Desktop** : « Connecter Claude Desktop » lui donne le jeton du fichier ouvert ; il n'accède qu'à ce fichier-là. Si Pointo est ouvert sur un autre fichier, la carte le dit et propose « Relier à ce fichier » (puis redémarrer Claude Desktop). **Si vous aviez déjà connecté Claude Desktop, cliquez une fois sur « Relier à ce fichier » après la mise à jour.**
- **LM Studio** : la configuration à copier contient maintenant le jeton (`"headers": { "Authorization": "Bearer …" }`). Si vous aviez déjà branché LM Studio, recopiez-la dans son `mcp.json`.

## [0.1.83] - 2026-12-05

Le champ Tiers propose les tiers déjà utilisés sur le compte.

### Ajouté

- **Suggestions de tiers** : en cliquant dans « Payé à » / « Reçu de » (formulaire de saisie, fenêtre de modification d'une opération, validation d'un ticket), une liste s'ouvre comme celle des catégories : d'abord les tiers les plus utilisés sur ce compte (ceux des opérations pointées en tête), puis les autres tiers du compte, puis ceux des autres comptes. On tape quelques lettres pour la réduire (accents et majuscules ignorés : « societe » trouve « Société Générale »), flèches ou Tab pour s'y déplacer, Entrée pour choisir, Échap pour garder ce qu'on a tapé. Un nom nouveau reste possible : il apparaît en bas de la liste (« Nouveau tiers « … » »).
- **Un tiers écrit de plusieurs façons n'apparaît qu'une fois** : « Société Générale », « SOCIETE GENERALE » et « Societe generale. » ne font qu'une entrée, sous la forme la mieux écrite (avec ses accents et ses minuscules ; à égalité, la plus utilisée). Taper l'une de ces variantes et quitter le champ la remplace par cette forme.
- Choisir un tiers connu remplit, s'ils sont vides, la catégorie, le montant et le moyen de paiement de sa dernière opération sur ce compte.

## [0.1.82] - 2026-12-05

Pointo se comporte davantage comme un logiciel que comme une page web.

### Ajouté

- **Menu clic droit propre à Pointo** : le menu du navigateur (Précédent, Actualiser, « Enregistrer l'image sous… ») disparaît. Le clic droit propose les actions de ce qui est sous la souris :
  - **une opération du registre** : Modifier, Détails et pièces jointes, Afficher le PDF joint, Pointer ou Dépointer, Copier le montant ou le tiers, Supprimer ;
  - **plusieurs lignes sélectionnées** : Pointer, Dépointer, Copier le total, Supprimer les lignes ;
  - **une échéance à venir** : Saisir maintenant, Saisir avec un autre montant, Ignorer cette occurrence ;
  - **un compte** (barre latérale ou Gérer › Comptes) : Ouvrir le registre, Nouvelle opération, Rapprocher, Importer un relevé, Modifier, Monter, Descendre, Fermer, Supprimer ;
  - **une catégorie ou un tiers** : Renommer, Fusionner dans, Nouvelle sous-catégorie, Supprimer ;
  - **une pièce jointe, une photo ou un PDF affiché** : Afficher, Ouvrir avec l'application par défaut, Enregistrer sous, zoom, rotation ;
  - **ailleurs** : Annuler, Rétablir, Rechercher, Précédent, Suivant, Guide, Paramètres.

  Il s'utilise aussi au clavier (touche Menu ou Maj+F10, flèches, Entrée, Échap). Dans les champs de saisie, le menu Couper / Copier / Coller de Windows reste là.

### Modifié

- **Rapprochement** : les tableaux Débits et Crédits prennent le style du registre : vraies cases à cocher (au lieu des pastilles « C » et « ○ »), case d'en-tête pour pointer ou dépointer toute la colonne, compteur « 3 pointées sur 6 », mémo sous le tiers, et repères « écart ? » et « doublon ? » plus lisibles. Le clic droit sur une opération permet de l'ouvrir dans le registre.

### Corrigé

- **Pavé tactile** : en remontant tout en haut (ou en descendant tout en bas) d'une liste, toute la fenêtre ne « rebondit » plus avant de revenir d'un coup. Les listes intérieures (barre latérale, guide, catégories, recherche) ne font plus défiler la page une fois au bout.
- Les images (logo, vignettes) ne se glissent plus hors de la fenêtre comme sur une page web.

## [0.1.81] - 2026-12-04

Pointo occupe moins de mémoire, surtout avec les PDF et quand il est réduit.

### Amélioré

- **Visionneuse PDF** : seules les pages à l'écran (et juste autour) gardent leur image en mémoire ; les autres sont redessinées en y revenant. Pour un PDF de 40 pages parcouru jusqu'au bout, les images passent de près de 500 Mo à environ 30 Mo.
- **Lecture locale des tickets** : le moteur de lecture quitte la mémoire après 5 minutes sans ticket, ou dès que la fenêtre est réduite. Il se recharge tout seul, en une demi-seconde, au ticket suivant.
- **Fenêtre réduite** : Pointo rend aussi à Windows le cache du fichier de comptes (environ 16 Mo pour 100 000 opérations). Rien n'est perdu, il se remplit de nouveau à la prochaine lecture.

## [0.1.80] - 2026-12-04

Les échéances à venir du registre sont plus agréables à lire.

### Modifié

- **Échéances à venir dans le registre** : les grosses rayures grises sont remplacées par de fines hachures discrètes sur un fond à peine teinté. Les montants et libellés se lisent mieux, le motif ne se coupe plus entre les colonnes, et le survol de la ligne reste visible. Même rendu en thème clair, sombre, nuit et avec le thème de Noël.

## [0.1.79] - 2026-12-04

Les photos envoyées depuis le téléphone arrivent de nouveau dans Pointo.

### Corrigé

- **Envoi de photos par QR code** : le téléphone affichait « Relié à votre PC », mais chaque photo était refusée avec « Photo attendue en octets. » et rien n'arrivait. La politique de sécurité de la fenêtre bloquait le canal par lequel Pointo passe la photo de la liaison à l'enregistrement ; il est autorisé, et Pointo accepte aussi la photo si elle arrive par le canal de secours. Photos d'origine jusqu'à 25 Mo comprises.

## [0.1.78] - 2026-12-03

Plusieurs opérations sélectionnées se suppriment d'un coup.

### Ajouté

- **Supprimer plusieurs opérations** : avec plusieurs lignes sélectionnées (Maj+clic ou Ctrl+clic), le bouton « Supprimer… » de la barre de sélection, ou la touche Suppr, ouvre une confirmation qui indique le nombre de lignes et leur total. Si certaines sont rapprochées, il faut en plus cocher « Je confirme », comme pour modifier une opération rapprochée, et leur suppression entre au journal d'audit. Un seul Ctrl+Z rétablit toute la suppression. Si une ligne ne peut pas être supprimée (ligne venue d'une ventilation, titres d'un placement), rien n'est supprimé.

## [0.1.77] - 2026-12-03

Les échéances à venir restent affichées avec les vues « Ce mois-ci » et « Non pointées ».

### Amélioré

- Registre : le bloc « À venir dans les 60 jours » reste visible avec « Ce mois-ci », « 60 derniers jours » et « Non pointées » (y compris les échéances du mois suivant). La recherche garde les échéances dont le libellé ou la catégorie correspond. Toujours une seule ligne par échéance : la prochaine à valider.

## [0.1.76] - 2026-12-03

L'écran de démarrage n'a plus de halo noir.

### Corrigé

- Écran de démarrage : le halo noir autour de la carte et du logo animé a disparu (les ombres sombres s'affichaient en noir sur la fenêtre transparente de Windows). L'animation est inchangée.

## [0.1.75] - 2026-12-03

Modifier une opération rapprochée est plus clair, et le focus se voit sur les boutons Débit / Crédit.

### Amélioré

- Opération rapprochée : la case de confirmation est plus grande, dans un encadré avec un libellé clair, et se coche avec Espace. Enregistrer sans l'avoir cochée explique pourquoi et place le curseur sur la case.

### Corrigé

- Le contour de focus des boutons Débit / Crédit n'était pas visible en entier au clavier.

## [0.1.74] - 2026-12-03

Les clés d'API de l'IA sont maintenant enregistrées dans le fichier de comptes : elles le suivent d'un PC à l'autre.

### Modifié

- **Clés d'API dans le fichier de comptes** : la clé de Claude, Gemini, Groq, OpenRouter ou d'un autre service est enregistrée dans le fichier `.pointo` ouvert, et non plus dans le gestionnaire d'identifiants de Windows. Si le fichier est protégé par un mot de passe ou un fichier-clé, la clé est chiffrée avec lui ; sinon, Paramètres › Intelligence artificielle prévient qu'elle voyage en clair avec le fichier. Elle n'apparaît jamais dans l'export complet, dans « annuler / rétablir » ni dans ce que lit Claude Desktop.
- **Reprise automatique** : les clés déjà enregistrées sur ce PC sont copiées dans le premier fichier ouvert (modifiable) après la mise à jour, puis effacées du gestionnaire d'identifiants. Un autre fichier de comptes demandera de saisir la clé à nouveau.

## [0.1.73] - 2026-12-03

La liste des catégories se parcourt maintenant à la souris comme au clavier.

### Corrigé

- Cliquer sur la barre de défilement de la liste des catégories ne la ferme plus.

### Amélioré

- Dans la liste des catégories ouverte d'un clic (ou parcourue avec les flèches ou en tapant), Tab descend, Maj+Tab remonte et Entrée applique la catégorie surlignée. Ouverte en arrivant au clavier, Tab passe toujours au champ suivant.

## [0.1.72] - 2026-12-03

Le registre s'ouvre avec les opérations les plus récentes en haut, et les échéances à venir restent visibles quel que soit le sens du tri par date.

### Modifié

- **Plus récentes en haut par défaut** : sans tri choisi, le registre est maintenant trié par date décroissante. Si vous préférez les plus anciennes en haut, cliquez sur « Date » : ce choix reste mémorisé pour le compte.

### Corrigé

- **Échéances à venir avec le tri « plus récentes en haut »** : le bloc grisé « À venir dans les 60 jours » disparaissait quand le registre était trié par date décroissante. Il s'affiche maintenant dans les deux sens : en bas avec les plus anciennes en haut, en haut avec les plus récentes en haut, la plus proche juste à côté de la dernière opération. Le tri choisi reste mémorisé pour chaque compte.
- **Une seule ligne par échéance** : le bloc ne montre plus que la prochaine occurrence pas encore validée de chaque échéance (et non les deux ou trois suivantes). La courbe et le solde prévus comptent toujours toutes les occurrences des 60 jours.

### Amélioré

- Quand un filtre ou un tri par une autre colonne masque les échéances à venir, une ligne le signale sous la liste, avec un bouton « Les afficher ».

## [0.1.71] - 2026-12-03

Les gros comptes s'ouvrent et défilent maintenant sans attendre, même avec des milliers d'opérations.

### Amélioré

- **Registre des gros comptes beaucoup plus rapide** : au-delà de 1 000 opérations, seules celles autour de l'écran sont dessinées, les autres le sont au fil du défilement. Avec 15 000 opérations, le registre s'ouvre en 0,3 s au lieu de 5,6 s, défile sans à-coups et changer de thème ne fige plus la fenêtre. L'affichage ne change pas : mêmes colonnes, même largeur, mêmes raccourcis (flèches, Début, Fin, « Aller à »).

## [0.1.70] - 2026-12-03

Chasse aux bugs : six corrections dans l'import, l'assistant, la saisie et l'affichage.

### Corrigé

- **Import d'un tableur Excel** : un montant calculé par une formule (par exemple `=100-87,66`) est enregistré par Excel avec des restes de calcul (`12.340000000000003`) ; la ligne était refusée (« montant »). Elle est maintenant lue au centime.
- **Questions et Claude Desktop, total par catégorie** : « combien en Alimentation ? » comptait le montant entier d'une opération ventilée (ticket de supermarché réparti sur plusieurs catégories). Seule la part de la catégorie demandée est maintenant additionnée.
- **Calcul dans le montant** : `-0,05/2` donnait -0,02 alors que `0,05/2` donne 0,03. Une dépense s'arrondit désormais comme une recette (demi-centime arrondi loin de zéro).
- **« À valider »** : une proposition déposée entre minuit et 1 h (2 h en été) affichait la date de la veille (heure UTC). Elle est maintenant datée à l'heure du PC.
- **Import OFX** : un libellé contenant `&amp;lt;` était décodé deux fois (« < » au lieu de « &lt; »).
- **Avertissements lisibles dans tous les thèmes** : les messages orange (IA en ligne, lecture de ticket, envoi depuis le téléphone) étaient trop pâles sur fond clair et trop sombres en thème sombre ou nuit. Ils utilisent une couleur adaptée à chaque thème.

## [0.1.69] - 2026-12-03

Vous choisissez maintenant comment les comptes sont triés dans la barre latérale, et dans quelles catégories ils sont rangés.

### Ajouté

- **Trier les comptes de la barre latérale** : bouton « Trier » au-dessus des comptes, avec « Ordre personnalisé », « Nom (A à Z) », « Solde (du plus élevé au plus bas) », « Type de compte » ou « Dernière opération ». Le tri s'applique dans chaque catégorie et se manie aussi au clavier (flèches, Entrée, Échap).
- **Catégories de comptes personnalisables** (Gérer › Comptes) : les comptes y sont affichés par catégorie, comme dans la barre latérale. On peut créer une catégorie (« Cartes », « Comptes pro »…), la renommer d'un clic sur son nom, la monter ou la descendre, et la supprimer (ses comptes vont dans la catégorie de votre choix).
- **Ranger les comptes** : faites glisser un compte ou une catégorie par sa poignée, ou utilisez les flèches haut et bas (au bord d'une catégorie, le compte passe dans la voisine). La liste de chaque compte permet aussi de changer sa catégorie, comme le formulaire du compte.
- L'**Accueil** suit les mêmes catégories et le même ordre que la barre latérale.

### Modifié

- Les catégories, leur ordre, la place des comptes et le tri sont **enregistrés dans le fichier de comptes** : ils suivent le fichier d'un PC à l'autre. Un fichier existant est mis à jour automatiquement à l'ouverture (une sauvegarde est faite avant) : il garde les catégories d'avant (Comptes courants, Épargne, Placements, Crédits, Biens) et le même ordre.
- Tout changement de catégorie ou d'ordre s'annule avec **Ctrl+Z**. Un nouveau compte se range à la fin de la catégorie de son type.

## [0.1.68] - 2026-12-02

Les factures et tickets en PDF s'affichent maintenant dans Pointo, sans ouvrir un autre programme.

### Ajouté

- **Visionneuse PDF intégrée** : un PDF joint à une opération s'affiche en grand dans Pointo, toutes les pages à la suite, avec changement de page, zoom (boutons, Ctrl+molette, + et −), « Largeur » ou « Page entière », rotation et plein écran. Boutons « Ouvrir avec… » (lecteur PDF de Windows), « Enregistrer… » (copie du PDF) et « Retirer ». Le PDF est dessiné sur le PC : rien n'est envoyé sur Internet, et cela marche hors ligne.
- **Aperçu de la première page** dans le détail de l'opération (au lieu d'une simple icône), avec « Afficher le PDF ».
- **Trombone dans le registre** sur les opérations qui ont une pièce jointe : un clic ouvre directement le PDF joint.
- **Tickets et factures en PDF** : « 📷 Tickets… » accepte aussi les PDF. La première page est affichée et lue (module de lecture locale ou IA) comme une photo, et le PDF est joint tel quel à l'opération.
- **Arrêter la lecture d'un ticket** : pendant la lecture (module local ou IA), **Échap** ou le bouton **« Annuler »** l'arrête. La demande au modèle est coupée, rien n'est rempli ni enregistré, et l'écran affiche « Lecture annulée » pour saisir l'opération à la main. En lot, arrêter le lot abandonne aussi les lectures faites d'avance.

## [0.1.67] - 2026-12-02

Claude Desktop se branche sur Pointo en un clic, et peut maintenant classer vos opérations ou en ajouter, avec votre accord.

### Ajouté

- **Bouton « Connecter Claude Desktop »** (Paramètres › Claude Desktop et autres assistants) : Pointo écrit lui-même la configuration de Claude Desktop (sans toucher à vos autres connexions, l'ancien fichier est gardé) et active son serveur. Quittez puis rouvrez Claude Desktop : Pointo apparaît dans ses outils. C'est Claude Desktop qui se sert de Pointo, avec votre abonnement Claude, sans clé d'API.
- **Ce que Claude Desktop peut faire**, au choix :
  - **Lecture seule** : il consulte vos comptes ; une opération qu'il propose arrive dans « À valider » ;
  - **À confirmer** (par défaut) : chaque modification s'affiche dans Pointo, avec « Appliquer » et « Refuser » ;
  - **Automatique** : les modifications vérifiées sont faites tout de suite, un bandeau les annonce avec « Annuler ».
- Modifications possibles : changer la catégorie d'opérations, ajouter une opération (par exemple depuis la photo d'un ticket donnée à Claude), créer ou renommer une catégorie. Ce sont les mêmes actions vérifiées que l'assistant de l'onglet « Questions » ; rien n'est jamais supprimé. Une sauvegarde du fichier est faite avant la première modification, chacune est notée dans le journal et s'annule.
- Si Pointo est fermé, il s'ouvre à la première question de Claude. Il agit toujours sur le fichier ouvert : c'est Pointo qui le déverrouille, le mot de passe n'est jamais confié à Claude Desktop ni enregistré.
- L'écran explique que ce que Claude Desktop lit dans Pointo part chez Anthropic avec vos conversations.

## [0.1.66] - 2026-12-02

L'onglet « Questions » ressemble désormais à une messagerie avec une IA, et l'assistant continue de répondre quand vous changez d'onglet.

### Ajouté

- **Réponse en arrière-plan** : vous pouvez quitter l'onglet « Questions » pendant que l'assistant travaille. La réponse arrive quand même, la discussion et le message en cours de saisie sont conservés. Une petite roue à côté de « Questions » dans la barre latérale montre que l'assistant travaille, puis un point bleu signale la nouvelle réponse.
- **Bouton Arrêter** (carré, à la place d'« Envoyer ») : interrompt vraiment la demande au modèle. Votre question revient dans la zone de saisie ; les modifications déjà préparées restent affichées et annulables.
- **Régénérer** sous la dernière réponse : le modèle reformule sa réponse, qui remplace l'ancienne (refusé si elle a modifié vos comptes : annulez d'abord la modification).
- **Copier** une réponse d'un clic.
- **Mise en forme des réponses** : gras, listes, titres, tableaux et code s'affichent proprement. Le texte du modèle est toujours affiché sans HTML actif.

### Modifié

- Nouvelle présentation : discussions à gauche groupées par date (Aujourd'hui, Hier, 7 derniers jours, 30 derniers jours, puis par mois), fil centré, avatar Pointo, questions dans des bulles, cartes des modifications plus lisibles (icône et couleur selon l'état).
- Zone de saisie en bas qui s'agrandit avec le texte : Entrée envoie, Maj+Entrée va à la ligne. Le fil défile en douceur et un bouton ramène en bas quand on relit plus haut.
- Écran d'accueil avec quatre suggestions de questions.
- Le réglage des modifications (À confirmer, Automatique, Désactivées) se choisit dans un menu en haut à droite, avec l'explication de chaque mode.
- Icônes au trait cohérentes avec la barre latérale : renommer (crayon), supprimer (corbeille), joindre (trombone), envoyer, arrêter, copier, régénérer, nouvelle discussion. Plus d'émojis.
- Thèmes clair, sombre, nuit et Noël pris en charge.

## [0.1.65] - 2026-12-02

Correctif : un fichier enregistré par une version précédente s'ouvre de nouveau.

### Corrigé

- **Mise à jour automatique de l'ancien format, même quand le fichier semble déjà ouvert.** Après une mise à jour de Pointo, un fichier (protégé par mot de passe ou non) pouvait refuser de s'ouvrir avec « le fichier est dans un ancien format (version 12) : ouvrez-le d'abord en écriture ». Il est maintenant mis à jour tout seul à l'ouverture, avec une sauvegarde juste avant (dossier « Sauvegardes »).
- **Verrou laissé par un Pointo fermé brutalement** (mise à jour, plantage) sur ce PC : il est repris sans rien demander, et le fichier s'ouvre normalement en écriture au lieu de la lecture seule. Un fichier réellement ouvert sur un autre PC reste en lecture seule.

## [0.1.64] - 2026-12-02

Le choix du modèle Gemini, Groq ou OpenRouter ne propose plus de modèles qui ne peuvent pas répondre.

### Corrigé

- **Liste des modèles** (Paramètres › Intelligence artificielle › Tester la connexion) : seuls les modèles qui savent répondre en texte sont proposés. Les modèles de conversation en direct (« live »), de voix, de transcription, de génération d'images et d'embeddings sont écartés. Pour Gemini, Pointo demande à Google la liste des modèles qui répondent vraiment (et non plus la liste complète). Les modèles retirés de Groq n'apparaissent plus.
- Le modèle conseillé (gemini-flash-latest, Llama 4 Scout sur Groq, openrouter/free) est en tête de liste. Si le modèle choisi ne convient pas, le test de connexion le dit et en présélectionne un qui marche.
- Si un modèle ne convient pas, le message d'erreur l'explique en français (« ce modèle ne convient pas… choisissez un autre modèle dans la liste ») au lieu d'afficher la réponse brute du service.

## [0.1.63] - 2026-12-02

L'onglet « Questions » devient une vraie discussion avec l'assistant, qui peut aussi modifier vos comptes.

### Ajouté

- **L'assistant agit sur vos comptes** : changer la catégorie d'une ou plusieurs opérations, corriger une opération (date, montant, tiers, mémo), ajouter une opération, créer ou renommer une catégorie. Chaque demande est vérifiée par Pointo avant d'être faite (opérations et catégories existantes, montants, ventilation, opérations rapprochées protégées).
- **Ticket de caisse dans la discussion** : le bouton 📎 joint la photo d'un ticket ; Pointo la lit (module local ou IA) et l'assistant l'ajoute comme opération, photo jointe.
- **Trois réglages** (Paramètres › Modifications par l'assistant, ou directement dans l'onglet) :
  - **À confirmer** (par défaut) : chaque modification s'affiche avec « Appliquer » et « Refuser » ;
  - **Automatique** : la modification est faite tout de suite, avec un bouton « Annuler cette modification » ;
  - **Désactivées** : l'assistant répond seulement, une opération proposée va dans « À valider ».
- **Liste des discussions** : nouvelle discussion, rouvrir, renommer, supprimer. Les discussions sont enregistrées dans le fichier de comptes ouvert (et chiffrées avec lui s'il est protégé).
- Chaque modification de l'assistant est notée dans le journal d'audit, s'annule aussi par Ctrl+Z, et une sauvegarde du fichier est faite avant la première modification de chaque discussion.

## [0.1.62] - 2026-12-02

Une IA gratuite au choix : sur le PC ou en ligne, en plus de LM Studio et Claude.

### Ajouté

- **Nouveaux fournisseurs d'IA** (Paramètres › Intelligence artificielle), pour lire les tickets, proposer les catégories à l'import et répondre aux questions :
  - **Ollama**, sur ce PC : gratuit, rien ne part sur Internet ;
  - **Google Gemini**, **Groq** et **OpenRouter** (modèles « :free ») : offres gratuites en ligne avec une clé, nombre de demandes limité ;
  - **Autre service compatible OpenAI** : adresse, modèle et clé facultative.
- Les choix sont rangés en « Sur ce PC », « En ligne, offre gratuite » et « En ligne, payant », avec pour chacun une ligne qui dit ce qui est gratuit et ce qui est envoyé. Un avertissement rappelle ce qui part en ligne, et que les offres gratuites peuvent conserver et utiliser les données.
- « Tester la connexion » liste les modèles de chaque service (pour OpenRouter, seulement les gratuits) et présélectionne le plus adapté.

### Modifié

- **Une clé d'API par service**, toujours dans le gestionnaire d'identifiants de Windows, jamais dans le fichier de comptes ni dans les réglages. La clé Claude déjà enregistrée est conservée.
- Si un service refuse la réponse au format JSON strict, la demande est refaite automatiquement avec le format décrit dans la consigne.
- La carte Claude précise que l'API est payante à l'usage et non comprise dans un abonnement Claude.

## [0.1.61] - 2026-12-02

Envoi des tickets depuis le téléphone : fiable même quand la connexion coupe, et photos plus grandes.

### Modifié

- **Rien ne se perd** : chaque photo reste gardée sur le téléphone tant que Pointo ne l'a pas reçue et rangée. Elle part par petits morceaux confirmés un à un. Si la 4G coupe, si le téléphone se met en veille, si la page est rechargée ou si Pointo redémarre, l'envoi reprend tout seul là où il s'était arrêté, sans renvoyer ce qui est déjà arrivé, et sans jamais ranger deux fois la même photo.
- **Reconnexion automatique** des deux côtés : le téléphone réessaie avec une attente croissante (et le dit), Pointo se réenregistre auprès du service de mise en relation tant qu'il le faut. Une liaison muette est détectée en 15 secondes et rouverte.
- **Pointo redémarré** : la session en cours (même code, même QR code) reprend d'elle-même pendant l'heure qu'elle dure.
- **Photos plus grandes** : réduites à 3 000 pixels de côté (au lieu de 2 000) pour qu'un long ticket reste net, ou envoyées **d'origine** sans réduction (case à cocher sur le téléphone, 25 Mo au plus). Sessions d'une heure, 200 photos.
- Le téléphone garde l'écran allumé pendant l'envoi quand il le permet, et affiche l'avancement de chaque photo ; Pointo affiche la photo en cours de réception.
- Les photos restent toujours chiffrées avec le code de bout en bout, et rien n'est à configurer.

## [0.1.60] - 2026-12-02

Pointo plus rapide sur les gros fichiers, sans rien changer à l'écran.

### Modifié

- **Accueil et barre des comptes** : les soldes sont calculés directement dans le fichier, sans relire toutes les opérations (5 à 10 fois plus rapide sur un gros fichier).
- **Recherche globale (Ctrl+K)** : seules les opérations affichées sont lues (environ 4 fois plus rapide, à chaque lettre tapée).
- **Import d'un relevé** : la recherche des doublons ne compare plus chaque ligne à tout le compte (analyse de 1 000 lignes : 2 s → 0,25 s) ; la validation écrit tout en une seule fois, et si elle échoue, le fichier reste exactement comme avant l'import.
- **Fichiers protégés par mot de passe** : aussi rapides que les fichiers en clair une fois ouverts (le registre n'est plus redéchiffré à chaque affichage).
- **Annuler, supprimer, dernière date d'import, n° du prochain chèque, nombre d'usages des tiers et catégories** : quasi instantanés grâce à de nouveaux index. Le fichier passe au format 12 à sa première ouverture (une sauvegarde est faite avant, aucune donnée ne change).
- Exécutable plus compact (optimisation de l'ensemble du programme à la compilation).

## [0.1.59] - 2026-12-02

Un thème de Noël discret, activé tout seul pendant les fêtes.

### Ajouté

- **Thème de Noël** (Paramètres › Thème de Noël) : Automatique (du 1er décembre au 6 janvier, par défaut), Toujours ou Jamais. Le choix est mémorisé sur ce PC.
- Seulement quelques touches : un petit bonnet sur le logo et une fine guirlande lumineuse, immobile, sous la barre du haut ; sur l'écran de démarrage, une neige légère et le bonnet sur le logo. La neige reste immobile si les animations sont coupées ou si Windows demande de les réduire.
- Rien ne change dans le registre, les formulaires ni les montants : les couleurs des débits et crédits, l'accent et les thèmes clair, sombre et nuit restent les mêmes. Pas de décoration à l'impression.

## [0.1.58] - 2026-12-02

Registre plus confortable : barre « Aller à » sur le côté, raccourcis et total de la sélection.

### Ajouté

- **Barre « Aller à » sur le côté droit de la liste** du registre : quatre boutons ronds qui suivent le défilement, juste sous les titres de colonnes. Tout en haut, aujourd'hui, aller à une date, tout en bas. Un bouton devient pâle quand on est déjà en haut ou en bas.
- **Aller à une date** (Ctrl+G, ou le bouton calendrier de la barre) : tapez « 15 », « 15/11 » ou « 15/11/2026 » ; la liste se place sur la première opération de ce jour (ou la plus proche) et la sélectionne.
- **T** dans la liste : aller aux opérations d'aujourd'hui.
- **Début et Fin** remontent tout en haut ou descendent tout en bas de la liste, aussi quand le clavier n'est pas dans la liste (comme Ctrl+Début et Ctrl+Fin). Dans un champ de saisie, ces touches gardent leur rôle habituel.
- **Total de la sélection** : avec plusieurs lignes sélectionnées (Maj+clic, Ctrl+clic, Maj+flèches), le bandeau affiche la somme de leurs montants.

### Modifié

- La ligne active se repère mieux : un liseré bleu à gauche, même quand le clavier n'est pas dans la liste.
- Les boutons « ↑ Début » et « ↓ Dernières opérations », qui flottaient au milieu de l'écran au-dessus du formulaire, sont remplacés par la barre latérale.
- Guide (F1) : raccourcis du registre mis à jour.

## [0.1.57] - 2026-12-02

Envoi de photos de tickets depuis le téléphone, même en 4G, et site de Pointo.

### Ajouté

- **Tickets depuis le téléphone** (registre d'un compte, bouton « 📱 Depuis le téléphone… ») : Pointo affiche un QR code et un code à taper. Scannez-le avec l'appareil photo du téléphone, ou ouvrez drfrrobin.github.io/pointo/envoi et tapez le code, puis photographiez vos tickets ou choisissez-les dans la galerie. Le téléphone peut être en 4G ou sur un autre Wi-Fi que le PC. Chaque photo affiche « Reçue par Pointo » sur le téléphone dès que le PC l'a acceptée.
- Les photos reçues attendent dans « Tickets reçus (N) », dans l'en-tête du registre, et passent par l'écran de validation habituel (lecture par l'IA ou le module local, création de l'opération ou rattachement). Une photo validée quitte la liste ; « Supprimer la photo » écarte une photo ratée. La réception continue si l'on ferme la fenêtre du QR code.
- **Liaison directe et sécurité** : le téléphone et Pointo se retrouvent grâce au service public de mise en relation PeerJS, puis les photos passent par une liaison directe WebRTC (par un relais qui ne peut pas la lire si la 4G bloque la liaison directe). Rien n'est stocké en chemin. Chaque photo est aussi réduite puis chiffrée sur le téléphone (AES-256) avec une clé tirée du code : Pointo refuse tout ce qui ne vient pas d'un appareil qui a le code, et tout ce qui n'est pas une photo JPEG ou PNG lisible. Aucun port du PC n'est ouvert. Session de 30 minutes, 50 photos au plus, boutons Arrêter et Nouveau code.
- **Site de Pointo** (GitHub Pages) : présentation du logiciel et page « Envoyer des tickets » pour le téléphone.

## [0.1.56] - 2026-12-02

Chasse aux bugs : chiffrement, placements, pointage, import QIF et dates.

### Corrigé

- **Chiffrement, mot de passe mémorisé sur ce PC** : changer ou retirer la protection échouait toujours (« le mot de passe actuel ne correspond pas »), alors que l'écran ne le redemande pas. Le secret mémorisé sert maintenant de secret actuel.
- **Chiffrement, perte de données possible** : si Windows empêchait de remplacer le fichier au moment de le chiffrer ou de le déchiffrer (antivirus, outil de synchronisation), Pointo continuait sur une base vide en mémoire et tout ce qui était saisi ensuite était perdu. Le fichier d'origine, intact, est rouvert et l'erreur affichée.
- **Fichier redevenu en clair** (protection retirée sur un autre PC, copie remise à sa place) : avec un mot de passe mémorisé sur ce PC, il ne s'ouvrait plus du tout (« mot de passe incorrect » à chaque essai).
- **Restaurer une sauvegarde d'avant la protection** du fichier était refusé (« mot de passe incorrect ») : elle se restaure, et le fichier redevient en clair comme elle.
- Le secret enregistré ne contient que ce que la méthode choisie utilise (un mot de passe resté dans le formulaire ne s'ajoute plus à un fichier-clé).
- **Placements** : supprimer dans le registre l'opération d'un achat pouvait rendre impossible une vente plus récente ; la valeur du compte ne se calculait plus et l'Accueil, la barre latérale et les rapports tombaient en erreur. C'est maintenant refusé, comme dans l'écran Placements.
- **Pointage** : une opération ou une jambe de virement déplacée vers un autre compte gardait son état « pointé » ou « rapproché », ce qui faussait le solde pointé et le rapprochement du nouveau compte. Elle repart non pointée.
- **Import QIF** : un fichier commençant par un en-tête de compte (`!Account`) ou une liste de catégories était refusé ; le dernier enregistrement d'un fichier sans `^` final était perdu ; un QIF sans l'extension `.qif` n'était pas reconnu s'il commençait par `!Account` ou `!Option`.
- **Date du jour** : l'assistant de nouveau fichier, les placements, la création d'un compte et le tableau de prêt prenaient la date en temps universel, donc celle de la veille entre minuit et 1 h (2 h l'été).
- **Accessibilité** : la demande de mot de passe d'un fichier protégé se ferme avec Échap et est annoncée comme une boîte de dialogue.

## [0.1.55] - 2026-12-02

Chiffrement du fichier, assistant de nouveau fichier et filtres du registre mémorisés.

### Ajouté

- **Chiffrement du fichier** (Gérer › Chiffrement, en bas de la barre de gauche) : protégez le fichier ouvert, changez sa protection ou retirez-la. Quatre méthodes au choix : mot de passe ; mot de passe mémorisé sur ce PC (Gestionnaire d'identification de Windows, le fichier s'ouvre sans rien demander ici mais reste protégé ailleurs) ; fichier-clé (à garder par exemple sur une clé USB) ; mot de passe et fichier-clé. Tout le fichier est chiffré (AES-256, SQLCipher), sauvegardes comprises.
- À l'ouverture d'un fichier protégé (depuis l'écran d'accueil, les fichiers récents ou un double-clic dans Windows), Pointo demande le mot de passe ou le fichier-clé.
- **Assistant de nouveau fichier** : « Nouveau fichier de comptes » guide en quatre écrans, emplacement et devise, protection (ou aucune), premiers comptes (nom, type, banque, solde et date d'ouverture), puis récapitulatif.
- **Registre : filtres mémorisés par compte.** La vue rapide (Toutes, 60 derniers jours, Ce mois-ci, Non pointées), les filtres avancés et le tri de chaque compte sont gardés sur ce PC, en changeant de compte comme au redémarrage. « Réinitialiser », à côté des vues rapides, revient à la vue par défaut.

## [0.1.54] - 2026-12-02

En-tête du registre fixe, barre latérale réparée et corrections de bugs.

### Modifié

- **Registre : l'en-tête reste en haut** quand on fait défiler les opérations : nom du compte, soldes (actuel, pointé, prévu fin de mois), boutons Rapprocher, Tickets, Importer et Prévision, vues rapides, recherche et filtres, puis les titres de colonnes. Seules les lignes défilent. En fenêtre étroite ou basse, seuls les titres de colonnes restent fixes, pour garder de la place aux opérations.

### Corrigé

- **Barre latérale** : un clic sur un autre compte alors qu'un registre est déjà ouvert affiche bien ce compte (de même depuis l'Accueil, Ctrl+K et Précédent / Suivant).
- Barre réduite : elle ne reste plus dépliée par-dessus le registre après un clic à la souris.
- Registre : une frappe rapide dans la recherche ou des changements de compte rapprochés n'affichent plus les lignes d'une réponse dépassée ; le registre ne se charge plus deux fois à l'ouverture.
- Registre : en fenêtre moyenne, la colonne Catégorie ne s'affiche plus une lettre par ligne.
- Import CSV : un relevé daté sur deux chiffres (25/11/26) n'est plus importé en l'an 26.
## [0.1.53] - 2026-12-02

Fin de l'étape 3 : mensualités de prêt inscrites façon Money, placements titre par titre et assistant de questions.

### Ajouté

- **Questions sur vos comptes** (nouvel écran « Questions » de la barre latérale) : posez une question en français, par exemple « Combien ai-je dépensé en restaurants cette année ? ». Le modèle choisi dans les Paramètres (LM Studio sur le PC, ou Claude) fait calculer Pointo sur votre fichier (recherche, total, récapitulatif par catégorie, soldes) et répond en citant les opérations consultées, que l'on ouvre d'un clic. Il ne modifie rien : une opération qu'il propose arrive dans la boîte « À valider ».
- **Placements titre par titre** (bouton « Titres… » du registre d'un compte-titres, PEA ou assurance-vie, ou écran « Placements ») : achats (frais compris), ventes et dividendes, cours du jour saisi à la main ; pour chaque titre, quantité (fractions de parts acceptées), prix de revient moyen (PRU), valorisation, plus-value latente en euros et en %, plus-value réalisée et dividendes. Chaque mouvement passe par une opération du compte ; achats et ventes ne sont ni dépense ni revenu, les dividendes vont dans « Dividendes ». Le compte vaut son argent plus ses titres sur l'Accueil, dans la barre latérale et le rapport de patrimoine.
- **Mensualités de prêt inscrites automatiquement** : dans le tableau d'amortissement, choisissez « Payé depuis » (le compte courant). Chaque mensualité est inscrite à sa date sur ce compte, en une seule ligne ventilée comme sur le relevé : intérêts (« Intérêts d'emprunt »), assurance (« Assurance emprunteur ») et capital versé au compte de prêt, dont le solde suit le tableau. Pour les échéances déjà passées : « Les inscrire » (un Ctrl+Z les retire) ou « Elles sont déjà dans mes comptes ».
- **Une ligne de ventilation peut aller vers un autre compte** : dans la liste des catégories d'une ligne, choisissez « → nom du compte ». Exemple : une mensualité de prêt de 584,60 € ventilée en intérêts (catégorie), assurance (catégorie) et capital « → Prêt immobilier ». Le compte de destination reçoit automatiquement la ligne opposée, affichée « Ventilation de Compte courant ».
- La ligne reçue suit l'opération d'origine : modifier le montant ou la date, retirer la ligne ou supprimer l'opération met l'autre compte à jour (son pointage est gardé), et Ctrl+Z défait les deux d'un coup. Elle ne se modifie pas de son côté (son mémo et son pointage, si).
- Cette part ne compte ni en dépense ni en revenu : rapports, budgets et récapitulatif l'ignorent, comme un virement. Les deux comptes doivent avoir la même devise.

## [0.1.52] - 2026-12-02

Tableau d'amortissement des prêts (étape 3, tâche 3.9).

### Ajouté

- **Tableau d'amortissement** d'un compte de prêt, ouvert par « Tableau d'amortissement… » dans son registre : capital emprunté, taux annuel, durée en mois, assurance (aucune, % du capital par an ou montant par mois) et première échéance. Le tableau se recalcule à chaque saisie ; « Enregistrer » garde les paramètres dans le fichier (annulable avec Ctrl+Z).
- Résumé : mensualité et assurance, coût total du crédit (intérêts et assurance), capital restant dû aujourd'hui, échéances passées et à venir, date de la dernière échéance, et écart avec le solde du compte s'il y en a un. Courbe du capital restant dû et tableau année par année, chaque année dépliable mois par mois.
- La mensualité est calculée sans nombre à virgule, au centime près : 100 000 € à 3 % sur 20 ans donnent 554,60 €.

## [0.1.51] - 2026-12-02

Le prévisionnel compte les budgets (étape 3, tâche 3.7).

### Ajouté

- **Prévision de trésorerie** (Rapports) : horizon de 30 jours, 3, 6 ou 12 mois, et case « Compter les budgets ». Ce qui reste à dépenser de chaque budget est réparti jour par jour jusqu'à la fin de sa période, déduction faite de ce qui est déjà dépensé ou prévu par une échéance dans la catégorie ; chaque catégorie pèse sur le compte courant où elle est le plus dépensée. Un tableau donne la dépense budgétée prévue par catégorie, et le total s'affiche à côté du solde final.

## [0.1.50] - 2026-12-02

Pointo prend l'ergonomie de Microsoft Money, en plus moderne.

### Ajouté

- **Barre latérale** à la place des onglets du haut : Accueil, Échéancier (avec une pastille pour les échéances à valider), Rapports, Budgets, Importer, Rapprochements ; puis tous les comptes, groupés, avec leur solde (un clic ouvre le registre) et le patrimoine ; « Gérer » regroupe Comptes, Catégories et tiers, Règles, Devises, Exports. Elle se réduit à des icônes (bouton « Réduire » ou Paramètres, d'office en fenêtre moyenne) et devient un tiroir en fenêtre étroite.
- **Précédent / Suivant** comme dans un navigateur : flèches de la barre du haut, Alt+← / Alt+→, boutons latéraux de la souris.
- **Recherche universelle (Ctrl+K)** : aller à un compte, un écran ou un rapport, lancer une action (« Rapprocher Livret A », « Nouvelle échéance », « Nouveau virement »…), ou retrouver une opération dans tous les comptes (tiers, mémo, libellé, n° de chèque, catégorie).
- **Registre** :
  - en-tête du compte : nom (cliquer pour changer de compte), banque, dernier import et dernier rapprochement, soldes actuel, pointé et prévu en fin de mois, boutons Rapprocher…, Tickets, Importer ;
  - vues rapides : Toutes, 60 derniers jours, Ce mois-ci, Non pointées ;
  - colonnes Débit et Crédit (ou une seule colonne Montant) et mémo en seconde ligne, au choix dans Paramètres › Registre ;
  - les échéances des 60 prochains jours en lignes grises hachurées, avec le solde prévu, « Saisir » (ou un autre montant avec « ± ») et « Ignorer » ;
  - courbe du solde prévu sur 60 jours, point le plus bas en rouge.
- **Formulaire de saisie ancré** en bas du registre, à onglets Dépense, Recette, Virement et Ventilée (Alt+D, Alt+R, Alt+V, Alt+E) :
  - cliquer une ligne la charge pour la corriger, Échap revient à une nouvelle saisie ; « Plus… » ouvre la fiche complète ;
  - dans la date : + et − (jour suivant ou précédent), Page préc. et Page suiv. (± 1 mois), T (aujourd'hui), dates abrégées (« 27 », « 27/11 ») ;
  - « + » dans le N° donne le numéro de chèque suivant ;
  - petits calculs dans le montant (« 12,50+3,20 », « 3*4,99 ») ;
  - ventilation en ligne, avec le reste à répartir ; après Entrée, le curseur revient sur la date.
- **Rapprochement depuis le registre** : la date et le solde du relevé sont pré-remplis d'après le dernier relevé OFX importé ; le registre ne montre que les opérations à rapprocher, avec un bandeau Relevé / Pointé / Écart et les boutons Terminer, Ajuster et terminer, Pause, Abandonner ; l'écran détaillé reste disponible.
- **Échéancier** : les prochaines occurrences rangées par urgence (en retard, aujourd'hui, cette semaine, ce mois-ci, plus tard), avec Payer, Déposer ou Virer (montant ajustable) et Ignorer ; vue **calendrier** du mois.
- **Accueil en modules** : factures et dépôts à venir, dépenses du mois, prévision de solde, budgets à surveiller, points à vérifier, mes comptes. « Personnaliser » choisit les modules affichés et leur ordre.
- **Catégories et tiers** : un écran à deux volets. La fiche d'une catégorie ou d'un tiers donne le total du mois, de l'année, la moyenne sur 12 mois, le budget, douze mois en barres et les dernières opérations (un clic les ouvre dans le registre). Les tiers se renomment, se fusionnent (opérations, échéances et règles suivent ; Ctrl+Z annule), reçoivent une catégorie par défaut et se suppriment quand ils ne servent plus.
- **Rapports** : une galerie de six rapports, Où va mon argent (l'ancien Récapitulatif), Évolution mois par mois, Revenus et dépenses, Qui je paie, Évolution du patrimoine, Prévision de trésorerie ; graphiques lisibles au survol, clic jusqu'aux opérations, rapports favoris (étoile) gardés dans le fichier de comptes.

### Modifié

- Ctrl+1 à Ctrl+7 : Accueil, Registre, Importer, Rapprochements, Échéancier, Rapports, Budgets.
- Renommer un tiers avec un nom vide ou déjà pris est refusé (le message propose la fusion).
- Guide et visite guidée mis à jour.
## [0.1.49] - 2026-12-02

### Ajouté

- **Reprise d'un fichier Microsoft Money (.mny)** (étape 2.7). Dans l'écran Import, « Reprendre un fichier Microsoft Money » lit directement le fichier Money, sans passer par un export QIF :
  - le mot de passe du fichier est demandé s'il y en a un (il n'est jamais enregistré) ;
  - la liste des comptes Money s'affiche avec leur type, leur nombre d'opérations, leur période et leur solde ; on coche ceux à reprendre ;
  - sont repris : les comptes (solde d'ouverture, devise, comptes fermés), les opérations avec leur tiers, leur catégorie, leur numéro de chèque, leur mémo et leur état de pointage, les opérations ventilées, les virements entre comptes (reliés dans Pointo) et les échéances (en mode rappel) ;
  - seuls les catégories et tiers utilisés sont créés ; ceux qui existent déjà sous le même nom sont réutilisés ;
  - toute la reprise s'annule d'un seul Ctrl+Z, et une copie du fichier Pointo est faite avant.
- Le fichier Money n'est jamais modifié : il est lu en mémoire.

### Technique

- Crate `pointo-money` : déchiffrement des bases MSISAM (mot de passe condensé en MD5 ou SHA-1, RC4) et lecteur Jet 4 en lecture seule (catalogue, définitions de tables, cartes de pages, lignes déplacées, mémos longs, texte compressé). Vérifié sur un vrai fichier Money : lecture identique, ligne à ligne, à celle de la bibliothèque de référence Jackcess.
- Tests sur un faux fichier Money aux données inventées (`crates/pointo-money/tests/donnees/exemple.mny`), fabriqué par un programme fourni avec.

## [0.1.48] - 2026-12-01

### Ajouté

- **Points à vérifier sur l'Accueil.** Pointo signale ce qui mérite un coup d'œil dans les opérations des 30 derniers jours :
  - un montant inhabituel pour un tiers (au moins trois fois ce que vous lui payez d'habitude, et 20 € de plus) ;
  - des frais bancaires qui n'avaient pas été prélevés ces 12 derniers mois ;
  - un prélèvement apparemment en double (même compte, même tiers, même montant d'au moins 20 €, à moins de 3 jours) ;
  - une échéance en rappel toujours pas validée une semaine après sa date.
- Un clic ouvre le registre du compte (ou les échéances). « Écarter » ne signale plus ce point ; un lien les affiche de nouveau.

## [0.1.47] - 2026-12-01

### Ajouté

- **Abonnements détectés** (écran Échéances). Pointo repère les paiements réguliers au même tiers qui n'ont pas encore d'échéance : chaque mois, trimestre ou année, de montant proche (une hausse de prix de quelques centimes ne gêne pas), et toujours en cours. Pour chacun : rythme, montant, nombre de paiements, prochain paiement attendu et coût sur un an ; en tête, le coût annuel de tous les abonnements détectés.
  - « Créer l'échéance » l'ajoute en mode rappel à partir du prochain paiement attendu (Ctrl+Z l'annule) ;
  - « Écarter » ne le propose plus ; un lien permet de proposer de nouveau les abonnements écartés.
- Les courses au même magasin, les virements et les paiements arrêtés ne sont pas proposés.

## [0.1.46] - 2026-12-01

### Ajouté

- **Budgets à surveiller sur l'Accueil.** Une section « Budgets à surveiller ce mois-ci » liste, pour la devise de référence :
  - les budgets dépassés (de combien) ;
  - les budgets bientôt atteints, à partir de 80 % (ce qui reste) ;
  - les budgets dépensés plus vite que le mois ne s'écoule, avec la dépense attendue à ce jour (par exemple 50 % du budget dès le 10 du mois).
- Un clic ouvre l'écran Budgets. Sans budget à signaler, la section n'apparaît pas.
- **Budgets annuels.** Chaque budget se fixe « par mois » ou « par an ». Un budget annuel (vacances, impôts, cadeaux…) se suit de janvier à la fin du mois affiché, et l'Accueil le compare à la part de l'année écoulée.
- **Report d'un mois sur l'autre.** Avec la case « reporter », ce qui reste d'un mois s'ajoute au suivant et un dépassement s'en retire (par exemple 130 € dépensés en janvier pour 100 € : 70 € disponibles en février). Le report repart de zéro chaque mois de janvier.
- **Bilan de l'année** d'un budget, mois par mois : reporté, disponible, dépensé, reste.

### Format de fichier

- Table `budget` : colonnes `periode` et `report` (migration 0007).

## [0.1.45] - 2026-12-01

### Ajouté

- **Journal des modifications dans les Paramètres.** Nouvelle section en bas des Paramètres (et bouton « Voir les nouveautés » dans « Mises à jour ») :
  - l'historique de toutes les versions, en français, avec leur date ; il est intégré à Pointo et se lit sans connexion ;
  - la version installée est mise en évidence et dépliée ;
  - les versions arrivées depuis votre dernière visite portent la mention « Nouveau » ;
  - un champ de recherche filtre les versions (« budget », « OCR », « 0.1.40 »…) ;
  - les versions plus anciennes sont repliées, un clic les déplie.

### Modifié

- CHANGELOG : chaque version publiée porte sa date de publication (au lieu de « à venir »).
- CI : `npm test` vérifie que le CHANGELOG a une section datée pour la version de l'application, que les numéros de version de `Cargo.toml`, `package.json` et `tauri.conf.json` concordent et que les versions sont dans l'ordre. Une release ne peut donc plus partir sans ses notes.

## [0.1.44] - 2026-12-01

### Ajouté

- **Budgets mensuels (début de l'étape 3).** Nouvel écran « Budgets » (Ctrl+7) :
  - un montant mensuel par catégorie de dépense, saisi directement dans la liste (Entrée pour enregistrer, champ vide pour retirer) ; chaque changement s'annule par Ctrl+Z ;
  - un budget sur une catégorie compte aussi ses sous-catégories (« Alimentation » suit le supermarché, la boulangerie, le restaurant) ;
  - dépensé du mois, reste et jauge par catégorie : verte, orange à partir de 80 %, rouge en cas de dépassement ; un trait montre la part du mois déjà écoulée ;
  - totaux budgété / dépensé / reste et dépenses hors budget ; nombre de budgets dépassés ;
  - « Proposer » remplit le budget avec la dépense moyenne des 12 derniers mois, arrondie à l'euro ;
  - un clic sur un montant dépensé affiche les opérations du mois.
- Comme dans le récapitulatif, les virements entre comptes ne comptent pas, une opération ventilée compte pour sa part et un remboursement diminue le dépensé.
- Fusionner deux catégories garde le budget (celui de la catégorie qui reste, sinon celui de la catégorie fusionnée).
- Plan de développement : tâches de l'étape 3 détaillées (3.1 à 3.10).

### Format de fichier

- Nouvelle table `budget` (migration 0006). Un fichier ouvert avec cette version ne s'ouvre plus avec une version plus ancienne de Pointo (une sauvegarde est faite avant la migration).

## [0.1.43] - 2026-12-01

### Ajouté

- **Photo de ticket en grand.** Un clic sur la photo, ou le bouton « Plein écran », l'ouvre dans une visionneuse plein écran :
  - zoom à la molette (vers l'endroit pointé), aux boutons + et −, ou au double-clic ;
  - déplacement en glissant ou avec les flèches ;
  - rotation d'un quart de tour, « Ajuster à la fenêtre » et « 100 % » ;
  - fermeture par Échap ou par « Fermer ».
- La photo est affichée plus nette (jusqu'à 2 400 pixels) pour lire les petits caractères.
- À côté de la photo, les champs lus (tiers, date, montant, catégorie, moyen de paiement) restent modifiables pour comparer et corriger sans fermer la photo. Le texte lu par le module local y est aussi affiché.
- Disponible à la validation d'un ticket, dans l'essai du module de lecture (Paramètres) et sur les photos jointes à une opération.

## [0.1.42] - 2026-12-01

### Corrigé

- **Échéances : « Valider » et « Ignorer » ne marchaient pas** (« invalid args `echeanceId` for command `valider_occurrence` »). L'interface envoyait le paramètre sous le mot `echeance_id` alors que Pointo l'attend sous la forme `echeanceId` : aucun rappel ne pouvait être validé ni ignoré depuis l'écran Échéances (bug présent depuis la v0.1.7).

### Ajouté

- Vérification automatique (`npm run verifier`, lancée par la CI) : chaque appel de l'interface est comparé aux paramètres de la commande correspondante, pour que ce genre d'erreur ne puisse plus passer. Les 97 appels actuels sont conformes.

## [0.1.41] - 2026-12-01

### Modifié

- **Lecture locale des tickets : lignes penchées et tickets de transport.**
  - Une ligne un peu penchée (ticket courbé, photo de biais) est maintenant suivie le long de sa pente avant d'être lue. Avant, la lecture mordait sur les lignes voisines : sur un ticket TCL, « Justificatif d'achat » sortait en « Justificatifd'ac », espaces et fin de ligne perdus.
  - Les titres génériques (« Justificatif d'achat », « Reçu », « Ticket client », « Facture », « Duplicata »…) ne sont plus pris pour le commerçant.
  - « Le réseau X vous remercie » et « X vous remercie » donnent le nom du commerçant, même s'il est court (« TCL »).
  - Transports reconnus avec leur catégorie : réseaux urbains (TCL, RATP, Navigo, Tisséo, TBM, RTM, Ilévia…), trains (SNCF, TER, Ouigo, Trainline), cars et covoiturage (FlixBus, BlaBlaCar), péages et parkings (Vinci Autoroutes, APRR, Sanef, Bip&Go, Indigo, Effia…), taxis et VTC (G7, Uber, Heetch). Sans enseigne connue, « 1 VOYAGE ZONE 1 », « TITRE DE TRANSPORT » ou « GARE DE PEAGE » suffisent pour proposer la catégorie.

## [0.1.40] - 2026-12-01

### Ajouté

- **Registre : aller aux dernières opérations** : à l'ouverture d'un compte, la liste se place directement sur les opérations les plus récentes (en bas). Quand on remonte, un bouton « ↓ Dernières opérations » apparaît en bas à droite, et « ↑ Début » pour revenir en haut. Raccourcis : Ctrl+Fin et Ctrl+Début (hors d'un champ de saisie). Avec un tri par date décroissante, les boutons s'adaptent (les plus récentes sont alors en haut).

## [0.1.39] - 2026-12-01

### Corrigé (échéances)

- **« Modifier » une échéance ne faisait rien** : le formulaire ne s'ouvrait pas (erreur interne en copiant l'échéance affichée). Il s'ouvre maintenant, prérempli, et l'écran défile jusqu'à lui. La même erreur empêchait de choisir un profil d'import mémorisé.
- **Date de début avancée** : une échéance pas encore utilisée dont on avançait la date de début (du 5 décembre au 5 novembre) sautait les occurrences d'avant l'ancienne date. Elle repart maintenant de la nouvelle date.
- **Échéance terminée prolongée** : si sa dernière occurrence avait été ignorée, elle était proposée une seconde fois. Pointo repart désormais de la dernière occurrence traitée, créée ou ignorée.
- **Report au jour ouvré** : une échéance quotidienne reportée au jour ouvré créait trois opérations le lundi (samedi, dimanche, lundi). Une seule désormais.
- **Montant ajusté d'un rappel** : tapé sans signe (« 92 » pour un prélèvement de -89,00), il devenait une recette. Il garde maintenant le sens de l'échéance.
- **Virement récurrent** : le montant est toujours enregistré positif, même s'il avait été saisi en débit avant de cocher « Virement ».

### Modifié

- Échéances : la date de la prochaine occurrence s'affiche au format français, et « Supprimer » demande une confirmation (les opérations déjà créées restent).

## [0.1.38] - 2026-12-01

### Ajouté

- **Mise à jour automatique du module de lecture des tickets.**
  - Au lancement, au plus une fois par jour et sans ralentir l'ouverture, Pointo regarde si une nouvelle version du module est publiée. Si oui, une notification discrète propose « Mettre à jour » ou « Plus tard ».
  - Dans Paramètres, la carte du module affiche la version installée et un bouton « Rechercher une mise à jour ».
  - L'annonce de la nouvelle version est signée avec la même clé que les mises à jour de Pointo, et chaque fichier est vérifié (SHA-256) avant d'être utilisé.
  - La nouvelle version est téléchargée à côté de l'ancienne, qui reste en service jusqu'à ce que tout soit vérifié : en cas d'échec ou de coupure, rien ne change.
  - Rien n'est envoyé : la recherche ne fait que lire une page publique. Hors ligne, elle reste silencieuse.

## [0.1.37] - 2026-12-01

### Modifié

- **Lecture locale des tickets : commerçant et catégorie bien mieux trouvés.**
  - Le nom de l'enseigne est cherché sur tout le ticket, pas seulement en haut : le logo est souvent une image illisible, alors que le nom revient dans le site web, la ligne SIRET ou le pied de ticket. Environ 80 enseignes françaises sont reconnues (supermarchés, stations-service, restauration rapide, bricolage, etc.).
  - Sinon, Pointo cherche « Bienvenue chez… », puis une ligne de métier (« PHARMACIE DU MARCHÉ », « BOULANGERIE… »), et ignore les adresses, téléphones, SIRET, formes juridiques et lignes illisibles.
  - Le nom est rapproché de vos tiers, même s'il est écrit en pied de ticket ou mal lu d'une lettre.
  - Catégorie proposée dans cet ordre : vos règles (sur le nom ou sur une ligne du ticket), puis la dernière catégorie utilisée chez ce tiers, puis votre dernière correction, puis le genre de commerce (gazole donne Carburant, Doliprane donne Pharmacie, couverts donnent Restaurant, baguette donne Boulangerie).

## [0.1.36] - 2026-12-01

### Ajouté

- **Débit ou crédit** : dans les fenêtres de saisie et de modification d'une opération (y compris ventilée et ses lignes, montant en devise), la validation d'un ticket et le formulaire d'échéance, deux boutons « Débit » / « Crédit » à côté du montant. On tape le montant sans signe ; Débit est choisi par défaut (ou le sens du total pour une ligne de ventilation). Au clavier, la touche « - » choisit Débit et « + » Crédit ; un montant tapé ou collé avec un signe moins est toujours compris. Le montant s'affiche en rouge pour un débit, en vert pour un crédit.

## [0.1.35] - 2026-12-01

### Ajouté

- **Fenêtre de chargement** : dès qu'une action dure plus d'une demi-seconde (ouverture, création ou fermeture d'un fichier, lecture et import d'un relevé, classement par l'IA, lecture d'un ticket, pièce jointe, clôture d'un rapprochement, exports, restauration d'une sauvegarde, taux de change, test de l'IA, mise à jour), une petite fenêtre affiche ce qui se passe avec une barre de chargement. La barre montre l'avancement réel quand il est connu (téléchargement d'une mise à jour, en Mo et en %), sinon elle est animée avec le temps écoulé. Clavier et souris sont mis en pause pendant ce temps pour éviter une double action ; les actions rapides n'affichent rien, pour éviter les clignotements.

## [0.1.34] - 2026-12-01

### Ajouté

- **Lecture des tickets sur le PC, sans IA** : un module facultatif, absent de l'installateur. Dans les Paramètres, « Télécharger » (une trentaine de Mo, avec barre de progression ; une coupure se reprend où elle s'est arrêtée, et chaque fichier est vérifié par son empreinte SHA-256), puis un interrupteur pour l'activer. Le montant, la date, le commerçant et le moyen de paiement sont trouvés sur la photo ; la catégorie vient de vos règles, du tiers ou de vos corrections passées. La photo ne quitte jamais l'ordinateur. Comptez 1 à 3 secondes par ticket sur un petit PC. Le module se supprime depuis les Paramètres.

## [0.1.33] - 2026-12-01

### Ajouté

- **Règles proposées après un import** : quand vous avez choisi des catégories à l'écran (avec l'IA ou à la main), Pointo propose à la fin de créer les règles correspondantes (« Si le libellé contient CARREF MKT → Alimentation : Courses »). Le texte cherché se corrige, chaque règle se coche ou se décoche, et les prochains relevés se classent tout seuls.
- **Catégorie à la main à l'import** : chaque ligne à créer sans catégorie trouvée a maintenant son champ tiers et catégorie, même sans IA.

### Modifié

- **Dates au format français** (24/11/2026) dans le registre, l'import, l'accueil, le rapprochement, les échéances et le récapitulatif ; elles ne se coupent plus sur deux lignes.
- **Écran d'import plus lisible** : la colonne « Groupe » disparaît (les lignes ignorées sont grisées), un résumé « 6 à créer, 0 à fusionner… » et les boutons Retour et Valider restent collés en bas de la fenêtre, et les propositions de l'IA peu sûres (moins de 70 %) sont signalées en orange.
- Import : pluriels accordés dans les messages (« 6 lignes, dont 6 nouvelles »).

## [0.1.32] - 2026-12-01

### Modifié

- **Filtres du registre** : seule la recherche reste affichée ; les autres filtres (dates, montants, catégorie, pointage) se déplient avec le bouton « Filtres », avec des étiquettes visibles. Les filtres en cours s'affichent en pastilles (« « edf » ✕ », « non pointées ✕ ») avec « Tout effacer » : un filtre oublié ne fait plus croire que des opérations ont disparu.
- **Messages d'erreur** : plus de « Error: » en tête, et les erreurs techniques fréquentes de Windows et du fichier (fichier utilisé par un autre programme, accès refusé, disque plein, fichier introuvable, serveur injoignable…) sont expliquées en une phrase, avec le détail d'origine entre parenthèses.

### Ajouté

- **États vides utiles** : un registre vide propose d'importer un relevé ou de saisir une première opération ; une recherche sans résultat propose d'effacer les filtres. Sans aucun compte, le registre, l'import et le rapprochement proposent un bouton « Créer un compte ».
- **Confirmation de saisie** : après une opération saisie dans le registre, « ✓ Opération enregistrée (EDF, -89,00) » s'affiche quelques secondes avec un lien « Annuler ».

## [0.1.31] - 2026-12-01

### Modifié

- **Barre du haut resserrée** : six écrans de tous les jours restent visibles (Accueil, Registre, Importer, Rapprochement, Échéances, Récapitulatif). Comptes, Catégories, Règles, Devises et Exports sont rangés sous « Gérer ▾ ». La barre tient sur un écran plus étroit avant de se replier en menu ; c'est le nom du fichier qui se raccourcit d'abord.
- **Ctrl+1 à Ctrl+6** ouvrent les six écrans principaux.
- **Compte actif partagé** : le compte choisi dans le registre, l'import ou le rapprochement reste le même en passant d'un écran à l'autre.

### Ajouté

- **Accueil** : un clic sur un compte ouvre son registre ; « Voir toutes les échéances » et un clic sur une échéance ouvrent l'écran des échéances.

### Corrigé

- Accueil : le message sur les taux de change renvoyait à un onglet « Taux de change » qui s'appelle « Devises » ; c'est maintenant un lien vers cet écran.

## [0.1.30] - 2026-12-01

### Ajouté

- **Fichiers récents** (écran d'accueil) : un bouton ✕ à côté de chaque fichier le retire de la liste, et « Vider la liste… » la vide entièrement après confirmation. Les fichiers eux-mêmes ne sont jamais supprimés, seulement oubliés de la liste ; c'est rappelé à l'écran.

## [0.1.29] - 2026-12-01

### Ajouté

- **Catégorie au clavier** : au lieu d'une longue liste déroulante, on tape quelques lettres (« cour » pour « Alimentation : Courses ») et la liste se réduit aux catégories qui les contiennent, sans tenir compte des accents ni des majuscules. Les catégories les plus utilisées sont en tête. Flèches puis Entrée ou Tab pour choisir, Échap pour annuler. Partout où l'on choisit une catégorie : registre, modification d'une opération et ventilation, import, tickets, échéances, règles, boîte « À valider ».
- **Registre au clavier** : un clic sur une ligne (ou Tab jusqu'à la liste) la rend active. Ensuite :
  - flèches haut et bas, Début, Fin, Page préc. et Page suiv. pour se déplacer ;
  - Maj+flèche ou Maj+clic pour sélectionner plusieurs lignes, Ctrl+clic pour en ajouter une, Ctrl+A pour tout sélectionner, Échap pour désélectionner ;
  - Espace pour pointer ou dépointer, Entrée pour modifier, Suppr pour supprimer (Ctrl+Z la rétablit) ;
  - Ctrl+N place le curseur sur la ligne de saisie, Ctrl+F sur la recherche.
- **Cases de pointage** : la pastille ronde (« C », « R ») devient une vraie case à cocher, plus grande et plus facile à viser. Coche = pointée, cadenas = rapprochée.
  - Maj+clic sur une autre case pointe (ou dépointe) toute la plage entre les deux.
  - La case de l'en-tête pointe toutes les lignes affichées, ou les dépointe si elles le sont déjà ; combinée aux filtres, elle pointe par exemple toutes les opérations d'un mois.
  - Avec plusieurs lignes sélectionnées, une barre propose « Pointer », « Dépointer » et « Désélectionner ».
  - Un pointage en lot s'annule d'un seul Ctrl+Z ; les opérations rapprochées ne changent jamais.

### Modifié

- Registre : les titres de colonnes restent visibles en haut pendant le défilement, et la ligne de saisie reste visible en bas de la fenêtre.
- Registre : le bouton « Modifier » n'apparaît que sur la ligne survolée ou active, et la colonne d'état s'appelle « Pointé » au lieu de « É ».
- Guide (F1) : rubriques « Registre » et « Raccourcis clavier » mises à jour.

## [0.1.28] - 2026-12-01

### Corrigé

- **Navigation au clavier** : dans la barre du haut, le contour qui montre l'élément sélectionné (touche Tab) avait la couleur de la barre et restait invisible. Il est désormais blanc (ou noir sur un accent clair).
- **Thème sombre plus lisible** : les liens, les survols de boutons, le contour clavier et les choix sélectionnés des Paramètres utilisent une version éclaircie de la couleur d'accent (le bleu par défaut passait sous le seuil de lisibilité sur fond sombre). Les messages de réussite sont d'un vert plus clair.
- **Montants négatifs** : rouge un peu plus foncé en thème clair et plus clair en thème sombre, pour un contraste suffisant sur les deux fonds.
- **Import par IA** : le message affichait « 5 proposition(s) sur 0 ligne(s) » ; il donne maintenant le bon nombre de lignes envoyées, avec les pluriels accordés (« 5 propositions pour 6 lignes »).

## [0.1.26] - 2026-12-01

### Ajouté

- **Catégorisation des imports par l'IA** (étape 2.6), si l'IA est activée : à l'écran d'import, « ✨ Proposer tiers et catégories » traite les lignes à créer qui n'ont pas de catégorie (ni règle, ni historique, ni catégorie dans le fichier) :
  - pour chacune, l'IA propose un **nom lisible** (« CB CARREF MKT 2411 LYON » donne « Carrefour Market ») et une **catégorie choisie dans votre liste**, avec sa confiance ;
  - chaque proposition se garde, se corrige (tiers et catégorie modifiables) ou s'écarte (✕) avant de valider l'import ;
  - vos derniers classements servent d'exemples, et chaque import validé améliore les suivants ;
  - seuls le libellé et le montant des lignes concernées sont envoyés, jamais le nom ni le numéro du compte.

### Corrigé

- Paramètres › IA : le message « aucun modèle n'est installé » contenait une longue suite d'espaces.

## [0.1.25] - 2026-11-30

### Corrigé

- **Double-clic sur un fichier .pointo** : Pointo pouvait mettre très longtemps à démarrer puis rester bloqué sur « Chargement… ». L'interface interrogeait l'application avant qu'elle soit prête, pendant que le fichier s'ouvrait en bloquant tout le démarrage. Désormais la fenêtre s'affiche tout de suite avec « Ouverture de « nom du fichier »… », le fichier s'ouvre en arrière-plan, et :
  - si l'ouverture échoue, le message d'erreur s'affiche avec l'écran d'accueil ;
  - si elle dure plus d'une minute (disque réseau, OneDrive indisponible…), un message clair remplace l'attente ;
  - l'écran ne peut plus rester vide sur « Chargement… ».
- Même chose quand Pointo est déjà ouvert : la fenêtre ne se fige plus pendant l'ouverture du fichier.

### Ajouté

- **Icône des fichiers .pointo** dans l'Explorateur de Windows : une page avec le logo de Pointo. L'installateur la pose et rafraîchit l'Explorateur ; avec l'installation MSI, Pointo la pose lui-même au premier lancement.
- **La fenêtre se rouvre comme à la fermeture** : agrandie si elle l'était, sinon à la même taille. Elle s'ouvre toujours sur l'écran principal, centrée et à l'intérieur de l'écran, jamais sur un écran débranché depuis.

## [0.1.24] - 2026-11-30

### Modifié

- **Choix du modèle LM Studio dans une liste** (Paramètres › Intelligence artificielle) : « Tester la connexion » récupère les modèles disponibles dans LM Studio et les propose dans une liste, en indiquant ceux qui lisent les images et ceux déjà chargés. Un modèle qui lit les images est présélectionné (ou celui déjà choisi s'il existe encore), et le choix est mémorisé. « Autre (saisie manuelle)… » permet toujours de taper l'identifiant ; les modèles d'embeddings sont écartés.

## [0.1.23] - 2026-11-30

### Ajouté

- **Serveur MCP pour les assistants** (étape 2.5), désactivé par défaut (Paramètres › Assistants) :
  - Claude Desktop, LM Studio ou un autre assistant installé sur ce PC peuvent **consulter** vos comptes et soldes, les catégories, chercher des opérations et obtenir un récapitulatif par catégorie ;
  - ils peuvent aussi **proposer** une opération (ventilée ou non) : elle n'entre jamais directement au registre ;
  - la configuration à copier est affichée pour Claude Desktop (`Pointo.exe --mcp`) et pour LM Studio (`http://127.0.0.1:7311/mcp`) ;
  - seules les applications de ce PC peuvent s'y connecter, et une page web ne le peut pas.
- **Boîte « À valider »** 📥 dans la barre du haut, avec le nombre de propositions en attente : chaque opération proposée se corrige puis se valide (elle entre au registre) ou se rejette ; Ctrl+Z annule la décision.
- Guide : rubrique « Assistants et boîte À valider ».

### Format du fichier

- Nouvelle table `brouillon` (migration 0005) pour la boîte « À valider ».

## [0.1.22] - 2026-11-30

### Modifié

- **Interface plus économe en place** : nouvelle densité **compacte**, choisie par défaut. Barre du haut plus fine, marges de page, cartes, titres, boutons, champs et lignes de tableau resserrés : on voit davantage d'opérations à l'écran. La taille du texte ne change pas.

### Ajouté

- Paramètres : réglage **« Densité »** (Compacte ou Confortable, qui garde l'ancien espacement), mémorisé sur ce PC.

## [0.1.21] - 2026-11-30

### Ajouté

- **L'IA apprend de vos corrections** (étape 2.4) : quand vous corrigez ce qu'elle a lu sur un ticket (tiers, date, montant ou catégorie), la version corrigée est gardée dans le fichier de comptes. Les 5 dernières sont jointes à chaque nouvelle lecture comme modèles : noms de commerçants et catégories à votre façon.
- **Tickets par lot** : « 📷 Tickets… » accepte jusqu'à 20 photos d'un coup. Les lectures s'enchaînent à l'avance, une par une, pendant que vous validez les tickets à la suite (« Ticket 3 sur 12 »). « Passer ce ticket » en laisse un de côté, « Arrêter le lot » s'arrête là ; un bilan s'affiche à la fin.

### Format du fichier

- Nouvelle table `exemple_ia` (migration 0004) : les lectures corrigées, 50 au plus. Un fichier ouvert par cette version ne s'ouvre plus avec une version plus ancienne de Pointo.

## [0.1.20] - 2026-11-30

### Ajouté

- **Écran de validation d'un ticket** (étape 2.3) : dans le registre, bouton **« 📷 Ticket… »**.
  - La photo s'affiche à gauche, remise à l'endroit ; à droite, ce que l'IA a lu : date, montant, tiers, moyen de paiement et catégorie, tous corrigeables. Les champs douteux (confiance faible ou incohérence) sont en orange, et les articles lus restent consultables.
  - La catégorie est proposée d'après l'historique du tiers, sinon d'après les catégories des articles.
  - **Rattachement** : Pointo cherche les opérations du compte de même montant (à 10 jours près) ou d'un montant proche (1 € d'écart, 3 jours) ; la plus évidente est présélectionnée. La photo y est jointe, l'opération garde sa date et son montant, et reçoit tiers et catégorie seulement s'ils manquaient.
  - Sinon, l'opération est créée avec la photo jointe. Dans les deux cas, un seul Ctrl+Z défait tout.
  - IA désactivée ou lecture en échec : l'écran s'ouvre vide avec la photo, pour une saisie à la main.

## [0.1.19] - 2026-11-30

### Ajouté

- **Lecture d'un ticket de caisse photographié** (étape 2.2), avec l'IA choisie dans les Paramètres :
  - la photo est préparée sur le PC avant tout envoi : **remise à l'endroit** d'après l'orientation enregistrée par le téléphone, **niveaux de gris et contraste renforcé** (papier thermique pâle), **réduite** (2 000 pixels de côté long au plus) ;
  - le modèle renvoie commerçant, date, total, moyen de paiement et articles avec une catégorie proposée, en centimes entiers ;
  - les incohérences sont signalées en clair : somme des articles différente du total, date dans le futur ou de plus d'un an, total nul.
- Bouton **« Essayer sur une photo de ticket »** dans la carte « Intelligence artificielle » : affiche ce qui a été lu, avec la confiance par champ et le temps de lecture. Rien n'est enregistré ; l'écran de validation et le rattachement à une opération viennent ensuite (2.3).
- Guide : rubrique « Intelligence artificielle ».

## [0.1.18] - 2026-11-30

### Ajouté

- **Écran de démarrage animé** : dès le lancement, une petite fenêtre sur fond dégradé bleu nuit montre le logo Pointo qui se dessine, son point rouge qui apparaît avec un rebond, le nom qui monte en fondu, une barre de chargement et le numéro de version. La fenêtre principale se charge derrière, cachée, et n'apparaît qu'une fois prête : plus d'éclair blanc au démarrage.
- L'option « Animations » des Paramètres (et le réglage Windows « réduire les animations ») est respectée : l'écran s'affiche alors immobile et s'efface sans délai.

## [0.1.17] - 2026-11-30

### Ajouté

- **Étape 1b terminée.** Import de l'export QIF de Microsoft Money validé sur un vrai fichier (870 opérations sur trois ans) : réimporter le même fichier ne crée **aucun doublon**.
- Le « Solde initial » d'un export Money n'est plus importé comme une opération : pour un compte encore vide, Pointo propose de le reprendre comme **solde d'ouverture** (case cochée par défaut).
- **Échéances reconnues à l'import** : une ligne du relevé qui correspond à une échéance attendue (même compte, même sens, à 7 jours et 10 % près) reprend sa catégorie et son tiers, y est rattachée, et l'échéance passe à l'occurrence suivante. L'écran de validation l'indique (« ↻ échéance … »).

### Tests

- Fichier d'essai synthétique au format de l'export Money (`money_export_fictif.qif` : dates `JJ/MM'AAAA`, fins de ligne Windows, montants à milliers, lignes identiques le même jour) ; aucune donnée réelle n'est publiée.

## [0.1.16] - 2026-11-30

### Ajouté

- **Connexion à l'intelligence artificielle** (Paramètres, carte « Intelligence artificielle »), désactivée par défaut, en préparation de la lecture des tickets de caisse :
  - **LM Studio** sur ce PC : adresse du serveur local et modèle ; rien ne quitte l'ordinateur ;
  - **Claude** (Anthropic) : modèle et clé d'API, rangée dans le **gestionnaire d'identifiants de Windows**, jamais dans un fichier ; la photo d'un ticket sera envoyée à Anthropic ;
  - bouton **« Tester la connexion »** avec un message clair : serveur LM Studio arrêté, modèle non chargé, clé refusée…

### Modifié

- **Mise à jour en notification** : à chaque lancement, Pointo cherche une nouvelle version en arrière-plan (silencieux sans réseau ou si tout est à jour). Si elle existe, une carte flottante animée apparaît en bas à droite avec « Installer et redémarrer » et « Plus tard ». Les messages de recherche manuelle s'affichent de la même façon et se referment seuls.
- Paramètres : nouvelle carte « Mises à jour » (version installée, « Rechercher une mise à jour maintenant ») ; le bouton ⟳ de la barre reste disponible.

## [0.1.15] - 2026-11-30

### Ajouté

- **Taux BCE automatiques** (onglet Devises) : à l'ouverture d'un fichier, une fois par jour, Pointo récupère les taux de référence de la Banque centrale européenne pour les devises utilisées par vos comptes. Un taux saisi à la main n'est jamais remplacé. Réglage par fichier (activé par défaut) et bouton « Actualiser maintenant ». Hors connexion, rien ne bloque.
- **Guide intégré** : touche **F1** ou bouton **?** de la barre. Les rubriques de l'écran en cours s'affichent en premier ; la recherche fonctionne hors ligne, sans tenir compte des accents ni des majuscules.
- **Fichier de démonstration** refait : trois mois fictifs qui se terminent aujourd'hui (salaire, courses, factures, loyer en échéance automatique, épargne mensuelle vers le Livret A, remboursement du prêt), mois passés rapprochés.
- **Visite guidée** : proposée à la première ouverture de la démonstration, puis depuis le guide.
- **Bancs d'essai** lancés par la CI : 100 000 opérations ouvertes en moins de 2 s, 1 000 lignes importées en moins de 5 s. Les tests de l'application tournent aussi en CI.

## [0.1.14] - 2026-11-30

### Ajouté

- **Fichiers `.pointo` reconnus par Windows** (installateur et MSI) : type « Fichier de comptes Pointo » avec l'icône de Pointo et « Ouvrir avec Pointo » ; un **double-clic** ouvre le fichier dans Pointo, comme un document Word.
  - Si Pointo est déjà ouvert, le fichier s'ouvre dans la fenêtre existante, ramenée au premier plan (une seule instance de Pointo).
  - Double-clic sur le fichier déjà ouvert : rien ne change. Fichier invalide ou introuvable : un bandeau l'explique et le fichier en cours reste ouvert.
  - Version portable : pas d'association automatique (rien n'est installé), mais « Ouvrir avec… » vers `pointo.exe` fonctionne.

### Modifié

- **Vrais boutons partout** : relief léger, bordure, survol qui soulève et appui qui enfonce, dans tous les thèmes. Les actions qui ressemblaient à des liens (Retour des Paramètres, Modifier, Supprimer, Annuler, Ignorer, Restaurer, Renommer, Fusionner…) sont devenues des boutons ; Supprimer et Retirer passent en rouge au survol. Les pastilles de pointage sont des boutons ronds. Seuls le tri des colonnes et le détail d'une ligne du récapitulatif restent des liens.
- Écrans Bienvenue et Comptes alignés sur le même style de boutons ; fichiers récents présentés en boutons.

### Corrigé

- **Menu replié compact** : quand les onglets ne tiennent pas dans la barre, le menu s'ouvre en petit panneau sous son bouton (largeur limitée, hauteur adaptée à la fenêtre avec défilement si besoin) au lieu d'occuper toute la largeur et une grande partie de l'écran. Il se ferme par Échap ou par un clic ailleurs.
- Plus de bandes de surlignage étirées sur toute la largeur de la fenêtre dans le menu.
- Fenêtre très étroite : le nom « Pointo » s'efface pour ne plus être recouvert par le bouton du menu.

## [0.1.13] - 2026-11-30

### Ajouté

- **Onglet Paramètres** (bouton ⚙ de la barre du haut, accessible même sans fichier ouvert), réglages mémorisés sur le PC et appliqués tout de suite :
  - **taille du texte** au choix dans une liste, de 80 % à 175 % ;
  - **thème** : comme Windows, clair, sombre, ou nuit (contraste élevé) ;
  - **couleur d'accent** dans une palette de 9 couleurs, ou n'importe quelle couleur au choix ;
  - animations activables ou non (désactivées d'office si Windows demande de réduire les animations).

### Modifié

- **Nouvelle interface** : barre du haut **fixe** qui reste visible en faisant défiler, et qui **s'adapte à la largeur de la fenêtre** (et à la taille du texte) : quand les onglets ne tiennent plus, ils se replient dans un menu déroulant. Annuler, rétablir, paramètres et mise à jour deviennent des icônes.
- Animations douces : changement d'écran, menus, bandeaux, survol des boutons et des lignes ; tableaux en cartes arrondies, champs mis en valeur à la saisie.
- Onglets « Taux de change » et « Exports et sauvegardes » renommés « Devises » et « Exports » dans la barre.

### Corrigé

- Accueil : les montants des comptes sont de nouveau alignés à droite sous leurs en-têtes.

## [0.1.12] - 2026-11-30

### Ajouté

- **Exports et sauvegardes** (étape 1d, tâches 1d.3 à 1d.5), dans un nouvel onglet :
  - **export complet** en archive ZIP : un CSV par table, toutes les données en JSON et les photos des pièces jointes, relisibles sans Pointo (format décrit dans `docs/FORMAT_FICHIER.md`) ;
  - **export des opérations d'un compte** en CSV (Excel français), XLSX, QIF ou OFX, sur une période au choix ;
  - **sauvegardes automatiques** à la fermeture d'un fichier modifié (y compris en quittant Pointo), avant chaque import et avant une mise à jour du format ; les 10 plus récentes sont gardées dans `Sauvegardes` à côté du fichier ;
  - **restauration en deux clics** : la sauvegarde est vérifiée avant d'être restaurée, et l'état actuel est sauvegardé d'abord.

## [0.1.11] - 2026-11-30

### Modifié

- **Installateur (setup.exe)** : si Pointo est déjà installé dans la même version, il propose « **Réinstaller ou réparer** » ou « Désinstaller » ; si une version plus ancienne est installée, il propose « **Mettre à jour** » (recommandé) ou d'installer par-dessus. Chaque écran rappelle que les fichiers de comptes (`.pointo`) et leurs sauvegardes sont conservés : ils ne sont jamais dans le dossier du programme. Fautes de frappe des textes français d'origine corrigées.

## [0.1.10] - 2026-11-30

### Ajouté

- **Récapitulatif par catégorie** (étape 1d, tâches 1d.1 et 1d.2) : nouvel onglet avec, pour un mois, le total de chaque catégorie, le **mois précédent** et la **moyenne des 12 mois précédents** ; ou pour une **période libre**, les totaux seuls. Les virements entre comptes sont exclus et une opération ventilée compte pour sa part dans chaque catégorie.
- **Graphique** en barres des dépenses par catégorie ; un clic sur une catégorie affiche les **opérations** qui la composent.
- **Export PDF** du récapitulatif (tableau et barres), généré par Pointo sans bibliothèque externe.

## [0.1.9] - 2026-11-30

### Ajouté

- **Pointage et rapprochement** (étape 1c, tâches 1c.5 à 1c.10) :
  - **pointage** dans le registre : un clic (ou la barre d'espace) sur la colonne d'état bascule une opération entre non pointée et pointée, avec annulation possible ;
  - nouvel écran **Rapprochement** : date et solde du relevé, bandeau solde de début / relevé / total pointé / **écart**, opérations en deux colonnes (débits, crédits), **pause** (le pointage survit à la fermeture du fichier), terminer à écart nul, ou **ajuster** l'écart par une opération « Écart de rapprochement » (après confirmation) ;
  - **historique** des rapprochements et **annulation du dernier** (opérations de nouveau pointées, ajustement supprimé) ;
  - **aide à l'écart** : opérations dont le montant égale l'écart ou sa moitié (signe inversé) et doublons probables ;
  - mêmes règles pour la **caisse** (comptage) et les **cartes à débit différé** (relevé de carte) ;
  - une opération ou un virement **rapproché** ne se modifie ni ne se supprime sans confirmation ; chaque modification confirmée est **tracée** (avant / après) dans le journal, consultable depuis l'écran Rapprochement.

## [0.1.8] - 2026-11-30

### Ajouté

- **Mise à jour de la version portable** (tâche 1d.12) : `pointo.exe` seul cherche maintenant une version plus récente et propose « Télécharger et remplacer pointo.exe ». Le fichier est téléchargé, sa **signature est vérifiée** (même clé que les installateurs), puis l'ancien exécutable est renommé en `pointo.exe.ancien`, le nouveau le remplace dans le même dossier et Pointo se relance. Rien n'est modifié sans clic, ni en dehors du dossier de `pointo.exe` ; si ce dossier n'est pas modifiable, l'ancien reste en place et un message l'explique.
- Le workflow Release signe l'exécutable portable et joint `latest-portable.json` **dès que** les secrets de signature existent ; sans eux, la release se fait comme avant. Les releases antérieures n'ont pas ce fichier : la portable indique alors de télécharger à la main.

## [0.1.7] - 2026-11-30

### Ajouté

- **Échéances** (étape 1c, tâches 1c.1 à 1c.4) :
  - nouvel écran **Échéances** : récurrence tous les N jours / semaines / mois, jour fixe, dernier jour du mois ou « 2e mardi », durée sans fin, jusqu'à une date ou N occurrences, report au jour ouvré suivant ;
  - **génération au démarrage** : en saisie automatique, les opérations échues sont créées (Pointo fermé deux mois = deux loyers, jamais un de plus) en une seule commande annulable ; en rappel, les occurrences sont à valider (montant ajustable) ou à ignorer, dans l'ordre ;
  - **échéances des 30 prochains jours** et colonne **Prévu à 30 j** sur l'Accueil ;
  - **virements récurrents** entre deux comptes de même devise (les deux jambes sont créées et liées à l'échéance).
- Supprimer une échéance garde les opérations déjà générées. La ventilation d'une échéance n'est pas encore gérée.

## [0.1.6] - 2026-11-30

### Ajouté

- **OFX à plusieurs comptes** (export « tous les comptes » du Crédit Mutuel) : le fichier est lu compte par compte (`STMTRS` / `CCSTMTRS`), avec numéro, type, dates et solde comptable final ; l'écran d'import demande quel compte du fichier importer. Avant, les opérations de tous les comptes étaient mélangées dans un seul.
- Le solde disponible (`AVAILBAL`, à 0,00 chez le Crédit Mutuel) est ignoré.
- **Profil CSV Crédit Mutuel / CIC définitif** (`Date;Date de valeur;Débit;Crédit;Libellé;Solde`, `;`, virgule décimale, Windows-1252), remplaçant le profil provisoire.
- Un même relevé lu en OFX puis en CSV (ou l'inverse) ne crée plus de doublons : une ligne de même date, montant et libellé bancaire qu'une opération déjà importée est ignorée (une pour une).
- Relevés de test **synthétiques** au format Crédit Mutuel (`crates/pointo-import/tests/donnees/`) : FITID avec `@ $ % # _`, opérations à 0,00, ACCTTYPE `CHECKING` pour un livret, plusieurs comptes.

### Corrigé

- La devinette du profil CSV ne reconnaissait pas une colonne Débit entièrement vide (livret où il n'y a que des crédits).

## [0.1.5] - 2026-11-30

### Ajouté

- **Mise à jour automatique** (début de la tâche 1d.11) : à l'ouverture, Pointo cherche une version plus récente et propose « Installer et redémarrer » (bandeau, notes de version, bouton ⟳ dans l'en-tête). Les mises à jour sont signées (plugin `tauri-plugin-updater`).
- Le workflow Release produit les fichiers signés et `latest.json` **dès que** les secrets `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_UPDATER_PUBKEY` existent ; sans eux, tout fonctionne comme avant et l'application indique que la mise à jour n'est pas activée. Mode d'emploi : `docs/MISE_A_JOUR.md`.
- Avec la mise à jour active, les releases sont publiées comme versions normales (et non pré-versions), car `releases/latest` ignore les pré-versions.
- La version portable ne se met pas à jour toute seule (elle l'indique).
- Non testé en local (plugin et workflow demandent Windows) : à vérifier avec la première release après activation des clés.

## [0.1.4] - 2026-11-30

### Corrigé

- **Version portable** : l'exécutable `pointo.exe` n'était pas joint à la release (l'option `uploadPlainBinary` de tauri-action ne le fait pas). Le workflow Release l'ajoute maintenant lui-même sous le nom `Pointo_<version>_x64_portable.exe`, et la Compilation le garde comme artefact `pointo-portable-windows-x64`.
- **Publication directe** : la release automatique est publiée (en pré-version) une fois tous les fichiers joints, au lieu de rester en brouillon. Au lancement manuel du workflow, l'option « publier » décochée la laisse en brouillon.

## [0.1.3] - 2026-11-30

### Ajouté

- **Version portable** : `pointo.exe` seul, sans installation, joint à chaque release en plus des installateurs MSI et NSIS (workflow Release) et gardé comme artefact de la compilation automatique. Non signé ; demande WebView2 (présent sur Windows 10 et 11 à jour). La release est aussi créée automatiquement quand la version de `Cargo.toml` change dans `main`, avec pour description la section du CHANGELOG correspondant à la version. Workflows non testés en local : à vérifier au prochain tag.

## [0.1.2] - 2026-11-30

### Ajouté

- **Étape 1a** (fichier, comptes, registre) :
  - création, ouverture et fermeture de fichiers `.pointo`, fichiers récents ;
  - verrou de fichier et ouverture en lecture seule quand le fichier est utilisé ailleurs ;
  - gestion des comptes (écran Comptes) et carte à débit différé : calcul **et enregistrement** du prélèvement mensuel en virement ;
  - taux de change saisis à la main, opérations en devise étrangère, patrimoine converti sur l'Accueil ;
  - registre avec solde courant, saisie rapide au clavier, saisie semi-automatique des tiers, moyens de paiement, tri, filtres et recherche ;
  - catégories sur deux niveaux (ajout, renommage, fusion), ventilation avec reste non affecté en direct, règles d'affectation ;
  - virements entre comptes (y compris entre devises) créés, modifiés et supprimés en synchronisation ;
  - annuler / rétablir (Ctrl+Z / Ctrl+Y) sur la session ;
  - pièces jointes (photo réduite à environ 300 Ko, PDF), polices Archivo et Inter embarquées.
- **Étape 1b** (import) :
  - import OFX, QIF (catégories, ventilations, état pointé), CSV et XLSX avec assistant de colonnes et profils mémorisés ;
  - encodages UTF-8, UTF-16 et Windows-1252 ;
  - empreinte de fichier et avertissement de réimport, détection des doublons, écran de validation en trois groupes, fusion avec la saisie manuelle ;
  - catégorisation par règles puis par historique du tiers, option « pointer les opérations importées » ;
  - import en un seul lot annulable, avec sauvegarde préalable du fichier.

## [0.1.1] - 2026-11-29

### Ajouté

- Lecteurs OFX (1.x et 2.x) et QIF dans `pointo-import`, avec décodage Windows-1252.
- Interface Svelte 5 + Vite et page d'accueil reliée à `pointo-core` (comptes groupés, trois soldes, totaux par devise).
- Compilation automatique de l'installateur Windows non signé à chaque fusion dans `main` (artefact du run).
- Workflow de release : construit l'installateur Windows non signé (MSI et NSIS) sur un tag `v*` ou à la main.

## [0.1.0] - 2026-11-29

### Ajouté
- Squelette du projet : workspace Cargo avec `pointo-core`, `pointo-store`, `pointo-import`,
  `pointo-export`, `pointo-ia`, `pointo-mcp` et l'application Tauri `pointo-app`.
- Modèle de données de base : montants en centimes, devises, comptes, opérations, états de
  pointage, catégories, ventilation, règles, échéances, virements, rapprochements.
- Schéma SQLite initial et migrations versionnées.
- Moteur de détection des doublons à l'import.
- Intégration continue GitHub Actions, licence GPL-3.0.

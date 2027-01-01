// Guide intégré (F1 ou bouton « ? ») : consultable hors ligne, filtré sans tenir compte des
// accents ni des majuscules. Chaque rubrique indique les onglets où elle s'affiche en premier.

import { paragraphesDisponibles, rubriqueDisponible } from "./enLigne.js";

export const RUBRIQUES = [
  {
    id: "demarrer",
    titre: "Bien démarrer",
    onglets: ["bienvenue", "accueil"],
    texte: [
      "Pointo range tous vos comptes dans un seul fichier « .pointo », sur votre PC. Créez-en un avec « Nouveau fichier de comptes », ou essayez d'abord les données de démonstration : trois mois fictifs, que vous pouvez modifier sans risque.",
      "Dans Windows, un double-clic sur un fichier .pointo (reconnaissable à son icône, une page avec le logo de Pointo) l'ouvre directement dans Pointo.",
      "Pointo se rouvre comme vous l'avez quitté, agrandi ou à la même taille, toujours sur l'écran principal.",
      "Chaque modification est enregistrée sur le disque tout de suite. Ctrl+Z annule, Ctrl+Y rétablit. Le bouton « Fichier » de la barre du haut regroupe : « Enregistrer » (Ctrl+S), qui recopie tout dans le fichier .pointo lui-même ; « Enregistrer sous… » (Ctrl+Maj+S), qui enregistre une copie complète ailleurs (clé USB, autre dossier), avec le même mot de passe, Pointo restant sur le fichier ouvert ; « Fermer le fichier » ; et « Enregistrer et quitter ». Il n'y a pas de « Quitter sans enregistrer » : vos saisies sont déjà dans le fichier. Avant d'installer une mise à jour de Pointo, le fichier est enregistré puis fermé automatiquement.",
      "Une sauvegarde horodatée est faite avant chaque import et à la fermeture d'un fichier modifié, dans le dossier « Sauvegardes » à côté du fichier, avec une copie de secours sur ce PC. Sont gardées les 10 plus récentes, la dernière de chaque jour sur deux semaines et celle de chaque mois sur six mois (Gérer › Exports et sauvegardes).",
    ],
  },
  {
    id: "nouveau-fichier",
    titre: "Créer un fichier pas à pas",
    onglets: ["bienvenue"],
    texte: [
      "« Nouveau fichier de comptes » ouvre un assistant en quatre écrans : l'emplacement et la devise de référence ; la protection (aucune, mot de passe, mot de passe mémorisé sur ce PC, fichier-clé, ou mot de passe et fichier-clé) ; vos premiers comptes (nom, type, banque, solde et date d'ouverture) ; puis un récapitulatif avant « Créer le fichier ».",
      "Tout se change ensuite : comptes dans Gérer › Comptes, devise dans Gérer › Devises, protection dans Gérer › Chiffrement.",
    ],
  },
  {
    id: "chiffrement",
    titre: "Protéger le fichier (chiffrement)",
    onglets: ["chiffrement", "bienvenue"],
    texte: [
      "Gérer › Chiffrement (en bas de la barre de gauche) protège le fichier ouvert, change sa protection ou la retire. Le fichier entier est chiffré (AES-256, SQLCipher) : sans le secret, il est illisible, sauvegardes comprises.",
      "Méthodes : mot de passe (demandé à chaque ouverture, 6 caractères au moins) ; mot de passe mémorisé sur ce PC (gardé dans le Gestionnaire d'identification de Windows : le fichier s'ouvre sans rien demander sur ce PC, mais reste protégé ailleurs) ; fichier-clé (un petit fichier à garder, par exemple sur une clé USB, choisi à l'ouverture) ; mot de passe et fichier-clé (les deux sont exigés).",
      "Pour changer ou retirer la protection, Pointo demande le secret actuel. Un mot de passe oublié ou un fichier-clé perdu ne peut pas être récupéré : notez-le en lieu sûr et gardez une copie du fichier-clé.",
      "Les sauvegardes automatiques sont chiffrées avec le même secret ; restaurer une sauvegarde faite avant un changement de mot de passe demande l'ancien.",
    ],
  },
  {
    id: "accueil",
    titre: "Accueil : un tableau de bord à composer",
    onglets: ["accueil"],
    texte: [
      "L'accueil est fait de modules : factures et dépôts à venir (avec Payer, Déposer ou Ignorer), dépenses du mois par catégorie, prévision de solde sur 60 jours, budgets à surveiller, points à vérifier et vos comptes.",
      "« Personnaliser » : cochez les modules à afficher et changez leur ordre avec les flèches. Le choix est gardé sur ce PC.",
      "Le module « Mes comptes » donne trois soldes par compte : actuel (opérations jusqu'à aujourd'hui), pointé (opérations vérifiées sur le relevé) et à venir (opérations futures comprises) ; « Prévu à 30 j » ajoute les échéances des 30 prochains jours. Le patrimoine est converti dans la devise de référence si un taux est connu pour chaque devise (Gérer › Devises).",
    ],
  },
  {
    id: "navigation",
    titre: "Se déplacer : barre latérale, Précédent, Ctrl+K",
    onglets: ["accueil", "registre"],
    texte: [
      "La barre de gauche liste les écrans de tous les jours, puis tous vos comptes avec leur solde : un clic ouvre le registre du compte. La pastille rouge de l'Échéancier compte les échéances à valider. Comptes, catégories et tiers, règles, devises et exports sont rangés sous « Gérer ».",
      "« Réduire » (en bas de la barre, ou Paramètres) ne garde que les icônes et les initiales des comptes ; la barre se déplie au survol. Dans une fenêtre étroite, elle s'ouvre avec le bouton menu.",
      "« Nouveau », dans la barre bleue, crée tout depuis n'importe quel écran : dépense, recette, virement, échéance, compte, ticket ou relevé. Ctrl+N ouvre directement une nouvelle opération, et la touche « ? » affiche tous les raccourcis clavier.",
      "Ctrl+K trouve aussi un réglage (« thème », « sauvegarde »), un rapport, une commande du menu Fichier ou une rubrique de ce guide. Sans rien taper, il propose ce que vous avez ouvert en dernier.",
      "Les flèches ‹ › de la barre du haut, Alt+← / Alt+→ ou les boutons latéraux de la souris reviennent à l'écran précédent ou suivant, comme dans un navigateur.",
      "Ctrl+K (ou « Rechercher… » en haut) : tapez quelques lettres pour aller à un compte, un écran, un rapport, lancer une action (« rapprocher livret », « nouvelle échéance ») ou retrouver une opération dans tous les comptes (tiers, mémo, libellé, n° de chèque, catégorie).",
    ],
  },
  {
    id: "comptes",
    titre: "Créer et gérer les comptes",
    onglets: ["comptes", "accueil"],
    texte: [
      "Onglet Comptes, bouton « Nouveau compte » : choisissez le type (compte courant, livret, PEA, crédit…), la devise, le solde et la date d'ouverture.",
      "Un compte qui contient des opérations ne peut pas être supprimé : fermez-le, son historique reste consultable.",
    ],
  },
  {
    id: "registre",
    titre: "Saisir des opérations (registre)",
    onglets: ["registre"],
    texte: [
      "En haut, le compte (cliquez sur son nom pour en changer) avec ses soldes : actuel, pointé et prévu à la fin du mois. Les boutons « Rapprocher… », « Tickets… » et « Importer… » agissent sur ce compte. La courbe montre le solde prévu sur 60 jours, point le plus bas en rouge (bouton « Prévision » pour la masquer).",
      "Vues rapides : Toutes, 60 derniers jours, Ce mois-ci, Non pointées. « Filtres » affine par dates, montant, catégorie ou pointage.",
      "Chaque compte garde sa vue, ses filtres et son tri sur ce PC : on les retrouve en revenant sur le compte et au prochain démarrage (« Ce mois-ci » suit le mois en cours). « Réinitialiser », à côté des vues rapides, revient à Toutes, sans filtre, triée par date. La recherche, elle, n'est pas gardée.",
      "Le formulaire en bas de l'écran sert à saisir : onglets Dépense, Recette, Virement et Ventilée (Alt+D, Alt+R, Alt+V, Alt+E), puis Entrée. Le curseur revient sur la date pour l'opération suivante.",
      "Dans la date : + ou − change de jour, Page préc. / Page suiv. de mois, T revient à aujourd'hui ; on peut taper « 27 » ou « 27/11 ». Dans le N°, « + » donne le numéro de chèque suivant. Dans le montant, on peut calculer : « 12,50+3,20 », « 3*4,99 ».",
      "Le tiers est proposé au fur et à mesure de la frappe ; sa dernière catégorie et son dernier montant sont repris. Pour la catégorie, tapez quelques lettres (« cour » pour « Alimentation : Courses »), flèches puis Entrée ou Tab.",
      "Pour corriger une opération, cliquez sa ligne : elle se charge dans le formulaire (bordure bleue). Modifiez puis Entrée ; Échap revient à une nouvelle saisie. « Plus… » ouvre la fiche complète (devise étrangère, pièces jointes, suppression).",
      "Ventilée : un montant réparti sur plusieurs catégories, ligne par ligne ; Pointo affiche ce qui reste à répartir. Virement : choisissez l'autre compte, les deux opérations liées sont créées.",
      "Virement vers une personne dont le compte n'est pas dans Pointo : dans l'onglet Virement, choisissez-la sous « Bénéficiaires externes », ou « + Nouveau bénéficiaire… » la première fois. L'argent sort du compte, la ligne affiche « votre compte → la personne » et compte comme une dépense, dans la catégorie de votre choix. « Depuis » inscrit un virement reçu. La liste se gère dans Catégories et tiers, onglet Bénéficiaires.",
      "Une ligne de ventilation peut aussi aller vers un autre compte, comme dans Money : dans la liste des catégories, choisissez « → nom du compte » (en bas, ou tapez son nom). Pratique pour une mensualité de prêt : intérêts et assurance en catégories, capital « → Prêt immobilier ». Le compte de destination reçoit la ligne tout seul (« Ventilation de … »), elle suit les modifications de l'opération d'origine et ne compte ni en dépense ni en revenu.",
      "Sous les opérations, la prochaine occurrence non validée de chaque échéance (sur 60 jours) apparaît en gris hachuré avec le solde prévu, y compris avec « Ce mois-ci » ou « Non pointées » : « Saisir » crée l'opération maintenant (« ± » pour un autre montant), « Ignorer » saute l'occurrence.",
      "Colonnes Débit et Crédit, ou une seule colonne Montant, et mémo en seconde ligne : au choix dans Paramètres › Registre. Cliquez sur un en-tête de colonne pour trier.",
      "La case à gauche pointe ou dépointe une opération (coche = pointée, cadenas = rapprochée). Maj+clic sur une autre case pointe toute la plage ; la case de l'en-tête pointe toutes les lignes affichées. Un seul Ctrl+Z annule un pointage en lot.",
      "Au clavier : flèches haut et bas pour se déplacer, Maj+flèche pour sélectionner plusieurs lignes, Espace pour pointer, Entrée pour aller dans le formulaire, Suppr pour supprimer (Ctrl+Z la rétablit), T pour aller à aujourd'hui. Avec plusieurs lignes sélectionnées (Maj+clic ou Ctrl+clic), le bandeau du haut donne leur total ; « Supprimer… » ou Suppr les supprime toutes après confirmation (une case à cocher en plus si certaines sont rapprochées), et un seul Ctrl+Z les rétablit.",
      "Sur le côté droit de la liste, une petite barre suit le défilement : tout en haut, aujourd'hui, aller à une date (on peut taper « 15 » ou « 15/11 »), tout en bas.",
      "« Tickets… » part de la photo d'un ticket de caisse : l'IA (si elle est activée) propose date, montant, tiers et catégorie, que vous corrigez ; puis vous créez l'opération, ou joignez la photo à une opération existante de même montant. Jusqu'à 20 photos d'un coup, lues à l'avance et validées à la suite.",
      "Un chèque photographié (ou en PDF) est reconnu : Pointo lit le montant, le bénéficiaire, la date et le numéro du chèque. Choisissez « Chèque émis » (dépense, le bénéficiaire en tiers) ou « Chèque reçu » (entrée d'argent, l'émetteur en tiers) ; le mode « Chèque » et le numéro sont déjà remplis. L'assistant sait aussi inscrire un chèque (« ajoute le chèque n° 8123456 de 125,50 € au garage Martin ») et propose le numéro suivant du chéquier si vous n'en donnez pas.",
    ],
  },
  {
    id: "rapprochement",
    titre: "Pointer et rapprocher un relevé",
    onglets: ["rapprochement", "registre"],
    texte: [
      "Rapprocher, c'est vérifier que vos opérations correspondent au relevé de la banque. Dans le registre, « Rapprocher… » demande la date et le solde final du relevé ; après un import OFX, ils sont pré-remplis d'après le relevé importé (vérifiez-les).",
      "Le registre ne montre alors que les opérations à rapprocher, avec un bandeau Relevé / Pointé / Écart. Cochez celles qui figurent sur le relevé : quand l'écart vaut zéro, « Terminer » les verrouille. S'il reste un écart introuvable, Pointo peut créer une opération d'ajustement.",
      "« Pause » garde le pointage (même fichier fermé) ; « Rapprocher… » le reprend. « Abandonner » annule le rapprochement sans dépointer. « Écran détaillé » (ou Rapprochements dans la barre) sépare débits et crédits, signale les opérations dont le montant explique l'écart et les doublons probables, et garde l'historique.",
      "Une opération rapprochée peut encore être modifiée après confirmation ; la modification est tracée dans le journal.",
    ],
  },
  {
    id: "rapports",
    titre: "Rapports et graphiques",
    onglets: ["rapports"],
    texte: [
      "La page Rapports présente six rapports : Où va mon argent (dépenses par catégorie, exportable en PDF), Évolution mois par mois, Revenus et dépenses, Qui je paie, Évolution du patrimoine et Prévision de trésorerie.",
      "Chaque rapport se règle (compte, devise, période). Survolez un graphique pour lire les valeurs ; cliquez sur un tiers ou une catégorie pour voir les opérations, puis sur une opération pour l'ouvrir dans son registre.",
      "L'étoile garde le rapport et ses réglages en tête de la galerie (favoris enregistrés dans le fichier de comptes). Les virements entre vos comptes ne comptent ni en dépense ni en revenu.",
      "La Prévision de trésorerie projette le solde des comptes courants sur 30 jours, 3, 6 ou 12 mois : échéances, opérations déjà saisies dans le futur et, si « Compter les budgets » est cochée, ce qui reste à dépenser de chaque budget, réparti jour par jour.",
    ],
  },
  {
    id: "pret",
    titre: "Tableau d'amortissement d'un prêt",
    onglets: ["pret"],
    texte: [
      "Depuis le registre d'un compte de prêt, « Tableau d'amortissement… » ouvre l'échéancier du prêt. Saisissez le capital emprunté, le taux annuel, la durée en mois, l'assurance (aucune, un pourcentage du capital par an, ou un montant par mois) et la date de la première échéance : le tableau se recalcule à chaque saisie, « Enregistrer » le garde dans le fichier.",
      "Vous voyez la mensualité (et l'assurance en plus), le coût total du crédit, le capital restant dû aujourd'hui et la date de la dernière échéance. La courbe suit le capital restant dû ; cliquez sur une année pour voir ses mois.",
      "La mensualité est constante, les intérêts du mois sont calculés sur le capital restant dû et arrondis au centime ; la dernière échéance solde le capital, à quelques centimes près. Si le solde du compte ne correspond pas au capital restant dû, l'écart est indiqué.",
      "Choisissez « Payé depuis » (votre compte courant) : Pointo inscrit alors chaque mensualité à sa date sur ce compte, comme Money, en une seule ligne ventilée qui correspond à la ligne du relevé : les intérêts (catégorie « Intérêts d'emprunt »), l'assurance (« Assurance emprunteur ») et le capital, versé au compte de prêt dont le solde suit ainsi le tableau. À l'import du relevé, la ligne de la banque est reconnue comme déjà saisie.",
      "Si des échéances sont déjà passées quand vous enregistrez le prêt, Pointo demande quoi en faire : « Les inscrire » les crée toutes d'un coup (un Ctrl+Z les retire), « Elles sont déjà dans mes comptes » ne crée que les suivantes. Quand le solde du compte de prêt correspond déjà au capital restant dû, il ne demande rien.",
    ],
  },
  {
    id: "assistant",
    titre: "Questions sur vos comptes",
    onglets: ["assistant"],
    texte: [
      "L'écran Questions répond en français à des questions comme « Combien ai-je dépensé en restaurants cette année ? » ou « Quelles sont mes plus grosses dépenses du mois dernier ? ». Il utilise l'IA choisie dans Paramètres › Intelligence artificielle : LM Studio ou Ollama (rien ne quitte le PC), une offre gratuite en ligne (Gemini, Groq, OpenRouter), Claude ou l'agent ACP (Claude).",
      "Le modèle ne lit pas vos comptes lui-même : il demande à Pointo des calculs (recherche d'opérations, total, récapitulatif par catégorie, soldes), Pointo les fait sur votre fichier et lui renvoie seulement les résultats. La réponse liste les opérations consultées ; un clic ouvre l'opération dans son registre.",
      "Selon le réglage « Modifications » (en haut de l'écran, ou Paramètres › Modifications par l'assistant), l'assistant peut aussi changer des catégories, corriger ou ajouter des opérations. « À confirmer » (par défaut) : chaque modification s'affiche avec « Appliquer » et « Refuser ». « Automatique » : elle est faite tout de suite, et « Annuler cette modification » la défait. « Désactivées » : il répond seulement, et une opération proposée arrive dans la boîte 📥 « À valider ».",
      "Le bouton trombone joint la photo d'un ticket de caisse : Pointo la lit, et l'assistant ajoute l'opération avec la photo. Chaque modification est notée dans le journal d'audit, s'annule aussi par Ctrl+Z, et une sauvegarde du fichier est faite avant la première modification de chaque discussion.",
      "La liste à gauche garde vos discussions, enregistrées dans le fichier de comptes ouvert et groupées par date (Aujourd'hui, Hier, 7 derniers jours…) : un clic en rouvre une, le crayon la renomme, la corbeille la supprime. Avec un modèle local, choisissez-en un qui sait appeler des outils (Qwen, Llama 3.1 ou plus récent…).",
      "Entrée envoie le message, Maj+Entrée va à la ligne. Pendant que Pointo répond, vous pouvez changer d'onglet : la réponse continue d'arriver, une petite roue tourne à côté de « Questions » dans la barre latérale, puis un point bleu signale la réponse arrivée. Le bouton carré « Arrêter » interrompt la réponse. Sous chaque réponse, « Copier » la met dans le presse-papiers et « Régénérer » demande une autre formulation de la dernière réponse (si elle n'a pas modifié vos comptes).",
    ],
  },
  {
    id: "placements",
    titre: "Placements : titres, PRU et plus-values",
    onglets: ["placements"],
    texte: [
      "Depuis le registre d'un compte de placement (compte-titres, PEA, assurance-vie…), « Titres… » ouvre l'écran Placements. Saisissez chaque achat (quantité et montant payé, frais compris), vente (montant reçu, net de frais) ou dividende : le titre se crée au premier achat, avec son code ISIN si vous l'avez. Les quantités acceptent les fractions de parts (4 décimales).",
      "Pour chaque titre : la quantité détenue, le prix de revient moyen pondéré (PRU), le dernier cours saisi, la valorisation et la plus-value latente, en euros et en pourcentage. Tapez le cours du jour dans la dernière colonne : il est gardé avec sa date. Un titre sans cours compte pour son prix de revient.",
      "Chaque mouvement passe par une opération du compte : un achat sort de l'argent du compte, une vente et un dividende en font entrer. Achats et ventes ne sont ni des dépenses ni des revenus ; les dividendes vont dans la catégorie de revenu « Dividendes ». Le compte vaut son argent plus ses titres, et c'est ce total qui compte sur l'Accueil et dans le patrimoine. Supprimer un mouvement supprime son opération (Ctrl+Z pour revenir).",
    ],
  },
  {
    id: "budgets",
    titre: "Budgets mensuels",
    onglets: ["budgets"],
    texte: [
      "Fixez un montant à ne pas dépasser chaque mois pour une catégorie de dépense : tapez-le dans la colonne « Budget mensuel » puis Entrée. Videz le champ pour retirer le budget. « Proposer » reprend votre dépense moyenne des 12 derniers mois, arrondie à l'euro.",
      "Un budget sur une catégorie compte aussi ses sous-catégories : le budget « Alimentation » suit le supermarché, la boulangerie et le restaurant. Les virements entre vos comptes ne comptent pas ; un remboursement diminue le dépensé.",
      "La jauge passe à l'orange à 80 % du budget et au rouge au-delà. Le trait vertical montre la part du mois déjà écoulée. Cliquez sur un montant dépensé pour voir les opérations du mois.",
      "« par an » : un budget annuel (vacances, impôts, cadeaux) se suit sur l'année civile, de janvier à la fin du mois affiché. « reporter » (budget mensuel) : ce qui reste d'un mois s'ajoute au suivant et un dépassement s'en retire ; le report repart de zéro en janvier. « Bilan » montre l'année mois par mois.",
      "L'Accueil rappelle les budgets du mois à surveiller : dépassés, bientôt atteints, ou dépensés plus vite que le mois ne s'écoule (15 points d'avance ou plus, par exemple 50 % du budget le 10 du mois).",
      "Objectifs d'épargne : en haut de l'écran Budgets, « Nouvel objectif » fixe un montant à atteindre sur un compte, à une date. La progression suit le solde actuel du compte, et Pointo calcule combien mettre de côté chaque mois. L'Accueil la rappelle.",
    ],
  },
  {
    id: "points-a-verifier",
    titre: "Points à vérifier (Accueil)",
    onglets: ["accueil"],
    texte: [
      "L'Accueil signale ce qui mérite un coup d'œil dans les opérations des 30 derniers jours : un montant inhabituel pour un tiers (au moins trois fois ce que vous lui payez d'habitude), des frais bancaires qui n'étaient pas prélevés ces 12 derniers mois, un prélèvement apparemment en double (même tiers, même montant, à moins de 3 jours), une échéance en rappel toujours pas validée une semaine après sa date.",
      "Cliquez sur un point pour ouvrir le registre du compte (ou les échéances). « Écarter » ne le signale plus ; un lien permet d'afficher de nouveau les points écartés.",
    ],
  },
  {
    id: "echeances",
    titre: "Échéancier (factures et opérations récurrentes)",
    onglets: ["echeances", "accueil"],
    texte: [
      "Une échéance est une opération qui revient : loyer, salaire, abonnement. Choisissez la fréquence, le jour et la durée (« Nouvelle échéance »).",
      "« À payer » range les prochaines occurrences par urgence : en retard, aujourd'hui, cette semaine, ce mois-ci, plus tard. « Payer » (ou « Déposer », « Virer ») crée l'opération ; « Montant… » pour une facture variable ; « Ignorer » saute l'occurrence. Une échéance se traite dans l'ordre des dates.",
      "« Calendrier » montre le mois avec les échéances de chaque jour (en rouge les factures, en vert les dépôts) ; cliquez un jour pour agir.",
      "En mode automatique, l'opération est créée à l'ouverture du fichier quand elle est due. En mode rappel, Pointo vous la propose. La pastille de l'Échéancier, dans la barre latérale, compte celles qui attendent.",
      "Abonnements détectés : Pointo repère les paiements réguliers au même tiers (au moins 3 par mois ou par trimestre, ou 2 par an, de montant proche) qui n'ont pas encore d'échéance, et affiche leur coût sur un an. « Créer l'échéance » l'ajoute en mode rappel ; « Écarter » ne la propose plus.",
    ],
  },
  {
    id: "import",
    titre: "Importer un relevé bancaire",
    onglets: ["import"],
    texte: [
      "Formats acceptés : OFX, QIF, CSV (avec choix des colonnes) et relevés Crédit Mutuel.",
      "Les opérations déjà présentes sont reconnues et écartées (doublons). Les règles de catégorisation s'appliquent à l'import.",
      "Avant de valider, vous pouvez fusionner une ligne importée avec une opération saisie à la main.",
    ],
  },
  {
    id: "categories",
    titre: "Catégories et tiers",
    onglets: ["categories"],
    texte: [
      "Gérer › Catégories et tiers : la liste à gauche (onglets Catégories, Tiers et Bénéficiaires, filtre), la fiche à droite : total du mois, depuis le 1er janvier, moyenne sur 12 mois, budget, douze mois en barres et dernières opérations (un clic les ouvre dans le registre).",
      "Les catégories ont deux niveaux (par exemple Alimentation : Supermarché). Renommez-les, fusionnez-en deux, ou supprimez celles qui ne servent pas.",
      "Un tiers se renomme, se fusionne dans un autre (toutes ses opérations, échéances et règles suivent) et reçoit une catégorie par défaut, proposée à la saisie. Ctrl+Z annule une fusion.",
    ],
  },
  {
    id: "regles",
    titre: "Règles de catégorisation",
    onglets: ["regles", "import"],
    texte: [
      "Une règle reconnaît un libellé bancaire ou un mémo (contient, commence par, est égal à, sans tenir compte des majuscules) et lui attribue un tiers et une catégorie. Elles s'appliquent à chaque import.",
      "Une règle peut aussi porter sur un montant (de, à, sans tenir compte du signe) et sur un seul compte. Toutes ses conditions doivent être remplies ; le texte devient alors facultatif.",
      "« Appliquer à l'historique… » montre les opérations déjà enregistrées que vos règles changeraient. Cochez celles à modifier ; un seul Ctrl+Z annule le tout. Les virements et les opérations ventilées ne sont pas concernés.",
    ],
  },
  {
    id: "devises",
    titre: "Devises et taux de change",
    onglets: ["taux"],
    texte: [
      "Un compte peut être tenu dans une autre devise que l'euro. Pour convertir le patrimoine, Pointo a besoin d'un taux : saisissez-le à la main, ou laissez Pointo récupérer chaque jour les taux de référence de la Banque centrale européenne (réglage désactivable).",
      "Un taux saisi à la main n'est jamais remplacé par celui de la BCE.",
    ],
  },
  {
    id: "exports",
    titre: "Exports et sauvegardes",
    onglets: ["exports"],
    texte: [
      "Exportez les opérations d'un compte en CSV, QIF, OFX ou Excel (XLSX), ou tout le fichier dans une archive.",
      "Les sauvegardes automatiques sont listées avec leur date ; « Restaurer » remplace le fichier actuel par une sauvegarde (la sauvegarde est vérifiée et l'état actuel est lui-même sauvegardé avant, pour pouvoir revenir en arrière).",
      "La place occupée par les sauvegardes est affichée au-dessus de la liste. « Limite par dossier » fixe un maximum (aucun au départ) : les plus anciennes sont alors supprimées, après votre confirmation, mais jamais les 5 plus récentes ni la dernière d'un jour précédent.",
    ],
  },
  {
    id: "parametres",
    titre: "Paramètres d'affichage",
    onglets: ["parametres"],
    texte: [
      "Bouton ⚙ : les réglages sont rangés en pages (Apparence, Registre, Intelligence artificielle, Assistants, Lecture des tickets, Mises à jour, Journal, Données et sauvegardes), dans la colonne de gauche ; « Chercher un réglage » trouve un réglage par son nom (« thème », « clé », « port »…). Une petite étiquette à côté de chaque catégorie montre son état (IA choisie, serveur en marche, module installé, nouvelles versions).",
      "Apparence : taille du texte (80 % à 175 %), densité (compacte, par défaut, ou confortable), thème clair, sombre ou nuit, couleur d'accent, animations, thème de Noël et barre latérale réduite. Registre : colonnes Débit / Crédit ou Montant, mémo en seconde ligne, courbe de prévision. Ces réglages sont mémorisés sur ce PC ; « Rétablir », en haut de chacune de ces deux pages, remet seulement ses réglages par défaut. Les « ? » déplient les explications.",
    ],
  },
  {
    id: "ia",
    titre: "Intelligence artificielle (facultative)",
    onglets: ["parametres"],
    texte: [
      "Désactivée par défaut. Bouton ⚙, page « Intelligence artificielle », « + Choisir une IA ». Le « ? » de chaque choix dit ce qui est gratuit et ce qui part sur Internet. Sur ce PC, gratuits et privés : LM Studio ou Ollama. En ligne avec une offre gratuite (clé gratuite, nombre de demandes limité) : Google Gemini, Groq ou OpenRouter ; leurs offres gratuites peuvent conserver et utiliser vos données. En ligne et payant : Claude, avec une clé d'API facturée à l'usage (non comprise dans un abonnement Claude). « Autre service compatible OpenAI » accepte toute adresse.",
      "Ordre d'utilisation : la première IA de la liste sert par défaut ; ajoutez-en d'autres (« + Ajouter une IA de secours ») et rangez-les avec ↑ et ↓. Avec « Basculer tout de suite sur la suivante », si une IA est injoignable, trop lente, refuse la clé, a atteint son quota ou n'a pas le modèle, Pointo essaie la suivante et dit laquelle a répondu. Si une IA de secours est en ligne alors que la première est sur le PC, un avertissement le rappelle : les données peuvent alors partir sur Internet. « Tester toutes les IA » vérifie la liste d'un coup.",
      "« Agent ACP (Claude) » passe par l'adaptateur Claude de l'Agent Client Protocol, que Pointo lance sur ce PC avec la commande npx : installez d'abord Node.js (version LTS, nodejs.org). Il utilise la même clé d'API que Claude (payant à l'usage), transmise au seul processus de l'adaptateur, jamais écrite ailleurs. L'agent n'a accès ni à vos fichiers ni au terminal : Pointo refuse toute demande d'outil, et c'est Pointo qui fait les calculs sur vos comptes. « Tester la connexion » démarre l'adaptateur, vérifie qu'il répond et propose ses modèles ; le premier lancement, qui le télécharge, peut prendre une minute. Si Node.js manque, si l'adaptateur s'arrête ou ne répond pas à temps, un message le dit et Pointo reste utilisable ; la demande est abandonnée au bout du délai (3 minutes pour une question).",
      "Les clés d'API, une par service, sont enregistrées dans le fichier de comptes : chiffrées avec lui s'il est protégé, jamais dans l'export complet ni dans les réglages du PC.",
      "Avec LM Studio ou Ollama, démarrez-le puis cliquez sur « Tester la connexion » : Pointo récupère les modèles disponibles et les propose dans une liste. Ceux qui lisent les images (nécessaires pour les tickets) viennent en premier et l'un d'eux est présélectionné ; « Autre (saisie manuelle)… » permet de taper un identifiant.",
      "Dans le registre, « Tickets… » lit un ticket photographié et ouvre l'écran de validation. « Essayer sur une photo de ticket » (Paramètres) lit un ticket : commerçant, date, total et articles. La photo est d'abord remise à l'endroit, contrastée et réduite sur le PC. Les incohérences (somme des articles différente du total, date improbable) sont signalées en orange. Rien n'est enregistré : l'IA propose, vous décidez.",
      "À l'import d'un relevé, « ✨ Proposer tiers et catégories » demande à l'IA un nom lisible et une catégorie de votre liste pour les lignes encore sans catégorie. Gardez, corrigez ou écartez (✕) chaque proposition avant de valider : vos choix servent d'exemples pour les imports suivants. Seuls le libellé et le montant de ces lignes sont envoyés.",
    ],
  },
  {
    id: "mcp",
    titre: "Assistants (Claude Desktop, LM Studio) et boîte « À valider »",
    onglets: ["parametres"],
    texte: [
      "Facultatif et désactivé par défaut : Paramètres › Assistants (Claude Desktop, MCP). Le bouton « Connecter Claude Desktop » écrit sa configuration ; quittez puis rouvrez Claude Desktop. C'est Claude Desktop qui se sert de Pointo, avec votre abonnement Claude : il consulte vos comptes, cherche des opérations, fait des totaux et des récapitulatifs. Ce qu'il lit part chez Anthropic avec vos conversations.",
      "Trois réglages : « Lecture seule » (une opération proposée arrive dans la boîte « À valider » 📥 de la barre du haut, à corriger puis valider ou rejeter), « À confirmer » (chaque modification s'affiche dans Pointo avec « Appliquer » et « Refuser ») et « Automatique ». Les modifications possibles : changer la catégorie d'opérations, ajouter une opération (par exemple depuis la photo d'un ticket donnée à Claude), créer ou renommer une catégorie. Une sauvegarde est faite avant la première, chacune est notée dans le journal et s'annule (bandeau « Annuler » ou Ctrl+Z).",
      "Pointo doit être ouvert sur votre fichier : c'est lui qui le déverrouille, le mot de passe n'est jamais confié à l'assistant. Si Pointo est fermé, il s'ouvre à la première question. Chaque fichier de comptes a son propre jeton d'accès, rangé dans le fichier (chiffré avec lui s'il est protégé) : seules les applications de ce PC qui le connaissent peuvent lire ce fichier. « Connecter Claude Desktop » donne à Claude Desktop le jeton du fichier ouvert : il n'accède qu'à celui-là, et la carte prévient s'il est relié à un autre fichier (« Relier à ce fichier »). LM Studio le reçoit dans la configuration à copier. « Régénérer » crée un nouveau jeton et refuse aussitôt l'ancien.",
    ],
  },
  {
    id: "plusieurs-pc",
    titre: "Utiliser le fichier sur plusieurs PC",
    onglets: [],
    texte: [
      "Le fichier peut vivre dans un dossier partagé (OneDrive, clé USB…). Quand il est ouvert sur un PC, il s'ouvre en lecture seule ailleurs, pour éviter que deux PC écrivent en même temps.",
      "Si Pointo s'est mal fermé, « Reprendre la main » libère le fichier : à n'utiliser que si personne d'autre ne l'a ouvert. Pointo dit quand l'autre PC ne donne plus signe de vie depuis plus d'une demi-heure. Pour un fichier protégé, le mot de passe déjà saisi sert à la reprise.",
      "Si un autre PC reprend la main pendant que vous travaillez, le fichier passe en lecture seule ici : rien de ce que vous avez saisi n'est perdu.",
      "Si OneDrive ou Google Drive a créé une copie en conflit (« Comptes-NOMDUPC.pointo », « Comptes (1).pointo »), Pointo la signale : elle peut contenir des saisies faites sur l'autre PC.",
    ],
  },
  {
    id: "raccourcis",
    titre: "Raccourcis clavier",
    onglets: [],
    texte: [
      "Ctrl+1 à Ctrl+7 : Accueil, Registre, Importer, Rapprochements, Échéancier, Rapports, Budgets. Ctrl+K : rechercher et aller à. Alt+← / Alt+→ : écran précédent / suivant.",
      "F1 : ce guide. Ctrl+S : enregistrer. Ctrl+Z : annuler. Ctrl+Y ou Ctrl+Maj+Z : rétablir. Échap : fermer un menu ou ce guide.",
      "Dans le registre : Ctrl+N nouvelle opération, Alt+D / Alt+R / Alt+V / Alt+E onglet Dépense, Recette, Virement, Ventilée ; dans la date + − T, Page préc. et Page suiv. ; « + » dans le N° pour le chèque suivant ; Entrée enregistre, Échap revient à une nouvelle saisie. Ctrl+F recherche, Ctrl+G va à une date, Début et Fin (ou Ctrl+Début et Ctrl+Fin) remontent tout en haut ou descendent tout en bas de la liste.",
      "Dans la liste : flèches, Début, Fin, Page préc. et Page suiv. pour se déplacer, Maj pour sélectionner, Ctrl+A pour tout sélectionner, Espace pour pointer, Entrée pour corriger dans le formulaire, Suppr pour supprimer, Échap pour désélectionner, T pour aller à aujourd'hui.",
    ],
  },
  {
    id: "format",
    titre: "Format du fichier .pointo",
    onglets: [],
    texte: [
      "Un fichier .pointo est une base SQLite ordinaire : il reste lisible sans Pointo, avec n'importe quel outil SQLite (un fichier protégé demande un outil compatible SQLCipher et son secret). Les montants sont stockés en centimes (nombres entiers), les dates au format AAAA-MM-JJ.",
      "Le détail des tables est publié avec le code source de Pointo (docs/FORMAT_FICHIER.md).",
    ],
  },
];

/** Texte sans accents ni majuscules, pour une recherche tolérante. */
export const normaliser = (t) =>
  t.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

/** Rubriques qui contiennent tous les mots cherchés ; sans recherche, celles de l'onglet d'abord. */
export function chercher(recherche, onglet, enLigne = false) {
  const rubriques = RUBRIQUES.filter((r) => rubriqueDisponible(r.id, enLigne))
    .map((r) => (enLigne ? { ...r, texte: paragraphesDisponibles(r.texte, true) } : r))
    .filter((r) => r.texte.length);
  const mots = normaliser(recherche).split(/\s+/).filter(Boolean);
  if (!mots.length) {
    const ici = rubriques.filter((r) => r.onglets.includes(onglet));
    return [...ici, ...rubriques.filter((r) => !ici.includes(r))];
  }
  return rubriques.filter((r) => {
    const tout = normaliser([r.titre, ...r.texte].join(" "));
    return mots.every((m) => tout.includes(m));
  });
}

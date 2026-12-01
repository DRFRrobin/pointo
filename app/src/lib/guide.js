// Guide intégré (F1 ou bouton « ? ») : consultable hors ligne, filtré sans tenir compte des
// accents ni des majuscules. Chaque rubrique indique les onglets où elle s'affiche en premier.

export const RUBRIQUES = [
  {
    id: "demarrer",
    titre: "Bien démarrer",
    onglets: ["bienvenue", "accueil"],
    texte: [
      "Pointo range tous vos comptes dans un seul fichier « .pointo », sur votre PC. Créez-en un avec « Nouveau fichier de comptes », ou essayez d'abord les données de démonstration : trois mois fictifs, que vous pouvez modifier sans risque.",
      "Dans Windows, un double-clic sur un fichier .pointo (reconnaissable à son icône, une page avec le logo de Pointo) l'ouvre directement dans Pointo.",
      "Pointo se rouvre comme vous l'avez quitté, agrandi ou à la même taille, toujours sur l'écran principal.",
      "Chaque modification est enregistrée tout de suite : il n'y a pas de bouton « Enregistrer ». Ctrl+Z annule, Ctrl+Y rétablit.",
      "Une sauvegarde horodatée est faite avant chaque import et à la fermeture d'un fichier modifié, dans le dossier « Sauvegardes » à côté du fichier ; les 10 plus récentes sont gardées (onglet Exports).",
    ],
  },
  {
    id: "accueil",
    titre: "Accueil : soldes et patrimoine",
    onglets: ["accueil"],
    texte: [
      "L'accueil regroupe vos comptes (courants, épargne, placements, crédits) avec trois soldes : actuel (toutes les opérations jusqu'à aujourd'hui), pointé (opérations vérifiées sur le relevé) et à venir (opérations futures comprises).",
      "« Prévu à 30 j » ajoute les échéances des 30 prochains jours.",
      "Le patrimoine est converti dans la devise de référence si un taux est connu pour chaque devise (onglet Devises).",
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
      "Le registre liste les opérations d'un compte avec le solde courant. La ligne de saisie en bas : date, tiers, catégorie, mémo, dépense ou recette, puis Entrée.",
      "Le tiers est proposé au fur et à mesure de la frappe ; sa dernière catégorie est reprise automatiquement.",
      "Pour la catégorie, tapez quelques lettres (« cour » pour « Alimentation : Courses ») : la liste se réduit, les plus utilisées en tête ; flèches puis Entrée ou Tab pour choisir.",
      "« Saisie ventilée » répartit un montant sur plusieurs catégories. « Virement » crée les deux opérations liées entre deux comptes.",
      "Cliquez sur un en-tête de colonne pour trier ; double-cliquez sur une ligne pour la modifier.",
      "La case à gauche pointe ou dépointe une opération (coche = pointée, cadenas = rapprochée). Maj+clic sur une autre case pointe toute la plage entre les deux ; la case de l'en-tête pointe toutes les lignes affichées. Un seul Ctrl+Z annule un pointage en lot.",
      "Au clavier : cliquez une ligne (ou Tab jusqu'à la liste), puis flèches haut et bas pour vous déplacer, Maj+flèche pour sélectionner plusieurs lignes, Espace pour pointer, Entrée pour modifier, Suppr pour supprimer (Ctrl+Z la rétablit).",
      "« 📷 Tickets… » part de la photo d'un ticket de caisse : l'IA (si elle est activée) propose date, montant, tiers et catégorie, que vous corrigez ; puis vous créez l'opération, ou joignez la photo à une opération existante de même montant (par exemple déjà importée du relevé).",
      "Vous pouvez choisir jusqu'à 20 photos d'un coup : elles sont lues à l'avance, une à une, et vous les validez à la suite (« Passer ce ticket » pour en laisser un de côté). Vos corrections sont retenues et aident l'IA à mieux lire les tickets suivants.",
    ],
  },
  {
    id: "rapprochement",
    titre: "Pointer et rapprocher un relevé",
    onglets: ["rapprochement", "registre"],
    texte: [
      "Rapprocher, c'est vérifier que vos opérations correspondent au relevé de la banque. Saisissez la date et le solde final du relevé, puis cochez les opérations qui y figurent.",
      "Quand l'écart vaut zéro, « Terminer » marque ces opérations comme rapprochées. S'il reste un écart, Pointo peut créer une opération d'ajustement.",
      "Les opérations dont le montant explique l'écart et les doublons probables sont signalés.",
      "Une opération rapprochée peut encore être modifiée après confirmation ; la modification est tracée dans le journal.",
    ],
  },
  {
    id: "recapitulatif",
    titre: "Récapitulatif des dépenses",
    onglets: ["recapitulatif"],
    texte: [
      "Totaux par catégorie pour un mois, une année ou une période libre, avec comparaison au mois précédent et à la moyenne des 12 derniers mois.",
      "Cliquez sur une catégorie pour voir ses opérations. Le récapitulatif s'exporte en PDF.",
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
    titre: "Échéances (opérations récurrentes)",
    onglets: ["echeances", "accueil"],
    texte: [
      "Une échéance est une opération qui revient : loyer, salaire, abonnement. Choisissez la fréquence, le jour et la durée.",
      "En mode automatique, l'opération est créée à l'ouverture du fichier quand elle est due. En mode rappel, Pointo vous la propose : validez-la (en ajustant le montant si besoin) ou ignorez-la.",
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
      "Les catégories ont deux niveaux (par exemple Alimentation : Supermarché). Renommez-les, fusionnez-en deux, ou supprimez celles qui ne servent pas.",
    ],
  },
  {
    id: "regles",
    titre: "Règles de catégorisation",
    onglets: ["regles", "import"],
    texte: [
      "Une règle reconnaît un libellé bancaire ou un mémo (contient, commence par, est égal à, sans tenir compte des majuscules) et lui attribue un tiers et une catégorie. Elles s'appliquent à chaque import.",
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
    ],
  },
  {
    id: "parametres",
    titre: "Paramètres d'affichage",
    onglets: ["parametres"],
    texte: [
      "Bouton ⚙ : taille du texte (80 % à 175 %), densité (compacte, par défaut, ou confortable), thème clair, sombre ou nuit, couleur d'accent, animations. Les réglages sont mémorisés sur ce PC.",
    ],
  },
  {
    id: "ia",
    titre: "Intelligence artificielle (facultative)",
    onglets: ["parametres"],
    texte: [
      "Désactivée par défaut. Bouton ⚙, carte « Intelligence artificielle » : choisissez LM Studio (sur ce PC, rien ne quitte l'ordinateur) ou Claude (la photo est envoyée à Anthropic, avec votre clé d'API).",
      "Avec LM Studio, démarrez son serveur local puis cliquez sur « Tester la connexion » : Pointo récupère les modèles disponibles et les propose dans une liste. Ceux qui lisent les images (nécessaires pour les tickets) viennent en premier et l'un d'eux est présélectionné ; « Autre (saisie manuelle)… » permet de taper un identifiant.",
      "Dans le registre, « 📷 Tickets… » lit un ticket photographié et ouvre l'écran de validation. « Essayer sur une photo de ticket » (Paramètres) lit un ticket : commerçant, date, total et articles. La photo est d'abord remise à l'endroit, contrastée et réduite sur le PC. Les incohérences (somme des articles différente du total, date improbable) sont signalées en orange. Rien n'est enregistré : l'IA propose, vous décidez.",
      "À l'import d'un relevé, « ✨ Proposer tiers et catégories » demande à l'IA un nom lisible et une catégorie de votre liste pour les lignes encore sans catégorie. Gardez, corrigez ou écartez (✕) chaque proposition avant de valider : vos choix servent d'exemples pour les imports suivants. Seuls le libellé et le montant de ces lignes sont envoyés.",
    ],
  },
  {
    id: "mcp",
    titre: "Assistants (Claude Desktop, LM Studio) et boîte « À valider »",
    onglets: ["parametres"],
    texte: [
      "Facultatif et désactivé par défaut : Paramètres › Assistants (serveur MCP). Une fois activé, un assistant installé sur ce PC peut consulter vos comptes, chercher des opérations et faire un récapitulatif. La configuration à copier dans Claude Desktop ou LM Studio est affichée sous l'option.",
      "Un assistant ne modifie jamais votre registre : quand il propose une opération, elle arrive dans la boîte « À valider » (icône 📥 dans la barre du haut, avec le nombre en attente). Corrigez-la si besoin, puis validez ou rejetez ; Ctrl+Z annule la décision.",
      "Seules les applications de ce PC peuvent se connecter, et seulement quand Pointo est ouvert.",
    ],
  },
  {
    id: "plusieurs-pc",
    titre: "Utiliser le fichier sur plusieurs PC",
    onglets: [],
    texte: [
      "Le fichier peut vivre dans un dossier partagé (OneDrive, clé USB…). Quand il est ouvert sur un PC, il s'ouvre en lecture seule ailleurs, pour éviter que deux PC écrivent en même temps.",
      "Si Pointo s'est mal fermé, « Reprendre la main » libère le fichier : à n'utiliser que si personne d'autre ne l'a ouvert.",
    ],
  },
  {
    id: "raccourcis",
    titre: "Raccourcis clavier",
    onglets: [],
    texte: [
      "Ctrl+1 à Ctrl+7 : Accueil, Registre, Importer, Rapprochement, Échéances, Récapitulatif, Budgets.",
      "F1 : ce guide. Ctrl+Z : annuler. Ctrl+Y ou Ctrl+Maj+Z : rétablir. Échap : fermer un menu ou ce guide. Entrée : valider la saisie d'une opération.",
      "Dans le registre : Ctrl+N place le curseur sur la ligne de saisie, Ctrl+F sur la recherche, Ctrl+Fin descend aux dernières opérations et Ctrl+Début remonte en haut de la liste. Dans la liste : flèches, Début, Fin, Page préc. et Page suiv. pour se déplacer, Maj pour sélectionner, Ctrl+A pour tout sélectionner, Espace pour pointer, Entrée pour modifier, Suppr pour supprimer, Échap pour désélectionner.",
    ],
  },
  {
    id: "format",
    titre: "Format du fichier .pointo",
    onglets: [],
    texte: [
      "Un fichier .pointo est une base SQLite ordinaire : il reste lisible sans Pointo, avec n'importe quel outil SQLite. Les montants sont stockés en centimes (nombres entiers), les dates au format AAAA-MM-JJ.",
      "Le détail des tables est publié avec le code source de Pointo (docs/FORMAT_FICHIER.md).",
    ],
  },
];

/** Texte sans accents ni majuscules, pour une recherche tolérante. */
export const normaliser = (t) =>
  t.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

/** Rubriques qui contiennent tous les mots cherchés ; sans recherche, celles de l'onglet d'abord. */
export function chercher(recherche, onglet) {
  const mots = normaliser(recherche).split(/\s+/).filter(Boolean);
  if (!mots.length) {
    const ici = RUBRIQUES.filter((r) => r.onglets.includes(onglet));
    return [...ici, ...RUBRIQUES.filter((r) => !ici.includes(r))];
  }
  return RUBRIQUES.filter((r) => {
    const tout = normaliser([r.titre, ...r.texte].join(" "));
    return mots.every((m) => tout.includes(m));
  });
}

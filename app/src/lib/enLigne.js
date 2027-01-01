// Ce qui n'existe pas dans Pointo en ligne : ces fonctions ont besoin de Windows, du réseau ou d'un
// autre programme. Les menus, la recherche, les Paramètres et le guide consultent cette liste ; on
// ne montre pas un bouton qui ne peut pas marcher. Fonctions pures, testées par enLigne.test.js.
const ECRANS = ["assistant", "import", "exports", "chiffrement"];
const PAGES = ["ia", "assistants", "tickets", "ressources", "rappels", "maj", "donnees", "diagnostic"];
const RUBRIQUES = ["assistant", "ia", "mcp", "import", "exports", "chiffrement", "plusieurs-pc"];
// Le coffre de Windows et les fichiers-clés ne sont pas accessibles à une page web.
const METHODES = ["mot_de_passe_memorise", "fichier_cle", "mot_de_passe_et_fichier_cle"];

export const ecranDisponible = (code, enLigne) => !enLigne || !ECRANS.includes(code);
/** Pages qui n'ont de sens qu'en ligne ; les autres suivent la liste. */
const PAGES_EN_LIGNE = ["installation", "application"];
export const pageDisponible = (id, enLigne) => (enLigne ? !PAGES.includes(id) : !PAGES_EN_LIGNE.includes(id));
export const rubriqueDisponible = (id, enLigne) => !enLigne || !RUBRIQUES.includes(id);
export const methodeDisponible = (code, enLigne) => !enLigne || !METHODES.includes(code);

/** Paragraphes du guide sur une fonction absente en ligne, dans une rubrique par ailleurs utile. */
const ABSENTES = /l'IA\b|« Tickets…|Chèque émis|Ctrl\+N|sauvegarde horodatée|double-clic sur un fichier|Assistants, Lecture des tickets|OneDrive|\bBCE\b/;
/** Paragraphes du guide dits autrement en ligne : [début du texte d'origine, texte en ligne]. */
const AUTREMENT = [
  ["La barre de gauche liste", "La barre de gauche liste les écrans de tous les jours, puis tous vos comptes avec leur solde : un clic ouvre le registre du compte. La pastille rouge de l'Échéancier compte les échéances à valider. Comptes, catégories et tiers, règles et devises sont rangés sous « Gérer »."],
  ["Ctrl+K trouve aussi un réglage", "Ctrl+K trouve aussi un réglage (« thème »), un rapport, une commande du menu Fichier ou une rubrique de ce guide. Sans rien taper, il propose ce que vous avez ouvert en dernier."],
  ["Rapprocher, c'est vérifier", "Rapprocher, c'est vérifier que vos opérations correspondent au relevé de la banque. Dans le registre, « Rapprocher… » demande la date et le solde final du relevé."],
  ["La page Rapports présente", "La page Rapports présente six rapports : Où va mon argent (dépenses par catégorie), Évolution mois par mois, Revenus et dépenses, Qui je paie, Évolution du patrimoine et Prévision de trésorerie."],
  ["Choisissez « Payé depuis »", "Choisissez « Payé depuis » (votre compte courant) : Pointo inscrit alors chaque mensualité à sa date sur ce compte, comme Money, en une seule ligne ventilée qui correspond à la ligne du relevé : les intérêts (catégorie « Intérêts d'emprunt »), l'assurance (« Assurance emprunteur ») et le capital, versé au compte de prêt dont le solde suit ainsi le tableau."],
  ["Ctrl+1 à Ctrl+7", "Ctrl+1 : Accueil. Ctrl+2 : Registre. Ctrl+4 à Ctrl+7 : Rapprochements, Échéancier, Rapports, Budgets. Ctrl+K : rechercher et aller à. Alt+← / Alt+→ : écran précédent / suivant."],
  ["« Nouveau fichier de comptes » ouvre", "« Nouveau fichier de comptes » ouvre un assistant en quatre écrans : l'emplacement et la devise de référence ; la protection (aucune, ou un mot de passe) ; vos premiers comptes (nom, type, banque, solde et date d'ouverture) ; puis un récapitulatif avant « Créer le fichier »."],
  ["Une règle reconnaît", "Une règle reconnaît un libellé bancaire ou un mémo (contient, commence par, est égal à, sans tenir compte des majuscules) et lui attribue un tiers et une catégorie. Elles s'appliquent quand vous saisissez une opération sans catégorie."],
  ["Tout se change ensuite", "Les comptes se changent ensuite dans Gérer › Comptes, la devise dans Gérer › Devises. Pour changer la protection, ouvrez le fichier dans l'application Windows."],
  ["Chaque modification est enregistrée sur le disque", "Ctrl+Z annule, Ctrl+Y rétablit. Dans Chrome et Edge, vos modifications sont enregistrées dans le fichier au bout d'une seconde ou deux. Dans les autres navigateurs, « Enregistrer » (Ctrl+S), dans le bouton « Fichier », télécharge le fichier à jour : faites-le avant de fermer l'onglet."],
];
export const DEBUTS_REMPLACES = AUTREMENT.map(([debut]) => debut);
export const paragraphesDisponibles = (textes, enLigne) =>
  enLigne
    ? textes.map((t) => AUTREMENT.find(([debut]) => t.startsWith(debut))?.[1] ?? t).filter((t) => !ABSENTES.test(t))
    : textes;

/** Ce que l'application Windows fait en plus : montré dans les Paramètres de Pointo en ligne. */
export const SEULEMENT_WINDOWS = [
  ["assistant", "Questions à l'IA", "Interroger vos comptes, faire classer des opérations, brancher Claude Desktop."],
  ["ticket", "Tickets et factures", "Lire une photo ou un PDF, sur le PC ou envoyé depuis le téléphone."],
  ["import", "Relevés bancaires et Microsoft Money", "Importer OFX, QIF, CSV et XLSX, reprendre un fichier .mny."],
  ["exports", "Exports et sauvegardes automatiques", "CSV, Excel, QIF, OFX, PDF, archive complète, copies datées à restaurer."],
  ["cadenas", "Protection du fichier", "Changer ou retirer le mot de passe, utiliser un fichier-clé, mémoriser le mot de passe."],
  ["devises", "Taux de change du jour", "Récupérer chaque jour les taux de la Banque centrale européenne."],
];
export const LIEN_WINDOWS = "https://github.com/DRFRrobin/pointo/releases/latest";

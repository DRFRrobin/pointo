// Pages des Paramètres et index de la recherche « Chercher un réglage ». Aucune clé de
// configuration ici : seulement des libellés, des mots-clés et l'ancre du réglage dans sa page.

import { pageDisponible } from "./enLigne.js";

/** Pages, dans l'ordre de la colonne de navigation. `retablir` : réglages d'affichage remis par défaut. */
export const PAGES_PARAMETRES = [
  {
    id: "apparence", titre: "Apparence", icone: "apparence", stockage: "Enregistré sur ce PC",
    intro: "Couleurs, taille du texte et disposition. Chaque changement s'applique tout de suite.",
    retablir: ["taille", "theme", "accent", "animations", "densite", "noel", "barre"],
  },
  {
    id: "registre", titre: "Registre", icone: "registre", stockage: "Enregistré sur ce PC",
    intro: "Présentation des opérations dans le registre de chaque compte.",
    retablir: ["colonnes", "memo_seconde_ligne", "prevision_registre", "prevues_registre", "prevision_fenetre_basse", "prevues_fenetre_basse"],
  },
  {
    id: "rappels", titre: "Rappels d'échéances", court: "Rappels", icone: "echeancier", stockage: "Enregistré sur ce PC",
    intro: "Une notification de Windows annonce vos échéances à venir, même quand Pointo est fermé.",
    retablir: ["rappels", "rappels_jours", "rappels_heure", "rappels_details"],
  },
  {
    id: "ia", titre: "Intelligence artificielle", icone: "etincelle", separateur: true,
    stockage: "Réglages sur ce PC · clés dans le fichier de comptes",
    intro: "Facultative : elle lit les tickets, propose des catégories à l'import et répond à vos questions. Elle propose, vous validez toujours.",
  },
  {
    id: "assistants", titre: "Assistants (Claude Desktop, MCP)", court: "Assistants", icone: "assistant",
    intro: "Branchez Claude Desktop (ou LM Studio) sur Pointo pour lui poser des questions sur vos comptes.",
  },
  {
    id: "tickets", titre: "Lecture des tickets", icone: "ticket", stockage: "Module rangé sur ce PC",
    intro: "Un module facultatif qui lit les tickets sur ce PC, sans IA ni connexion.",
  },
  {
    id: "ressources", titre: "Mémoire et processeur", court: "Mémoire", icone: "eclair", stockage: "Enregistré sur ce PC",
    intro: "Pointo adapte sa consommation à ce PC, et se fait plus discret quand un autre programme a besoin de mémoire.",
  },
  { id: "maj", titre: "Mises à jour", icone: "regenerer", separateur: true, stockage: "Enregistré sur ce PC" },
  { id: "journal", titre: "Journal des modifications", court: "Journal", icone: "journal" },
  {
    id: "diagnostic", titre: "Diagnostic", icone: "outil", stockage: "Enregistré sur ce PC",
    intro: "Pointo note ses plantages et ses erreurs dans un journal gardé sur ce PC. Rien n'est envoyé.",
  },
  {
    id: "donnees", titre: "Données et sauvegardes", icone: "donnees",
    intro: "Exports, sauvegardes, chiffrement du fichier et ouverture des fichiers .pointo.",
  },
  {
    id: "installation", titre: "Installer Pointo", icone: "telephone", separateur: true,
    intro: "Pointo en ligne s'ajoute à l'écran d'accueil d'un téléphone ou d'une tablette, et au bureau d'un ordinateur. Il s'ouvre alors comme une application, même sans connexion.",
  },
  {
    id: "application", titre: "Application Windows", icone: "donnees",
    intro: "Pointo en ligne tient vos comptes dans le navigateur. Ces fonctions ont besoin de l'application, gratuite elle aussi ; elle ouvre les mêmes fichiers .pointo.",
  },
];

/** Pages de cette version de Pointo (application, ou en ligne). */
export const pagesVisibles = (enLigne) => PAGES_PARAMETRES.filter((p) => pageDisponible(p.id, enLigne));

/** Réglages trouvables : libellé, détail, page, ancre (id de l'élément), mots-clés. */
export const INDEX_REGLAGES = [
  { libelle: "Installer Pointo", detail: "Sur l'écran d'accueil ou le bureau", page: "installation", ancre: "reglage-installation", mots: "ajouter ecran accueil telephone tablette icone application raccourci bureau dock partager" },
  { libelle: "Langue", detail: "Français, English, Español, Português, Română, Deutsch, Italiano, Nederlands", page: "apparence", ancre: "reglage-langue", mots: "langue language idioma lingua sprache taal limba traduction anglais english espagnol portugais roumain allemand italien neerlandais" },
  { libelle: "Thème", detail: "Comme Windows, clair, sombre ou nuit", page: "apparence", ancre: "reglage-theme", mots: "couleurs mode sombre clair nuit contraste windows" },
  { libelle: "Couleur d'accent", detail: "Barre du haut, boutons et liens", page: "apparence", ancre: "reglage-accent", mots: "couleur bleu violet vert" },
  { libelle: "Taille du texte", detail: "De 80 % à 175 %", page: "apparence", ancre: "reglage-taille", mots: "police zoom agrandir grand petit lisibilite" },
  { libelle: "Densité", detail: "Compacte ou confortable", page: "apparence", ancre: "reglage-densite", mots: "espacement marges compacte confortable" },
  { libelle: "Animations", detail: "Changements d'écran et menus", page: "apparence", ancre: "reglage-animations", mots: "mouvement transitions" },
  { libelle: "Thème de Noël", detail: "Automatique, toujours ou jamais", page: "apparence", ancre: "reglage-noel", mots: "fetes decorations bonnet flocons guirlande" },
  { libelle: "Barre latérale", detail: "Réduire à des icônes", page: "apparence", ancre: "reglage-barre", mots: "menu gauche comptes icones reduire" },
  { libelle: "Colonnes des montants", detail: "Débit et Crédit, ou Montant", page: "registre", ancre: "reglage-colonnes", mots: "debit credit montant colonne" },
  { libelle: "Mémo sur une seconde ligne", detail: "Sous le tiers", page: "registre", ancre: "reglage-memo", mots: "memo note commentaire ligne" },
  { libelle: "Courbe de prévision", detail: "Au-dessus du registre", page: "registre", ancre: "reglage-prevision", mots: "prevision solde graphique courbe" },
  { libelle: "Rappels d'échéances", detail: "Notification de Windows avant chaque échéance", page: "rappels", ancre: "reglage-rappels", mots: "notification windows rappel alerte echeance facture loyer prevenir desactiver" },
  { libelle: "Moment du rappel", detail: "Combien de jours avant, et à quelle heure", page: "rappels", ancre: "reglage-rappels-moment", mots: "notification veille jour heure avance echeance" },
  { libelle: "Contenu du rappel", detail: "Afficher ou non le tiers et le montant", page: "rappels", ancre: "reglage-rappels-details", mots: "notification confidentialite discret montant tiers echeance" },
  { libelle: "Ordre d'utilisation des IA", detail: "IA par défaut, IA de secours et bascule automatique", page: "ia", mots: "priorite defaut secours bascule basculer fournisseur repli" },
  { libelle: "Fournisseur d'IA", detail: "LM Studio, Ollama, Gemini, Groq, OpenRouter, Claude…", page: "ia", mots: "lm studio ollama gemini groq openrouter claude anthropic modele serveur adresse agent acp" },
  { libelle: "Clé d'API", detail: "Enregistrer ou effacer la clé du service en ligne", page: "ia", mots: "cle api key" },
  { libelle: "Tester la connexion à l'IA", detail: "Et essayer sur une photo de ticket", page: "ia", mots: "test essai connexion photo ticket" },
  { libelle: "Modifications par l'assistant", detail: "À confirmer, automatiques ou désactivées", page: "ia", ancre: "assistant-modifications", mots: "questions discussion chat confirmer automatique" },
  { libelle: "Claude Desktop", detail: "Connecter ou déconnecter", page: "assistants", mots: "mcp claude desktop connecter" },
  { libelle: "Serveur MCP", detail: "Activer, port", page: "assistants", mots: "mcp serveur port marche" },
  { libelle: "Ce que l'assistant peut faire", detail: "Lecture seule, à confirmer, automatique", page: "assistants", mots: "mcp lecture seule confirmation droits" },
  { libelle: "Jeton d'accès", detail: "Afficher, copier ou régénérer (« clé » d'accès de Claude Desktop)", page: "assistants", mots: "jeton token cle securite regenerer" },
  { libelle: "Brancher LM Studio", detail: "Configuration mcp.json à copier", page: "assistants", mots: "lm studio mcp json configuration" },
  { libelle: "Module de lecture locale", detail: "Télécharger, activer ou supprimer", page: "tickets", mots: "ocr tickets sans ia paddleocr telecharger module photo" },
  { libelle: "Mémoire et processeur", detail: "Automatique, économe, équilibré ou confortable", page: "ressources", ancre: "reglage-ressources", mots: "ram memoire processeur cpu performances lent rapide ressources economie consommation" },
  { libelle: "Rechercher une mise à jour", detail: "Version installée", page: "maj", ancre: "reglage-maj", mots: "version mise a jour nouvelle" },
  { libelle: "Canal de mise à jour", detail: "Stable ou Bêta", page: "maj", ancre: "reglage-canal", mots: "beta stable canal version essai avance" },
  { libelle: "Journal des modifications", detail: "Ce qui a changé à chaque version", page: "journal", mots: "nouveautes changelog versions" },
  { libelle: "Copier le diagnostic", detail: "Journal d'erreurs à joindre à un signalement de bug", page: "diagnostic", ancre: "reglage-diagnostic", mots: "bug plantage erreur journal signaler probleme aide github" },
  { libelle: "Exports et sauvegardes", detail: "CSV, Excel, QIF, OFX, archive complète", page: "donnees", ancre: "reglage-exports", mots: "export sauvegarde place limite espace disque csv excel xlsx qif ofx archive" },
  { libelle: "Chiffrement du fichier", detail: "Mot de passe, fichier-clé", page: "donnees", ancre: "reglage-chiffrement", mots: "chiffrement mot de passe proteger fichier cle securite" },
  { libelle: "Ouvrir les fichiers .pointo", detail: "Association avec Windows (version portable)", page: "donnees", mots: "association double clic explorateur portable windows fichier" },
];

/** Réglages de cette version de Pointo. */
export const reglagesVisibles = (enLigne) => INDEX_REGLAGES.filter((r) => pageDisponible(r.page, enLigne));

/** Minuscules sans accents, pour comparer « clé » et « cle ». */
export const normaliser = (t) => String(t ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

/** Réglages dont le libellé, le détail, la page ou les mots-clés contiennent tous les mots cherchés. */
export function chercherReglages(texte, index = INDEX_REGLAGES, traduire = null) {
  const mots = normaliser(texte).split(/\s+/).filter(Boolean);
  if (!mots.length) return [];
  const titres = Object.fromEntries(PAGES_PARAMETRES.map((p) => [p.id, p.titre]));
  return index
    .map((r) => {
      const libelle = normaliser(r.libelle);
      // Dans une autre langue, on cherche aussi dans les libellés traduits.
      const traduits = traduire ? ` ${normaliser(traduire(r.libelle))} ${normaliser(traduire(r.detail ?? ""))} ${normaliser(traduire(titres[r.page] ?? ""))} ${normaliser(traduire(r.mots ?? ""))}` : "";
      const tout = `${libelle} ${normaliser(r.detail)} ${normaliser(titres[r.page])} ${normaliser(r.mots)}${traduits}`;
      if (!mots.every((m) => tout.includes(m))) return null;
      // Les correspondances dans le libellé passent en premier, puis les mots entiers.
      const motsLibelle = libelle.split(/[^a-z0-9.]+/);
      const entiers = new Set(tout.split(/[^a-z0-9.]+/));
      const score =
        2 * mots.filter((m) => motsLibelle.some((w) => w.startsWith(m))).length + mots.filter((m) => entiers.has(m)).length;
      return { ...r, score };
    })
    .filter(Boolean)
    .sort((a, b) => b.score - a.score);
}

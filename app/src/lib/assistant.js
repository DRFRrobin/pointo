// Assistant (onglet « Questions ») : textes du réglage des modifications et petites fonctions
// pures de l'écran, testées par `npm test`.

/** Ce que l'assistant peut modifier, avec l'explication affichée. */
export const MODES = [
  ["manuel", "À confirmer", "L'assistant propose chaque modification ; vous l'appliquez ou la refusez d'un clic."],
  ["automatique", "Automatique", "Les modifications demandées sont faites tout de suite. Chacune s'annule d'un clic (ou Ctrl+Z)."],
  ["desactive", "Désactivées", "L'assistant répond seulement. Une opération proposée va dans « À valider »."],
];

export const libelleMode = (mode) => MODES.find(([m]) => m === mode)?.[1] ?? "À confirmer";

/** Libellé du statut d'une action. */
export const STATUTS = {
  proposee: "À confirmer",
  appliquee: "Appliquée",
  refusee: "Refusée",
  annulee: "Annulée",
  echec: "Échec",
};

/** « 2026-12-01 18:03:40 » → « 1 déc. » (ou l'heure si c'est aujourd'hui). */
export function quand(horodatage, maintenant = new Date()) {
  const m = /^(\d{4})-(\d{2})-(\d{2})[ T](\d{2}):(\d{2})/.exec(horodatage ?? "");
  if (!m) return "";
  const [, a, mo, j, h, mi, ext] = m;
  const d = new Date(+a, +mo - 1, +j, +h, +mi);
  const memeJour = d.toDateString() === maintenant.toDateString();
  if (memeJour) return `${h} h ${mi}`;
  const mois = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."][d.getMonth()];
  return d.getFullYear() === maintenant.getFullYear() ? `${+j} ${mois}` : `${+j} ${mois} ${a}`;
}

/** Filtre la liste des discussions (titre, sans tenir compte des accents ni de la casse). */
export function filtrerDiscussions(liste, recherche) {
  const norm = (t) => t.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLocaleLowerCase("fr");
  const q = norm(recherche.trim());
  return q ? liste.filter((d) => norm(d.titre).includes(q)) : liste;
}

/** Discussions groupées comme dans ChatGPT : Aujourd'hui, Hier, 7 jours, 30 jours, puis par mois. */
export function grouperParDate(liste, maintenant = new Date()) {
  const jour = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const aujourdhui = jour(maintenant);
  const MOIS = ["Janvier", "Février", "Mars", "Avril", "Mai", "Juin", "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre"];
  const groupes = [];
  for (const d of liste) {
    const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(d.modifie_le ?? "");
    let titre = "Plus ancien";
    if (m) {
      const date = new Date(+m[1], +m[2] - 1, +m[3]);
      const ecart = Math.round((aujourdhui - date) / 86400000);
      if (ecart <= 0) titre = "Aujourd'hui";
      else if (ecart === 1) titre = "Hier";
      else if (ecart <= 7) titre = "7 derniers jours";
      else if (ecart <= 30) titre = "30 derniers jours";
      else titre = date.getFullYear() === aujourdhui.getFullYear() ? MOIS[date.getMonth()] : `${MOIS[date.getMonth()]} ${date.getFullYear()}`;
    }
    const dernier = groupes[groupes.length - 1];
    if (dernier?.titre === titre) dernier.discussions.push(d);
    else groupes.push({ titre, discussions: [d] });
  }
  return groupes;
}

/** Message d'attente selon le temps écoulé (secondes), pour qu'une longue réponse ne paraisse pas figée. */
export function messageAttente(secondes, piece = false) {
  if (piece && /\.pdf$/i.test(String(piece)) && secondes < 30) return "Pointo lit le document";
  if (piece && secondes < 20) return "Pointo lit le ticket";
  if (secondes < 8) return "Pointo réfléchit";
  if (secondes < 30) return "Pointo consulte vos comptes";
  return "Le modèle prend son temps, la réponse arrive";
}

/** Nom affiché d'un ticket joint : une photo reçue du téléphone (« ticket-telephone-
 *  20261209-134512-01.jpg ») devient « Photo du téléphone, 9 déc. à 13:45 », un PDF
 *  « PDF du téléphone, 9 déc. à 13:45 ». */
export function nomPiece(chemin) {
  const nom = chemin?.split(/[\\/]/).pop() ?? "";
  const m = /^ticket-telephone-(\d{4})(\d{2})(\d{2})-(\d{2})(\d{2})\d{2}-\d+\.(jpg|png|pdf)$/.exec(nom);
  if (!m) return nom;
  const [, a, mo, j, h, mi, ext] = m;
  const MOIS = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
  return `${ext === "pdf" ? "PDF" : "Photo"} du téléphone, ${Number(j)} ${MOIS[Number(mo) - 1]}${a === String(new Date().getFullYear()) ? "" : ` ${a}`} à ${h}:${mi}`;
}

/** Pièces que l'on peut joindre à une question : photo de ticket ou document PDF. */
export const EXTENSIONS_PIECES = ["pdf", "jpg", "jpeg", "png"];

/** Vrai si le chemin désigne une pièce que l'assistant sait lire. */
export const pieceAcceptee = (chemin) =>
  EXTENSIONS_PIECES.includes(String(chemin ?? "").split(".").pop().toLowerCase());

/** Icône d'une pièce jointe : un document pour un PDF, un ticket pour une photo. */
export const iconePiece = (chemin) => (/\.pdf$/i.test(String(chemin ?? "")) ? "document" : "ticket");

/** Question envoyée avec une pièce jointe seule (mêmes phrases que Pointo côté Rust). */
export function questionParDefaut(piece) {
  return /\.pdf$/i.test(String(piece ?? ""))
    ? "Voici un document PDF : analyse-le et dis-moi ce qu'il contient d'utile pour mes comptes."
    : "Voici un ticket de caisse : ajoute-le à mes comptes.";
}

// Balises d'appel d'outil qu'un modèle écrit parfois dans son texte (<invoke name="…">,
// <parameter name="…">, <function_calls>, <tool_call>, avec ou sans préfixe). Pointo les
// retire et les exécute depuis la 0.2.3 ; ce filtre nettoie aussi les réponses enregistrées
// avant.
const BALISE_OUTIL = /<\/?(?:[\w-]+:)?(?:function_calls|invoke|parameter|tool_calls?)\b[^<>]{0,200}>/g;

/** Réponse sans balisage d'appel d'outil (ni ce qu'il contenait). */
export function sansBalisageOutils(texte) {
  const t = String(texte ?? "");
  if (t.search(BALISE_OUTIL) < 0) return t;
  // Blocs complets d'abord (avec leur contenu), puis balises isolées.
  return t
    .replace(/<((?:[\w-]+:)?(?:function_calls|tool_calls?|invoke))\b[^<>]*>[\s\S]*?<\/\1>/g, "")
    .replace(/<((?:[\w-]+:)?parameter)\b[^<>]*>[^<]*<\/\1>/g, "")
    .replace(BALISE_OUTIL, "")
    .replace(/\n[ \t]*(?=\n)/g, "\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

/** Le message envoyé n° `index` peut-il être modifié ? Pas si la discussion a été enregistrée
 *  avant cette possibilité, ni si une réponse à partir de lui a modifié les comptes (il faut
 *  d'abord annuler ces modifications). */
export function etatModification(messages, index) {
  const m = messages[index];
  if (!m || m.historique_avant == null) return "impossible";
  const suite = messages.slice(index).flatMap((x) => x.actions ?? []);
  return suite.some((a) => a.statut === "appliquee") ? "bloque" : "possible";
}

const nombre = (n) => n.toLocaleString("fr-FR").replace(/\s/g, " ");

/** Coût en dollars d'un nombre de millionièmes : « 0,06 », arrondi au centime supérieur. */
const dollars = (micro) => (Math.ceil(micro / 10_000) / 100).toLocaleString("fr-FR", { minimumFractionDigits: 2 }).replace(/\s/g, " ");

/** « ≈ 12 400 jetons · 0,06 $ » : consommation d'une réponse de l'IA (coût si le tarif est connu). */
export function texteUsage(u) {
  const jetons = nombre(u.entree + u.sortie);
  return u.cout_micro_usd == null ? `≈ ${jetons} jetons` : `≈ ${jetons} jetons, ${dollars(u.cout_micro_usd)} $`;
}

/** Détail au survol. */
export const detailUsage = (u) =>
  `Usage estimé de l'IA : ${nombre(u.entree)} jetons envoyés, ${nombre(u.sortie)} reçus. Lecture des pièces jointes et titre non compris.`;

/** Total d'une discussion ; `null` s'il y a moins de deux réponses mesurées. Le coût n'est donné
 *  que si celui de chaque réponse est connu. */
export function usageTotal(messages) {
  const us = messages.map((m) => m.usage).filter(Boolean);
  if (us.length < 2) return null;
  const somme = (f) => us.reduce((t, u) => t + f(u), 0);
  return {
    entree: somme((u) => u.entree),
    sortie: somme((u) => u.sortie),
    cout_micro_usd: us.some((u) => u.cout_micro_usd == null) ? null : somme((u) => u.cout_micro_usd),
  };
}

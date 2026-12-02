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
  const [, a, mo, j, h, mi] = m;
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

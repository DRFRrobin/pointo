// Ergonomie du registre : aller à une date, total de la sélection. Fonctions pures, testées par
// `npm test` (registre.test.js).

/**
 * Index de la ligne à montrer pour une date ISO.
 * Liste triée par date : la première ligne de ce jour, sinon la première qui suit dans l'ordre
 * d'affichage (le jour d'après en ordre croissant, le jour d'avant en ordre décroissant) ; au-delà
 * de la liste, la dernière ligne. Autre tri : la ligne la plus proche de la date.
 * Renvoie -1 si la liste est vide.
 */
export function indexPourDate(lignes, date, tri = "date", decroissant = false) {
  if (!lignes?.length || !date) return -1;
  if (tri === "date") {
    const i = lignes.findIndex((l) => (decroissant ? l.date <= date : l.date >= date));
    return i < 0 ? lignes.length - 1 : i;
  }
  const jour = (d) => Date.UTC(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8, 10));
  const cible = jour(date);
  let meilleur = 0;
  let ecart = Infinity;
  lignes.forEach((l, i) => {
    const e = Math.abs(jour(l.date) - cible);
    if (e < ecart) [meilleur, ecart] = [i, e];
  });
  return meilleur;
}

/** Nombre de lignes et total (centimes, débits négatifs) des lignes sélectionnées. */
export function totalSelection(lignes, ids) {
  let n = 0;
  let centimes = 0;
  for (const l of lignes ?? []) {
    if (!ids.has(l.id)) continue;
    n += 1;
    centimes += l.centimes;
  }
  return { n, centimes };
}

/** Une touche tapée dans un champ (ou une liste déroulante) ne doit pas déclencher de raccourci. */
export function dansChamp(cible) {
  return /^(INPUT|TEXTAREA|SELECT)$/.test(cible?.tagName ?? "") || !!cible?.isContentEditable;
}

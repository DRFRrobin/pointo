// Historique de navigation façon navigateur (boutons Précédent / Suivant, Alt+← / Alt+→,
// boutons latéraux de la souris). Une étape = { onglet, compte, params } ; fonctions pures,
// testées par `npm test`.

export const TAILLE_MAX = 50;

const memeEtape = (a, b) =>
  a && b && a.onglet === b.onglet && (a.compte ?? null) === (b.compte ?? null) &&
  JSON.stringify(a.params ?? null) === JSON.stringify(b.params ?? null);

/** Historique de départ. */
export function nouvelHistorique(etape) {
  return { pile: [etape], index: 0 };
}

/** Ajoute une étape après la position courante (le « futur » est oublié, comme un navigateur). */
export function visiter(h, etape) {
  if (memeEtape(h.pile[h.index], etape)) return h;
  const pile = [...h.pile.slice(0, h.index + 1), etape].slice(-TAILLE_MAX);
  return { pile, index: pile.length - 1 };
}

/** Remplace l'étape courante (changement de compte dans le registre, par exemple). */
export function remplacer(h, etape) {
  const pile = [...h.pile];
  pile[h.index] = etape;
  return { pile, index: h.index };
}

export const peutReculer = (h) => h.index > 0;
export const peutAvancer = (h) => h.index < h.pile.length - 1;

export function reculer(h) {
  return peutReculer(h) ? { pile: h.pile, index: h.index - 1 } : h;
}

export function avancer(h) {
  return peutAvancer(h) ? { pile: h.pile, index: h.index + 1 } : h;
}

export const courante = (h) => h.pile[h.index];

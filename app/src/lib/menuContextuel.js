// Menu contextuel (clic droit) propre à Pointo : fonctions pures, testées sans interface.
// L'état partagé et l'ouverture sont dans menuContextuel.svelte.js ; l'affichage dans
// MenuContextuel.svelte.
//
// Une entrée de menu : { libelle, action, icone?, raccourci?, desactive?, danger?, coche? }
// ou "-" pour un séparateur. Les entrées fausses (false, null, undefined) sont ignorées, ce qui
// permet d'écrire `!lectureSeule && { libelle: "Supprimer", … }`.

export const SEPARATEUR = "-";

/** Retire les entrées vides et les séparateurs en trop (en tête, en fin, ou doublés). */
export function nettoyerEntrees(entrees) {
  const sortie = [];
  for (const e of entrees ?? []) {
    if (!e) continue;
    if (e === SEPARATEUR) {
      if (sortie.length && sortie.at(-1) !== SEPARATEUR) sortie.push(e);
    } else sortie.push(e);
  }
  while (sortie.at(-1) === SEPARATEUR) sortie.pop();
  return sortie;
}

const TYPES_TEXTE = new Set(["", "text", "search", "email", "url", "tel", "password", "number", "date", "datetime-local", "month", "time", "week"]);

/**
 * Vrai pour un champ où l'on écrit (texte, zone de texte, contenu modifiable) : le menu natif
 * Couper / Copier / Coller y reste. Faux pour les cases à cocher, boutons, listes, etc.
 */
export function champEditable(el) {
  if (!el || el.nodeType !== 1) return false;
  if (el.isContentEditable) return true;
  if (el.tagName === "TEXTAREA") return true;
  if (el.tagName === "INPUT") return TYPES_TEXTE.has((el.getAttribute("type") ?? "").toLowerCase());
  return false;
}

/**
 * Position du menu dans la fenêtre : à droite et sous le pointeur, ou à gauche / au-dessus s'il
 * déborderait, et jamais hors de l'écran (marge de 4 px).
 */
export function placerMenu(x, y, largeur, hauteur, largeurFenetre, hauteurFenetre, marge = 4) {
  let gauche = x + largeur + marge > largeurFenetre ? x - largeur : x;
  let haut = y + hauteur + marge > hauteurFenetre ? y - hauteur : y;
  gauche = Math.max(marge, Math.min(gauche, largeurFenetre - largeur - marge));
  haut = Math.max(marge, Math.min(haut, hauteurFenetre - hauteur - marge));
  return { gauche, haut };
}

/** Index de l'entrée suivante (sens +1 ou -1) qui n'est ni un séparateur ni désactivée. */
export function entreeSuivante(entrees, depuis, sens) {
  const n = entrees.length;
  for (let pas = 1; pas <= n; pas++) {
    const i = (((depuis + sens * pas) % n) + n) % n;
    const e = entrees[i];
    if (e !== SEPARATEUR && !e.desactive) return i;
  }
  return -1;
}

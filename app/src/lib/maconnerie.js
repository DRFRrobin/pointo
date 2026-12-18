// Cartes de hauteurs différentes rangées sans trou, en gardant leur ordre : chaque carte occupe
// autant de fines lignes de grille que sa hauteur. À poser sur la grille avec {@attach maconnerie}.
const LIGNE = 4; // px, comme grid-auto-rows de la grille

/** Nombre de lignes de grille qu'occupe une carte de cette hauteur, espace sous elle compris. */
export const lignesPour = (hauteur, ecart) => Math.max(1, Math.ceil((hauteur + ecart) / LIGNE));

export function maconnerie(grille) {
  const placer = (carte) => {
    const ecart = parseFloat(getComputedStyle(grille).columnGap) || 0;
    const valeur = `span ${lignesPour(carte.offsetHeight, ecart)}`;
    if (carte.style.gridRowEnd !== valeur) carte.style.gridRowEnd = valeur;
  };
  const tailles = new ResizeObserver((l) => l.forEach((x) => placer(x.target)));
  const suivre = () => {
    tailles.disconnect();
    for (const carte of grille.children) tailles.observe(carte);
  };
  const enfants = new MutationObserver(suivre);
  enfants.observe(grille, { childList: true });
  suivre();
  return () => {
    tailles.disconnect();
    enfants.disconnect();
  };
}

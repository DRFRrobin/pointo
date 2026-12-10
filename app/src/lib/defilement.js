// Zone qui défile sous la barre bleue (#defilement dans App.svelte).
//
// La barre bleue sert aussi de barre de titre (boutons Réduire / Agrandir / Fermer) : elle reste
// hors de la zone qui défile, pour que l'ascenseur commence dessous et que les boutons de la
// fenêtre restent dans le coin. La page entière ne défile donc plus ; ce module retrouve la zone
// qui défile et lui donne le clavier quand le focus n'est nulle part ou dans la barre bleue
// (sinon Page suivante, Fin, Espace… ne feraient rien tant qu'on n'a pas cliqué dans la page).

/** La zone qui défile (la page entière en repli, par exemple dans un test). */
export function zoneDefilement() {
  if (typeof document === "undefined") return null;
  return document.getElementById("defilement") ?? document.scrollingElement ?? document.documentElement;
}

const LIGNE = 40;

/**
 * Défilement voulu par une touche : `{ par }` (décalage en pixels) ou `{ vers }` (position), ou
 * null si la touche ne fait pas défiler. `bouton` : le focus est sur un bouton de la barre, où
 * Espace et les flèches gardent leur rôle.
 */
export function defilementPourTouche(touche, { shift = false, hauteur = 0, bouton = false } = {}) {
  const page = Math.max(LIGNE, Math.round(hauteur * 0.875));
  switch (touche) {
    case "PageDown": return { par: page };
    case "PageUp": return { par: -page };
    case "Home": return { vers: 0 };
    case "End": return { vers: Infinity };
    case " ": return bouton ? null : { par: shift ? -page : page };
    case "ArrowDown": return bouton ? null : { par: LIGNE };
    case "ArrowUp": return bouton ? null : { par: -LIGNE };
    default: return null;
  }
}

/**
 * Touche de défilement pressée hors de la zone qui défile (focus sur la page vide ou dans la barre
 * bleue) : fait défiler la zone et renvoie vrai. Ailleurs, rien (le navigateur s'en charge).
 */
export function defilementClavier(e, zone) {
  if (!zone || e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey) return false;
  const cible = e.target;
  const surPage = !cible || cible === document.body || cible === document.documentElement;
  const dansBarre = !surPage && !!cible.closest?.("header");
  if (!surPage && !dansBarre) return false;
  if (dansBarre && cible.closest("input, textarea, select, [contenteditable], [role=menu], [role=listbox]")) return false;
  const voulu = defilementPourTouche(e.key, { shift: e.shiftKey, hauteur: zone.clientHeight, bouton: dansBarre });
  if (!voulu) return false;
  e.preventDefault();
  const doux = !matchMedia?.("(prefers-reduced-motion: reduce)").matches && document.documentElement.dataset.animations !== "non";
  const comportement = doux ? "smooth" : "auto";
  if ("vers" in voulu) zone.scrollTo({ top: voulu.vers === Infinity ? zone.scrollHeight : voulu.vers, behavior: comportement });
  else zone.scrollBy({ top: voulu.par, behavior: comportement });
  return true;
}

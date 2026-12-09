// Garde du zoom de la page entière.
//
// Pour que le pincement à deux doigts sur le pavé tactile arrive jusqu'aux visionneuses (photo,
// PDF), le pincement de WebView2 est activé (`zoomHotkeysEnabled` dans tauri.conf.json) : sinon
// WebView2 l'ignore et la page ne reçoit rien. Ce réglage active aussi le zoom de toute la page
// (Ctrl+molette, Ctrl++, Ctrl+−, Ctrl+0, pincement), qu'on empêche ici : Pointo a son propre
// réglage « Taille du texte », et seules les visionneuses zooment.
//
// Sous Windows, un pincement sur le pavé tactile arrive dans la page comme une suite
// d'événements « wheel » avec ctrlKey = true (et de petits deltaY) : la visionneuse sous le
// curseur les traite d'abord ; ici on annule seulement le zoom de page qu'ils déclencheraient.

const TOUCHES_ZOOM = new Set(["+", "=", "-", "_", "0", "Add", "Subtract"]);

/** Vrai si l'événement clavier est un raccourci de zoom de la page (Ctrl++, Ctrl+−, Ctrl+0). */
export function estToucheZoomPage(e) {
  return !!(e.ctrlKey || e.metaKey) && !e.altKey && TOUCHES_ZOOM.has(e.key);
}

/** Branche la garde sur `cible` (la fenêtre). Renvoie la fonction qui débranche. */
export function brancherGardeZoomPage(cible) {
  function molette(e) {
    if (e.ctrlKey) e.preventDefault();
  }
  function touche(e) {
    if (estToucheZoomPage(e)) e.preventDefault();
  }
  // Non passif : sur window, Chromium rend les écouteurs « wheel » passifs par défaut, et
  // preventDefault serait alors ignoré.
  cible.addEventListener("wheel", molette, { passive: false });
  cible.addEventListener("keydown", touche);
  return () => {
    cible.removeEventListener("wheel", molette);
    cible.removeEventListener("keydown", touche);
  };
}

// Zoom « aux doigts » des visionneuses (photo et PDF) :
// - pincement à deux doigts sur un écran tactile ;
// - pincement sur le pavé tactile, que Windows transmet comme Ctrl+molette avec de petits pas ;
// - molette de la souris, cran par cran.

/**
 * Facteur de zoom d'un événement molette. Un pavé tactile envoie beaucoup de petits pas : le zoom
 * suit alors le geste en continu ; une molette de souris avance d'un cran (`pas`) à la fois.
 */
export function facteurMolette(e, pas) {
  const delta = e.deltaMode === 1 ? e.deltaY * 33 : e.deltaY; // lignes → pixels
  if (!delta) return 1;
  if (Math.abs(delta) < 50) return Math.min(1.5, Math.max(1 / 1.5, Math.exp(-delta * 0.01)));
  return delta < 0 ? pas : 1 / pas;
}

const ecart = (a, b) => Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
const milieu = (a, b) => [(a.clientX + b.clientX) / 2, (a.clientY + b.clientY) / 2];

/**
 * Pincement à deux doigts sur `element` (écran tactile). `zoom(facteur, x, y)` reçoit le facteur
 * depuis le dernier mouvement et le milieu des deux doigts (coordonnées de la fenêtre) ;
 * `debut()` est appelé quand le second doigt se pose (pour arrêter un glisser en cours).
 * Pendant le pincement, la page ne défile pas et ne zoome pas. Renvoie la fonction qui débranche.
 */
export function brancherPincement(element, { zoom, debut = () => {} }) {
  let avant = null; // écart précédent entre les deux doigts
  const touches = (e) => [...e.touches].slice(0, 2);
  function pose(e) {
    if (e.touches.length !== 2) return;
    const [a, b] = touches(e);
    avant = ecart(a, b);
    debut();
  }
  function bouge(e) {
    if (e.touches.length !== 2 || !avant) return;
    e.preventDefault();
    const [a, b] = touches(e);
    const d = ecart(a, b);
    if (!d) return;
    const [x, y] = milieu(a, b);
    zoom(d / avant, x, y);
    avant = d;
  }
  function leve(e) {
    if (e.touches.length < 2) avant = null;
  }
  element.addEventListener("touchstart", pose, { passive: true });
  element.addEventListener("touchmove", bouge, { passive: false });
  element.addEventListener("touchend", leve);
  element.addEventListener("touchcancel", leve);
  return () => {
    element.removeEventListener("touchstart", pose);
    element.removeEventListener("touchmove", bouge);
    element.removeEventListener("touchend", leve);
    element.removeEventListener("touchcancel", leve);
  };
}

/**
 * Regroupe les petits zooms d'un geste continu (pavé tactile, pincement) : `appliquer(facteur, ...point)`
 * est appelé au plus toutes les `ms` millisecondes avec le produit des facteurs reçus et le
 * dernier point reçu (par exemple la position du curseur). Sert à la visionneuse PDF, dont chaque
 * changement d'échelle redessine les pages.
 */
export function regrouperZoom(appliquer, ms = 90) {
  let cumul = 1;
  let point = [];
  let minuteur = null;
  return (facteur, ...ou) => {
    cumul *= facteur;
    point = ou;
    if (minuteur) return;
    minuteur = setTimeout(() => {
      const f = cumul;
      cumul = 1;
      minuteur = null;
      appliquer(f, ...point);
    }, ms);
  };
}

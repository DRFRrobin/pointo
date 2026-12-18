// Pointo en ligne : l'appareil (tactile, téléphone), l'installation et l'état du fichier. Dans
// l'application Windows, tout reste à faux.
import { versionWeb, surEtatFichier } from "./web.js";

const media = (requete) => versionWeb && typeof matchMedia === "function" ? matchMedia(requete) : null;
const doigt = media("(pointer: coarse)");
const etroit = media("(max-width: 759.98px)");
// Mêmes seuils que web.css : barre du bas et saisie dans un volet.
const bas = media("(max-width: 759.98px), (pointer: coarse) and (max-width: 999.98px)");
const fenetre = media("(display-mode: standalone)");

export const appareil = $state({
  /** On touche l'écran du doigt : grandes cibles, pas de raccourcis clavier affichés. */
  tactile: !!doigt?.matches,
  telephone: !!etroit?.matches,
  /** Téléphone, ou tablette tenue droite. */
  volet: !!bas?.matches,
  installee: !!fenetre?.matches || (versionWeb && navigator.standalone === true),
  /** Proposition d'installation du navigateur (Chrome, Edge), ou null. */
  invite: null,
  /** Des modifications ne sont pas encore dans un fichier. */
  aEnregistrer: false,
});

doigt?.addEventListener("change", (e) => (appareil.tactile = e.matches));
etroit?.addEventListener("change", (e) => (appareil.telephone = e.matches));
bas?.addEventListener("change", (e) => (appareil.volet = e.matches));
fenetre?.addEventListener("change", (e) => (appareil.installee = e.matches));
if (versionWeb) {
  surEtatFichier((v) => (appareil.aEnregistrer = v));
  window.addEventListener("beforeinstallprompt", (e) => {
    e.preventDefault();
    appareil.invite = e;
  });
  window.addEventListener("appinstalled", () => {
    appareil.invite = null;
    appareil.installee = true;
  });
}

/** Ouvre la fenêtre d'installation du navigateur ; elle ne sert qu'une fois. */
export async function installer() {
  const invite = appareil.invite;
  appareil.invite = null;
  await invite?.prompt();
}

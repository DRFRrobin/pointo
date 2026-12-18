// Installer Pointo en ligne comme une application : quelle marche à suivre sur cet appareil.
// Fonctions pures, testées par installer.test.js.

/** iPhone et iPad (un iPad récent se présente comme un Mac tactile). */
export const estIos = ({ userAgent = "", maxTouchPoints = 0 } = {}) => /iPhone|iPad|iPod/.test(userAgent) || (/Macintosh/.test(userAgent) && maxTouchPoints > 1);

const IOS = [
  "Touchez le bouton Partager du navigateur (un carré avec une flèche vers le haut).",
  "Faites défiler, puis touchez « Sur l'écran d'accueil ».",
  "Touchez « Ajouter » : Pointo a maintenant son icône.",
];
const ANDROID = [
  "Ouvrez le menu du navigateur (⋮).",
  "Touchez « Installer l'application » ou « Ajouter à l'écran d'accueil ».",
  "Confirmez : Pointo a maintenant son icône.",
];
const MAC = ["Dans Safari, ouvrez le menu Fichier.", "Choisissez « Ajouter au Dock », puis « Ajouter »."];
const PC = [
  "Cliquez sur l'icône d'installation, à droite dans la barre d'adresse de Chrome ou d'Edge.",
  "Choisissez « Installer » : Pointo s'ouvre dans sa propre fenêtre, avec son icône.",
];
const FIREFOX = ["Ce navigateur n'installe pas les applications web : ouvrez cette page dans Chrome ou Edge."];

/** Étapes à montrer quand le navigateur ne propose pas lui-même l'installation. */
export function etapesInstallation(nav = {}) {
  const ua = nav.userAgent ?? "";
  if (estIos(nav)) return IOS;
  if (/Android/.test(ua)) return ANDROID;
  if (/Firefox\//.test(ua)) return FIREFOX;
  if (/Macintosh/.test(ua) && !/Chrome|Chromium|Edg/.test(ua)) return MAC;
  return PC;
}

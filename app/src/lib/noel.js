// Thème de Noël, volontairement discret : un petit bonnet sur le logo, une fine guirlande
// sous la barre du haut et quelques flocons sur l'écran de démarrage. Rien ne change dans
// le registre, les formulaires ni la couleur des montants.
// public/demarrage.js reprend la même règle (script classique, sans import possible).

export const MODES_NOEL = [
  ["auto", "Automatique", "Du 1er décembre au 6 janvier."],
  ["toujours", "Toujours", "Même hors saison."],
  ["jamais", "Jamais", "Aucune décoration."],
];

/** Vrai pendant la période des fêtes : du 1er décembre au 6 janvier inclus. */
export function periodeDeNoel(date = new Date()) {
  const mois = date.getMonth();
  return mois === 11 || (mois === 0 && date.getDate() <= 6);
}

/** Le thème de Noël doit-il s'afficher, selon le réglage (auto, toujours, jamais) et la date ? */
export function noelActif(mode, date = new Date()) {
  if (mode === "toujours") return true;
  if (mode === "jamais") return false;
  return periodeDeNoel(date);
}

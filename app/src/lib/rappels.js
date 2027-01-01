// Rappels d'échéances dans Windows : réglages proposés et textes des notifications. Windows les
// affiche à l'heure dite, même Pointo fermé (app/src-tauri/src/rappels.rs). Fonctions pures.

import { dateFr, symbole } from "./format.js";

/** Combien de jours avant l'échéance. */
export const AVANCES = [
  [0, "Le jour même"],
  [1, "La veille"],
  [2, "2 jours avant"],
  [3, "3 jours avant"],
  [7, "Une semaine avant"],
];
export const HEURES = [7, 8, 9, 10, 12, 14, 17, 18, 19, 20, 21];

/** Les rappels sont préparés pour les 60 prochains jours, et refaits à chaque ouverture du fichier. */
export const HORIZON = 60;
const LIGNES = 3;

const remplir = (modele, ...valeurs) => modele.replace(/\{(\d+)\}/g, (_, n) => valeurs[+n]);

function titre(nombre, date, jours, t) {
  if (nombre === 1) {
    if (jours === 0) return t("Échéance aujourd'hui");
    if (jours === 1) return t("Échéance demain");
    return remplir(t("Échéance le {0}"), dateFr(date));
  }
  if (jours === 0) return remplir(t("{0} échéances aujourd'hui"), nombre);
  if (jours === 1) return remplir(t("{0} échéances demain"), nombre);
  return remplir(t("{0} échéances le {1}"), nombre, dateFr(date));
}

/**
 * Un rappel par jour d'échéance : [{ date, titre, corps }]. `details` à faux (réglage, ou fichier
 * protégé par un mot de passe) : ni tiers ni montant, car Windows garde le texte hors du fichier.
 */
export function composerRappels(occurrences, { jours, details, t = (x) => x }) {
  const parDate = new Map();
  for (const o of occurrences) {
    if (!parDate.has(o.date)) parDate.set(o.date, []);
    parDate.get(o.date).push(o);
  }
  return [...parDate].map(([date, liste]) => {
    let corps = t("Ouvrez Pointo pour voir le détail.");
    if (details) {
      const lignes = liste.slice(0, LIGNES).map((o) => `${o.libelle || o.compte} : ${o.montant} ${symbole(o.devise)}`);
      const reste = liste.length - LIGNES;
      if (reste > 0) lignes.push(remplir(t("et {0} de plus"), reste));
      corps = lignes.join("\n");
    }
    return { date, titre: titre(liste.length, date, jours, t), corps };
  });
}

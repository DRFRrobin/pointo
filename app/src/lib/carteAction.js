// Carte d'une modification proposée par l'IA (onglet « Questions ») : ce que l'écran montre case
// par case d'un ajout d'opération, d'un virement ou d'une échéance (voir pointo_mcp::actions::
// Carte). Fonctions pures, testées dans carteAction.test.js.

import { dateFr } from "./format.js";

export const MOYENS = { carte: "Carte", especes: "Espèces", cheque: "Chèque", prelevement: "Prélèvement", virement: "Virement", tip: "TIP" };

/** « negatif » (dépense, en rouge), « positif » (entrée d'argent, en vert) ou « neutre » (virement). */
export function sens(carte) {
  if (carte.destination) return "neutre";
  return carte.centimes < 0 ? "negatif" : "positif";
}

/** Titre de l'en-tête de la carte. */
export function genre(carte) {
  if (carte.genre === "virement") return "Virement entre comptes";
  if (carte.genre === "echeance") return carte.destination ? "Nouveau virement récurrent" : "Nouvelle échéance";
  return carte.centimes < 0 ? "Nouvelle dépense" : "Nouvelle entrée d'argent";
}

/** Symbole de la pastille : −, +, ⇄ ou ↻. */
export function symbole(carte) {
  if (carte.genre === "echeance") return "↻";
  if (carte.genre === "virement") return "⇄";
  return carte.centimes < 0 ? "−" : "+";
}

/** Montant affiché en grand : signe « − » typographique, « + » devant une entrée d'argent. */
export function montantAffiche(carte) {
  const m = String(carte.montant ?? "").replace(/^-/, "−");
  return sens(carte) === "positif" && !m.startsWith("+") ? `+${m}` : m;
}

/** « tous les mois », « toutes les 2 semaines »… */
export function frequence(f) {
  if (!f) return "";
  const n = f.intervalle ?? 1;
  if (f.periode === "mois" && n === 12) return "Tous les ans";
  if (n === 1) return { jours: "Tous les jours", semaines: "Toutes les semaines", mois: "Tous les mois" }[f.periode] ?? "";
  return { jours: `Tous les ${n} jours`, semaines: `Toutes les ${n} semaines`, mois: `Tous les ${n} mois` }[f.periode] ?? "";
}

/** Fin d'une échéance : « Sans fin », « Jusqu'au 31/12/2027 », « 12 fois ». */
export function fin(carte) {
  if (carte.fin) return `Jusqu'au ${dateFr(carte.fin)}`;
  if (carte.occurrences) return `${carte.occurrences} fois`;
  return "Sans fin";
}

/** Sous-titre sous le tiers : nature et date. */
export function sousTitre(carte) {
  const d = dateFr(carte.date);
  if (carte.genre === "echeance") {
    if (carte.destination) return `Virement récurrent · à partir du ${d}`;
    return carte.centimes < 0 ? `Dépense récurrente · à partir du ${d}` : `Entrée d'argent récurrente · à partir du ${d}`;
  }
  if (carte.genre === "virement") return `Virement · ${d}`;
  return carte.centimes < 0 ? `Dépense · ${d}` : `Entrée d'argent · ${d}`;
}

/** Cases de la carte, dans l'ordre : [libellé, valeur, donnée de l'utilisateur ?]. */
export function champs(carte) {
  const c = [];
  if (!carte.destination) c.push(["Compte", carte.compte, true]);
  if (carte.categorie) c.push(["Catégorie", carte.categorie, true]);
  if (carte.moyen_paiement) c.push(["Paiement", MOYENS[carte.moyen_paiement] ?? carte.moyen_paiement, false]);
  if (carte.numero) c.push([carte.moyen_paiement === "cheque" ? "N° de chèque" : "Référence", carte.numero, true]);
  if (carte.genre === "echeance") {
    c.push(["Fréquence", frequence(carte.frequence), false]);
    c.push(["Fin", fin(carte), false]);
    c.push(["Inscription", carte.mode === "automatique" ? "Automatique le jour venu" : "À valider à chaque fois", false]);
  }
  if (carte.memo && carte.memo !== carte.titre) c.push(["Mémo", carte.memo, true]);
  return c;
}

/** Libellé du bouton qui accepte la proposition. */
export function boutonAppliquer(carte) {
  if (!carte) return "Appliquer";
  if (carte.genre === "echeance") return "Créer l'échéance";
  if (carte.genre === "virement") return "Faire le virement";
  return "Ajouter";
}

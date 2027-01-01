// Réglages d'affichage (onglet Paramètres) : taille du texte, densité, thème, couleur d'accent,
// animations, thème de Noël. Mémorisés sur ce PC (stockage local de la fenêtre), indépendants du fichier
// de comptes, et appliqués dès le démarrage.

import { noelActif } from "./noel.js";
import { versionWeb } from "./web.js";
import { DELAI_VERROUILLAGE } from "./verrouillage.js";

const CLE = "pointo.reglages";

export const TAILLES = [80, 90, 100, 110, 125, 150, 175];
export const THEMES = [
  ["systeme", versionWeb ? "Comme l'appareil" : "Comme Windows"],
  ["clair", "Clair"],
  ["sombre", "Sombre"],
  ["nuit", "Nuit (contraste élevé)"],
];
export const PALETTE = [
  ["#1d3bd1", "Encre (bleu Pointo)"],
  ["#0f766e", "Sarcelle"],
  ["#15803d", "Vert"],
  ["#7c3aed", "Violet"],
  ["#c026d3", "Fuchsia"],
  ["#e11d48", "Framboise"],
  ["#ea580c", "Orange"],
  ["#a16207", "Ocre"],
  ["#334155", "Ardoise"],
];

export const DENSITES = [
  ["compacte", "Compacte", "Plus de lignes à l'écran, marges resserrées."],
  ["confortable", "Confortable", "Plus d'air entre les éléments."],
];

// Modules de l'Accueil, dans l'ordre d'affichage (on peut les masquer et les réordonner).
export const MODULES_ACCUEIL = [
  ["factures", "Factures et dépôts"],
  ["depenses", "Dépenses du mois"],
  ["grosses", "Plus grosses dépenses du mois"],
  ["habitude", "Ce mois-ci et d'habitude"],
  ["prevision", "Prévision de solde"],
  ["budgets", "Budgets"],
  ["objectifs", "Objectifs d'épargne"],
  ["verifier", "Points à vérifier"],
  ["comptes", "Mes comptes"],
];

export const COLONNES = [
  ["debit_credit", "Débit et Crédit", "Deux colonnes, comme sur un relevé bancaire."],
  ["montant", "Montant", "Une seule colonne, signe moins pour les dépenses."],
];

const DEFAUT = {
  taille: 100, theme: "systeme", accent: "#1d3bd1", animations: true, densite: "compacte",
  // Registre : colonnes Débit / Crédit, mémo en seconde ligne, courbe de prévision dépliée.
  colonnes: "debit_credit", memo_seconde_ligne: true, prevision_registre: true,
  // Échéances à venir dépliées ; sur une fenêtre basse, la courbe et les échéances ont leur propre
  // état, repliées d'origine pour laisser la place aux opérations.
  prevues_registre: true, prevision_fenetre_basse: false, prevues_fenetre_basse: false,
  // Accueil : dépenses du mois en anneau ou en barre.
  forme_depenses: "anneau",
  // Barre latérale : « complete » (comptes et soldes) ou « icones » (réduite).
  barre: "complete",
  // Thème de Noël : « auto » (du 1er décembre au 6 janvier), « toujours » ou « jamais ».
  noel: "auto",
  // Rappels d'échéances dans Windows : jours d'avance, heure, tiers et montants affichés.
  rappels: true, rappels_jours: 1, rappels_heure: 9, rappels_details: true,
  accueil: MODULES_ACCUEIL.map(([id]) => ({ id, visible: true })),
  // Langue de l'interface (lib/langues) : null jusqu'au premier lancement, où l'on reprend celle
  // de Windows si Pointo la parle (sinon le français).
  langue: null,
  // Fichier protégé : minutes sans activité avant de redemander le mot de passe (0 = jamais).
  verrouillage: DELAI_VERROUILLAGE,
};

function lire() {
  try {
    const brut = JSON.parse(localStorage.getItem(CLE) ?? "{}");
    const r = { ...DEFAUT, ...brut };
    // Modules de l'Accueil : on garde l'ordre choisi et on ajoute ceux apparus depuis.
    const connus = Array.isArray(r.accueil) ? r.accueil.filter((m) => MODULES_ACCUEIL.some(([id]) => id === m?.id)) : [];
    r.accueil = [...connus, ...DEFAUT.accueil.filter((m) => !connus.some((c) => c.id === m.id))];
    return r;
  } catch {
    return { ...DEFAUT };
  }
}

export const reglages = $state(lire());

/** Couleur de texte lisible sur l'accent (noir ou blanc selon la luminance). */
function texteSur(hex) {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((c) => {
    const v = c / 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.4 ? "#111827" : "#ffffff";
}

/** Applique les réglages au document et les mémorise. */
export function appliquer() {
  const racine = document.documentElement;
  racine.style.fontSize = `${reglages.taille}%`;
  racine.dataset.theme = reglages.theme;
  racine.dataset.animations = reglages.animations ? "oui" : "non";
  racine.dataset.densite = reglages.densite === "confortable" ? "confortable" : "compacte";
  racine.dataset.noel = noelActif(reglages.noel) ? "oui" : "non";
  const accent = /^#[0-9a-fA-F]{6}$/.test(reglages.accent) ? reglages.accent : DEFAUT.accent;
  racine.style.setProperty("--encre", accent);
  racine.style.setProperty("--sur-encre", texteSur(accent));
  try {
    localStorage.setItem(CLE, JSON.stringify(reglages));
  } catch {
    // Stockage indisponible : les réglages valent pour cette session seulement.
  }
}

/**
 * Remet les réglages par défaut : tous, ou seulement ceux de `cles` (bouton « Rétablir » d'une
 * page des Paramètres : les autres réglages, dont les modules de l'Accueil, ne bougent pas).
 */
export function reinitialiser(cles = Object.keys(DEFAUT)) {
  for (const c of cles) if (c in DEFAUT) reglages[c] = structuredClone(DEFAUT[c]);
  appliquer();
}

/** Les réglages de `cles` sont déjà à leur valeur par défaut. */
export function parDefaut(cles) {
  return cles.every((c) => JSON.stringify(reglages[c]) === JSON.stringify(DEFAUT[c]));
}

/** Durée d'animation à utiliser dans les transitions Svelte (0 si désactivées ou en affichage léger). */
export function duree(ms) {
  const reduit = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  const leger = typeof document !== "undefined" && document.documentElement.dataset.leger === "oui";
  return reglages.animations && !reduit && !leger ? ms : 0;
}

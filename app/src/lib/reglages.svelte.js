// Réglages d'affichage (onglet Paramètres) : taille du texte, densité, thème, couleur d'accent,
// animations. Mémorisés sur ce PC (stockage local de la fenêtre), indépendants du fichier
// de comptes, et appliqués dès le démarrage.

const CLE = "pointo.reglages";

export const TAILLES = [80, 90, 100, 110, 125, 150, 175];
export const THEMES = [
  ["systeme", "Comme Windows"],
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

const DEFAUT = { taille: 100, theme: "systeme", accent: "#1d3bd1", animations: true, densite: "compacte" };

function lire() {
  try {
    const brut = JSON.parse(localStorage.getItem(CLE) ?? "{}");
    return { ...DEFAUT, ...brut };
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
  const accent = /^#[0-9a-fA-F]{6}$/.test(reglages.accent) ? reglages.accent : DEFAUT.accent;
  racine.style.setProperty("--encre", accent);
  racine.style.setProperty("--sur-encre", texteSur(accent));
  try {
    localStorage.setItem(CLE, JSON.stringify(reglages));
  } catch {
    // Stockage indisponible : les réglages valent pour cette session seulement.
  }
}

export function reinitialiser() {
  Object.assign(reglages, DEFAUT);
  appliquer();
}

/** Durée d'animation à utiliser dans les transitions Svelte (0 si désactivées). */
export function duree(ms) {
  const reduit = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  return reglages.animations && !reduit ? ms : 0;
}

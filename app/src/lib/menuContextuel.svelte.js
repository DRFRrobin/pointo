// Menu contextuel (clic droit) de Pointo : remplace celui du navigateur (Précédent, Actualiser,
// Enregistrer l'image sous…). Chaque écran ouvre le sien avec ouvrirMenu(e, entrees) sur ses
// lignes ; ailleurs, App.svelte propose un menu général, et les champs de saisie gardent le
// menu Couper / Copier / Coller du système.
import { nettoyerEntrees } from "./menuContextuel.js";

export const menuContextuel = $state({ ouvert: false, x: 0, y: 0, entrees: [], titre: "", retour: null });

// Élément qui porte le menu. Quand une fenêtre modale (<dialog>) est ouverte, tout le reste de
// la page est inerte : l'hôte passe alors dans cette fenêtre le temps du menu, puis revient.
let hote = null;
export function hoteMenu() {
  if (!hote) {
    hote = document.createElement("div");
    hote.className = "hote-menu-contextuel";
    document.body.append(hote);
  }
  return hote;
}
function placerHote() {
  const modales = [...document.querySelectorAll("dialog[open]")].filter((d) => d.matches(":modal"));
  const parent = modales.at(-1) ?? document.body;
  if (hote && hote.parentElement !== parent) parent.append(hote);
}

/**
 * Ouvre le menu à l'endroit du clic droit (ou sous l'élément, depuis la touche Menu ou Maj+F10).
 * Le menu du navigateur est toujours empêché, même si la liste est vide.
 */
export function ouvrirMenu(e, entrees, titre = "") {
  e.preventDefault();
  e.stopPropagation();
  const liste = nettoyerEntrees(entrees);
  if (!liste.length) return fermerMenu();
  let x = e.clientX ?? 0;
  let y = e.clientY ?? 0;
  if (!x && !y && e.target?.getBoundingClientRect) {
    const r = e.target.getBoundingClientRect();
    x = r.left + Math.min(24, r.width / 2);
    y = r.top + Math.min(r.height, 28);
  }
  const actif = document.activeElement;
  placerHote();
  Object.assign(menuContextuel, { ouvert: true, x, y, entrees: liste, titre, retour: actif instanceof HTMLElement ? actif : null });
}

export function fermerMenu(rendreFocus = false) {
  if (!menuContextuel.ouvert) return;
  const retour = menuContextuel.retour;
  menuContextuel.ouvert = false;
  menuContextuel.entrees = [];
  menuContextuel.retour = null;
  if (hote && hote.parentElement !== document.body) document.body.append(hote);
  if (rendreFocus && retour?.isConnected) retour.focus({ preventScroll: true });
}

/** Texte sélectionné dans la page (hors champs), pour proposer « Copier ». */
export function texteSelectionne() {
  return window.getSelection?.()?.toString().trim() ?? "";
}

/** Copie un texte dans le presse-papiers ; renvoie vrai si cela a marché. */
export async function copierTexte(texte) {
  try {
    await navigator.clipboard.writeText(texte);
    return true;
  } catch {
    return false;
  }
}

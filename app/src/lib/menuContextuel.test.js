import { test } from "node:test";
import assert from "node:assert/strict";
import { nettoyerEntrees, champEditable, placerMenu, entreeSuivante, SEPARATEUR } from "./menuContextuel.js";

const a = { libelle: "Modifier" };
const b = { libelle: "Supprimer" };
const c = { libelle: "Pointer", desactive: true };

test("menu : entrées vides et séparateurs en trop retirés", () => {
  assert.deepEqual(nettoyerEntrees(["-", false, a, "-", "-", null, b, "-", undefined]), [a, SEPARATEUR, b]);
  assert.deepEqual(nettoyerEntrees([false, "-", null]), []);
  assert.deepEqual(nettoyerEntrees(undefined), []);
});

test("menu : reste dans la fenêtre", () => {
  // Place libre : à droite et sous le pointeur.
  assert.deepEqual(placerMenu(100, 100, 200, 150, 1200, 800), { gauche: 100, haut: 100 });
  // Trop près du bord droit et du bas : à gauche et au-dessus du pointeur.
  assert.deepEqual(placerMenu(1100, 750, 200, 150, 1200, 800), { gauche: 900, haut: 600 });
  // Menu plus haut que la fenêtre : collé en haut, avec la marge.
  assert.deepEqual(placerMenu(10, 10, 200, 900, 1200, 800), { gauche: 10, haut: 4 });
});

test("menu : le clavier saute les séparateurs et les entrées grisées", () => {
  const l = [a, SEPARATEUR, c, b];
  assert.equal(entreeSuivante(l, -1, 1), 0);
  assert.equal(entreeSuivante(l, 0, 1), 3);
  assert.equal(entreeSuivante(l, 3, 1), 0); // reboucle
  assert.equal(entreeSuivante(l, 0, -1), 3);
  assert.equal(entreeSuivante([SEPARATEUR, c], -1, 1), -1);
});

test("menu : les champs de saisie gardent Couper / Copier / Coller", () => {
  const el = (tagName, type = null, extra = {}) => ({ nodeType: 1, tagName, getAttribute: () => type, ...extra });
  assert.equal(champEditable(el("INPUT")), true);
  assert.equal(champEditable(el("INPUT", "search")), true);
  assert.equal(champEditable(el("INPUT", "checkbox")), false);
  assert.equal(champEditable(el("TEXTAREA")), true);
  assert.equal(champEditable(el("SELECT")), false);
  assert.equal(champEditable(el("DIV", null, { isContentEditable: true })), true);
  assert.equal(champEditable(el("IMG")), false);
  assert.equal(champEditable(null), false);
});

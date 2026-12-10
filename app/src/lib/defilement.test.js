import { test } from "node:test";
import assert from "node:assert/strict";
import { defilementPourTouche } from "./defilement.js";

test("pages, début et fin", () => {
  assert.deepEqual(defilementPourTouche("PageDown", { hauteur: 800 }), { par: 700 });
  assert.deepEqual(defilementPourTouche("PageUp", { hauteur: 800 }), { par: -700 });
  assert.deepEqual(defilementPourTouche("Home"), { vers: 0 });
  assert.deepEqual(defilementPourTouche("End"), { vers: Infinity });
});

test("Espace et flèches, sauf sur un bouton de la barre", () => {
  assert.deepEqual(defilementPourTouche(" ", { hauteur: 800 }), { par: 700 });
  assert.deepEqual(defilementPourTouche(" ", { hauteur: 800, shift: true }), { par: -700 });
  assert.deepEqual(defilementPourTouche("ArrowDown"), { par: 40 });
  assert.equal(defilementPourTouche(" ", { bouton: true }), null);
  assert.equal(defilementPourTouche("ArrowUp", { bouton: true }), null);
  // Page suivante reste utile depuis un bouton de la barre.
  assert.deepEqual(defilementPourTouche("PageDown", { hauteur: 800, bouton: true }), { par: 700 });
});

test("autres touches ignorées, page minuscule bornée", () => {
  assert.equal(defilementPourTouche("a"), null);
  assert.deepEqual(defilementPourTouche("PageDown", { hauteur: 10 }), { par: 40 });
});

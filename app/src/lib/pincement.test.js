import { test } from "node:test";
import assert from "node:assert/strict";
import { facteurMolette, brancherPincement, regrouperZoom } from "./pincement.js";

test("molette de souris : un cran ; pavé tactile : zoom progressif", () => {
  assert.equal(facteurMolette({ deltaY: -100, deltaMode: 0 }, 1.25), 1.25);
  assert.equal(facteurMolette({ deltaY: 100, deltaMode: 0 }, 1.25), 1 / 1.25);
  assert.equal(facteurMolette({ deltaY: -3, deltaMode: 1 }, 1.25), 1.25);
  const doux = facteurMolette({ deltaY: -4, deltaMode: 0 }, 1.25);
  assert.ok(doux > 1 && doux < 1.1, String(doux));
  assert.ok(facteurMolette({ deltaY: 6, deltaMode: 0 }, 1.25) < 1);
  assert.equal(facteurMolette({ deltaY: 0, deltaMode: 0 }, 1.25), 1);
});

function faux() {
  const ecouteurs = {};
  return {
    addEventListener: (t, f) => (ecouteurs[t] = f),
    removeEventListener: (t) => delete ecouteurs[t],
    emettre: (t, points) => {
      let empeche = false;
      ecouteurs[t]?.({ touches: points.map(([clientX, clientY]) => ({ clientX, clientY })), preventDefault: () => (empeche = true) });
      return empeche;
    },
    ecouteurs,
  };
}

test("pincement à deux doigts : facteur et milieu des doigts, sans faire défiler", () => {
  const el = faux();
  const zooms = [];
  let debuts = 0;
  const debrancher = brancherPincement(el, { zoom: (f, x, y) => zooms.push([f, x, y]), debut: () => debuts++ });
  el.emettre("touchstart", [[100, 100]]);
  assert.equal(el.emettre("touchmove", [[120, 100]]), false); // un doigt : la page défile
  el.emettre("touchstart", [[100, 100], [200, 100]]);
  assert.equal(debuts, 1);
  assert.equal(el.emettre("touchmove", [[50, 100], [250, 100]]), true);
  assert.deepEqual(zooms, [[2, 150, 100]]);
  el.emettre("touchmove", [[100, 100], [200, 100]]);
  assert.equal(zooms[1][0], 0.5);
  el.emettre("touchend", [[100, 100]]);
  el.emettre("touchmove", [[100, 100], [300, 100]]);
  assert.equal(zooms.length, 2);
  debrancher();
  assert.deepEqual(Object.keys(el.ecouteurs), []);
});

test("les petits zooms d'un geste sont regroupés", async () => {
  const appliques = [];
  const zoom = regrouperZoom((f) => appliques.push(f), 10);
  zoom(1.1);
  zoom(1.1);
  zoom(1 / 1.1);
  await new Promise((r) => setTimeout(r, 30));
  assert.equal(appliques.length, 1);
  assert.ok(Math.abs(appliques[0] - 1.1) < 1e-9);
});

test("regroupement : le zoom garde le dernier point reçu (curseur)", async () => {
  const appliques = [];
  const zoom = regrouperZoom((...a) => appliques.push(a), 10);
  zoom(1.1, 10, 20);
  zoom(1.1, 30, 40);
  await new Promise((r) => setTimeout(r, 30));
  assert.equal(appliques.length, 1);
  assert.ok(Math.abs(appliques[0][0] - 1.21) < 1e-9);
  assert.deepEqual(appliques[0].slice(1), [30, 40]);
});

test("pincement du pavé tactile (Ctrl+molette à petits pas) : zoom continu proportionnel à deltaY", () => {
  // Chromium envoie deltaY = -100 × ln(échelle) : le facteur rendu suit exactement le geste.
  for (const echelle of [1.02, 1.05, 0.97]) {
    const f = facteurMolette({ deltaY: -100 * Math.log(echelle), deltaMode: 0, ctrlKey: true }, 1.2);
    assert.ok(Math.abs(f - echelle) < 1e-9, `${f} ≠ ${echelle}`);
  }
});

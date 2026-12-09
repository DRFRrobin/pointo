import { test } from "node:test";
import assert from "node:assert/strict";
import { brancherGardeZoomPage, estToucheZoomPage } from "./zoomPage.js";

function fausseFenetre() {
  const ecouteurs = {};
  const options = {};
  return {
    addEventListener: (t, f, o) => ((ecouteurs[t] = f), (options[t] = o)),
    removeEventListener: (t) => delete ecouteurs[t],
    emettre(t, e) {
      let empeche = false;
      ecouteurs[t]?.({ ...e, preventDefault: () => (empeche = true) });
      return empeche;
    },
    ecouteurs,
    options,
  };
}

test("pincement du pavé tactile (Ctrl+molette) : pas de zoom de la page entière", () => {
  const w = fausseFenetre();
  const debrancher = brancherGardeZoomPage(w);
  assert.equal(w.options.wheel?.passive, false);
  assert.equal(w.emettre("wheel", { ctrlKey: true, deltaY: -3 }), true);
  // Molette seule : la page défile normalement.
  assert.equal(w.emettre("wheel", { ctrlKey: false, deltaY: 100 }), false);
  debrancher();
  assert.deepEqual(Object.keys(w.ecouteurs), []);
});

test("Ctrl++, Ctrl+−, Ctrl+0 : pas de zoom de la page ; les autres raccourcis passent", () => {
  for (const key of ["+", "=", "-", "0", "Add", "Subtract"]) {
    assert.equal(estToucheZoomPage({ ctrlKey: true, key }), true, key);
  }
  assert.equal(estToucheZoomPage({ ctrlKey: false, key: "+" }), false);
  assert.equal(estToucheZoomPage({ ctrlKey: true, key: "s" }), false);
  assert.equal(estToucheZoomPage({ ctrlKey: true, altKey: true, key: "0" }), false);
  const w = fausseFenetre();
  brancherGardeZoomPage(w);
  assert.equal(w.emettre("keydown", { ctrlKey: true, key: "-" }), true);
  assert.equal(w.emettre("keydown", { ctrlKey: true, key: "z" }), false);
});

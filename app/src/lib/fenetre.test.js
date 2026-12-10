import { test } from "node:test";
import assert from "node:assert/strict";
import { LIBELLES_FENETRE, libellesFenetre } from "./fenetre.js";
import { LANGUES } from "./langues/index.js";

test("chaque langue de l'interface a tous les libellés de la fenêtre", () => {
  const cles = Object.keys(LIBELLES_FENETRE.fr);
  for (const { code } of LANGUES) {
    const l = LIBELLES_FENETRE[code];
    assert.ok(l, `langue ${code}`);
    for (const c of cles) assert.ok(l[c], `${code}.${c}`);
  }
});

test("langue inconnue : français", () => {
  assert.equal(libellesFenetre("xx").agrandir, "Agrandir");
  assert.equal(libellesFenetre("en").reduire, "Minimize");
});

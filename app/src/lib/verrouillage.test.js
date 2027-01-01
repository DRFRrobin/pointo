import { test } from "node:test";
import assert from "node:assert/strict";
import { suiviInactivite, delaiValide, DELAI_VERROUILLAGE } from "./verrouillage.js";

const MIN = 60_000;

test("le délai s'écoule sans activité, et chaque geste le fait repartir", () => {
  let h = 0;
  const s = suiviInactivite(() => 5, () => h);
  h = 4 * MIN;
  assert.equal(s.ecoule(), false);
  assert.equal(s.activite(), true);
  h = 8 * MIN;
  assert.equal(s.ecoule(), false);
  h = 9 * MIN;
  assert.equal(s.ecoule(), true);
});

test("le premier geste après la veille du PC ne prolonge pas un délai dépassé", () => {
  let h = 0;
  const s = suiviInactivite(() => 5, () => h);
  h = 60 * MIN;
  assert.equal(s.activite(), false);
  assert.equal(s.ecoule(), true);
  s.repartir();
  assert.equal(s.ecoule(), false);
});

test("« Jamais » ne verrouille pas, et un réglage abîmé revient au délai par défaut", () => {
  let h = 0;
  const s = suiviInactivite(() => 0, () => h);
  h = 1000 * MIN;
  assert.equal(s.ecoule(), false);
  assert.equal(delaiValide("x"), DELAI_VERROUILLAGE);
  assert.equal(delaiValide(-3), DELAI_VERROUILLAGE);
});

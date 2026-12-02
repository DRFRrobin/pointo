import { test } from "node:test";
import assert from "node:assert/strict";
import { periodeDeNoel, noelActif, MODES_NOEL } from "./noel.js";

const le = (a, m, j) => new Date(a, m - 1, j, 12);

test("période des fêtes : du 1er décembre au 6 janvier", () => {
  assert.equal(periodeDeNoel(le(2026, 11, 30)), false);
  assert.equal(periodeDeNoel(le(2026, 12, 1)), true);
  assert.equal(periodeDeNoel(le(2026, 12, 25)), true);
  assert.equal(periodeDeNoel(le(2026, 12, 31)), true);
  assert.equal(periodeDeNoel(le(2027, 1, 6)), true);
  assert.equal(periodeDeNoel(le(2027, 1, 7)), false);
  assert.equal(periodeDeNoel(le(2027, 7, 14)), false);
});

test("réglage : automatique suit la date, toujours et jamais l'emportent", () => {
  assert.equal(noelActif("auto", le(2026, 12, 2)), true);
  assert.equal(noelActif("auto", le(2026, 6, 2)), false);
  assert.equal(noelActif("toujours", le(2026, 6, 2)), true);
  assert.equal(noelActif("jamais", le(2026, 12, 24)), false);
  // Valeur inconnue (ancien fichier de réglages) : comme « automatique ».
  assert.equal(noelActif(undefined, le(2026, 12, 24)), true);
  assert.equal(noelActif("bizarre", le(2026, 3, 1)), false);
});

test("trois choix proposés dans les Paramètres", () => {
  assert.deepEqual(MODES_NOEL.map(([code]) => code), ["auto", "toujours", "jamais"]);
});

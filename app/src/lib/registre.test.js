import { test } from "node:test";
import assert from "node:assert/strict";
import { indexPourDate, totalSelection, dansChamp } from "./registre.js";

const L = [
  { id: 1, date: "2026-11-02", centimes: -1250 },
  { id: 2, date: "2026-11-10", centimes: 300000 },
  { id: 3, date: "2026-11-10", centimes: -4599 },
  { id: 4, date: "2026-11-25", centimes: -800 },
];

test("aller à une date : première ligne du jour en ordre croissant", () => {
  assert.equal(indexPourDate(L, "2026-11-10"), 1);
  assert.equal(indexPourDate(L, "2026-11-05"), 1); // jour sans opération : la suivante
  assert.equal(indexPourDate(L, "2026-10-01"), 0);
  assert.equal(indexPourDate(L, "2026-12-31"), 3); // après la fin : la dernière
});

test("aller à une date : ordre décroissant", () => {
  const d = [...L].reverse();
  assert.equal(indexPourDate(d, "2026-11-10", "date", true), 1);
  assert.equal(indexPourDate(d, "2026-11-20", "date", true), 1); // le 10, juste avant
  assert.equal(indexPourDate(d, "2026-12-31", "date", true), 0);
  assert.equal(indexPourDate(d, "2026-10-01", "date", true), 3);
});

test("aller à une date : autre tri, la ligne la plus proche", () => {
  const t = [L[3], L[0], L[2], L[1]];
  assert.equal(indexPourDate(t, "2026-11-24", "montant"), 0);
  assert.equal(indexPourDate(t, "2026-11-01", "tiers"), 1);
  assert.equal(indexPourDate(t, "2026-11-11", "tiers"), 2);
});

test("aller à une date : liste vide ou date absente", () => {
  assert.equal(indexPourDate([], "2026-11-10"), -1);
  assert.equal(indexPourDate(L, ""), -1);
  assert.equal(indexPourDate(L, null), -1);
});

test("total de la sélection", () => {
  assert.deepEqual(totalSelection(L, new Set([1, 3])), { n: 2, centimes: -5849 });
  assert.deepEqual(totalSelection(L, new Set([1, 2, 3, 4])), { n: 4, centimes: 293351 });
  assert.deepEqual(totalSelection(L, new Set([99])), { n: 0, centimes: 0 });
});

test("raccourcis ignorés dans les champs", () => {
  assert.equal(dansChamp({ tagName: "INPUT" }), true);
  assert.equal(dansChamp({ tagName: "SELECT" }), true);
  assert.equal(dansChamp({ tagName: "DIV", isContentEditable: true }), true);
  assert.equal(dansChamp({ tagName: "TBODY" }), false);
  assert.equal(dansChamp(null), false);
});

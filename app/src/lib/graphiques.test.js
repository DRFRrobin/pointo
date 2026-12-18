import { test } from "node:test";
import assert from "node:assert/strict";
import { regrouper, parRacine, ecart, graduations, couleur } from "./graphiques.js";

const l = (libelle, centimes) => ({ libelle, centimes });

test("les parts de 20 % ou plus sont nommées, le reste devient « Autres »", () => {
  const { total, parts } = regrouper([l("A", -500), l("B", -250), l("C", -100), l("D", -100), l("E", -50)]);
  assert.equal(total, 1000);
  assert.deepEqual(parts.map((p) => [p.libelle, p.rang]), [["A", 0], ["B", 1], ["Autres (3)", null]]);
  assert.equal(parts[2].centimes, -250);
  assert.deepEqual(parts[2].detail, ["C", "D", "E"]);
  assert.equal(parts.reduce((s, p) => s + p.part, 0), 1);
});

test("une seule petite part restante garde son nom", () => {
  const { parts } = regrouper([l("A", -700), l("B", -300)], 0.5);
  assert.deepEqual(parts.map((p) => p.libelle), ["A", "B"]);
});

test("sans part au-dessus du seuil, les deux plus grosses sont nommées", () => {
  const { parts } = regrouper([l("A", -10), l("B", -9), l("C", -8), l("D", -7), l("E", -6), l("F", -5)]);
  assert.deepEqual(parts.map((p) => p.libelle), ["A", "B", "Autres (4)"]);
  assert.deepEqual(regrouper([]), { total: 0, parts: [] });
});

test("regroupement par catégorie principale", () => {
  const r = parRacine([l("Alimentation : Supermarché", -300), { ...l("Alimentation : Restaurant", -200), moyenne: -150 }, l("Loisirs", -400)]);
  assert.deepEqual(r.map((p) => [p.libelle, p.centimes, p.moyenne]), [["Alimentation", -500, -150], ["Loisirs", -400, 0]]);
});

test("écart, graduations et couleurs", () => {
  assert.equal(ecart(-110, -100), 10);
  assert.equal(ecart(-50, 0), null);
  assert.deepEqual(graduations(1450), [500, 1000]);
  assert.deepEqual(graduations(300000), [100000, 200000, 300000]);
  assert.equal(couleur(0), "var(--serie-1)");
  assert.equal(couleur(null), "var(--serie-autres)");
});

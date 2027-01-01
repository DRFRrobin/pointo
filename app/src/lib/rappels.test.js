import { test } from "node:test";
import assert from "node:assert/strict";
import { AVANCES, composerRappels } from "./rappels.js";

const o = (date, libelle, montant = "-10,00") => ({ date, libelle, montant, devise: "EUR", compte: "Courant" });

test("un rappel par jour, avec tiers et montants", () => {
  const r = composerRappels([o("2027-01-05", "EDF", "-68,00"), o("2027-01-07", ""), o("2027-01-05", "Loyer")], { jours: 1, details: true });
  assert.deepEqual(r, [
    { date: "2027-01-05", titre: "2 échéances demain", corps: "EDF : -68,00 €\nLoyer : -10,00 €" },
    { date: "2027-01-07", titre: "Échéance demain", corps: "Courant : -10,00 €" },
  ]);
});

test("au-delà de trois échéances, le reste est compté", () => {
  const r = composerRappels(["a", "b", "c", "d", "e"].map((l) => o("2027-01-05", l)), { jours: 3, details: true });
  assert.equal(r[0].titre, "5 échéances le 05/01/2027");
  assert.equal(r[0].corps.split("\n").at(-1), "et 2 de plus");
});

test("sans détail, rien du fichier n'apparaît", () => {
  const [r] = composerRappels([o("2027-01-05", "EDF")], { jours: 0, details: false });
  assert.deepEqual(r, { date: "2027-01-05", titre: "Échéance aujourd'hui", corps: "Ouvrez Pointo pour voir le détail." });
});

test("le titre est traduit, pas les données", () => {
  const t = (x) => ({ "Échéance le {0}": "Due on {0}" })[x] ?? x;
  const [r] = composerRappels([o("2027-01-05", "Échéance")], { jours: 7, details: true, t });
  assert.equal(r.titre, "Due on 05/01/2027");
  assert.ok(r.corps.startsWith("Échéance : "));
  assert.ok(AVANCES.some(([j]) => j === 7));
});

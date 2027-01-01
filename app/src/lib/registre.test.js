import { test } from "node:test";
import assert from "node:assert/strict";
import { fenetreBasse, indexPourDate, totalSelection, dansChamp, resumeSuppression } from "./registre.js";

const L = [
  { id: 1, date: "2026-11-02", centimes: -1250 },
  { id: 2, date: "2026-11-10", centimes: 300000 },
  { id: 3, date: "2026-11-10", centimes: -4599 },
  { id: 4, date: "2026-11-25", centimes: -800 },
];

test("fenêtre basse : 1280 × 800 oui, plein écran 1080 non, selon la taille du texte", () => {
  assert.equal(fenetreBasse(800), true);
  assert.equal(fenetreBasse(1030), false);
  assert.equal(fenetreBasse(1030, 125), true);
  assert.equal(fenetreBasse(800, 80), false);
  assert.equal(fenetreBasse(0), false); // pas encore mesurée
});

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

import { fenetrePour, lignesLarges, largeurParCaracteres, texteTiers, AVANT_FENETRE, MARGE_FENETRE } from "./registre.js";

test("fenêtre : autour de l'écran, bornée à la liste", () => {
  assert.deepEqual(fenetrePour(0, 0, 20), [0, 0]);
  assert.deepEqual(fenetrePour(10_000, 0, 20), [0, 20 + 2 * AVANT_FENETRE]);
  assert.deepEqual(fenetrePour(10_000, 5_000, 20), [5_000 - AVANT_FENETRE, 5_020 + AVANT_FENETRE]);
  assert.deepEqual(fenetrePour(10_000, 9_999, 20), [10_000 - 20 - 2 * AVANT_FENETRE, 10_000]);
  assert.deepEqual(fenetrePour(100, 50, 20), [0, 100]);
});

test("fenêtre : gardée tant que l'écran reste loin de ses bords", () => {
  const f = fenetrePour(10_000, 5_000, 20);
  assert.equal(fenetrePour(10_000, 5_000 + 10, 20, f), f);
  assert.notEqual(fenetrePour(10_000, f[1] - 20 - MARGE_FENETRE + 1, 20, f), f);
  assert.notEqual(fenetrePour(10_000, f[0] + MARGE_FENETRE - 1, 20, f), f);
  const fin = fenetrePour(10_000, 9_990, 20);
  assert.equal(fenetrePour(10_000, 9_980, 20, fin), fin); // au bord de la liste : pas de marge exigée
});

test("lignes larges : les textes les plus longs de chaque colonne", () => {
  const l = Array.from({ length: 500 }, (_, i) => ({ id: i, tiers: "Tiers", memo: "", categorie: "Cat", montant: "-1,00", solde: "10,00" }));
  l[42].tiers = "Un tiers au nom vraiment très long";
  l[300].memo = "Mémo-sans-espace-très-long";
  l[7].solde = "-1 234 567,89";
  const ids = lignesLarges(l, undefined, 1).map((x) => x.id);
  for (const id of [42, 300, 7]) assert.ok(ids.includes(id), `ligne ${id} gardée`);
  assert.ok(ids.length <= 10);
});

test("largeur par caractères : chaque caractère mesuré une fois", () => {
  const vus = [];
  const largeur = largeurParCaracteres((c) => (vus.push(c), c === "W" ? 3 : 1));
  assert.equal(largeur("WaW"), 7);
  assert.equal(largeur("aaW"), 5);
  assert.deepEqual(vus, ["W", "a"]);
  const l = [{ id: 1, date: "2026-11-11" }, { id: 2, date: "2026-08-08" }];
  const large = largeurParCaracteres((c) => (c === "8" ? 2 : 1));
  assert.deepEqual(lignesLarges(l, large, 1).map((x) => x.id).includes(2), true);
});

test("resumeSuppression : total et rapprochées des lignes à supprimer", () => {
  const r = resumeSuppression([
    { id: 1, centimes: -2559, etat: "rapproche" },
    { id: 2, centimes: -7504, etat: "pointe" },
    { id: 3, centimes: 20000, etat: "non_pointe" },
  ]);
  assert.deepEqual(r, { ids: [1, 2, 3], centimes: 9937, rapprochees: 1 });
  assert.deepEqual(resumeSuppression([]), { ids: [], centimes: 0, rapprochees: 0 });
});

test("un virement montre son compte source et son compte destination", () => {
  assert.equal(texteTiers({ tiers: "", virement: true, virement_de: "Courant", virement_vers: "Livret A" }), "Courant → Livret A");
  assert.equal(texteTiers({ tiers: "Banque", virement: true, virement_de: "Courant", virement_vers: "Livret A" }), "Courant → Livret A · Banque");
  assert.equal(texteTiers({ tiers: "Élise", externe: true, virement_de: "Courant", virement_vers: "Élise" }), "Courant → Élise");
  assert.equal(texteTiers({ tiers: "EDF" }), "EDF");
  assert.equal(texteTiers({}), "");
  // La largeur de la colonne tient compte du trajet du virement.
  const l = [{ id: 1, tiers: "EDF" }, { id: 2, tiers: "", virement: true, virement_de: "Compte courant joint", virement_vers: "Livret A" }];
  assert.ok(lignesLarges(l, undefined, 1).map((x) => x.id).includes(2));
});

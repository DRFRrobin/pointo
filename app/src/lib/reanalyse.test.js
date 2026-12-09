import { test } from "node:test";
import assert from "node:assert/strict";
import { differences, moyenLu } from "./reanalyse.js";

const op = { date: "2026-11-24", tiers: "Carrefour Market", montant: "-42,10", moyen_paiement: "carte" };

test("la relecture propose les champs qui changent, le montant garde son sens", () => {
  const d = differences(op, { date: "2026-11-28", commercant: "carrefour market", total_centimes: 4217, moyen_paiement: "CB" });
  assert.deepEqual(d.map((x) => x.champ), ["date", "montant"]);
  assert.equal(d[0].apres, "28/11/2026");
  assert.equal(d[1].valeur, "-42,17");
  assert.equal(d[1].avant, "42,10");
});

test("une recette reste une recette, un champ illisible n'est pas proposé", () => {
  const d = differences({ ...op, montant: "120,00" }, { date: null, commercant: null, total_centimes: 15000, moyen_paiement: null });
  assert.deepEqual(d, [{ champ: "montant", libelle: "Montant", avant: "120,00", apres: "150,00", valeur: "150,00" }]);
});

test("rien à changer : aucune proposition", () => {
  assert.deepEqual(differences(op, { date: "2026-11-24", commercant: "Carrefour Market", total_centimes: 4210, moyen_paiement: "Carte bancaire" }), []);
});

test("moyen de paiement imprimé", () => {
  assert.equal(moyenLu("CB SANS CONTACT"), "carte");
  assert.equal(moyenLu("Espèces"), "especes");
  assert.equal(moyenLu(null), null);
});

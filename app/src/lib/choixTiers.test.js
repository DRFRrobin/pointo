import { test } from "node:test";
import assert from "node:assert/strict";
import { cleTiers, optionsTiers, tiersCorrespondant } from "./choixTiers.js";

const tiers = [
  { nom: "Société Générale", usages: 8, pointees: 6, variantes: ["SOCIETE GENERALE", "Societe generale"] },
  { nom: "EDF", usages: 3, pointees: 2, variantes: ["E.D.F."] },
  { nom: "Amazon", usages: 9, pointees: 0, variantes: [] },
  { nom: "Carrefour Market", usages: 1, pointees: 0, variantes: [] },
  { nom: "Boulangerie Petit", usages: 0, pointees: 0, variantes: [] },
];
const noms = (o) => o.map((t) => (t.nouveau ? `+${t.nom}` : t.nom));

test("la clé ignore accents, casse, espaces et ponctuation", () => {
  assert.equal(cleTiers("Société  Générale."), cleTiers("SOCIETE GENERALE"));
  assert.equal(cleTiers("E.D.F."), "edf");
  assert.notEqual(cleTiers("Carrefour"), cleTiers("Carrefour Market"));
});

test("sans saisie : les plus utilisés du compte, puis les autres comptes", () => {
  const o = optionsTiers(tiers, "", false);
  assert.deepEqual(noms(o), ["Société Générale", "EDF", "Amazon", "Carrefour Market", "Boulangerie Petit"]);
  assert.equal(o[0].groupe, "Les plus utilisés sur ce compte");
  assert.equal(o[4].groupe, "Autres comptes");
});

test("la saisie sans accent trouve le tiers accentué, une seule fois", () => {
  assert.deepEqual(noms(optionsTiers(tiers, "societe", true)), ["Société Générale", "+societe"]);
  assert.deepEqual(noms(optionsTiers(tiers, "SOCIETE GENERALE", true)), ["Société Générale"]);
});

test("un mot qui commence par la saisie passe devant une simple inclusion", () => {
  const t = [{ nom: "Le Marché", usages: 5, pointees: 5 }, { nom: "Marché bio", usages: 1, pointees: 0 }];
  assert.deepEqual(noms(optionsTiers(t, "mar", true)), ["Le Marché", "Marché bio", "+mar"]);
  assert.deepEqual(noms(optionsTiers(t, "arch", true)), ["Le Marché", "Marché bio", "+arch"]);
});

test("un nouveau nom est proposé tel quel en dernier", () => {
  assert.deepEqual(noms(optionsTiers(tiers, "Garage Dupont", true)), ["+Garage Dupont"]);
});

test("tiers correspondant : variante, accents et ponctuation près", () => {
  assert.equal(tiersCorrespondant(tiers, "edf")?.nom, "EDF");
  assert.equal(tiersCorrespondant(tiers, "E.D.F")?.nom, "EDF");
  assert.equal(tiersCorrespondant(tiers, "societe  generale")?.nom, "Société Générale");
  assert.equal(tiersCorrespondant(tiers, "Carrefour"), null);
});

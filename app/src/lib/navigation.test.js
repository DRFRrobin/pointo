import { test } from "node:test";
import assert from "node:assert/strict";
import { suiteCompteActif } from "./navigation.js";

const comptes = [{ id: 1 }, { id: 2 }];

test("un clic sur un autre compte de la barre latérale bascule le registre déjà ouvert", () => {
  assert.equal(suiteCompteActif(2, 1, comptes), "basculer");
});

test("le compte déjà affiché ne recharge rien", () => {
  assert.equal(suiteCompteActif(1, 1, comptes), "rien");
  assert.equal(suiteCompteActif(null, 1, comptes), "rien");
});

test("un compte absent de la liste chargée (nouveau, rouvert) relit les comptes", () => {
  assert.equal(suiteCompteActif(3, 1, comptes), "recharger");
});

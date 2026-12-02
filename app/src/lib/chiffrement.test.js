import { test } from "node:test";
import assert from "node:assert/strict";
import { verifierSaisie, erreurProtege, methode } from "./chiffrement.js";

test("saisie selon la méthode", () => {
  assert.equal(verifierSaisie(null, {}), "");
  assert.match(verifierSaisie("mot_de_passe", { mot_de_passe: "abc" }), /au moins 6/);
  assert.match(verifierSaisie("mot_de_passe", { mot_de_passe: "abcdef" }, "abcdeg"), /pas identiques/);
  assert.equal(verifierSaisie("mot_de_passe", { mot_de_passe: "abcdef" }, "abcdef"), "");
  assert.match(verifierSaisie("fichier_cle", { mot_de_passe: "" }), /fichier-clé/);
  assert.equal(verifierSaisie("fichier_cle", { fichier_cle: "E:\\pointo.cle" }), "");
  assert.match(verifierSaisie("mot_de_passe_et_fichier_cle", { mot_de_passe: "abcdef" }), /fichier-clé/);
  assert.equal(methode("inconnue").code, null);
});

test("erreurs d'un fichier protégé", () => {
  assert.ok(erreurProtege("Ce fichier est protégé par un mot de passe : saisissez-le."));
  assert.ok(erreurProtege("Mot de passe incorrect (ou mauvais fichier-clé)."));
  assert.ok(!erreurProtege("Fichier introuvable"));
});

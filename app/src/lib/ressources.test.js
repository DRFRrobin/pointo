import { test } from "node:test";
import assert from "node:assert/strict";
import { CHOIX_RESSOURCES, resumeMachine, profilEnVigueur, appliquerAffichageLeger } from "./ressources.js";

test("quatre choix, Automatique en premier", () => {
  assert.deepEqual(CHOIX_RESSOURCES.map(([id]) => id), ["automatique", "econome", "equilibre", "confortable"]);
});

test("résumé de la machine", () => {
  const vue = { machine: { ram_totale_mo: 32 * 1024, ram_libre_mo: 19 * 1024 + 300, coeurs: 12 } };
  assert.equal(resumeMachine(vue), "32 Go de mémoire, dont 19 Go libres · 12 cœurs");
  assert.equal(resumeMachine({ machine: { ram_totale_mo: 7900, ram_libre_mo: 2048, coeurs: 1 } }), "7,7 Go de mémoire, dont 2 Go libres · 1 cœur");
  assert.equal(resumeMachine({ machine: null }), null);
});

test("profil en vigueur, choisi, forcé ou en pénurie", () => {
  assert.equal(profilEnVigueur({ choix: "automatique", profil: "confortable", auto: "confortable" }), "Confortable, choisi d'après ce PC.");
  assert.match(profilEnVigueur({ choix: "econome", profil: "econome", auto: "confortable" }), /Automatique choisirait : Confortable/);
  assert.match(profilEnVigueur({ choix: "automatique", profil: "econome", auto: "confortable", penurie: true }), /mémoire libre du PC est rare/);
});

test("affichage léger posé sur la racine", () => {
  const racine = { dataset: {} };
  appliquerAffichageLeger({ affichage_leger: true }, racine);
  assert.equal(racine.dataset.leger, "oui");
  appliquerAffichageLeger({ affichage_leger: false }, racine);
  assert.equal(racine.dataset.leger, "non");
});

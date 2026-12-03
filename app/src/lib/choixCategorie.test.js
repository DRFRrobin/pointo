import { test } from "node:test";
import assert from "node:assert/strict";
import { indiceApresTab } from "./choixCategorie.js";

const liste = { ouvert: true, parcours: true, n: 5 };

test("Tab descend d'une catégorie, Maj+Tab remonte", () => {
  assert.equal(indiceApresTab({ ...liste, actif: 1, arriere: false }), 2);
  assert.equal(indiceApresTab({ ...liste, actif: 2, arriere: true }), 1);
});

test("Tab boucle en bas comme en haut, comme les flèches", () => {
  assert.equal(indiceApresTab({ ...liste, actif: 4, arriere: false }), 0);
  assert.equal(indiceApresTab({ ...liste, actif: 0, arriere: true }), 4);
});

test("Tab passe au champ suivant quand la liste est fermée ou vide", () => {
  assert.equal(indiceApresTab({ ...liste, ouvert: false, actif: 0, arriere: false }), null);
  assert.equal(indiceApresTab({ ...liste, n: 0, actif: 0, arriere: false }), null);
});

test("liste ouverte par le seul passage au clavier : Tab traverse le formulaire", () => {
  assert.equal(indiceApresTab({ ...liste, parcours: false, actif: 0, arriere: false }), null);
  assert.equal(indiceApresTab({ ...liste, parcours: false, actif: 0, arriere: true }), null);
});

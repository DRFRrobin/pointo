import { test } from "node:test";
import assert from "node:assert/strict";
import { lignesPour } from "./maconnerie.js";

test("une carte occupe toute sa hauteur plus l'espace, arrondi à la ligne de grille", () => {
  assert.equal(lignesPour(100, 12), 28);
  assert.equal(lignesPour(101, 12), 29);
  assert.equal(lignesPour(0, 0), 1);
});

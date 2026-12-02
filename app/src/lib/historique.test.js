// Tests de l'historique de navigation (Précédent / Suivant).
import { test } from "node:test";
import assert from "node:assert/strict";
import { nouvelHistorique, visiter, reculer, avancer, courante, peutReculer, peutAvancer, remplacer, TAILLE_MAX } from "./historique.js";

test("précédent puis suivant, comme un navigateur", () => {
  let h = nouvelHistorique({ onglet: "accueil", compte: null });
  h = visiter(h, { onglet: "registre", compte: 1 });
  h = visiter(h, { onglet: "registre", compte: 1 }); // même écran : rien de plus
  h = visiter(h, { onglet: "rapports", compte: 1, params: { rapport: "tiers" } });
  assert.equal(h.pile.length, 3);
  h = reculer(h);
  assert.deepEqual(courante(h), { onglet: "registre", compte: 1 });
  assert.ok(peutAvancer(h));
  h = avancer(h);
  assert.equal(courante(h).onglet, "rapports");
  h = reculer(reculer(h));
  assert.ok(!peutReculer(h));
  assert.equal(reculer(h), h);
  // Une nouvelle visite efface le « futur ».
  h = visiter(h, { onglet: "echeances", compte: null });
  assert.ok(!peutAvancer(h));
  assert.deepEqual(h.pile.map((e) => e.onglet), ["accueil", "echeances"]);
  h = remplacer(h, { onglet: "echeances", compte: 2 });
  assert.equal(courante(h).compte, 2);
});

test("l'historique reste borné", () => {
  let h = nouvelHistorique({ onglet: "accueil", compte: null });
  for (let i = 0; i < TAILLE_MAX + 10; i++) h = visiter(h, { onglet: "registre", compte: i });
  assert.equal(h.pile.length, TAILLE_MAX);
  assert.equal(courante(h).compte, TAILLE_MAX + 9);
});

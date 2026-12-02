import { test } from "node:test";
import assert from "node:assert/strict";
import { MODES, libelleMode, quand, filtrerDiscussions } from "./assistant.js";

test("trois modes, « À confirmer » par défaut", () => {
  assert.deepEqual(MODES.map(([m]) => m), ["manuel", "automatique", "desactive"]);
  assert.equal(libelleMode("automatique"), "Automatique");
  assert.equal(libelleMode(undefined), "À confirmer");
});

test("date courte d'une discussion", () => {
  const maintenant = new Date(2026, 11, 2, 19, 0);
  assert.equal(quand("2026-12-02 18:03:40", maintenant), "18 h 03");
  assert.equal(quand("2026-11-28 10:15:00", maintenant), "28 nov.");
  assert.equal(quand("2025-01-05 10:15:00", maintenant), "5 janv. 2025");
  assert.equal(quand("", maintenant), "");
});

test("recherche dans les discussions, sans accents", () => {
  const liste = [{ titre: "Dépenses de Noël" }, { titre: "Ticket Carrefour" }];
  assert.deepEqual(filtrerDiscussions(liste, "noel"), [liste[0]]);
  assert.deepEqual(filtrerDiscussions(liste, "  "), liste);
});

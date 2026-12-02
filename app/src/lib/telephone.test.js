import { test } from "node:test";
import assert from "node:assert/strict";
import { messageErreurPeer } from "./telephone.js";

test("erreurs de mise en relation lisibles", () => {
  assert.match(messageErreurPeer("unavailable-id"), /Nouveau code/);
  assert.match(messageErreurPeer("network"), /injoignable/);
  assert.match(messageErreurPeer("inattendu"), /réessaie/);
});

import { test } from "node:test";
import assert from "node:assert/strict";
import { lirePhoto, messageErreurPeer, TAILLE_MAX } from "./telephone.js";

test("photo reçue du téléphone", () => {
  const p = lirePhoto({ t: "photo", n: 2, data: new Uint8Array([1, 2, 3]).buffer });
  assert.equal(p.n, 2);
  assert.deepEqual([...p.octets], [1, 2, 3]);
  const vue = new Uint8Array([9, 8, 7, 6]).subarray(1, 3);
  assert.deepEqual([...lirePhoto({ t: "photo", n: 1, data: vue }).octets], [8, 7]);
});

test("messages invalides écartés ou refusés", () => {
  assert.equal(lirePhoto({ t: "autre", n: 1 }), null);
  assert.equal(lirePhoto({ t: "photo", n: -1, data: new ArrayBuffer(3) }), null);
  assert.equal(lirePhoto({ t: "photo", n: "1", data: new ArrayBuffer(3) }), null);
  assert.equal(lirePhoto("photo"), null);
  assert.deepEqual(lirePhoto({ t: "photo", n: 1, data: "texte" }), { n: 1, refus: "Photo vide ou illisible." });
  assert.deepEqual(lirePhoto({ t: "photo", n: 1, data: new ArrayBuffer(TAILLE_MAX + 1) }), { n: 1, refus: "Photo trop volumineuse." });
});

test("erreurs lisibles", () => {
  assert.match(messageErreurPeer("unavailable-id"), /Nouveau code/);
  assert.match(messageErreurPeer("network"), /injoignable/);
});

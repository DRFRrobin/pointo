import { test } from "node:test";
import assert from "node:assert/strict";
import { sansDoublon } from "./garde.js";

test("un second appel pendant le premier est ignoré", async () => {
  let n = 0;
  let finir;
  const action = sansDoublon(() => new Promise((r) => { n++; finir = r; }));
  const a = action();
  const b = action();
  assert.equal(n, 1);
  finir("ok");
  assert.equal(await a, "ok");
  assert.equal(await b, undefined);
  // Une fois terminé, l'action repart.
  const c = action();
  assert.equal(n, 2);
  finir();
  await c;
});

test("une erreur libère la garde", async () => {
  const action = sansDoublon(async () => { throw new Error("non"); });
  await assert.rejects(action());
  await assert.rejects(action());
});

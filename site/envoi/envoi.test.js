// Page « Envoyer des tickets » : mêmes calculs que crates/pointo-telephone (vecteurs partagés)
// et mêmes messages que app/src/lib/telephone.js.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  normaliserCode, lireFragment, deriverOctets, deriver, chiffrer, dechiffrer, lireReponse, messageErreur,
} from "./envoi.js";

const hex = (o) => Array.from(o, (x) => x.toString(16).padStart(2, "0")).join("");

test("code tapé remis en forme", () => {
  assert.equal(normaliserCode("k7qm-2xpa 9fdt-h4nc"), "K7QM2XPA9FDTH4NC");
  assert.equal(normaliserCode("O0IL-0000-0000-0000"), "0011000000000000");
  assert.equal(normaliserCode("K7QM-2XPA-9FDT"), null);
  assert.equal(normaliserCode("K7QM-2XPA-9FDT-H4NU"), null);
});

test("code lu dans l'adresse du QR code", () => {
  assert.equal(lireFragment("#K7QM2XPA9FDTH4NC"), "K7QM2XPA9FDTH4NC");
  assert.equal(lireFragment("#K7QM2XPA9FDTH4NC&autre=1"), "K7QM2XPA9FDTH4NC");
  assert.equal(lireFragment("#%E0%A4%A"), null);
  assert.equal(lireFragment(""), null);
});

test("dérivation identique à Pointo (Rust)", async () => {
  const { cle, pair } = await deriverOctets("K7QM2XPA9FDTH4NC");
  assert.equal(hex(cle), "1ea3d589c6d3828f500c439e90397567a8dc449f86a9388fa6a7648db0d329db");
  assert.equal(pair, "pointo-v1-a90c4aeb42f107489cc36863eed6b5");
});

test("chiffrement au format de Pointo (Rust)", async () => {
  const cle = await crypto.subtle.importKey("raw", Uint8Array.from({ length: 32 }, (_, i) => i), "AES-GCM", false, ["encrypt"]);
  const iv = Uint8Array.from({ length: 12 }, (_, i) => 100 + i);
  const c = await chiffrer(cle, new TextEncoder().encode("Bonjour Pointo"), iv);
  assert.equal(hex(c.slice(0, 12)), hex(iv));
  assert.equal(hex(c.slice(12)), "0a74b00c169c24be6e0d3686ae0acb5e9e50a52e199701ede04095560d9b");
});

test("aller-retour et refus d'une autre clé", async () => {
  const a = await deriver("K7QM2XPA9FDTH4NC");
  const b = await deriver("0000000000000000");
  const c = await chiffrer(a.cle, new Uint8Array([1, 2, 3]));
  assert.deepEqual([...(await dechiffrer(a.cle, c))], [1, 2, 3]);
  assert.equal(await dechiffrer(b.cle, c), null);
});

test("réponses de Pointo vérifiées", () => {
  assert.deepEqual(lireReponse({ t: "bienvenue", restant_s: 1700, restantes: 50, x: 1 }), { t: "bienvenue", restant_s: 1700, restantes: 50 });
  assert.deepEqual(lireReponse({ t: "ok", n: 3 }), { t: "ok", n: 3 });
  assert.equal(lireReponse({ t: "refus", n: 4, raison: "x".repeat(500) }).raison.length, 200);
  assert.deepEqual(lireReponse({ t: "fin" }), { t: "fin" });
  assert.equal(lireReponse({ t: "ok", n: -1 }), null);
  assert.equal(lireReponse({ t: "bienvenue", restant_s: "1" }), null);
  assert.equal(lireReponse({ t: "<script>" }), null);
  assert.equal(lireReponse("ok"), null);
  assert.equal(lireReponse(null), null);
});

test("erreurs lisibles", () => {
  assert.match(messageErreur("peer-unavailable"), /Code inconnu/);
  assert.match(messageErreur("network"), /connexion/);
  assert.match(messageErreur("inattendu"), /Réessayez/);
});

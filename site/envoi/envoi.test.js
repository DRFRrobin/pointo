// Page « Envoyer des tickets » : mêmes calculs que crates/pointo-telephone (vecteurs partagés)
// et mêmes messages que app/src/lib/telephone.js.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  normaliserCode, lireFragment, deriverOctets, deriver, chiffrer, dechiffrer, messageErreur,
  natureFichier, octetsPdf, preparerPdf,
} from "./envoi.js";
import { TAILLE_MAX } from "./protocole.js";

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

test("erreurs lisibles", () => {
  assert.match(messageErreur("peer-unavailable"), /Code inconnu/);
  assert.match(messageErreur("network"), /connexion/);
  assert.match(messageErreur("inattendu"), /Réessayez/);
});

test("PDF reconnu à son type ou à son nom, vérifié à ses octets", () => {
  assert.equal(natureFichier({ type: "application/pdf", name: "x" }), "pdf");
  assert.equal(natureFichier({ type: "", name: "Facture EDF.PDF" }), "pdf");
  assert.equal(natureFichier({ type: "image/jpeg", name: "ticket.jpg" }), "image");
  const pdf = new TextEncoder().encode("%PDF-1.7\n%%EOF\n");
  assert.ok(octetsPdf(pdf));
  assert.ok(!octetsPdf(new TextEncoder().encode("%PDF")));
  assert.ok(!octetsPdf(new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 0])));
  assert.equal(preparerPdf(pdf).octets, pdf);
  assert.match(preparerPdf(new TextEncoder().encode("MZ programme")).raison, /pas un PDF/);
  const lourd = new Uint8Array(TAILLE_MAX);
  lourd.set(pdf);
  assert.match(preparerPdf(lourd).raison, /25 Mo/);
});

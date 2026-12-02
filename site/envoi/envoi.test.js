// Page « Envoyer des tickets » : mêmes calculs que crates/pointo-telephone (vecteurs partagés).
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  normaliserCode, normaliserServeur, lireFragment, deriverOctets, deriver, chiffrer, dechiffrer,
  lireAnnonce, etatSession, deposer, SERVEUR_DEFAUT,
} from "./envoi.js";

const hex = (o) => Array.from(o, (x) => x.toString(16).padStart(2, "0")).join("");
const b64url = (o) => Buffer.from(o).toString("base64url");

test("code tapé remis en forme", () => {
  assert.equal(normaliserCode("k7qm-2xpa 9fdt-h4nc"), "K7QM2XPA9FDTH4NC");
  assert.equal(normaliserCode("O0IL-0000-0000-0000"), "0011000000000000");
  assert.equal(normaliserCode("K7QM-2XPA-9FDT"), null);
  assert.equal(normaliserCode("K7QM-2XPA-9FDT-H4NU"), null);
});

test("adresse du QR code", () => {
  assert.deepEqual(lireFragment("#K7QM2XPA9FDTH4NC"), { code: "K7QM2XPA9FDTH4NC", serveur: SERVEUR_DEFAUT });
  assert.deepEqual(lireFragment("#K7QM2XPA9FDTH4NC&s=https://ntfy.maison.fr"), { code: "K7QM2XPA9FDTH4NC", serveur: "https://ntfy.maison.fr" });
  // Un serveur douteux est ignoré : on garde celui par défaut.
  assert.equal(lireFragment("#K7QM2XPA9FDTH4NC&s=http://pirate.example").serveur, SERVEUR_DEFAUT);
  assert.equal(lireFragment("#K7QM2XPA9FDTH4NC&s=javascript:alert(1)").serveur, SERVEUR_DEFAUT);
  assert.equal(lireFragment("").code, null);
  assert.equal(normaliserServeur("http://127.0.0.1:8080/"), "http://127.0.0.1:8080");
});

test("dérivation identique à Pointo (Rust)", async () => {
  const { cle, sujet } = await deriverOctets("K7QM2XPA9FDTH4NC");
  assert.equal(hex(cle), "1ea3d589c6d3828f500c439e90397567a8dc449f86a9388fa6a7648db0d329db");
  assert.equal(sujet, "pointo-a90c4aeb42f107489cc36863eed6b5");
});

test("chiffrement au format de Pointo (Rust)", async () => {
  const cle = await crypto.subtle.importKey("raw", Uint8Array.from({ length: 32 }, (_, i) => i), "AES-GCM", false, ["encrypt"]);
  const iv = Uint8Array.from({ length: 12 }, (_, i) => 100 + i);
  const c = await chiffrer(cle, new TextEncoder().encode("Bonjour Pointo"), iv);
  assert.equal(hex(c.slice(0, 12)), hex(iv));
  assert.equal(hex(c.slice(12)), "0a74b00c169c24be6e0d3686ae0acb5e9e50a52e199701ede04095560d9b");
});

test("annonces de session", async () => {
  const { cle } = await deriver("K7QM2XPA9FDTH4NC");
  const autre = await deriver("0000000000000000");
  const annonce = async (k, objet) => b64url(await chiffrer(k, new TextEncoder().encode(JSON.stringify(objet))));
  const ligne = (message, extra = {}) => JSON.stringify({ event: "message", message, ...extra });
  const ouverte = await annonce(cle, { type: "session", expire: 2000 });
  assert.deepEqual(await lireAnnonce(cle, ouverte), { type: "session", expire: 2000 });
  assert.equal(await lireAnnonce(autre.cle, ouverte), null);
  assert.equal(await lireAnnonce(cle, "<script>"), null);

  const flux = [JSON.stringify({ event: "open" }), ligne(ouverte), ligne("x", { attachment: { url: "u" } }), "pas du json"].join("\n");
  assert.deepEqual(await etatSession(cle, flux, 1000), { etat: "ouverte", expire: 2000 });
  assert.deepEqual(await etatSession(cle, flux, 3000), { etat: "terminee" });
  assert.deepEqual(await etatSession(autre.cle, flux, 1000), { etat: "inconnue" });
  const fin = await annonce(cle, { type: "fin", expire: 2000 });
  assert.deepEqual(await etatSession(cle, flux + "\n" + ligne(fin), 1000), { etat: "terminee" });
});

test("aller-retour et refus d'une autre clé", async () => {
  const a = await deriver("K7QM2XPA9FDTH4NC");
  const b = await deriver("0000000000000000");
  const c = await chiffrer(a.cle, new Uint8Array([1, 2, 3]));
  assert.deepEqual([...(await dechiffrer(a.cle, c))], [1, 2, 3]);
  assert.equal(await dechiffrer(b.cle, c), null);
});

test("dépôt dans la boîte aux lettres", async () => {
  let appel;
  const ok = async (url, init) => ((appel = { url, init }), { ok: true, status: 200 });
  assert.equal(await deposer("https://ntfy.sh", "pointo-ab", new Uint8Array([9]), ok), null);
  assert.equal(appel.url, "https://ntfy.sh/pointo-ab?filename=ticket.bin&firebase=no&message=ticket");
  assert.equal(appel.init.method, "PUT");
  assert.equal(appel.init.headers, undefined);
  assert.match(await deposer("s", "t", new Uint8Array(), async () => ({ ok: false, status: 429 })), /patientez/);
  assert.match(await deposer("s", "t", new Uint8Array(), async () => { throw new Error(); }), /connexion/);
});

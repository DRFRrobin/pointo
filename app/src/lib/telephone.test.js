import { test } from "node:test";
import assert from "node:assert/strict";
import { messageErreurPeer, refusDefinitif } from "./telephone.js";

test("erreurs de mise en relation lisibles", () => {
  assert.match(messageErreurPeer("unavailable-id"), /Nouveau code/);
  assert.match(messageErreurPeer("network"), /injoignable/);
  assert.match(messageErreurPeer("inattendu"), /réessaie/);
});

test("refus définitif ou passager d'une photo", () => {
  // Le fichier lui-même ne va pas : retiré du téléphone.
  assert.equal(refusDefinitif("Fichier trop volumineux (25 Mo au plus)."), true);
  assert.equal(refusDefinitif("Ce fichier n'est ni une photo JPEG ou PNG, ni un PDF."), true);
  assert.equal(refusDefinitif("Image trop grande (100 millions de pixels au plus) : envoyez-la réduite."), true);
  // Passager : la photo reste sur le téléphone pour un nouvel essai.
  assert.equal(refusDefinitif("La réception est arrêtée dans Pointo."), false);
  assert.equal(refusDefinitif("Enregistrement du fichier impossible : disque plein"), false);
  assert.equal(refusDefinitif("PDF incomplet ou abîmé : renvoyez-le."), false);
  assert.equal(refusDefinitif(undefined), false);
});

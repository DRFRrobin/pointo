import { test } from "node:test";
import assert from "node:assert/strict";
import { texteDesMorceaux, pageScannee, estPdf } from "./pdf.js";

const m = (str, x, y, extra = {}) => ({ str, transform: [10, 0, 0, 10, x, y], width: str.length * 5, height: 10, ...extra });

test("texte d'une page PDF : lignes et espaces reconstitués", () => {
  const morceaux = [
    m("FACTURE", 50, 800), m("n° 2026-118", 100, 800, { hasEOL: true }),
    m("Total TTC", 50, 700), m("89,00 €", 200, 700),
    m("Échéance : 15/12/2026", 50, 680),
  ];
  assert.equal(texteDesMorceaux(morceaux), "FACTURE n° 2026-118\nTotal TTC 89,00 €\nÉchéance : 15/12/2026");
  // Morceaux collés (une même chaîne coupée en deux) : pas d'espace ajoutée.
  assert.equal(texteDesMorceaux([m("Pointo", 50, 500), m("s", 80, 500)]), "Pointos");
  assert.equal(texteDesMorceaux([]), "");
});

test("une page sans texte est une page scannée, à lire en image", () => {
  assert.ok(pageScannee(""));
  assert.ok(pageScannee("  \n 12 "));
  assert.ok(!pageScannee("Relevé de compte du 1er au 30 novembre 2026"));
  assert.ok(estPdf("C:\\a\\B.PDF") && !estPdf("b.png"));
});

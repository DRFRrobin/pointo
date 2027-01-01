import test from "node:test";
import assert from "node:assert/strict";
import { memoriser } from "./ecrans.js";

test("un écran n'est chargé qu'une fois", async () => {
  let appels = 0;
  const charger = memoriser({ taux: async () => ({ default: `écran ${++appels}` }) });
  const premiere = charger("taux");
  assert.equal(charger("taux"), premiere, "même promesse : l'écran ouvert n'est pas recréé");
  assert.equal(await premiere, "écran 1");
  assert.equal(appels, 1);
});

test("un chargement échoué peut être réessayé", async () => {
  let appels = 0;
  const charger = memoriser({
    taux: async () => {
      if (++appels === 1) throw new Error("hors connexion");
      return { default: "écran" };
    },
  });
  await assert.rejects(charger("taux"));
  assert.equal(await charger("taux"), "écran");
});

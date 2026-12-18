import { test } from "node:test";
import assert from "node:assert/strict";
import { estIos, etapesInstallation } from "./installer.js";
import { aRetirer } from "./reprise.js";

const UA = {
  iphone: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile/15E148 Safari/604.1",
  mac: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/18.0 Safari/605.1.15",
  android: "Mozilla/5.0 (Linux; Android 15) AppleWebKit/537.36 Chrome/131.0 Mobile Safari/537.36",
  edge: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36 Edg/131.0",
  firefox: "Mozilla/5.0 (Windows NT 10.0; rv:133.0) Gecko/20100101 Firefox/133.0",
};

test("chaque appareil a sa marche à suivre", () => {
  assert.match(etapesInstallation({ userAgent: UA.iphone }).join(), /Partager/);
  assert.match(etapesInstallation({ userAgent: UA.mac, maxTouchPoints: 5 }).join(), /Partager/); // iPad
  assert.match(etapesInstallation({ userAgent: UA.mac, maxTouchPoints: 0 }).join(), /Dock/);
  assert.match(etapesInstallation({ userAgent: UA.android }).join(), /⋮/);
  assert.match(etapesInstallation({ userAgent: UA.edge }).join(), /barre d'adresse/);
  assert.match(etapesInstallation({ userAgent: UA.firefox }).join(), /Chrome ou Edge/);
  assert.ok(!estIos({ userAgent: UA.edge, maxTouchPoints: 10 }));
});

test("une copie pas encore enregistrée dans un fichier n'est jamais retirée toute seule", () => {
  const copie = (id, nom, date, enregistre = true) => ({ id, nom, date, enregistre });
  const liste = [copie("a", "Maison.pointo", 1), copie("b", "Maison.pointo", 2, false), copie("c", "X.pointo", 3), copie("d", "Y.pointo", 4), copie("e", "Z.pointo", 5), copie("f", "Maison.pointo", 6)];
  // La plus ancienne copie du même nom part, et il reste trois copies déjà enregistrées.
  assert.deepEqual(aRetirer(liste, "f").sort(), ["a", "c"]);
});

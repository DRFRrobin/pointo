import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { preparer, traduireAvec } from "./traduction-noyau.js";
import { LANGUES, langueDuSysteme, langueValide } from "./langues/index.js";

const dico = preparer({
  Accueil: "Home",
  Enregistrer: "Save",
  "Page {0} sur {1}": "Page {0} of {1}",
  "{0} opérations": "{0} transactions",
  "Dépenses de {0}": "Spending in {0}",
  décembre: "December",
  "le {0}": "on {0}",
  "{0}le {1}": "{0}on {1}",
  "{0} (Alt+{1})": "{0} (Alt+{1})",
  Dépense: "Expense",
  "Dans le budget": "Within budget",
  "tous les mois": "every month",
  "dernier jour du mois": "last day of the month",
});

test("texte connu, espaces autour conservés", () => {
  assert.equal(traduireAvec(dico, "Accueil"), "Home");
  assert.equal(traduireAvec(dico, "  Enregistrer "), " Save ");
  assert.equal(traduireAvec(dico, "Texte inconnu"), "Texte inconnu");
  assert.equal(traduireAvec(dico, "12,50 €"), "12,50 €");
});

test("morceaux variables, traduits à leur tour s'ils sont connus", () => {
  assert.equal(traduireAvec(dico, "Page 2 sur 5"), "Page 2 of 5");
  assert.equal(traduireAvec(dico, "12 opérations"), "12 transactions");
  assert.equal(traduireAvec(dico, "Dépenses de décembre"), "Spending in December");
  assert.equal(traduireAvec(dico, "Dépense (Alt+D)"), "Expense (Alt+D)");
});

test("un motif trop large ne découpe pas une phrase française", () => {
  // « {0}le {1} » est ignoré, et « le {0} » ne s'applique pas à un bout de phrase.
  assert.equal(traduireAvec(dico, "Simple lecture"), "Simple lecture");
  assert.equal(traduireAvec(dico, "le modèle n'a rien répondu"), "le modèle n'a rien répondu");
  assert.equal(traduireAvec(dico, "le 12/11/2026"), "on 12/11/2026");
});

test("textes assemblés : séparateur « · » et virgules", () => {
  assert.equal(traduireAvec(dico, "40 % · Dans le budget"), "40 % · Within budget");
  assert.equal(traduireAvec(dico, "tous les mois, dernier jour du mois"), "every month, last day of the month");
  // Une virgule dans une phrase ordinaire ne déclenche rien.
  assert.equal(traduireAvec(dico, "Accueil, puis ailleurs"), "Accueil, puis ailleurs");
});

test("langue du système et langue enregistrée", () => {
  assert.equal(langueDuSysteme(["en-GB", "fr"]), "en");
  assert.equal(langueDuSysteme(["ja-JP", "ro-RO"]), "ro");
  assert.equal(langueDuSysteme(["ja-JP"]), "fr");
  assert.equal(langueDuSysteme([]), "fr");
  assert.equal(langueValide("de"), "de");
  assert.equal(langueValide("xx"), "fr");
  assert.equal(langueValide(null), "fr");
});

test("chaque dictionnaire est complet, et garde les morceaux variables de ses clés", () => {
  const anglais = JSON.parse(readFileSync(new URL("./langues/en.json", import.meta.url), "utf8"));
  for (const { code } of LANGUES) {
    if (code === "fr") continue;
    const textes = JSON.parse(readFileSync(new URL(`./langues/${code}.json`, import.meta.url), "utf8"));
    assert.deepEqual(Object.keys(textes).sort(), Object.keys(anglais).sort(), `${code} : mêmes clés que en`);
    for (const [cle, valeur] of Object.entries(textes)) {
      assert.ok(valeur.trim(), `${code} : traduction vide pour « ${cle} »`);
      // Une traduction peut omettre un morceau (accord du pluriel), jamais en inventer un.
      const trous = new Set(cle.match(/\{\d+\}/g) ?? []);
      for (const t of valeur.match(/\{\d+\}/g) ?? []) assert.ok(trous.has(t), `${code} : ${t} inconnu dans « ${cle} »`);
    }
  }
});

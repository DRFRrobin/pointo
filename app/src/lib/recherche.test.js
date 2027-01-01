import { test } from "node:test";
import assert from "node:assert/strict";
import { classer, noter, retenir } from "./recherche.js";

const entrees = [
  { cle: "compte:1", groupe: "Comptes", libelle: "Compte courant", mots: "compte registre" },
  { cle: "ecran:rapports", groupe: "Aller à", libelle: "Rapports", mots: "graphique" },
  { cle: "ecran:regles", groupe: "Aller à", libelle: "Règles", mots: "categorie automatique" },
  { cle: "reglage:theme", groupe: "Paramètres", libelle: "Thème", mots: "sombre clair nuit", surRecherche: true },
];

test("le libellé passe avant les mots-clés, sans tenir compte des accents", () => {
  assert.equal(classer(entrees, "reg")[0].cle, "ecran:regles");
  assert.equal(classer(entrees, "règles")[0].cle, "ecran:regles");
  assert.ok(classer(entrees, "reg").some((e) => e.cle === "compte:1"));
});

test("tous les mots doivent être trouvés", () => {
  assert.equal(noter(entrees[1], "rapports banane"), 0);
  assert.deepEqual(classer(entrees, "banane"), []);
});

test("un réglage se trouve par son mot-clé, mais n'encombre pas la liste vide", () => {
  assert.equal(classer(entrees, "sombre")[0].cle, "reglage:theme");
  assert.ok(!classer(entrees, "").some((e) => e.cle === "reglage:theme"));
});

test("sans recherche, les dernières entrées utilisées sont en tête, sans doublon", () => {
  const r = classer(entrees, "", { recentes: ["ecran:rapports", "disparue"] });
  assert.equal(r[0].groupe, "Récemment utilisés");
  assert.equal(r.filter((e) => e.cle === "ecran:rapports").length, 1);
});

test("chaque rubrique n'apparaît qu'une fois", () => {
  const groupes = classer(entrees, "re").map((e) => e.groupe);
  assert.equal(groupes.filter((g, i) => i === 0 || groupes[i - 1] !== g).length, new Set(groupes).size);
});

test("une entrée traduite se trouve dans les deux langues", () => {
  const traduire = (x) => (x === "Rapports" ? "Reports" : x);
  assert.equal(classer(entrees, "reports", { traduire })[0].cle, "ecran:rapports");
});

test("retenir : la dernière en tête, quatre au plus", () => {
  assert.deepEqual(retenir(["a", "b", "c", "d"], "c"), ["c", "a", "b", "d"]);
  assert.deepEqual(retenir(["a", "b", "c", "d"], "e"), ["e", "a", "b", "c"]);
});

test("mots-clés cherchés aussi dans la langue de l'interface", () => {
  const entree = { libelle: "Échéancier", mots: "facture loyer", groupe: "Aller à" };
  const traduire = (x) => ({ "facture loyer": "bill rent", Échéancier: "Schedule" })[x] ?? x;
  assert.ok(noter(entree, "rent", traduire) > 0);
  assert.ok(noter(entree, "loyer", traduire) > 0);
  assert.equal(noter(entree, "rent"), 0);
});

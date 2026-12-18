import { test } from "node:test";
import assert from "node:assert/strict";
import { DEBUTS_REMPLACES, ecranDisponible, methodeDisponible, pageDisponible, rubriqueDisponible } from "./enLigne.js";
import { PAGES_PARAMETRES, pagesVisibles, reglagesVisibles } from "./parametres.js";
import { RUBRIQUES, chercher } from "./guide.js";
import { METHODES } from "./chiffrement.js";

test("dans l'application, rien n'est retiré", () => {
  for (const e of ["assistant", "import", "exports", "chiffrement", "registre"]) assert.ok(ecranDisponible(e, false));
  for (const m of METHODES) assert.ok(methodeDisponible(m.code, false));
  for (const r of RUBRIQUES) assert.ok(rubriqueDisponible(r.id, false));
  assert.deepEqual(pagesVisibles(false).map((p) => p.id), PAGES_PARAMETRES.map((p) => p.id).filter((id) => !["installation", "application"].includes(id)));
});

test("en ligne, l'IA, les imports, les exports et la protection disparaissent", () => {
  for (const e of ["assistant", "import", "exports", "chiffrement"]) assert.ok(!ecranDisponible(e, true));
  for (const e of ["accueil", "registre", "rapprochement", "echeances", "rapports", "budgets", "placements", "comptes", "categories", "regles", "taux"]) assert.ok(ecranDisponible(e, true));
  assert.deepEqual(pagesVisibles(true).map((p) => p.id), ["apparence", "registre", "journal", "installation", "application"]);
  assert.ok(!pageDisponible("ia", true));
});

test("en ligne, seul le mot de passe simple protège un nouveau fichier", () => {
  assert.deepEqual(METHODES.filter((m) => methodeDisponible(m.code, true)).map((m) => m.code), [null, "mot_de_passe"]);
});

test("en ligne, la recherche ne mène pas à un réglage ou une rubrique absents", () => {
  const pages = new Set(pagesVisibles(true).map((p) => p.id));
  assert.ok(reglagesVisibles(true).length > 0);
  for (const r of reglagesVisibles(true)) assert.ok(pages.has(r.page), r.libelle);
  assert.ok(!chercher("claude", "accueil", true).some((r) => r.id === "mcp"));
  assert.ok(chercher("", "accueil", true).length < RUBRIQUES.length);
  assert.equal(chercher("", "accueil").length, RUBRIQUES.length);
  const textes = chercher("", "registre", true).flatMap((r) => r.texte).join("\n");
  assert.ok(!/l'IA\b|Ctrl\+N|\b[Ii]mport(er|ez|s)?\b|\b[Ee]xport|Chiffrement|fichier-clé|Enregistrer et quitter/.test(textes));
  // Un paragraphe réécrit pour la version en ligne doit toujours exister dans le guide.
  for (const d of DEBUTS_REMPLACES) assert.ok(RUBRIQUES.some((r) => r.texte.some((t) => t.startsWith(d))), d);
  assert.ok(chercher("", "registre", true).find((r) => r.id === "registre").texte.length > 5);
});

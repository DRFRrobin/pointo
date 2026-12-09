import { test } from "node:test";
import assert from "node:assert/strict";
import { chercherReglages, INDEX_REGLAGES, PAGES_PARAMETRES, normaliser } from "./parametres.js";

test("chaque réglage de l'index pointe vers une page existante", () => {
  const ids = new Set(PAGES_PARAMETRES.map((p) => p.id));
  for (const r of INDEX_REGLAGES) assert.ok(ids.has(r.page), r.libelle);
});

test("la recherche ignore accents et majuscules", () => {
  assert.equal(normaliser("Clé d'API"), "cle d'api");
  const r = chercherReglages("CLE");
  assert.ok(r.some((x) => x.libelle === "Clé d'API"));
  assert.ok(r.some((x) => x.libelle === "Jeton d'accès"));
  assert.ok(r.some((x) => x.libelle === "Chiffrement du fichier"));
});

test("le libellé passe avant les mots-clés, et tous les mots doivent correspondre", () => {
  assert.equal(chercherReglages("thème")[0].libelle, "Thème");
  // « port » : le port du serveur MCP avant la version portable.
  assert.equal(chercherReglages("port")[0].libelle, "Serveur MCP");
  assert.equal(chercherReglages("thème zzz").length, 0);
  assert.equal(chercherReglages("   ").length, 0);
});

test("la bascule entre IA se trouve", () => {
  const r = chercherReglages("secours");
  assert.equal(r[0].page, "ia");
});

test("« Rétablir » ne touche que des réglages d'affichage connus", () => {
  const cles = PAGES_PARAMETRES.flatMap((p) => p.retablir ?? []);
  assert.ok(!cles.includes("accueil"), "les modules de l'Accueil ne sont pas remis à zéro");
  assert.equal(new Set(cles).size, cles.length);
});

test("le réglage de la mémoire se trouve", () => {
  assert.equal(chercherReglages("ram")[0].page, "ressources");
  assert.equal(chercherReglages("processeur")[0].libelle, "Mémoire et processeur");
});

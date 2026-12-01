// Tests du journal des modifications : `npm test` (node --test, sans dépendance).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { lireJournal, comparerVersions, nouveautes, enLigne, dateLisible } from "./journal.js";

const lire = (chemin) => readFileSync(new URL(chemin, import.meta.url), "utf8");

const EXEMPLE = `# Journal des modifications

## [Non publié]

_Rien pour l'instant._

## [0.1.10] - 2026-12-01

### Ajouté

- **Budgets** : un montant par catégorie :
  - jauge verte ;
  - jauge rouge
    en cas de dépassement.
- Ligne simple
  sur deux lignes.

### Format de fichier

Nouvelle table \`budget\`.

## [0.1.9] - à venir

- Puce sans section.

## [0.1.0] - 2026-11-29
`;

test("découpe les versions, sections, puces et sous-puces", () => {
  const v = lireJournal(EXEMPLE);
  assert.deepEqual(v.map((x) => x.version), ["0.1.10", "0.1.9", "0.1.0"]);
  assert.equal(v[0].date, "2026-12-01");
  assert.equal(v[1].date, null, "« à venir » n'est pas une date");
  const [ajoute, format] = v[0].sections;
  assert.equal(ajoute.titre, "Ajouté");
  assert.equal(ajoute.elements.length, 2);
  assert.equal(ajoute.elements[0].texte, "**Budgets** : un montant par catégorie :");
  assert.deepEqual(ajoute.elements[0].sous, ["jauge verte ;", "jauge rouge en cas de dépassement."]);
  assert.equal(ajoute.elements[1].texte, "Ligne simple sur deux lignes.");
  assert.equal(format.titre, "Format de fichier");
  assert.deepEqual(format.paragraphes, ["Nouvelle table `budget`."]);
  assert.equal(v[1].sections[0].titre, "");
  assert.equal(v[1].sections[0].elements[0].texte, "Puce sans section.");
  assert.deepEqual(v[2].sections, [], "une version vide n'a pas de section");
});

test("accepte les fins de ligne Windows", () => {
  const v = lireJournal(EXEMPLE.replace(/\n/g, "\r\n"));
  assert.equal(v[0].sections[0].elements[0].sous[1], "jauge rouge en cas de dépassement.");
});

test("compare les versions numériquement", () => {
  assert.ok(comparerVersions("0.1.10", "0.1.9") > 0);
  assert.ok(comparerVersions("0.2.0", "0.1.44") > 0);
  assert.equal(comparerVersions("0.1.4", "0.1.4"), 0);
  assert.ok(comparerVersions("0.1.4", "1.0.0") < 0);
});

test("nouveautés : versions après la dernière vue, jusqu'à l'installée", () => {
  const v = lireJournal(EXEMPLE);
  assert.deepEqual([...nouveautes(v, "0.1.0", "0.1.10")], ["0.1.10", "0.1.9"]);
  assert.deepEqual([...nouveautes(v, "0.1.0", "0.1.9")], ["0.1.9"]);
  assert.deepEqual([...nouveautes(v, "0.1.10", "0.1.10")], []);
  assert.deepEqual([...nouveautes(v, null, "0.1.10")], [], "première consultation : rien de marqué");
});

test("mise en forme sûre", () => {
  assert.equal(enLigne("**Gras** et `<code>`"), "<strong>Gras</strong> et <code>&lt;code&gt;</code>");
  assert.equal(enLigne("<img src=x onerror=alert(1)>"), "&lt;img src=x onerror=alert(1)&gt;");
  assert.equal(enLigne("_Version portable_ seule"), "<em>Version portable</em> seule");
  assert.equal(enLigne("`pointo_core` et `**x**`"), "<code>pointo_core</code> et <code>**x**</code>");
  assert.equal(enLigne("Format [SemVer](https://semver.org/lang/fr/)."), "Format SemVer.", "un lien garde son texte");
  assert.ok(!enLigne("[x](javascript:alert(1))").includes("<a"), "aucun lien n'est rendu");
});

test("date en toutes lettres", () => {
  assert.equal(dateLisible("2026-12-01"), "1er décembre 2026");
  assert.equal(dateLisible("2026-11-29"), "29 novembre 2026");
  assert.equal(dateLisible(null), "");
});

// Garde-fou de la release : le CHANGELOG embarqué doit décrire la version construite.
test("le CHANGELOG du dépôt a une entrée datée pour la version de l'application", () => {
  const versionApp = JSON.parse(lire("../../package.json")).version;
  const versionCargo = /^version = "([^"]+)"/m.exec(lire("../../../Cargo.toml"))[1];
  const versionTauri = JSON.parse(lire("../../src-tauri/tauri.conf.json")).version;
  assert.equal(versionApp, versionCargo, "app/package.json et Cargo.toml doivent avoir la même version");
  assert.equal(versionTauri, versionCargo, "tauri.conf.json et Cargo.toml doivent avoir la même version");

  const journal = lireJournal(lire("../../../CHANGELOG.md"));
  const entree = journal.find((v) => v.version === versionCargo);
  assert.ok(entree, `CHANGELOG.md n'a pas de section « ## [${versionCargo}] - AAAA-MM-JJ »`);
  assert.ok(entree.date, `la section ${versionCargo} du CHANGELOG doit être datée (AAAA-MM-JJ)`);
  assert.ok(entree.sections.length, `la section ${versionCargo} du CHANGELOG est vide`);
  assert.equal(journal[0].version, versionCargo, "la version de l'application doit être la plus récente du CHANGELOG");

  const numeros = journal.map((v) => v.version);
  assert.equal(new Set(numeros).size, numeros.length, "une version apparaît deux fois");
  for (let i = 1; i < numeros.length; i++) {
    assert.ok(comparerVersions(numeros[i - 1], numeros[i]) > 0, `ordre : ${numeros[i - 1]} doit suivre ${numeros[i]}`);
  }
  for (const v of journal) assert.ok(v.date, `la version ${v.version} n'a pas de date`);
});

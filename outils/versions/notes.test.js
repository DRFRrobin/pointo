import { test } from "node:test";
import assert from "node:assert/strict";
import { comparer, notesGroupees } from "./notes.mjs";

const JOURNAL = `# Journal

## [Non publié]

_Texte général._

## [0.2.10] - 2026-12-20

### Corrigé

- C10

## [0.2.9] - 2026-12-19

### Ajouté

- A9
  suite

### Corrigé

- C9

## [0.2.8] - 2026-12-18

### Ajouté

- A8
`;

test("les versions se comparent par nombre", () => {
  assert.ok(comparer("0.2.10", "0.2.9") > 0);
  assert.ok(comparer("0.3.0", "0.2.99") > 0);
  assert.equal(comparer("0.2.9", "0.2.9"), 0);
});

test("les bêtas depuis la stable précédente sont réunies par rubrique", () => {
  assert.equal(notesGroupees(JOURNAL, "0.2.10", "0.2.8"), "### Corrigé\n\n- C10\n- C9\n\n### Ajouté\n\n- A9\n  suite");
  assert.equal(notesGroupees(JOURNAL, "0.2.9", "0.2.8"), "### Ajouté\n\n- A9\n  suite\n\n### Corrigé\n\n- C9");
  assert.equal(notesGroupees(JOURNAL, "0.2.8", "0.2.8"), "");
});

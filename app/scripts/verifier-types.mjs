// Contrôle de l'interface par svelte-check (« npm run types ») : types et avertissements Svelte.
// Le code n'est pas annoté : les familles d'erreurs déjà présentes sont comptées sans bloquer.
// Toute autre (nom ou import inconnu, propriété obligatoire oubliée, style inutile…) fait échouer
// la commande. Une famille entièrement corrigée peut être retirée de la liste.
// « npm run types -- --tout » affiche aussi les erreurs tolérées.
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const TOLEREES = new Set([
  2322, 2339, 2345, 2349, 2353, 2551, 2554, // type trop large ou déduit trop étroit (DOM, objets vides)
  2362, 2363, 2365, // calculs sur des dates ou des valeurs mixtes
  2448, // variable lue dans une fonction avant sa déclaration
  18047, // valeur peut-être nulle
  "state_referenced_locally",
  "a11y_no_noninteractive_tabindex",
  "a11y_no_noninteractive_element_interactions",
  "a11y_no_noninteractive_element_to_interactive_role",
  "a11y_no_static_element_interactions",
]);

const racine = join(dirname(fileURLToPath(import.meta.url)), "..");
const outil = join(racine, "node_modules", "svelte-check", "bin", "svelte-check");
const r = spawnSync(process.execPath, [outil, "--tsconfig", "./jsconfig.json", "--output", "machine-verbose"], {
  cwd: racine, encoding: "utf8", maxBuffer: 64 * 1024 * 1024,
});
if (!/ COMPLETED /.test(r.stdout ?? "")) {
  console.error(`svelte-check n'a pas abouti.\n${r.error ?? ""}${r.stdout ?? ""}${r.stderr ?? ""}`);
  process.exit(1);
}

const tout = process.argv.includes("--tout");
let bloquantes = 0;
let tolerees = 0;
for (const ligne of r.stdout.split(/\r?\n/)) {
  const json = /^\d+ (\{.*\})$/.exec(ligne);
  if (!json) continue;
  const d = JSON.parse(json[1]);
  const toleree = TOLEREES.has(d.code);
  if (toleree) tolerees++;
  else bloquantes++;
  if (!toleree || tout) console.error(`${toleree ? "(tolérée) " : ""}${d.filename}:${d.start.line + 1} : ${d.message} [${d.code}]`);
}
console.log(`${bloquantes} erreur(s) bloquante(s), ${tolerees} tolérée(s).`);
process.exit(bloquantes ? 1 : 0);

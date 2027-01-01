// Notes d'une version stable : regroupe, rubrique par rubrique (Ajouté, Modifié, Corrigé…), les
// sections du CHANGELOG publiées en bêta depuis la version stable précédente.
// Usage : node outils/versions/notes.mjs <version> <stable précédente>   (ex. 0.2.35 0.2.30)
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const nombres = (v) => v.split(".").map(Number);

/** Négatif, nul ou positif selon que `a` est avant, égale ou après `b`. */
export function comparer(a, b) {
  const [x, y] = [nombres(a), nombres(b)];
  return x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
}

/** Notes des versions comprises entre `depuis` (exclue) et `jusqua` (incluse). */
export function notesGroupees(changelog, jusqua, depuis) {
  const rubriques = new Map();
  let retenue = false;
  let rubrique = "";
  for (const ligne of changelog.split(/\r?\n/)) {
    const version = ligne.match(/^## \[(.+?)\]/)?.[1];
    if (version) {
      retenue = /^\d+\.\d+\.\d+$/.test(version) && comparer(version, depuis) > 0 && comparer(version, jusqua) <= 0;
      rubrique = "";
    } else if (!retenue) {
      continue;
    } else if (ligne.startsWith("### ")) {
      rubrique = ligne.slice(4).trim();
    } else if (ligne.trim()) {
      if (!rubriques.has(rubrique)) rubriques.set(rubrique, []);
      rubriques.get(rubrique).push(ligne);
    }
  }
  return [...rubriques]
    .sort(([a], [b]) => (a ? 1 : 0) - (b ? 1 : 0)) // le texte sans rubrique d'abord
    .map(([titre, lignes]) => (titre ? `### ${titre}\n\n` : "") + lignes.join("\n"))
    .join("\n\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [jusqua, depuis] = process.argv.slice(2);
  const changelog = readFileSync(new URL("../../CHANGELOG.md", import.meta.url), "utf8");
  process.stdout.write(notesGroupees(changelog, jusqua, depuis) || `_Pas de notes de version pour ${jusqua}._`);
}

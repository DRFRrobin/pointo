// Vérifie que chaque appel `appeler("commande", { … })` de src/lib/api.js passe exactement les
// paramètres attendus par la commande Tauri du même nom (app/src-tauri/src/*.rs).
// Tauri attend les noms en camelCase côté JavaScript (`echeance_id` en Rust → `echeanceId`) :
// un nom mal écrit ne se voit qu'au clic, avec « missing required key ». Lancé par `npm run
// verifier` (et donc par la CI avant la construction de l'interface).
import { readFileSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const racine = join(dirname(fileURLToPath(import.meta.url)), "..");
const camel = (s) => s.replace(/_([a-z0-9])/g, (_, c) => c.toUpperCase());

/** Découpe au premier niveau (hors <>, (), {}, []). */
function decouper(texte, sep = ",") {
  const parts = [];
  let prof = 0, debut = 0;
  for (let i = 0; i < texte.length; i++) {
    const c = texte[i];
    if ("<({[".includes(c)) prof++;
    else if (">)}]".includes(c)) prof--;
    else if (c === sep && prof === 0) { parts.push(texte.slice(debut, i)); debut = i + 1; }
  }
  parts.push(texte.slice(debut));
  return parts.map((p) => p.trim()).filter(Boolean);
}

/** Texte entre la parenthèse ouvrante à `i` et sa fermante. */
function entre(texte, i, ouvre = "(", ferme = ")") {
  let prof = 0;
  for (let j = i; j < texte.length; j++) {
    if (texte[j] === ouvre) prof++;
    else if (texte[j] === ferme && --prof === 0) return texte.slice(i + 1, j);
  }
  throw new Error(`parenthèse non fermée à ${i}`);
}

// --- Commandes Rust ---------------------------------------------------------------------------
const INJECTES = /\b(State|AppHandle|Window|WebviewWindow|Webview|Request|Channel)\b/;
const commandes = new Map();
const dossierRust = join(racine, "src-tauri", "src");
for (const fichier of readdirSync(dossierRust).filter((f) => f.endsWith(".rs"))) {
  const src = readFileSync(join(dossierRust, fichier), "utf8").replace(/\/\/[^\n]*/g, "");
  const motif = /#\[tauri::command([^\]]*)\]\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+([a-z0-9_]+)\s*(?:<[^>]*>)?\s*\(/g;
  for (const m of src.matchAll(motif)) {
    const snake = /rename_all\s*=\s*"snake_case"/.test(m[1]);
    const params = decouper(entre(src, m.index + m[0].length - 1))
      .map((p) => {
        const [nom, ...type] = p.split(":");
        return { nom: nom.replace(/^mut\s+/, "").trim(), type: type.join(":").trim() };
      })
      .filter((p) => !INJECTES.test(p.type))
      .map((p) => ({ cle: snake ? p.nom : camel(p.nom), optionnel: /^Option\s*</.test(p.type) }));
    commandes.set(m[2], { fichier, params });
  }
}

// --- Appels JavaScript ------------------------------------------------------------------------
const api = readFileSync(join(racine, "src", "lib", "api.js"), "utf8");
const erreurs = [];
let appels = 0;
for (const m of api.matchAll(/appeler\(\s*"([a-z0-9_]+)"\s*(,\s*\{)?/g)) {
  appels++;
  const nom = m[1];
  const ligne = api.slice(0, m.index).split("\n").length;
  const cmd = commandes.get(nom);
  if (!cmd) {
    erreurs.push(`api.js:${ligne} : la commande « ${nom} » n'existe pas côté Rust`);
    continue;
  }
  const cles = m[2]
    ? decouper(entre(api, m.index + m[0].length - 1, "{", "}")).map((e) => e.split(":")[0].trim())
    : [];
  for (const c of cles) {
    if (!cmd.params.some((p) => p.cle === c)) {
      const attendu = cmd.params.map((p) => p.cle).join(", ") || "aucun";
      erreurs.push(`api.js:${ligne} : « ${nom} » reçoit « ${c} », inconnu de ${cmd.fichier} (attendus : ${attendu})`);
    }
  }
  for (const p of cmd.params) {
    if (!p.optionnel && !cles.includes(p.cle)) {
      erreurs.push(`api.js:${ligne} : « ${nom} » n'envoie pas « ${p.cle} », exigé par ${cmd.fichier}`);
    }
  }
}

if (erreurs.length) {
  console.error(`${erreurs.length} appel(s) de commande incorrect(s) :\n- ${erreurs.join("\n- ")}`);
  process.exit(1);
}
console.log(`${appels} appels vérifiés contre ${commandes.size} commandes Tauri : tous les paramètres correspondent.`);

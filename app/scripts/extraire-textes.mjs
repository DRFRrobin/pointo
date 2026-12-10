// Relève les textes français de l'interface (composants Svelte et modules de src/lib) et compare
// avec les dictionnaires de src/lib/langues/ : affiche ce qui n'est pas encore traduit.
//
//   node scripts/extraire-textes.mjs            → résumé par langue
//   node scripts/extraire-textes.mjs --json     → liste JSON des textes relevés (clé → fichiers)
//   node scripts/extraire-textes.mjs --manquants en → textes sans traduction anglaise
//
// Les clés suivent la règle de lib/traduction.js : espaces resserrés, chaque morceau variable
// (expression Svelte ou ${…}) remplacé par {0}, {1}…

import { readFileSync, readdirSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "svelte/compiler";

const RACINE = fileURLToPath(new URL("..", import.meta.url));
const SRC = join(RACINE, "src");

const ATTRIBUTS = new Set(["title", "placeholder", "aria-label", "alt"]);
// Attributs jamais affichés (classes, styles, liens, SVG…).
const NON_AFFICHES = /^(class|style|id|href|src|type|name|for|role|autocomplete|inputmode|d|viewBox|fill|stroke.*|transform|lang|accept|pattern|step|min|max|rel|target|data-.*|xmlns|points|width|height|x|y|cx|cy|r|rx|ry|x1|x2|y1|y2|icone|nom|variante|taille|translate)$/;
const IGNORER_FICHIERS = /\.test\.js$|langues[\\/]/;

export const normaliserCle = (t) => t.replace(/\s+/g, " ").trim();

/** Le texte ressemble-t-il à du français affiché (et pas à une clé, un nom de classe, du CSS…) ? */
export function ressembleTexte(t) {
  const s = normaliserCle(t);
  if (s.length < 2) return false;
  const sansTrous = s.replace(/\{\d+\}/g, "");
  if (!/\p{L}{2}/u.test(sansTrous)) return false;
  if (/^[a-z0-9_.\-\/:#]+$/.test(s)) return false; // identifiant, chemin, classe
  if (/^(https?:|mailto:|data:|var\(|#[0-9a-f]{3})/i.test(s)) return false;
  if (/[{};]\s*$/.test(s) && /:\s*[^ ]+;/.test(s)) return false; // CSS
  if (/^[A-Z0-9_]+$/.test(s)) return false; // CONSTANTE
  if (/^\.?[a-z][\w-]*(\s+\.?[a-z][\w-]*)*$/.test(s) && !/[àâçéèêëîïôûùüÿœ]/.test(s) && !/\s/.test(s)) return false;
  return true;
}

function fichiers(dossier) {
  const r = [];
  for (const e of readdirSync(dossier, { withFileTypes: true })) {
    const p = join(dossier, e.name);
    if (e.isDirectory()) r.push(...fichiers(p));
    else if (/\.(svelte|js)$/.test(e.name) && !IGNORER_FICHIERS.test(p)) r.push(p);
  }
  return r;
}

/** Textes d'un composant : nœuds texte (avec leurs trous), attributs affichés, chaînes du script. */
function textesSvelte(source) {
  const textes = [];
  let ast;
  try {
    ast = parse(source, { modern: true });
  } catch {
    return textes;
  }
  const visiter = (noeud) => {
    if (!noeud || typeof noeud !== "object") return;
    if (Array.isArray(noeud)) return noeud.forEach(visiter);
    if (noeud.type === "Fragment" && Array.isArray(noeud.nodes)) {
      // Texte et expressions voisins forment un seul nœud texte à l'exécution.
      let morceaux = [];
      const vider = () => {
        if (morceaux.some((m) => m.type === "Text" && /\p{L}/u.test(m.data))) {
          let n = 0;
          const cle = morceaux.map((m) => (m.type === "Text" ? m.data : `{${n++}}`)).join("");
          textes.push(cle);
          // Les morceaux littéraux seuls servent aussi (texte passé à un autre nœud).
        }
        morceaux = [];
      };
      for (const enfant of noeud.nodes) {
        if (enfant.type === "Text" || enfant.type === "ExpressionTag") morceaux.push(enfant);
        else {
          vider();
          visiter(enfant);
        }
      }
      vider();
      return;
    }
    if (noeud.type === "Attribute" && Array.isArray(noeud.value)) {
      const statique = noeud.value.every((v) => v.type === "Text");
      if (statique) {
        const v = noeud.value.map((x) => x.data).join("");
        if (ATTRIBUTS.has(noeud.name) || (!NON_AFFICHES.test(noeud.name) && (/[\s'’àâçéèêëîïôûùüœ]/.test(v) || /^[A-ZÀ-Ý]/.test(v)))) textes.push(v);
      } else if (ATTRIBUTS.has(noeud.name) && noeud.value.some((v) => v.type === "Text" && /\p{L}{2}/u.test(v.data))) {
        let n = 0;
        textes.push(noeud.value.map((m) => (m.type === "Text" ? m.data : `{${n++}}`)).join(""));
      }
    }
    for (const [k, v] of Object.entries(noeud)) {
      if (k === "parent" || k === "metadata") continue;
      if (v && typeof v === "object") visiter(v);
    }
  };
  visiter(ast.fragment);
  // Attributs non visités par Fragment (éléments)
  for (const m of source.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)) textes.push(...textesJs(m[1]));
  // Chaînes dans les expressions du gabarit ({cond ? "Oui" : "Non"}).
  const gabarit = source.replace(/<script[^>]*>[\s\S]*?<\/script>/g, "").replace(/<style[^>]*>[\s\S]*?<\/style>/g, "");
  for (const m of gabarit.matchAll(/\{([^{}]*(?:\{[^{}]*\}[^{}]*)*)\}/g)) textes.push(...textesJs(m[1]));
  return textes;
}

/** Chaînes littérales d'un code JS ("…", '…', `…${x}…`). */
export function textesJs(code) {
  const textes = [];
  const re = /"((?:[^"\\\n]|\\.)*)"|'((?:[^'\\\n]|\\.)*)'|`((?:[^`\\]|\\.)*)`/g;
  // On retire les commentaires pour ne pas relever leurs apostrophes.
  const propre = code.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:"'`\\])\/\/[^\n]*/g, "$1");
  for (const m of propre.matchAll(re)) {
    let t = m[1] ?? m[2];
    if (t === undefined) {
      let n = 0;
      t = m[3].replace(/\$\{(?:[^{}]|\{[^{}]*\})*\}/g, () => `{${n++}}`);
    }
    t = t.replace(/\\n/g, "\n").replace(/\\(["'`\\])/g, "$1");
    if (ressembleTexte(t) && (/\s/.test(t.trim()) || /^[A-ZÀ-Ý]/.test(t) || /[àâçéèêëîïôûùüœ]/.test(t))) textes.push(t);
  }
  return textes;
}

/** Retire les passages entre « traduction: ignorer » et « traduction: reprendre » (données factices…). */
const sansPassagesIgnores = (source) => source.replace(/\/\/ traduction: ignorer[\s\S]*?\/\/ traduction: reprendre/g, "");

/** Libellés renvoyés par le moteur (types de compte, moyens de paiement…) et affichés tels quels. */
function textesMoteur() {
  const textes = [];
  const dossier = join(RACINE, "..", "crates", "pointo-core", "src");
  for (const f of ["compte.rs", "operation.rs", "placement.rs"]) {
    const source = readFileSync(join(dossier, f), "utf8");
    for (const bloc of source.matchAll(/fn libelle\(self\)[^{]*\{([\s\S]*?)\n {4}\}/g)) {
      for (const m of bloc[1].matchAll(/=> "([^"]+)"/g)) textes.push(m[1]);
    }
  }
  return textes;
}

export function relever() {
  const tout = new Map();
  for (const f of fichiers(SRC)) {
    const source = sansPassagesIgnores(readFileSync(f, "utf8"));
    const liste = f.endsWith(".svelte") ? textesSvelte(source) : textesJs(source);
    for (const t of liste) {
      const cle = normaliserCle(t);
      if (!ressembleTexte(cle)) continue;
      if (!tout.has(cle)) tout.set(cle, new Set());
      tout.get(cle).add(relative(RACINE, f));
    }
  }
  for (const t of textesMoteur()) {
    if (!tout.has(t)) tout.set(t, new Set());
    tout.get(t).add("crates/pointo-core");
  }
  return tout;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const tout = relever();
  const args = process.argv.slice(2);
  if (args[0] === "--json") {
    console.log(JSON.stringify(Object.fromEntries([...tout].map(([k, v]) => [k, [...v]])), null, 1));
  } else {
    const { LANGUES } = await import("../src/lib/langues/index.js");
    const code = args[0] === "--manquants" ? args[1] : null;
    for (const l of LANGUES) {
      if (l.code === "fr" || (code && l.code !== code)) continue;
      const fichier = new URL(`../src/lib/langues/${l.code}.json`, import.meta.url);
      const textes = JSON.parse(readFileSync(fichier, "utf8"));
      const manquants = [...tout.keys()].filter((k) => !(k in textes));
      if (code) for (const k of manquants) console.log(JSON.stringify(k), "  ←", [...tout.get(k)].join(", "));
      console.log(`${l.code} : ${tout.size - manquants.length}/${tout.size} textes relevés traduits`);
    }
  }
}

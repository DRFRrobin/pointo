// Classement des résultats de la recherche universelle (Ctrl+K), sans dépendance à l'interface :
// testé par recherche.test.js.
const normal = (s) => String(s ?? "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
const mots = (s) => normal(s).split(/[^a-z0-9]+/).filter(Boolean);

/** Note d'une entrée pour les mots cherchés ; 0 si l'un d'eux est absent. Le libellé prime sur les mots-clés. */
export function noter(entree, recherche, traduire = (x) => x) {
  const cherches = normal(recherche).split(/\s+/).filter(Boolean);
  if (!cherches.length) return 1;
  const libelle = normal(`${entree.libelle} ${traduire(entree.libelle)}`);
  const duLibelle = mots(libelle);
  // Mots-clés et détail aussi dans la langue de l'interface (« budget », « rent »…).
  const aCote = [entree.mots, entree.detail, entree.groupe].filter(Boolean);
  const annexes = normal([...aCote, ...aCote.map(traduire)].join(" "));
  const desAnnexes = mots(annexes);
  let note = libelle.startsWith(cherches.join(" ")) ? 50 : 0;
  for (const m of cherches) {
    if (duLibelle.includes(m)) note += 40;
    else if (duLibelle.some((x) => x.startsWith(m))) note += 30;
    else if (libelle.includes(m)) note += 15;
    else if (desAnnexes.some((x) => x.startsWith(m))) note += 8;
    else if (m.length > 2 && annexes.includes(m)) note += 3;
    else return 0;
  }
  return note;
}

/**
 * Entrées à montrer : les meilleures d'abord, regroupées par rubrique (la rubrique du meilleur
 * résultat en tête). Sans recherche : les dernières utilisées, puis les entrées courantes.
 */
export function classer(entrees, recherche, { recentes = [], max = 14, traduire } = {}) {
  if (!recherche.trim()) {
    const deja = recentes.map((c) => entrees.find((e) => e.cle === c)).filter(Boolean);
    return [
      ...deja.map((e) => ({ ...e, groupe: "Récemment utilisés" })),
      ...entrees.filter((e) => !e.surRecherche && !deja.includes(e)),
    ].slice(0, max);
  }
  const notees = entrees
    .map((e, i) => ({ e, i, note: noter(e, recherche, traduire) }))
    .filter((x) => x.note > 0)
    .sort((a, b) => b.note - a.note || a.i - b.i)
    .slice(0, max);
  const rubriques = [...new Set(notees.map((x) => x.e.groupe))];
  return rubriques.flatMap((g) => notees.filter((x) => x.e.groupe === g).map((x) => x.e));
}

/** Dernières entrées utilisées, la plus récente en tête. */
export const retenir = (recentes, cle, max = 4) => (cle ? [cle, ...recentes.filter((c) => c !== cle)].slice(0, max) : recentes);

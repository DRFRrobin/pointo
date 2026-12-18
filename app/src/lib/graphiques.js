// Outils communs des graphiques : couleurs des séries et regroupement des petites parts en
// « Autres ». Les montants sont en centimes (négatifs pour les dépenses).

/** Couleur CSS de la série `i` (0 à 7) ; `null` ou au-delà : le gris d'« Autres ». */
export const couleur = (i) => (i == null || i < 0 || i > 7 ? "var(--serie-autres)" : `var(--serie-${i + 1})`);

/** « Alimentation : Supermarché » → « Alimentation ». */
export const racine = (libelle) => String(libelle ?? "").split(" : ")[0];

/** Additionne les lignes de même catégorie principale (`moyenne` suit si elle est connue). */
export function parRacine(lignes) {
  const t = new Map();
  for (const l of lignes) {
    const nom = racine(l.libelle);
    const p = t.get(nom) ?? { libelle: nom, centimes: 0, moyenne: 0, ids: [] };
    p.centimes += l.centimes;
    p.moyenne += l.moyenne ?? 0;
    if (l.categorie_id != null) p.ids.push(l.categorie_id);
    t.set(nom, p);
  }
  return [...t.values()].sort((a, b) => Math.abs(b.centimes) - Math.abs(a.centimes));
}

/**
 * Parts nommées et « Autres » : une part est nommée si elle pèse au moins `seuil` du total
 * (au plus `max` parts nommées ; si aucune n'atteint le seuil, les deux plus grosses). Chaque part
 * a son `rang` de couleur (la plus grosse : 0) ; « Autres » a `rang: null` et la liste de ce
 * qu'il regroupe.
 */
export function regrouper(lignes, seuil = 0.2, max = 5) {
  const tries = [...lignes].filter((l) => l.centimes).sort((a, b) => Math.abs(b.centimes) - Math.abs(a.centimes));
  const total = tries.reduce((s, l) => s + Math.abs(l.centimes), 0);
  if (!total) return { total: 0, parts: [] };
  let nommees = tries.filter((l) => Math.abs(l.centimes) / total >= seuil).slice(0, max);
  if (!nommees.length) nommees = tries.slice(0, 2);
  const reste = tries.slice(nommees.length);
  const parts = nommees.map((l, rang) => ({ ...l, rang, part: Math.abs(l.centimes) / total }));
  if (reste.length === 1) parts.push({ ...reste[0], rang: nommees.length, part: Math.abs(reste[0].centimes) / total });
  else if (reste.length) {
    const c = reste.reduce((s, l) => s + l.centimes, 0);
    parts.push({ libelle: `Autres (${reste.length})`, centimes: c, rang: null, part: Math.abs(c) / total, detail: reste.map((l) => l.libelle) });
  }
  return { total, parts };
}

/** Écart en % entre `valeur` et `reference` (valeurs absolues), arrondi ; `null` sans référence. */
export function ecart(valeur, reference) {
  const r = Math.abs(reference ?? 0);
  return r ? Math.round(((Math.abs(valeur) - r) / r) * 100) : null;
}

/** Trois graduations « rondes » entre 0 et `max` (1, 2 ou 5 × 10^n). */
export function graduations(max, nombre = 3) {
  if (!(max > 0)) return [];
  const brut = max / nombre;
  const p = 10 ** Math.floor(Math.log10(brut));
  const pas = [1, 2, 5, 10].map((k) => k * p).find((v) => v >= brut);
  return Array.from({ length: Math.floor(max / pas) }, (_, i) => (i + 1) * pas);
}

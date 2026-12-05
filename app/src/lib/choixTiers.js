// Liste du champ Tiers (ChoixTiers.svelte) : les tiers déjà employés sur le compte, ceux des
// opérations pointées en tête. Les variantes d'écriture (« Société Générale »,
// « SOCIETE GENERALE ») sont déjà regroupées par Pointo en une seule entrée.

/** Minuscules sans accents : « Société » → « societe ». */
export const normal = (s) => String(s ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase()
  .replace(/œ/g, "oe").replace(/æ/g, "ae").replace(/ß/g, "ss");

/** Clé de comparaison : lettres et chiffres seulement (comme `cle_tiers` côté Rust). */
export const cleTiers = (s) => normal(s).replace(/[^\p{L}\p{N}]/gu, "");

const POPULAIRES = 6;

/**
 * Options affichées pour la saisie `texte` (`saisi` : l'utilisateur a tapé depuis l'ouverture).
 * Chaque option : { nom, groupe?, nouveau?, ...tiers }.
 * Sans saisie : « Les plus pointés » (6), « Ce compte », puis « Autres comptes ».
 * Avec saisie : les tiers dont le nom (ou une variante) contient tous les mots tapés ; un mot
 * qui commence par la saisie passe devant, puis l'ordre de Pointo (pointés d'abord). En dernier,
 * « Nouveau tiers « … » » quand le texte ne correspond exactement à aucun tiers.
 */
export function optionsTiers(tiers, texte, saisi) {
  const q = saisi ? normal(String(texte ?? "").trim()) : "";
  if (!q) {
    const ici = tiers.filter((t) => t.usages > 0);
    const populaires = ici.slice(0, POPULAIRES);
    const reste = ici.slice(POPULAIRES);
    const ailleurs = tiers.filter((t) => !(t.usages > 0));
    return [
      ...populaires.map((t, i) => ({ ...t, groupe: i === 0 ? "Les plus utilisés sur ce compte" : null })),
      ...reste.map((t, i) => ({ ...t, groupe: i === 0 ? "Ce compte" : null })),
      ...ailleurs.map((t, i) => ({ ...t, groupe: i === 0 ? "Autres comptes" : null })),
    ];
  }
  const mots = q.split(/\s+/);
  const cle = cleTiers(texte);
  let exact = false;
  const trouves = tiers
    .map((t, rang) => {
      const formes = [t.nom, ...(t.variantes ?? [])];
      if (formes.some((f) => cleTiers(f) === cle)) {
        exact = true;
        return { t, score: 3, rang };
      }
      const noms = formes.map(normal);
      const n = noms.find((l) => mots.every((m) => l.includes(m)));
      if (n === undefined) return null;
      const debut = noms.some((l) => mots.every((m) => l.startsWith(m) || l.includes(` ${m}`)));
      return { t, score: debut ? 2 : 1, rang };
    })
    .filter(Boolean)
    .sort((a, b) => b.score - a.score || a.rang - b.rang)
    .map(({ t }) => t);
  const nom = String(texte).trim();
  return exact || !nom ? trouves : [...trouves, { nom, nouveau: true }];
}

/** Tiers connu dont l'écriture correspond au texte (accents, casse, espaces, ponctuation près). */
export function tiersCorrespondant(tiers, texte) {
  const cle = cleTiers(texte);
  if (!cle) return null;
  return tiers.find((t) => [t.nom, ...(t.variantes ?? [])].some((f) => cleTiers(f) === cle)) ?? null;
}

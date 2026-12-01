// Journal des modifications (Paramètres) : lecture du CHANGELOG.md embarqué dans l'application,
// pour qu'il s'affiche hors ligne. Fonctions pures, testées par `npm test`.

/**
 * Découpe le CHANGELOG en versions.
 * @returns {{ version: string, date: string | null, sections: { titre: string, elements: { texte: string, sous: string[] }[], paragraphes: string[] }[] }[]}
 * Les versions sont rendues dans l'ordre du fichier (la plus récente d'abord) ; « Non publié » est ignoré.
 */
export function lireJournal(texte) {
  const versions = [];
  let version = null;
  let section = null;
  let element = null;

  const nouvelleSection = (titre) => {
    section = { titre, elements: [], paragraphes: [] };
    version.sections.push(section);
    element = null;
  };

  for (const brute of texte.replace(/\r\n?/g, "\n").split("\n")) {
    const ligne = brute.trimEnd();
    const entete = /^## \[([^\]]+)\](?:\s*-\s*(.+))?$/.exec(ligne);
    if (entete) {
      const numero = entete[1].trim();
      if (!/^\d+\.\d+\.\d+/.test(numero)) {
        version = null;
        continue;
      }
      const date = /^\d{4}-\d{2}-\d{2}$/.test((entete[2] ?? "").trim()) ? entete[2].trim() : null;
      version = { version: numero, date, sections: [] };
      versions.push(version);
      section = null;
      element = null;
      continue;
    }
    if (!version || !ligne.trim()) continue;
    const titre = /^###\s+(.+)$/.exec(ligne);
    if (titre) {
      nouvelleSection(titre[1].trim());
      continue;
    }
    if (!section) nouvelleSection("");
    const puce = /^(\s*)[-*]\s+(.*)$/.exec(ligne);
    if (puce) {
      if (puce[1].length >= 2 && element) {
        element.sous.push(puce[2]);
      } else {
        element = { texte: puce[2], sous: [] };
        section.elements.push(element);
      }
      continue;
    }
    // Ligne de continuation : rattachée à la dernière puce (ou sous-puce), sinon paragraphe.
    const suite = ligne.trim();
    if (element && /^\s/.test(ligne)) {
      if (element.sous.length) element.sous[element.sous.length - 1] += " " + suite;
      else element.texte += " " + suite;
    } else {
      section.paragraphes.push(suite);
      element = null;
    }
  }

  for (const v of versions) v.sections = v.sections.filter((s) => s.elements.length || s.paragraphes.length);
  return versions;
}

/** Compare deux numéros de version « a.b.c » (négatif si a < b). */
export function comparerVersions(a, b) {
  const pa = String(a).split(/[.-]/).map((n) => parseInt(n, 10) || 0);
  const pb = String(b).split(/[.-]/).map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length, 3); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

/**
 * Versions arrivées depuis la dernière consultée : strictement après `derniereVue`, jusqu'à
 * `installee` incluse. Sans version vue (première consultation), rien n'est marqué comme nouveau.
 */
export function nouveautes(versions, derniereVue, installee) {
  if (!derniereVue) return new Set();
  return new Set(
    versions
      .map((v) => v.version)
      .filter((n) => comparerVersions(n, derniereVue) > 0 && (!installee || comparerVersions(n, installee) <= 0)),
  );
}

const ECHAPPER = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };

/**
 * Mise en forme d'une ligne du journal en HTML sûr : le texte est d'abord échappé, puis
 * `code`, **gras** et _italique_ sont rendus ; un [lien](…) garde seulement son texte
 * (l'application n'ouvre pas de navigateur depuis le journal).
 */
export function enLigne(texte) {
  let html = texte.replace(/[&<>"']/g, (c) => ECHAPPER[c]);
  const codes = [];
  html = html.replace(/`([^`]+)`/g, (_, c) => {
    codes.push(c);
    return `\u0000${codes.length - 1}\u0000`;
  });
  html = html
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[\s(])_(.+?)_(?=$|[\s.,;:)!?])/g, "$1<em>$2</em>")
    .replace(/\[([^\]]+)\]\([^)\s]+\)/g, "$1");
  return html.replace(/\u0000(\d+)\u0000/g, (_, i) => `<code>${codes[+i]}</code>`);
}

/** Date ISO « 2026-12-01 » en toutes lettres : « 1er décembre 2026 ». */
export function dateLisible(iso) {
  if (!iso) return "";
  const [a, m, j] = iso.split("-").map(Number);
  const mois = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"][m - 1];
  return `${j === 1 ? "1er" : j} ${mois} ${a}`;
}

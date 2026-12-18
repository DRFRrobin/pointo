// Rendu Markdown des réponses de l'assistant (onglet « Questions »), sans dépendance.
// Le texte est d'abord échappé : le modèle ne peut injecter aucune balise HTML. Pris en charge :
// titres, paragraphes, listes à puces ou numérotées, tableaux, citations, blocs de code, trait
// horizontal, gras, italique, code en ligne. Les liens sont rendus en texte (aucune navigation
// depuis la fenêtre de Pointo).

const echapper = (t) =>
  t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

/** Gras, italique, code et liens d'une ligne déjà découpée. */
export function enLigne(texte) {
  const codes = [];
  // Le caractère nul sert de repère aux morceaux de code : un texte (réponse IA) qui en
  // contiendrait ferait planter le rendu.
  let t = String(texte).replace(/\u0000/g, "").replace(/`([^`\n]+)`/g, (_, c) => {
    codes.push(c);
    return `\u0000${codes.length - 1}\u0000`;
  });
  t = echapper(t)
    .replace(/\[([^\]\n]+)\]\((?:[^()\s]|\([^()\s]*\))+\)/g, "$1")
    .replace(/\*\*(?=\S)(.+?)(?<=\S)\*\*/g, "<strong>$1</strong>")
    .replace(/__(?=\S)(.+?)(?<=\S)__/g, "<strong>$1</strong>")
    .replace(/(^|[^*\w])\*(?=[^\s*])(.+?)(?<=[^\s*])\*(?!\*)/g, "$1<em>$2</em>")
    .replace(/(^|[^_\w])_(?=[^\s_])(.+?)(?<=[^\s_])_(?![_\w])/g, "$1<em>$2</em>")
    .replace(/~~(?=\S)(.+?)(?<=\S)~~/g, "<del>$1</del>");
  return t.replace(/\u0000(\d+)\u0000/g, (_, i) => `<code>${echapper(codes[+i])}</code>`);
}

const PUCE = /^\s*[-*+•]\s+(.*)$/;
const NUMERO = /^\s*(\d{1,3})[.)]\s+(.*)$/;
const LIGNE_TABLEAU = /^\s*\|.*\|\s*$/;
const SEPARATEUR_TABLEAU = /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/;

const cellules = (ligne) =>
  ligne.trim().replace(/^\|/, "").replace(/\|$/, "").split("|").map((c) => c.trim());

/** Markdown → HTML sûr (voir l'en-tête du fichier). */
export function markdown(source) {
  const lignes = String(source ?? "").replace(/\r\n?/g, "\n").split("\n");
  const blocs = [];
  let i = 0;
  while (i < lignes.length) {
    const l = lignes[i];
    if (!l.trim()) { i++; continue; }

    // Bloc de code ```
    const cloture = /^\s*(```|~~~)/.exec(l);
    if (cloture) {
      const code = [];
      i++;
      while (i < lignes.length && !lignes[i].trim().startsWith(cloture[1])) code.push(lignes[i++]);
      i++;
      blocs.push(`<pre><code>${echapper(code.join("\n"))}</code></pre>`);
      continue;
    }

    const titre = /^\s*(#{1,6})\s+(.*?)\s*#*\s*$/.exec(l);
    if (titre) {
      const niveau = Math.min(titre[1].length + 2, 6);
      blocs.push(`<h${niveau}>${enLigne(titre[2])}</h${niveau}>`);
      i++;
      continue;
    }

    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(l)) { blocs.push("<hr>"); i++; continue; }

    // Tableau : une ligne d'en-tête, puis |---|---|
    if (LIGNE_TABLEAU.test(l) && SEPARATEUR_TABLEAU.test(lignes[i + 1] ?? "")) {
      const entete = cellules(l);
      const aligner = cellules(lignes[i + 1]).map((c) => (c.endsWith(":") ? (c.startsWith(":") ? "center" : "right") : ""));
      const style = (k) => (aligner[k] ? ` style="text-align:${aligner[k]}"` : "");
      i += 2;
      const corps = [];
      while (i < lignes.length && LIGNE_TABLEAU.test(lignes[i])) corps.push(cellules(lignes[i++]));
      blocs.push(
        `<div class="md-tableau"><table><thead><tr>${entete.map((c, k) => `<th${style(k)}>${enLigne(c)}</th>`).join("")}</tr></thead>` +
          `<tbody>${corps.map((r) => `<tr>${entete.map((_, k) => `<td${style(k)}>${enLigne(r[k] ?? "")}</td>`).join("")}</tr>`).join("")}</tbody></table></div>`,
      );
      continue;
    }

    if (/^\s*>/.test(l)) {
      const cite = [];
      while (i < lignes.length && /^\s*>/.test(lignes[i])) cite.push(lignes[i++].replace(/^\s*>\s?/, ""));
      blocs.push(`<blockquote>${markdown(cite.join("\n"))}</blockquote>`);
      continue;
    }

    // Listes (les lignes en retrait qui suivent un élément le prolongent).
    const puce = PUCE.test(l);
    if (puce || NUMERO.test(l)) {
      const motif = puce ? PUCE : NUMERO;
      const elements = [];
      const debut = puce ? 1 : +NUMERO.exec(l)[1];
      while (i < lignes.length) {
        const m = motif.exec(lignes[i]);
        if (m) { elements.push(puce ? m[1] : m[2]); i++; continue; }
        if (elements.length && /^\s{2,}\S/.test(lignes[i]) && !PUCE.test(lignes[i]) && !NUMERO.test(lignes[i])) {
          elements[elements.length - 1] += "\n" + lignes[i].trim();
          i++;
          continue;
        }
        break;
      }
      const lis = elements.map((e) => `<li>${e.split("\n").map(enLigne).join("<br>")}</li>`).join("");
      blocs.push(puce ? `<ul>${lis}</ul>` : `<ol${debut !== 1 ? ` start="${debut}"` : ""}>${lis}</ol>`);
      continue;
    }

    // Paragraphe : jusqu'à la ligne vide ou au prochain bloc.
    const para = [];
    while (
      i < lignes.length && lignes[i].trim() &&
      !/^\s*(```|~~~|#{1,6}\s|>)/.test(lignes[i]) && !PUCE.test(lignes[i]) && !NUMERO.test(lignes[i]) &&
      !(LIGNE_TABLEAU.test(lignes[i]) && SEPARATEUR_TABLEAU.test(lignes[i + 1] ?? ""))
    ) para.push(lignes[i++]);
    if (!para.length) { blocs.push(`<p>${enLigne(lignes[i++])}</p>`); continue; }
    blocs.push(`<p>${para.map(enLigne).join("<br>")}</p>`);
  }
  return blocs.join("");
}

/** Texte brut d'une réponse (bouton « Copier ») : sans les marques Markdown les plus visibles. */
export function texteBrut(source) {
  return String(source ?? "")
    .replace(/\*\*(.+?)\*\*/g, "$1")
    .replace(/__(.+?)__/g, "$1")
    .replace(/`([^`\n]+)`/g, "$1")
    .replace(/^\s*#{1,6}\s+/gm, "")
    .trim();
}

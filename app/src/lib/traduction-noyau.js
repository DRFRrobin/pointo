// Cœur de la traduction, sans dépendance au navigateur ni à Tauri (testé par node --test) :
// préparation d'un dictionnaire et traduction d'un texte, morceaux variables compris.

/** Prépare un dictionnaire : recherche directe, et motifs pour les clés à morceaux variables. */
export function preparer(textes = {}) {
  const exacts = new Map();
  const motifs = [];
  for (const [cle, valeur] of Object.entries(textes)) {
    if (typeof valeur !== "string" || !valeur) continue;
    // Clé identique à sa traduction : inutile, sauf pour un motif (« {0} (Alt+{1}) »), dont les
    // morceaux variables seront traduits.
    if (valeur === cle && !/\{\d+\}/.test(cle)) continue;
    if (/\{\d+\}/.test(cle)) {
      const ordre = [];
      const source = cle
        .split(/(\{\d+\})/)
        .map((m) => {
          const trou = /^\{(\d+)\}$/.exec(m);
          if (trou) {
            ordre.push(+trou[1]);
            return "([\\s\\S]*?)";
          }
          return m.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
        })
        .join("");
      const fixe = cle.replace(/\{\d+\}/g, "");
      const lettres = (fixe.match(/\p{L}/gu) ?? []).length;
      // Motif sans texte fixe (« {0} {1} ») ou collé au début d'un mot (« {0}le {1} ») : trop
      // large, il découperait n'importe quelle phrase. Ignoré.
      if (!lettres || /\}\p{Ll}/u.test(cle)) continue;
      // Motif à peine plus précis (« le {0} », « {0} sur {1} ») : réservé aux textes courts dont
      // les morceaux variables ne sont pas des bouts de phrase (voir traduireAvec).
      const faible = lettres < 5;
      motifs.push({ re: new RegExp(`^${source}$`), ordre, valeur, poids: fixe.length, faible });
    } else exacts.set(cle, valeur);
  }
  // Les motifs les plus précis (le plus de texte fixe) d'abord.
  motifs.sort((a, b) => b.poids - a.poids);
  return { exacts, motifs };
}

const resserrer = (t) => t.replace(/\s+/g, " ").trim();

/** Traduit un texte avec un dictionnaire préparé ; renvoie le texte tel quel s'il est inconnu. */
export function traduireAvec(dico, texte, profondeur = 0) {
  if (!dico || typeof texte !== "string" || !/\p{L}/u.test(texte)) return texte;
  const cle = resserrer(texte);
  if (!cle) return texte;
  const debut = /^\s*/.exec(texte)[0] ? " " : "";
  const fin = /\s*$/.exec(texte)[0] ? " " : "";
  const direct = dico.exacts.get(cle);
  if (direct !== undefined) return debut + direct + fin;
  if (profondeur > 2 || cle.length > 2000) return texte;
  // « tous les mois, le 5 » : découpé aux virgules seulement si chaque morceau se traduit
  // (une phrase française ordinaire ne passe pas ce filtre).
  if (cle.includes(", ") && profondeur < 2) {
    const parts = cle.split(", ");
    const traduits = parts.map((p) => traduireAvec(dico, p, profondeur + 1));
    if (traduits.every((x, i) => x !== parts[i] || !/\p{L}/u.test(parts[i]))) return debut + traduits.join(", ") + fin;
  }
  for (const m of dico.motifs) {
    if (m.faible && cle.length > 60) continue;
    const r = m.re.exec(cle);
    if (!r) continue;
    const morceaux = [];
    let phrase = false;
    m.ordre.forEach((n, i) => {
      morceaux[n] = traduireAvec(dico, r[i + 1], profondeur + 1);
      // « Le modèle n'a rien répondu » n'est pas « Le {0} » : un morceau de trois mots ou plus
      // resté tel quel est une phrase française, pas une donnée.
      if (morceaux[n] === r[i + 1] && r[i + 1].trim().split(/\s+/).length >= 3) phrase = true;
    });
    if (m.faible && phrase) continue;
    return debut + m.valeur.replace(/\{(\d+)\}/g, (tout, n) => morceaux[+n] ?? tout) + fin;
  }
  // Textes assemblés sans clé propre : « 40 % · Dans le budget », « Échéancier (Ctrl+5) ».
  // Chaque morceau est traduit séparément ; le texte reste tel quel si aucun ne l'est.
  const raccourci = /^(.*\S)( \((?:Ctrl|Alt|Maj|Shift)\+[^()]+\))$/.exec(cle);
  if (raccourci) {
    const avant = traduireAvec(dico, raccourci[1], profondeur + 1);
    if (avant !== raccourci[1]) return debut + avant + raccourci[2] + fin;
  }
  if (cle.includes(" · ")) {
    const parts = cle.split(" · ");
    const traduits = parts.map((p) => traduireAvec(dico, p, profondeur + 1));
    if (traduits.some((x, i) => x !== parts[i])) return debut + traduits.join(" · ") + fin;
  }
  return texte;
}

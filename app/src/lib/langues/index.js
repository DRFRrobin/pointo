// Langues de l'interface. Le français est la langue d'origine : les textes du code servent de
// clés, et chaque dictionnaire (en.json, es.json…) associe un texte français à sa traduction.
// Un texte absent d'un dictionnaire reste affiché en français.

/** Code, nom dans la langue elle-même, nom en français (pour la recherche des Paramètres). */
export const LANGUES = [
  { code: "fr", nom: "Français", francais: "français" },
  { code: "en", nom: "English", francais: "anglais" },
  { code: "es", nom: "Español", francais: "espagnol" },
  { code: "pt", nom: "Português", francais: "portugais" },
  { code: "ro", nom: "Română", francais: "roumain" },
  { code: "de", nom: "Deutsch", francais: "allemand" },
  { code: "it", nom: "Italiano", francais: "italien" },
  { code: "nl", nom: "Nederlands", francais: "néerlandais" },
];

export const LANGUE_PAR_DEFAUT = "fr";

/** Langue prise en charge la plus proche de celles du système (« en-GB » → « en »), sinon le français. */
export function langueDuSysteme(preferees = []) {
  for (const p of preferees) {
    const code = String(p ?? "").toLowerCase().split(/[-_]/)[0];
    if (LANGUES.some((l) => l.code === code)) return code;
  }
  return LANGUE_PAR_DEFAUT;
}

/** Code reconnu, sinon le français. */
export const langueValide = (code) => (LANGUES.some((l) => l.code === code) ? code : LANGUE_PAR_DEFAUT);

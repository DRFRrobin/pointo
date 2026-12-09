// Profil d'usage des ressources du PC (Paramètres › Mémoire et processeur) : libellés, résumé de
// la machine et affichage léger. Le choix du profil et la surveillance de la mémoire libre sont
// faits côté Rust (ressources.rs, memoire.rs).

export const CHOIX_RESSOURCES = [
  ["automatique", "Automatique", "Pointo choisit selon la mémoire et le processeur de ce PC, et se fait plus discret dès qu'un autre programme manque de mémoire."],
  ["econome", "Économe", "Le moins de mémoire possible : l'agent IA et la lecture des tickets s'arrêtent après 1 minute sans usage, animations et flous coupés. Pour un PC de 8 Go ou moins."],
  ["equilibre", "Équilibré", "L'agent IA s'arrête après 3 minutes sans usage, la lecture des tickets après 5 minutes ; tout est rendu quand la fenêtre est réduite."],
  ["confortable", "Confortable", "Pour un PC bien doté (24 Go et plus) : l'agent IA et la lecture des tickets restent prêts 20 minutes, pour des réponses plus rapides."],
];

export const NOMS_PROFILS = { econome: "Économe", equilibre: "Équilibré", confortable: "Confortable" };

const go = (mo) => (mo / 1024).toLocaleString("fr-FR", { maximumFractionDigits: mo >= 10 * 1024 ? 0 : 1 });

/** « 32 Go de mémoire, dont 19 Go libres · 12 cœurs » (ou null si la machine est inconnue). */
export function resumeMachine(vue) {
  const m = vue?.machine;
  if (!m?.ram_totale_mo) return null;
  return `${go(m.ram_totale_mo)} Go de mémoire, dont ${go(m.ram_libre_mo)} Go libres · ${m.coeurs} cœur${m.coeurs > 1 ? "s" : ""}`;
}

/** Phrase sur le profil en vigueur, avec la pénurie éventuelle. */
export function profilEnVigueur(vue) {
  if (!vue) return "";
  const nom = NOMS_PROFILS[vue.profil] ?? vue.profil;
  if (vue.penurie) return `${nom} pour le moment : la mémoire libre du PC est rare, Pointo rend ce qu'il peut.`;
  if (vue.choix === "automatique") return `${nom}, choisi d'après ce PC.`;
  return `${nom}, choisi par vous (Automatique choisirait : ${NOMS_PROFILS[vue.auto] ?? vue.auto}).`;
}

/** Affichage léger (PC modeste ou mémoire rare) : appliqué à la racine du document. */
export function appliquerAffichageLeger(vue, racine = globalThis.document?.documentElement) {
  if (racine) racine.dataset.leger = vue?.affichage_leger ? "oui" : "non";
}

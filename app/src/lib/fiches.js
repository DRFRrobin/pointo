// Pointo en ligne : un tableau trop large pour un téléphone devient une liste de fiches (web.css).
// Chaque cellule reçoit le nom de sa colonne, relu quand les lignes ou la langue changent.
import { versionWeb } from "./web.js";

export function enFiches(table) {
  if (!versionWeb) return;
  table.classList.add("en-fiches");
  const nommer = () => {
    const titres = [...(table.tHead?.rows[0]?.cells ?? [])].map((c) => c.textContent.trim());
    for (const ligne of table.tBodies[0]?.rows ?? [])
      [...ligne.cells].forEach((c, i) => {
        if (titres[i] && c.colSpan === 1) {
          if (c.dataset.titre !== titres[i]) c.dataset.titre = titres[i];
        } else delete c.dataset.titre;
      });
  };
  nommer();
  const suivi = new MutationObserver(nommer);
  suivi.observe(table, { childList: true, subtree: true, characterData: true });
  return () => suivi.disconnect();
}

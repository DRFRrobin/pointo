// Garde contre la double exécution d'une action d'écriture : un double appui sur Entrée ou un
// double-clic sur « Enregistrer » partait deux fois et créait deux opérations identiques
// (la fenêtre de chargement n'arrive qu'après 500 ms, et pas pour ces commandes).

/** Enveloppe `action` : tant qu'un appel est en cours, les suivants sont ignorés. */
export function sansDoublon(action) {
  let enCours = false;
  return async function (...args) {
    if (enCours) return undefined;
    enCours = true;
    try {
      return await action.apply(this, args);
    } finally {
      enCours = false;
    }
  };
}

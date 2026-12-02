// Décisions de navigation sans dépendance à Svelte (testées par navigation.test.js).

/**
 * Que doit faire un registre déjà affiché quand le compte actif change ailleurs (barre latérale,
 * Accueil, Ctrl+K, Précédent / Suivant) ?
 * - "rien" : c'est déjà le compte affiché, ou aucun compte n'est choisi ;
 * - "basculer" : le compte est dans la liste chargée, on l'affiche tout de suite ;
 * - "recharger" : compte inconnu de la liste (créé ou rouvert entre-temps) : on relit les comptes.
 */
export function suiteCompteActif(actif, affiche, comptes) {
  if (actif == null || actif === affiche) return "rien";
  return comptes.some((c) => c.id === actif) ? "basculer" : "recharger";
}

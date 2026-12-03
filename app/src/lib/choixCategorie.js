// Navigation au clavier dans la liste de catégories (ChoixCategorie.svelte).

/**
 * Nouvel indice actif après Tab (descend) ou Maj+Tab (remonte), en bouclant comme les flèches.
 * Renvoie null quand Tab doit garder son rôle habituel (passer au champ suivant) :
 * liste fermée ou vide, ou liste ouverte par le seul passage du curseur (on n'a ni cliqué,
 * ni tapé, ni utilisé les flèches), pour que Tab traverse le formulaire comme avant.
 */
export function indiceApresTab({ ouvert, parcours, actif, n, arriere }) {
  if (!ouvert || !parcours || n <= 0) return null;
  return (actif + (arriere ? n - 1 : 1)) % n;
}

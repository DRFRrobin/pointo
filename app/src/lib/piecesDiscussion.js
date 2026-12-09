// Vignettes des photos envoyées à l'IA : lues une seule fois par chemin, puis gardées en mémoire
// (le fil se redessine à chaque réponse ; relire la photo à chaque fois serait inutile).

const VIGNETTES_MAX = 60;
const cache = new Map(); // chemin → Promise<URL>

/** Vignette d'une photo (promesse partagée ; un échec n'est pas gardé, pour réessayer plus tard). */
export function vignettePiece(chemin, lire) {
  if (cache.has(chemin)) {
    const p = cache.get(chemin);
    cache.delete(chemin);
    cache.set(chemin, p); // la plus récemment vue passe en dernier
    return p;
  }
  const p = Promise.resolve()
    .then(() => lire(chemin))
    .catch((e) => {
      cache.delete(chemin);
      throw e;
    });
  cache.set(chemin, p);
  while (cache.size > VIGNETTES_MAX) cache.delete(cache.keys().next().value);
  return p;
}

/** Vide le cache (changement de fichier de comptes ; tests). */
export function oublierVignettes() {
  cache.clear();
}

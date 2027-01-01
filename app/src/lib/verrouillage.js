// Verrouillage d'un fichier protégé après un temps sans activité (clavier, souris, doigt).
// L'heure est comparée à chaque signe : une minuterie seule s'arrête pendant la veille du PC,
// et le premier geste au réveil ne doit pas prolonger un délai déjà dépassé.

/** Délais proposés, en minutes (0 = jamais). */
export const DELAIS_VERROUILLAGE = [0, 1, 5, 10, 15, 30, 60];
export const DELAI_VERROUILLAGE = 15;

/** Délai utilisable : une valeur inconnue (réglage abîmé) revient au délai par défaut. */
export const delaiValide = (m) => (DELAIS_VERROUILLAGE.includes(m) ? m : DELAI_VERROUILLAGE);

/**
 * Suit l'inactivité. `minutes()` donne le délai en cours ; `maintenant()` l'heure en ms.
 * `activite()` renvoie faux, sans rien prolonger, si le délai était déjà écoulé.
 */
export function suiviInactivite(minutes, maintenant = Date.now) {
  let dernier = maintenant();
  const ecoule = () => {
    const m = delaiValide(minutes());
    return m > 0 && maintenant() - dernier >= m * 60_000;
  };
  return {
    ecoule,
    activite() {
      if (ecoule()) return false;
      dernier = maintenant();
      return true;
    },
    repartir() {
      dernier = maintenant();
    },
  };
}

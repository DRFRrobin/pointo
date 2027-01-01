// Écrans chargés à la demande : au lancement, seuls l'écran de démarrage, l'Accueil et le
// registre sont lus ; chacun des autres ne l'est qu'à sa première ouverture.
const CHARGEURS = {
  parametres: () => import("../Parametres.svelte"),
  exports: () => import("../Exports.svelte"),
  rapports: () => import("../Rapports.svelte"),
  budgets: () => import("../Budgets.svelte"),
  chiffrement: () => import("../Chiffrement.svelte"),
  assistant: () => import("../Assistant.svelte"),
  placements: () => import("../Placements.svelte"),
  pret: () => import("../Pret.svelte"),
  rapprochement: () => import("../Rapprochement.svelte"),
  echeances: () => import("../Echeances.svelte"),
  import: () => import("../Import.svelte"),
  categories: () => import("../CategoriesTiers.svelte"),
  regles: () => import("../Regles.svelte"),
  taux: () => import("../Taux.svelte"),
  comptes: () => import("../Comptes.svelte"),
};

/** Garde chaque chargement réussi ; un échec (connexion coupée) est oublié, pour pouvoir réessayer. */
export function memoriser(chargeurs) {
  const charges = new Map();
  return (nom) => {
    if (!charges.has(nom)) {
      const promesse = chargeurs[nom]().then((m) => m.default);
      charges.set(nom, promesse);
      promesse.catch(() => charges.delete(nom));
    }
    return charges.get(nom);
  };
}

/** Composant d'un écran (promesse, toujours la même une fois l'écran chargé). */
export const chargerEcran = memoriser(CHARGEURS);

/**
 * Pointo en ligne : une fois la page affichée, les autres écrans sont lus en arrière-plan. Ils
 * restent ainsi utilisables sans connexion, ou si le site est mis à jour pendant ce temps.
 */
export async function prechargerEcrans() {
  for (const nom of Object.keys(CHARGEURS)) await chargerEcran(nom).catch(() => {});
}

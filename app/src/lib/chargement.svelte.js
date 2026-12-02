// Actions longues en cours (ouverture, import, lecture d'un ticket, export…). La fenêtre
// `Chargement.svelte` ne s'affiche que si l'une d'elles dure plus d'une demi-seconde.

let suivant = 0;
export const chargement = $state({ taches: [] });

/** Déclare une action longue ; renvoie la fonction qui la termine. */
/** `annuler` (facultatif) : arrête l'action ; la fenêtre affiche alors « Annuler » et Échap. */
export function commencer(message, annuler = null) {
  const id = ++suivant;
  chargement.taches.push({ id, message, recus: null, total: null, debut: Date.now(), annuler, annulee: false });
  return () => {
    const i = chargement.taches.findIndex((t) => t.id === id);
    if (i >= 0) chargement.taches.splice(i, 1);
  };
}

/** Avancement connu (octets reçus sur total) de l'action la plus récente portant ce message. */
export function avancer(message, recus, total) {
  const t = chargement.taches.findLast((t) => t.message === message);
  if (t) {
    t.recus = recus;
    t.total = total ?? null;
  }
}

/** Exécute `travail` avec la fenêtre de chargement si cela prend du temps. */
export async function avecChargement(message, travail) {
  const fin = commencer(message);
  try {
    return await travail();
  } finally {
    fin();
  }
}

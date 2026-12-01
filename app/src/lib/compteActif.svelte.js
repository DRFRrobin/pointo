// Compte actif partagé par le registre, l'import et le rapprochement : choisi une fois, il suit
// d'un écran à l'autre (et depuis l'accueil, la barre latérale ou Ctrl+K, un clic sur un compte
// l'ouvre dans le registre).

export const compteActif = $state({ id: null });

/** Compte à afficher parmi `comptes` : le compte actif s'il y est, sinon le premier. */
export function choisirCompte(comptes) {
  const id = comptes.some((c) => c.id === compteActif.id) ? compteActif.id : (comptes[0]?.id ?? null);
  compteActif.id = id;
  return id;
}

// Demandes passées d'un écran à un autre (palette Ctrl+K, Accueil, rapports) : l'écran visé les
// prend à son ouverture. Exemples : { nom: "operation", valeur: 42 } sélectionne l'opération 42
// dans le registre ; « saisie », « rapprocher », « nouvelle-echeance », « nouveau-compte ».
export const demande = $state({ nom: null, valeur: null });

export function demander(nom, valeur = true) {
  demande.nom = nom;
  demande.valeur = valeur;
}

/** Prend la demande `nom` si elle est en attente (et l'efface) ; sinon undefined. */
export function prendre(nom) {
  if (demande.nom !== nom) return undefined;
  const v = demande.valeur;
  demande.nom = null;
  demande.valeur = null;
  return v;
}

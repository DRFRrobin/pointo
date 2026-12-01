// Compte actif partagé par le registre, l'import et le rapprochement : choisi une fois, il suit
// d'un écran à l'autre (et depuis l'accueil, un clic sur un compte l'ouvre dans le registre).

export const compteActif = $state({ id: null });

/** Compte à afficher parmi `comptes` : le compte actif s'il y est, sinon le premier. */
export function choisirCompte(comptes) {
  const id = comptes.some((c) => c.id === compteActif.id) ? compteActif.id : (comptes[0]?.id ?? null);
  compteActif.id = id;
  return id;
}

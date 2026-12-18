// Confirmations brèves (« Échéance payée », « Opération supprimée »), affichées par Annonces.svelte
// sous la barre bleue, sans décaler la page. Une seule à la fois : la dernière remplace la précédente.
export const annonce = $state({ id: 0, texte: "", genre: "succes", action: null });

let annulerDerniere = null;
/** App.svelte donne ici son « Annuler » (le même que Ctrl+Z). */
export function brancherAnnuler(f) {
  annulerDerniere = f;
}

/** `genre` : « succes », « info » ou « erreur ». `action` : { libelle, faire }. */
export function annoncer(texte, { genre = "succes", action = null } = {}) {
  Object.assign(annonce, { id: annonce.id + 1, texte, genre, action });
}

/** Confirmation d'une modification, avec un bouton « Annuler ». */
export function annoncerAnnulable(texte) {
  annoncer(texte, { action: annulerDerniere && { libelle: "Annuler", faire: annulerDerniere } });
}

export function fermerAnnonce() {
  annonce.texte = "";
  annonce.action = null;
}

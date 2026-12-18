// Erreurs de la mise en relation côté Pointo, en phrases lisibles (le protocole de la liaison
// est dans site/envoi/protocole.js, partagé avec la page du téléphone).

/** Téléphones reliés en même temps, au plus. */
export const LIAISONS_MAX = 3;

/** Erreur de PeerJS côté Pointo, en phrase lisible. */
export function messageErreurPeer(type) {
  switch (type) {
    case "unavailable-id":
      return "Ce code est encore réservé par une liaison précédente ; Pointo réessaie. Si cela dure, cliquez sur « Nouveau code ».";
    case "network":
    case "server-error":
    case "socket-error":
    case "socket-closed":
    case "disconnected":
      return "Service de mise en relation injoignable. Vérifiez la connexion Internet du PC ; Pointo réessaie tout seul.";
    case "browser-incompatible":
    case "webrtc":
      return "La fenêtre de Pointo ne peut pas ouvrir de liaison directe (WebRTC) sur ce PC.";
    default:
      return "La mise en relation a échoué ; Pointo réessaie. Si cela dure, cliquez sur « Nouveau code ».";
  }
}

/**
 * Vrai si le refus d'une photo par Pointo est définitif (le fichier lui-même ne va pas) : le
 * téléphone la retire alors de sa file. Un refus passager (réception arrêtée, disque plein,
 * PDF arrivé incomplet, erreur imprévue) la laisse sur le téléphone, souvent sa seule copie,
 * pour un nouvel essai.
 */
export function refusDefinitif(raison) {
  return /trop volumineux|ni une photo|illisible ou abîmée|trop petite|trop grande/i.test(String(raison ?? ""));
}

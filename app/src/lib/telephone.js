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

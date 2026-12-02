// Messages de la liaison avec la page « Envoyer des tickets » du téléphone (site/envoi). Tout ce
// qui arrive par la liaison est vérifié ici avant d'aller plus loin.
//
// Téléphone → Pointo : { t: "photo", n, data } (photo chiffrée avec la clé dérivée du code).
// Pointo → téléphone : { t: "bienvenue", restant_s, restantes }, { t: "ok", n },
//                      { t: "refus", n, raison }, { t: "fin" }.

/** Taille maximale d'une photo chiffrée (comme pointo-telephone). */
export const TAILLE_MAX = 10 * 1024 * 1024;
/** Téléphones reliés en même temps, au plus. */
export const LIAISONS_MAX = 3;

/** Photo reçue, vérifiée : `{ n, octets }`, ou `{ n, refus }` si elle est invalide, ou null. */
export function lirePhoto(m) {
  if (!m || typeof m !== "object" || m.t !== "photo") return null;
  if (!Number.isInteger(m.n) || m.n < 0 || m.n >= 1e9) return null;
  let octets = null;
  if (m.data instanceof ArrayBuffer) octets = new Uint8Array(m.data);
  else if (ArrayBuffer.isView(m.data)) octets = new Uint8Array(m.data.buffer, m.data.byteOffset, m.data.byteLength);
  if (!octets || octets.byteLength === 0) return { n: m.n, refus: "Photo vide ou illisible." };
  if (octets.byteLength > TAILLE_MAX) return { n: m.n, refus: "Photo trop volumineuse." };
  return { n: m.n, octets };
}

/** Erreur de PeerJS côté Pointo, en phrase lisible. */
export function messageErreurPeer(type) {
  switch (type) {
    case "unavailable-id":
      return "Ce code est déjà utilisé : cliquez sur « Nouveau code ».";
    case "network":
    case "server-error":
    case "socket-error":
    case "socket-closed":
    case "disconnected":
      return "Service de mise en relation injoignable. Vérifiez la connexion Internet du PC ; Pointo réessaie.";
    case "browser-incompatible":
    case "webrtc":
      return "La fenêtre de Pointo ne peut pas ouvrir de liaison directe (WebRTC) sur ce PC.";
    default:
      return "La mise en relation a échoué. Cliquez sur « Nouveau code ».";
  }
}

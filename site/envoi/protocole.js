// Protocole de la liaison téléphone ↔ Pointo, partagé par la page du téléphone (site/envoi) et
// par la fenêtre de Pointo (app/src/lib/telephone.svelte.js, qui importe ce fichier). Tout ce
// qui arrive par la liaison est vérifié ici avant d'aller plus loin.
//
// Une photo (déjà chiffrée avec la clé dérivée du code) est envoyée par morceaux, avec un
// identifiant tiré au hasard sur le téléphone :
//   téléphone → Pointo : { t: "debut", id, taille, total }, puis { t: "morceau", id, i, data }
//   Pointo → téléphone : { t: "pret", id, recus } (morceaux déjà reçus : reprise après coupure),
//                        { t: "recu", id, recus } (accusé régulier), puis { t: "ok", id } ou
//                        { t: "refus", id, raison }.
// Le téléphone garde la photo tant qu'il n'a pas reçu « ok » ou « refus » : après une coupure,
// il la renvoie à partir du dernier morceau reçu. Pointo reconnaît une photo déjà rangée à son
// identifiant et ne la range pas deux fois.
// Le reste : { t: "bienvenue", restant_s, restantes }, { t: "ping" } / { t: "pong" }, { t: "fin" }.

/** Taille maximale d'une photo chiffrée (comme pointo-telephone). */
export const TAILLE_MAX = 25 * 1024 * 1024;
/** Taille d'un morceau : sous le seuil où PeerJS redécoupe lui-même les messages. */
export const MORCEAU = 15_000;
/** Morceaux envoyés d'avance sans accusé, et fréquence des accusés. */
export const FENETRE = 64;
export const ACCUSE_TOUS_LES = 16;
/** Signe de vie : envoyé toutes les 4 s ; sans nouvelles depuis 15 s, la liaison est morte. */
export const PING_MS = 4_000;
export const SILENCE_MAX_MS = 15_000;
/** Photos en cours de réception en même temps, au plus (côté Pointo). */
export const RECEPTIONS_MAX = 4;

const entier = (x, max = 1e9) => Number.isInteger(x) && x >= 0 && x < max;
const identifiant = (x) => typeof x === "string" && /^[A-Za-z0-9_-]{16,64}$/.test(x);

/** Nombre de morceaux d'une photo de `taille` octets. */
export const nombreMorceaux = (taille) => Math.max(1, Math.ceil(taille / MORCEAU));

/** i-ème morceau d'une photo. */
export const morceau = (octets, i) => octets.subarray(i * MORCEAU, Math.min(octets.length, (i + 1) * MORCEAU));

/** Identifiant aléatoire d'une photo (128 bits, en hexadécimal). */
export function nouvelIdentifiant() {
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (o) => o.toString(16).padStart(2, "0")).join("");
}

function enOctets(data) {
  if (data instanceof ArrayBuffer) return new Uint8Array(data);
  if (ArrayBuffer.isView(data)) return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
  return null;
}

/** Message du téléphone, vérifié (côté Pointo), ou null. */
export function lireDuTelephone(m) {
  if (!m || typeof m !== "object") return null;
  switch (m.t) {
    case "ping":
      return { t: "ping" };
    case "debut":
      if (!identifiant(m.id) || !entier(m.taille, TAILLE_MAX + 1) || m.taille === 0) return null;
      if (m.total !== nombreMorceaux(m.taille)) return null;
      return { t: "debut", id: m.id, taille: m.taille, total: m.total };
    case "morceau": {
      const data = enOctets(m.data);
      if (!identifiant(m.id) || !entier(m.i) || !data || data.byteLength === 0 || data.byteLength > MORCEAU) return null;
      return { t: "morceau", id: m.id, i: m.i, data };
    }
    default:
      return null;
  }
}

/** Message de Pointo, vérifié (côté téléphone), ou null. */
export function lireDePointo(m) {
  if (!m || typeof m !== "object") return null;
  switch (m.t) {
    case "bienvenue":
      return entier(m.restant_s) && entier(m.restantes) ? { t: m.t, restant_s: m.restant_s, restantes: m.restantes } : null;
    case "pret":
    case "recu":
      return identifiant(m.id) && entier(m.recus) ? { t: m.t, id: m.id, recus: m.recus } : null;
    case "ok":
      return identifiant(m.id) ? { t: m.t, id: m.id } : null;
    case "refus":
      // `definitif` absent (ancien Pointo) : refus définitif, comme avant.
      return identifiant(m.id)
        ? { t: m.t, id: m.id, raison: String(m.raison ?? "Photo refusée.").slice(0, 200), definitif: m.definitif !== false }
        : null;
    case "pong":
    case "fin":
      return { t: m.t };
    default:
      return null;
  }
}

/**
 * Photos en cours de réception (côté Pointo). Les morceaux arrivent dans l'ordre sur une même
 * liaison ; après une coupure, le téléphone reprend à `recus`. Une photo commencée et
 * abandonnée est oubliée au bout d'une heure, ou dès qu'il en faut la place.
 */
export class Receptions {
  constructor(maintenant = () => Date.now()) {
    this.maintenant = maintenant;
    this.enCours = new Map(); // id → { taille, total, morceaux: [], recus, vu }
  }

  /** Début (ou reprise) d'une photo : renvoie le nombre de morceaux déjà reçus. */
  debut({ id, taille, total }) {
    this.nettoyer();
    let r = this.enCours.get(id);
    if (r && (r.taille !== taille || r.total !== total)) {
      this.enCours.delete(id);
      r = null;
    }
    if (!r) {
      if (this.enCours.size >= RECEPTIONS_MAX) {
        const plusVieux = [...this.enCours.entries()].sort((a, b) => a[1].vu - b[1].vu)[0][0];
        this.enCours.delete(plusVieux);
      }
      r = { taille, total, morceaux: [], recus: 0, vu: this.maintenant() };
      this.enCours.set(id, r);
    }
    r.vu = this.maintenant();
    return r.recus;
  }

  /**
   * Ajoute un morceau. Renvoie `{ recus }`, `{ recus, octets }` quand la photo est complète
   * (elle est alors oubliée), ou null si le morceau est inattendu (photo inconnue, hors
   * d'ordre : le téléphone reprendra à `recus`).
   */
  ajouter({ id, i, data }) {
    const r = this.enCours.get(id);
    if (!r || i !== r.recus || i >= r.total) return r ? { recus: r.recus, hors_ordre: true } : null;
    const attendu = i === r.total - 1 ? r.taille - i * MORCEAU : MORCEAU;
    if (data.byteLength !== attendu) return { recus: r.recus, hors_ordre: true };
    r.morceaux.push(data.slice());
    r.recus += 1;
    r.vu = this.maintenant();
    if (r.recus < r.total) return { recus: r.recus };
    this.enCours.delete(id);
    const octets = new Uint8Array(r.taille);
    let position = 0;
    for (const m of r.morceaux) {
      octets.set(m, position);
      position += m.byteLength;
    }
    return { recus: r.recus, octets };
  }

  nettoyer() {
    const limite = this.maintenant() - 3_600_000;
    for (const [id, r] of this.enCours) if (r.vu < limite) this.enCours.delete(id);
  }
}

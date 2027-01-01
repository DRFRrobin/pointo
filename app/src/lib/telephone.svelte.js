// Réception des photos du téléphone, côté fenêtre de Pointo. La fenêtre s'enregistre auprès du
// service public de mise en relation PeerJS sous l'identifiant dérivé du code (calculé par
// Rust), puis accepte les liaisons WebRTC directes de la page du téléphone. Chaque photo arrive
// chiffrée, par morceaux acquittés (site/envoi/protocole.js) ; complète, elle est passée à
// Rust, qui la déchiffre, la vérifie et la range dans la file des tickets reçus.
//
// Fiabilité : la réception continue fenêtre « Envoyer depuis le téléphone » fermée ; elle
// reprend d'elle-même au lancement de Pointo si la session est encore ouverte (même code) ;
// le service de mise en relation est rappelé tant qu'il le faut ; une liaison muette est
// coupée pour que le téléphone en rouvre une. Une photo n'est acquittée qu'une fois rangée.
import {
  demarrerEnvoiTelephone, etatEnvoiTelephone, arreterEnvoiTelephone, recevoirPhotoTelephone,
} from "./api.js";
import { messageErreurPeer, refusDefinitif, LIAISONS_MAX } from "./telephone.js";
import { Receptions, lireDuTelephone, ACCUSE_TOUS_LES, SILENCE_MAX_MS } from "../../../site/envoi/protocole.js";

export const telephone = $state({
  vue: null,
  /** "arret" | "attente" (prêt, aucun téléphone relié) | "relie" | "erreur" */
  statut: "arret",
  erreur: "",
  telephones: 0,
  /** Photo en cours de réception : part reçue, de 0 à 1 (null si aucune). */
  progression: null,
  /** Les photos vont à la discussion avec l'IA (et non à la file du registre). */
  versDiscussion: false,
});

let peer = null;
/** Bibliothèque PeerJS, lue seulement quand une session s'ouvre ou reprend. */
let Peer = null;
async function chargerPeer() {
  Peer ??= (await import("peerjs")).Peer;
}
const liaisons = new Map(); // liaison → instant du dernier message
const receptions = new Receptions();
let minuterie = null;
let surveillance = null;
let rappel = null;
let essais = 0;
const abonnes = new Set();
// Qui reçoit les photos : null = la file des tickets reçus du registre (par défaut) ; sinon une
// fonction (chemin) => Promise, branchée par la discussion avec l'IA qui a ouvert la fenêtre.
let preneur = null;

/** Les photos qui arrivent vont à `rappel(chemin)` (discussion avec l'IA), ou à la file du
 *  registre si `rappel` est null. La session et le code restent les mêmes. */
export function destiner(rappel) {
  preneur = rappel;
  telephone.versDiscussion = !!rappel;
}

/** Prévient les écrans (registre, fenêtre) qu'une photo est arrivée ou que l'état a changé. */
export function surChangement(rappelEcran) {
  abonnes.add(rappelEcran);
  return () => abonnes.delete(rappelEcran);
}
function prevenir() {
  for (const r of abonnes) r();
}

export async function actualiser() {
  telephone.vue = await etatEnvoiTelephone();
  if (!telephone.vue.en_marche && peer) fermer(true);
  return telephone.vue;
}

function fermer(prevenirTelephones) {
  clearInterval(minuterie);
  clearInterval(surveillance);
  clearTimeout(rappel);
  minuterie = surveillance = rappel = null;
  for (const l of liaisons.keys()) {
    try {
      if (prevenirTelephones && l.open) l.send({ t: "fin" });
    } catch {}
    setTimeout(() => l.close(), 300);
  }
  liaisons.clear();
  const p = peer;
  peer = null;
  setTimeout(() => p?.destroy(), 400);
  telephone.statut = "arret";
  telephone.telephones = 0;
  telephone.progression = null;
}

function envoyer(liaison, message) {
  try {
    if (liaison.open) liaison.send(message);
  } catch {}
}

function accueillir(liaison) {
  if (liaisons.size >= LIAISONS_MAX) {
    // La plus ancienne liaison muette laisse sa place (téléphone revenu après une coupure).
    const [plusVieille] = [...liaisons.entries()].sort((a, b) => a[1] - b[1])[0];
    plusVieille.close();
    liaisons.delete(plusVieille);
  }
  liaisons.set(liaison, Date.now());
  let file = Promise.resolve(); // une photo complète à la fois vers Rust, dans l'ordre
  liaison.on("open", () => {
    liaisons.set(liaison, Date.now());
    telephone.telephones = liaisons.size;
    telephone.statut = "relie";
    const v = telephone.vue;
    envoyer(liaison, { t: "bienvenue", restant_s: v?.restant_s ?? 0, restantes: Math.max(0, (v?.photos_max ?? 0) - (v?.recues ?? 0)) });
    prevenir();
  });
  liaison.on("data", (brut) => {
    liaisons.set(liaison, Date.now());
    const m = lireDuTelephone(brut);
    if (!m) return;
    if (m.t === "ping") return envoyer(liaison, { t: "pong" });
    if (m.t === "debut") {
      const recus = receptions.debut(m);
      telephone.progression = recus / m.total;
      return envoyer(liaison, { t: "pret", id: m.id, recus });
    }
    const r = receptions.ajouter(m);
    if (!r) return envoyer(liaison, { t: "pret", id: m.id, recus: 0 });
    if (r.hors_ordre) return envoyer(liaison, { t: "pret", id: m.id, recus: r.recus });
    if (!r.octets) {
      if (r.recus % ACCUSE_TOUS_LES === 0) {
        envoyer(liaison, { t: "recu", id: m.id, recus: r.recus });
        const enCours = receptions.enCours.get(m.id);
        telephone.progression = enCours ? r.recus / enCours.total : null;
      }
      return;
    }
    // Photo complète : acquittée seulement une fois rangée par Rust.
    file = file.then(async () => {
      try {
        const chemin = await recevoirPhotoTelephone(m.id, r.octets);
        envoyer(liaison, { t: "ok", id: m.id });
        // Une photo renvoyée (déjà prise) n'est plus dans la file : le preneur l'ignore.
        if (preneur) await preneur(chemin).catch(() => {});
      } catch (e) {
        envoyer(liaison, { t: "refus", id: m.id, raison: String(e), definitif: refusDefinitif(String(e)) });
      }
      telephone.progression = null;
      await actualiser().catch(() => {});
      prevenir();
    });
  });
  liaison.on("close", () => {
    liaisons.delete(liaison);
    telephone.telephones = liaisons.size;
    telephone.progression = null;
    if (peer && !liaisons.size) telephone.statut = "attente";
    prevenir();
  });
  liaison.on("error", () => liaison.close());
}

/** (Ré)enregistrement auprès du service de mise en relation, avec attente croissante. */
function ecouter(pair) {
  clearTimeout(rappel);
  const p = new Peer(pair, { debug: 0 });
  peer = p;
  p.on("open", () => {
    if (peer !== p) return;
    essais = 0;
    telephone.statut = liaisons.size ? "relie" : "attente";
    telephone.erreur = "";
    prevenir();
  });
  p.on("connection", (l) => peer === p && accueillir(l));
  p.on("disconnected", () => {
    // Les liaisons ouvertes continuent ; on se réenregistre pour en accepter d'autres.
    if (peer === p && !p.destroyed) rappel = setTimeout(() => peer === p && !p.destroyed && p.reconnect(), 2000);
  });
  p.on("error", (e) => {
    if (peer !== p) return;
    telephone.erreur = messageErreurPeer(e.type);
    if (!liaisons.size) telephone.statut = "erreur";
    prevenir();
    // Identifiant encore tenu par l'ancienne connexion (Pointo relancé), réseau coupé… : on
    // recrée l'enregistrement un peu plus tard, sans fin tant que la session est ouverte.
    if (["unavailable-id", "network", "server-error", "socket-error", "socket-closed"].includes(e.type)) {
      const attente = Math.min(30_000, 2_000 * 2 ** Math.min(essais++, 4));
      rappel = setTimeout(() => {
        if (peer !== p || !telephone.vue?.en_marche) return;
        p.destroy();
        ecouter(pair);
      }, attente);
    }
  });
}

function surveiller() {
  // Fin de session (durée écoulée, nombre de photos atteint) : Rust fait foi.
  minuterie = setInterval(() => actualiser().catch(() => {}), 15_000);
  // Liaison muette depuis trop longtemps : coupée, le téléphone en rouvrira une.
  surveillance = setInterval(() => {
    for (const [l, vu] of liaisons) if (Date.now() - vu > SILENCE_MAX_MS * 2) l.close();
  }, 5_000);
}

/** Nouveau code : l'ancien ne sert plus (ni ses photos commencées, chiffrées avec l'ancienne clé). */
export async function demarrer() {
  await chargerPeer();
  fermer(true);
  receptions.enCours.clear();
  telephone.vue = await demarrerEnvoiTelephone();
  essais = 0;
  ecouter(telephone.vue.pair);
  surveiller();
  prevenir();
  return telephone.vue;
}

/** Au lancement de Pointo : une session encore ouverte reprend avec le même code. */
export async function reprendre() {
  if (peer) return;
  const v = await actualiser().catch(() => null);
  if (!v?.en_marche) return;
  await chargerPeer();
  if (peer) return;
  ecouter(v.pair);
  surveiller();
  prevenir();
}

export async function arreter() {
  fermer(true);
  telephone.vue = await arreterEnvoiTelephone();
  prevenir();
}

export const enMarche = () => peer !== null;

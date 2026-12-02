// Réception des photos du téléphone, côté fenêtre de Pointo. La fenêtre s'enregistre auprès du
// service public de mise en relation PeerJS sous l'identifiant dérivé du code (calculé par
// Rust), puis accepte les liaisons WebRTC directes de la page du téléphone. Chaque photo reçue
// (chiffrée) est passée à Rust, qui la déchiffre, la vérifie et la range dans la file des
// tickets reçus. La réception continue fenêtre « Envoyer depuis le téléphone » fermée, jusqu'à
// « Arrêter », la fin de la session ou la fermeture de Pointo.
import { Peer } from "peerjs";
import {
  demarrerEnvoiTelephone, etatEnvoiTelephone, arreterEnvoiTelephone, recevoirPhotoTelephone,
} from "./api.js";
import { lirePhoto, messageErreurPeer, LIAISONS_MAX } from "./telephone.js";

export const telephone = $state({
  vue: null,
  /** "arret" | "attente" (prêt, aucun téléphone relié) | "relie" | "erreur" */
  statut: "arret",
  erreur: "",
  telephones: 0,
});

let peer = null;
const liaisons = new Set();
let minuterie = null;
const abonnes = new Set();

/** Prévient les écrans (registre, fenêtre) qu'une photo est arrivée ou que l'état a changé. */
export function surChangement(rappel) {
  abonnes.add(rappel);
  return () => abonnes.delete(rappel);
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
  minuterie = null;
  for (const l of liaisons) {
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
}

function accueillir(liaison) {
  if (liaisons.size >= LIAISONS_MAX) {
    liaison.on("open", () => liaison.close());
    return;
  }
  liaisons.add(liaison);
  liaison.on("open", () => {
    telephone.telephones = liaisons.size;
    telephone.statut = "relie";
    const v = telephone.vue;
    liaison.send({ t: "bienvenue", restant_s: v?.restant_s ?? 0, restantes: Math.max(0, (v?.photos_max ?? 0) - (v?.recues ?? 0)) });
    prevenir();
  });
  liaison.on("data", async (brut) => {
    const photo = lirePhoto(brut);
    if (!photo) return;
    if (photo.refus) {
      liaison.send({ t: "refus", n: photo.n, raison: photo.refus });
      return;
    }
    try {
      await recevoirPhotoTelephone(photo.octets);
      liaison.send({ t: "ok", n: photo.n });
    } catch (e) {
      liaison.send({ t: "refus", n: photo.n, raison: String(e) });
    }
    await actualiser().catch(() => {});
    prevenir();
  });
  liaison.on("close", () => {
    liaisons.delete(liaison);
    telephone.telephones = liaisons.size;
    if (peer && !liaisons.size) telephone.statut = "attente";
    prevenir();
  });
}

function ecouter(pair) {
  const p = new Peer(pair, { debug: 0 });
  peer = p;
  telephone.statut = "arret";
  telephone.erreur = "";
  p.on("open", () => {
    if (peer !== p) return;
    telephone.statut = liaisons.size ? "relie" : "attente";
    telephone.erreur = "";
    prevenir();
  });
  p.on("connection", (l) => peer === p && accueillir(l));
  p.on("disconnected", () => {
    // Les liaisons déjà ouvertes continuent ; on se réenregistre pour en accepter d'autres.
    if (peer === p && !p.destroyed) setTimeout(() => peer === p && !p.destroyed && p.reconnect(), 3000);
  });
  p.on("error", (e) => {
    if (peer !== p) return;
    telephone.erreur = messageErreurPeer(e.type);
    if (!liaisons.size) telephone.statut = "erreur";
    prevenir();
  });
}

/** Nouveau code : l'ancien ne sert plus. */
export async function demarrer() {
  fermer(true);
  telephone.vue = await demarrerEnvoiTelephone();
  ecouter(telephone.vue.pair);
  // Fin de session (durée écoulée, nombre de photos atteint) : Rust fait foi.
  minuterie = setInterval(() => actualiser().catch(() => {}), 15_000);
  prevenir();
  return telephone.vue;
}

export async function arreter() {
  fermer(true);
  telephone.vue = await arreterEnvoiTelephone();
  prevenir();
}

export const enMarche = () => peer !== null;

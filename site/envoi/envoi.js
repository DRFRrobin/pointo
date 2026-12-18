// Page « Envoyer des tickets » : le téléphone retrouve la fenêtre de Pointo grâce au service
// public de mise en relation PeerJS (identifiant dérivé du code), ouvre une liaison directe
// WebRTC et y envoie chaque photo ou PDF, chiffré avec la clé dérivée du code. Rien n'est envoyé au
// site lui-même (GitHub Pages ne fait que servir cette page) : le code reste dans la partie
// « # » de l'adresse, et ni le code ni la clé ne quittent le téléphone.
//
// Fiabilité : chaque photo est gardée sur le téléphone (IndexedDB) jusqu'à ce que Pointo l'ait
// rangée ; elle part par morceaux acquittés, reprend là où elle s'était arrêtée après une
// coupure (4G, veille, rechargement de la page, redémarrage de Pointo) et n'est jamais rangée
// deux fois. Voir protocole.js.
//
// Les fonctions exportées sont testées avec Node (envoi.test.js) et doivent rester identiques
// à crates/pointo-telephone (dérivation HKDF, AES-256-GCM).

import { TAILLE_MAX, MORCEAU, FENETRE, PING_MS, SILENCE_MAX_MS, nombreMorceaux, morceau, nouvelIdentifiant, lireDePointo } from "./protocole.js";
export { lireDePointo };

export const ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
export const LONGUEUR_CODE = 16;
export const SEL = "pointo-ticket-v1";
/** Côté long des photos réduites (un long ticket reste net) et poids visé. */
export const COTE_MAX = 3000;
export const POIDS_VISE = 3_000_000;
/** Nature d'un fichier choisi : "pdf" (d'après son type ou son nom), sinon "image". */
export const natureFichier = (fichier) =>
  fichier?.type === "application/pdf" || /\.pdf$/i.test(fichier?.name ?? "") ? "pdf" : "image";

/** Vrai si les octets sont ceux d'un PDF (en-tête « %PDF- »), comme le vérifie Pointo. */
export const octetsPdf = (o) => o?.length >= 5 && o[0] === 0x25 && o[1] === 0x50 && o[2] === 0x44 && o[3] === 0x46 && o[4] === 0x2d;

/** PDF à envoyer tel quel : ses octets, ou la raison du refus (montrée sur le téléphone). */
export function preparerPdf(octets) {
  if (!octetsPdf(octets)) return { raison: "Ce fichier n'est pas un PDF lisible." };
  if (octets.length + 28 > TAILLE_MAX) return { raison: "PDF trop lourd : 25 Mo au plus." };
  return { octets };
}

/** Délai de mise en relation, puis attente entre deux essais (croissante). */
export const DELAI_CONNEXION_MS = 20_000;
export const ATTENTES_MS = [1_000, 2_000, 4_000, 8_000, 15_000];

const enc = new TextEncoder();

/** Code tapé remis en forme (majuscules, sans tirets, O → 0, I et L → 1), ou null. */
export function normaliserCode(saisi) {
  const code = String(saisi ?? "")
    .replace(/[\s-]/g, "")
    .toUpperCase()
    .replace(/O/g, "0")
    .replace(/[IL]/g, "1");
  return code.length === LONGUEUR_CODE && [...code].every((c) => ALPHABET.includes(c)) ? code : null;
}

/** Lit le code de l'adresse du QR code (`#K7QM2XPA9FDTH4NC`). */
export function lireFragment(fragment) {
  let brut = String(fragment ?? "").replace(/^#/, "").split("&")[0];
  try {
    brut = decodeURIComponent(brut);
  } catch {}
  return normaliserCode(brut);
}

const hex = (octets) => Array.from(octets, (o) => o.toString(16).padStart(2, "0")).join("");

/** Clé AES-256 (octets) et identifiant de mise en relation, dérivés du code par HKDF-SHA256. */
export async function deriverOctets(code) {
  const base = await crypto.subtle.importKey("raw", enc.encode(code), "HKDF", false, ["deriveBits"]);
  const bits = async (info, n) =>
    new Uint8Array(
      await crypto.subtle.deriveBits({ name: "HKDF", hash: "SHA-256", salt: enc.encode(SEL), info: enc.encode(info) }, base, n * 8),
    );
  return { cle: await bits("cle", 32), pair: `pointo-v1-${hex(await bits("sujet", 15))}` };
}

export async function deriver(code) {
  const { cle, pair } = await deriverOctets(code);
  const cleAes = await crypto.subtle.importKey("raw", cle, "AES-GCM", false, ["encrypt", "decrypt"]);
  return { cle: cleAes, pair };
}

/** AES-256-GCM : nonce de 12 octets, puis texte chiffré et étiquette (format de Pointo). */
export async function chiffrer(cle, octets, iv = crypto.getRandomValues(new Uint8Array(12))) {
  const c = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv, additionalData: enc.encode(SEL) }, cle, octets));
  const sortie = new Uint8Array(12 + c.length);
  sortie.set(iv);
  sortie.set(c, 12);
  return sortie;
}

export async function dechiffrer(cle, octets) {
  if (octets.length < 28) return null;
  try {
    return new Uint8Array(
      await crypto.subtle.decrypt({ name: "AES-GCM", iv: octets.slice(0, 12), additionalData: enc.encode(SEL) }, cle, octets.slice(12)),
    );
  } catch {
    return null;
  }
}

/** Erreur de PeerJS en phrase lisible. */
export function messageErreur(type) {
  switch (type) {
    case "peer-unavailable":
      return "Code inconnu ou réception arrêtée. Vérifiez le code affiché par Pointo, ou cliquez sur « Nouveau code » dans Pointo.";
    case "network":
    case "server-error":
    case "socket-error":
    case "socket-closed":
      return "Impossible de joindre le service de mise en relation. Vérifiez la connexion du téléphone, puis réessayez.";
    case "browser-incompatible":
      return "Ce navigateur ne sait pas ouvrir de liaison directe. Essayez Chrome, Safari ou Firefox à jour.";
    case "delai":
      return "Pointo ne répond pas : vérifiez qu'il est ouvert sur le PC et relié à Internet.";
    default:
      return "La liaison avec Pointo a échoué. Réessayez.";
  }
}


/**
 * Envoi d'une photo chiffrée sur une liaison : début, morceaux par fenêtre glissante, reprise
 * au point indiqué par Pointo (`pret`, `recu`). `envoyer(message)` écrit sur la liaison.
 * `recevoir(message)` renvoie "ok" ou "refus" quand Pointo a tranché, sinon null.
 */
export class Expedition {
  constructor(id, chiffre, envoyer) {
    this.id = id;
    this.chiffre = chiffre;
    this.envoyer = envoyer;
    this.total = nombreMorceaux(chiffre.length);
    this.envoyes = 0;
    this.acquittes = 0;
    this.pret = false;
    this.raison = "";
  }

  demarrer() {
    this.envoyer({ t: "debut", id: this.id, taille: this.chiffre.length, total: this.total });
  }

  pousser() {
    if (!this.pret) return;
    while (this.envoyes < this.total && this.envoyes - this.acquittes < FENETRE) {
      this.envoyer({ t: "morceau", id: this.id, i: this.envoyes, data: morceau(this.chiffre, this.envoyes) });
      this.envoyes += 1;
    }
  }

  recevoir(m) {
    if (!m || m.id !== this.id) return null;
    if (m.t === "ok") return "ok";
    if (m.t === "refus") {
      this.raison = m.raison;
      this.definitif = m.definitif !== false;
      return "refus";
    }
    if (m.t === "pret") {
      // Reprise : Pointo indique où il en est (0 pour une photo qu'il ne connaît pas).
      this.pret = true;
      this.acquittes = Math.min(m.recus, this.total);
      this.envoyes = this.acquittes;
    } else if (m.t === "recu") {
      this.acquittes = Math.max(this.acquittes, Math.min(m.recus, this.envoyes));
    }
    this.pousser();
    return null;
  }

  /** Part déjà reçue par Pointo, de 0 à 1. */
  get progression() {
    return this.acquittes / this.total;
  }
}

// --- Interface (navigateur seulement) -----------------------------------------------------

/** Photo réduite et réencodée en JPEG (remise à l'endroit par le navigateur), ou null. */
async function reduire(fichier) {
  let image;
  try {
    image = await createImageBitmap(fichier, { imageOrientation: "from-image" });
  } catch {
    return null;
  }
  let echelle = Math.min(1, COTE_MAX / Math.max(image.width, image.height));
  for (let essai = 0; essai < 4; essai++) {
    const toile = document.createElement("canvas");
    toile.width = Math.round(image.width * echelle);
    toile.height = Math.round(image.height * echelle);
    toile.getContext("2d").drawImage(image, 0, 0, toile.width, toile.height);
    const blob = await new Promise((ok) => toile.toBlob(ok, "image/jpeg", 0.9 - essai * 0.08));
    if (blob && (blob.size <= POIDS_VISE || essai === 3)) return new Uint8Array(await blob.arrayBuffer());
    echelle *= 0.85;
  }
  return null;
}

/** Photo à envoyer : l'original (JPEG ou PNG) si demandé et pas trop lourd, sinon réduite. */
async function preparer(fichier, original) {
  const brut = /^image\/(jpeg|png)$/.test(fichier.type);
  if (original && brut && fichier.size + 28 <= TAILLE_MAX) return new Uint8Array(await fichier.arrayBuffer());
  const reduite = await reduire(fichier);
  if (reduite) return reduite;
  // Format que ce navigateur ne sait pas lire : l'original, s'il est accepté par Pointo.
  if (brut && fichier.size + 28 <= TAILLE_MAX) return new Uint8Array(await fichier.arrayBuffer());
  return null;
}

/** File d'envoi gardée sur le téléphone (IndexedDB) : elle survit à la veille et au rechargement. */
const fileEnvoi = (() => {
  let base = null;
  const ouvrir = () =>
    (base ??= new Promise((ok, echec) => {
      const r = indexedDB.open("pointo-envoi", 1);
      r.onupgradeneeded = () => r.result.createObjectStore("photos", { keyPath: "id" });
      r.onsuccess = () => ok(r.result);
      r.onerror = () => echec(r.error);
    }));
  const faire = async (mode, action) => {
    const db = await ouvrir();
    return new Promise((ok, echec) => {
      const t = db.transaction("photos", mode);
      const r = action(t.objectStore("photos"));
      t.oncomplete = () => ok(r?.result);
      t.onerror = () => echec(t.error);
    });
  };
  const memoire = new Map(); // si IndexedDB est indisponible (navigation privée…)
  return {
    async ajouter(p) {
      memoire.set(p.id, p);
      await faire("readwrite", (s) => s.put(p)).catch(() => {});
    },
    async retirer(id) {
      memoire.delete(id);
      await faire("readwrite", (s) => s.delete(id)).catch(() => {});
    },
    async toutes() {
      const gardees = await faire("readonly", (s) => s.getAll()).catch(() => []);
      for (const p of gardees ?? []) memoire.set(p.id, p);
      return [...memoire.values()].sort((a, b) => a.cree - b.cree);
    },
  };
})();

function demarrerPage() {
  const $ = (id) => document.getElementById(id);
  let cle = null;
  let pair = null;
  let peer = null;
  let liaison = null;
  let dernierMessage = 0;
  let ouverte = false; // Pointo a souhaité la bienvenue sur la liaison actuelle
  let arretee = false; // Pointo a arrêté la réception
  let expedition = null;
  let pompe = null;
  let attendreBienvenue = null;
  let verrouEcran = null;
  const lignes = new Map(); // id → { li, texte }

  function afficher(ecran) {
    $("saisie").hidden = ecran !== "saisie";
    $("envoi").hidden = ecran !== "envoi";
  }

  function etat(texte, ok = true) {
    $("etat").textContent = texte;
    $("etat").className = ok ? "connecte" : "deconnecte";
  }

  function ligne(p, texte, classe = "") {
    let l = lignes.get(p.id);
    if (!l) {
      const li = document.createElement("li");
      const vignette = document.createElement("img");
      vignette.alt = "";
      const span = document.createElement("span");
      li.append(vignette, span);
      $("liste").prepend(li);
      l = { li, vignette, texte: span };
      lignes.set(p.id, l);
    }
    // Vignette : la photo dès qu'elle est prête (la ligne apparaît pendant la préparation) ;
    // pour un PDF, une icône de document à la place.
    if (p.pdf && l.vignette.localName === "img") {
      const icone = document.createElement("span");
      icone.className = "vignette-pdf";
      icone.textContent = "PDF";
      icone.setAttribute("aria-hidden", "true");
      l.vignette.replaceWith(icone);
      l.vignette = icone;
    } else if (p.vignette && !l.vignette.src && l.vignette.localName === "img") {
      l.vignette.src = URL.createObjectURL(new Blob([p.vignette], { type: "image/jpeg" }));
    }
    l.texte.textContent = p.nom ? `${p.nom} · ${texte}` : texte;
    l.li.className = classe;
  }

  function resume() {
    const restantes = [...lignes.values()].filter((l) => !l.li.className).length;
    const recues = [...lignes.values()].filter((l) => l.li.className === "ok").length;
    const morceaux = [];
    if (recues) morceaux.push(`${recues} ticket${recues > 1 ? "s" : ""} reçu${recues > 1 ? "s" : ""} par Pointo, dans « Tickets reçus »`);
    if (restantes) morceaux.push(`${restantes} en attente, gardé${restantes > 1 ? "s" : ""} sur ce téléphone jusqu'à l'envoi`);
    $("statut").textContent = morceaux.join(" · ");
  }

  async function garderEcranAllume(actif) {
    try {
      if (actif && !verrouEcran && navigator.wakeLock) verrouEcran = await navigator.wakeLock.request("screen");
      if (!actif && verrouEcran) {
        await verrouEcran.release();
        verrouEcran = null;
      }
    } catch {}
  }

  function couper() {
    ouverte = false;
    try {
      liaison?.close();
    } catch {}
    liaison = null;
  }

  /** Ouvre une liaison avec Pointo ; résout quand Pointo a souhaité la bienvenue. */
  function relier() {
    return new Promise((ok, echec) => {
      let fini = false;
      const terminer = (erreur) => {
        if (fini) return;
        fini = true;
        clearTimeout(minuterie);
        attendreBienvenue = null;
        erreur ? echec(new Error(erreur)) : ok();
      };
      const minuterie = setTimeout(() => {
        couper();
        terminer(messageErreur("delai"));
      }, DELAI_CONNEXION_MS);
      attendreBienvenue = terminer;
      const ouvrir = () => {
        const l = peer.connect(pair, { reliable: true, serialization: "binary" });
        liaison = l;
        l.on("open", () => (dernierMessage = Date.now()));
        l.on("data", (brut) => {
          if (l !== liaison) return;
          dernierMessage = Date.now();
          const m = lireDePointo(brut);
          if (!m) return;
          if (m.t === "bienvenue") {
            ouverte = true;
            arretee = false;
            etat("✓ Relié à votre PC.");
            attendreBienvenue?.();
          } else if (m.t === "fin") {
            arretee = true;
            etat("Pointo a arrêté la réception. Les photos et PDF non envoyés restent sur ce téléphone : dans Pointo, cliquez sur « Nouveau code », puis scannez-le.", false);
            couper();
          } else if (expedition) {
            const issue = expedition.recevoir(m);
            if (issue) expedition.terminer(issue);
            else expedition.afficher?.();
          }
        });
        l.on("close", () => {
          if (l !== liaison) return;
          couper();
          expedition?.coupure();
          terminer(messageErreur());
        });
        l.on("error", () => terminer(messageErreur()));
      };
      if (!peer || peer.destroyed) {
        peer = new window.peerjs.Peer({ debug: 0 });
        peer.on("error", (e) => {
          attendreBienvenue?.(messageErreur(e.type));
          if (e.type === "peer-unavailable") couper();
        });
        peer.on("disconnected", () => {
          if (!peer.destroyed) setTimeout(() => !peer.destroyed && peer.disconnected && peer.reconnect(), 1000);
        });
      }
      if (peer.open) ouvrir();
      else peer.once("open", ouvrir);
    });
  }

  /** Envoie une photo sur la liaison ouverte ; résout par "ok", "refus" ou "coupure". */
  function envoyerPhoto(p, chiffre) {
    return new Promise((ok) => {
      const e = new Expedition(p.id, chiffre, (m) => liaison.send(m));
      e.afficher = () => ligne(p, `Envoi… ${Math.round(e.progression * 100)} %`);
      e.terminer = (issue) => {
        expedition = null;
        ok(issue === "refus" ? { issue, raison: e.raison, definitif: e.definitif } : { issue });
      };
      e.coupure = () => {
        expedition = null;
        ok({ issue: "coupure" });
      };
      expedition = e;
      e.afficher();
      e.demarrer();
    });
  }

  /** Envoie les photos en attente, une à une, en se reliant (et se reconnectant) autant qu'il faut. */
  async function pomper() {
    let essai = 0;
    await garderEcranAllume(true);
    try {
      for (;;) {
        const [p] = await fileEnvoi.toutes();
        if (!p || arretee) break;
        if (!liaison || !ouverte) {
          try {
            etat("Connexion à Pointo…");
            await relier();
            essai = 0;
          } catch (e) {
            const attente = ATTENTES_MS[Math.min(essai++, ATTENTES_MS.length - 1)];
            etat(`${e.message} Nouvel essai dans ${Math.round(attente / 1000)} s ; vos photos et PDF sont gardés sur ce téléphone.`, false);
            await new Promise((r) => setTimeout(r, attente));
            continue;
          }
        }
        // Même nonce à chaque essai : avec la même clé, le chiffré est identique d'un essai à
        // l'autre, si bien que Pointo peut reprendre une photo commencée sans la mélanger.
        if (!p.nonce) {
          p.nonce = crypto.getRandomValues(new Uint8Array(12));
          await fileEnvoi.ajouter(p);
        }
        const r = await envoyerPhoto(p, await chiffrer(cle, p.octets, p.nonce));
        if (r.issue === "ok") {
          await fileEnvoi.retirer(p.id);
          ligne(p, p.pdf ? "✓ Reçu par Pointo" : "✓ Reçue par Pointo", "ok");
        } else if (r.issue === "refus" && !r.definitif) {
          // Refus passager (réception arrêtée dans Pointo, disque plein…) : la photo reste sur
          // le téléphone, souvent sa seule copie, et repart plus tard.
          const attente = ATTENTES_MS[Math.min(essai++, ATTENTES_MS.length - 1)];
          ligne(p, `Pas encore reçue : ${r.raison} Nouvel essai dans ${Math.round(attente / 1000)} s.`);
          await new Promise((fin) => setTimeout(fin, attente));
        } else if (r.issue === "refus") {
          await fileEnvoi.retirer(p.id);
          ligne(p, `✗ ${r.raison}`, "echec");
        } else {
          ligne(p, "Liaison coupée : reprise dès que possible…");
        }
        resume();
      }
    } finally {
      pompe = null;
      await garderEcranAllume(false);
    }
  }

  function relancer() {
    if (cle && !pompe) pompe = pomper();
  }

  // Signe de vie : une liaison muette depuis trop longtemps est coupée, puis rouverte.
  setInterval(() => {
    if (!liaison || !ouverte) return;
    if (Date.now() - dernierMessage > SILENCE_MAX_MS) {
      couper();
      expedition?.coupure();
      relancer();
      return;
    }
    try {
      liaison.send({ t: "ping" });
    } catch {}
  }, PING_MS);

  // Retour au premier plan (après la veille ou un autre écran) : on reprend tout de suite.
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState !== "visible") return;
    if (liaison && Date.now() - dernierMessage > SILENCE_MAX_MS) {
      couper();
      expedition?.coupure();
    }
    relancer();
  });
  window.addEventListener("online", relancer);

  async function connecter(code) {
    $("erreur-code").textContent = "";
    $("connexion").disabled = true;
    $("connexion").textContent = "Connexion…";
    try {
      ({ cle, pair } = await deriver(code));
      await relier();
      try {
        sessionStorage.setItem("pointo-code", code);
      } catch {}
      afficher("envoi");
      // Photos restées en attente (page rechargée, téléphone en veille, ancienne session).
      for (const p of await fileEnvoi.toutes()) ligne(p, "En attente d'envoi…");
      resume();
      relancer();
    } catch (e) {
      $("erreur-code").textContent = e.message;
      afficher("saisie");
    } finally {
      $("connexion").disabled = false;
      $("connexion").textContent = "Se connecter";
    }
  }

  async function ajouter(fichiers) {
    const original = $("original").checked;
    for (const f of fichiers) {
      const p = { id: nouvelIdentifiant(), cree: Date.now(), octets: null, vignette: null, nonce: crypto.getRandomValues(new Uint8Array(12)) };
      if (natureFichier(f) === "pdf") {
        // PDF (facture, relevé…) : envoyé tel quel, sans vignette ; Pointo l'affiche et le lit.
        p.pdf = true;
        p.nom = f.name || "Document.pdf";
        ligne(p, "Préparation…");
        const r = preparerPdf(new Uint8Array(await f.arrayBuffer()));
        if (!r.octets) {
          ligne(p, `✗ ${r.raison}`, "echec");
          continue;
        }
        p.octets = r.octets;
        await fileEnvoi.ajouter(p);
        ligne(p, "En attente d'envoi…");
        continue;
      }
      ligne(p, "Préparation…");
      const octets = await preparer(f, original);
      if (!octets) {
        ligne(p, "✗ Ce fichier n'est pas une photo lisible.", "echec");
        continue;
      }
      p.octets = octets;
      p.vignette = octets.length < 4_000_000 ? octets : null;
      await fileEnvoi.ajouter(p);
      ligne(p, "En attente d'envoi…");
    }
    resume();
    relancer();
  }

  $("form-code").addEventListener("submit", (e) => {
    e.preventDefault();
    const saisi = normaliserCode($("code").value);
    if (!saisi) {
      $("erreur-code").textContent = "Le code fait 16 caractères, par exemple K7QM-2XPA-9FDT-H4NC.";
      return;
    }
    connecter(saisi);
  });
  for (const id of ["photo", "galerie", "pdf"]) {
    $(id).addEventListener("change", (e) => {
      ajouter([...e.target.files]);
      e.target.value = "";
    });
  }
  try {
    $("original").checked = localStorage.getItem("pointo-original") === "1";
  } catch {}
  $("original").addEventListener("change", () => {
    try {
      localStorage.setItem("pointo-original", $("original").checked ? "1" : "0");
    } catch {}
  });

  if (!window.peerjs || !window.RTCPeerConnection) {
    $("erreur-code").textContent = messageErreur("browser-incompatible");
    afficher("saisie");
    return;
  }
  // Le code du QR code est lu puis effacé de la barre d'adresse (et de l'historique).
  let depart = location.hash;
  if (depart.length > 1) history.replaceState(null, "", location.pathname);
  else {
    try {
      depart = sessionStorage.getItem("pointo-code") ?? "";
    } catch {}
  }
  const initial = lireFragment(depart);
  if (initial) connecter(initial);
  else afficher("saisie");
}

// Seulement sur la page d'envoi (le module peut être importé ailleurs, par exemple pour les essais).
if (typeof document !== "undefined" && document.getElementById("form-code")) demarrerPage();

// Page « Envoyer des tickets » : le téléphone retrouve la fenêtre de Pointo grâce au service
// public de mise en relation PeerJS (identifiant dérivé du code), ouvre une liaison directe
// WebRTC et y envoie chaque photo, chiffrée avec la clé dérivée du code. Rien n'est envoyé au
// site lui-même (GitHub Pages ne fait que servir cette page) : le code reste dans la partie
// « # » de l'adresse, et ni le code ni la clé ne quittent le téléphone.
//
// Les fonctions exportées sont testées avec Node (envoi.test.js) et doivent rester identiques
// à crates/pointo-telephone (dérivation HKDF, AES-256-GCM) et à app/src/lib/telephone.js
// (messages échangés).

export const ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
export const LONGUEUR_CODE = 16;
export const SEL = "pointo-ticket-v1";
/** Côté long des photos envoyées (un ticket reste lisible) et poids visé. */
export const COTE_MAX = 2000;
export const POIDS_VISE = 1_500_000;
/** Délais : mise en relation, puis réponse de Pointo à une photo. */
export const DELAI_CONNEXION_MS = 20_000;
export const DELAI_PHOTO_MS = 90_000;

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

/** Message de Pointo, vérifié : `{ t: "bienvenue", restant_s, restantes }`, `ok`, `refus`, `fin`. */
export function lireReponse(m) {
  if (!m || typeof m !== "object") return null;
  const entier = (x) => Number.isInteger(x) && x >= 0 && x < 1e9;
  switch (m.t) {
    case "bienvenue":
      return entier(m.restant_s) && entier(m.restantes) ? { t: m.t, restant_s: m.restant_s, restantes: m.restantes } : null;
    case "ok":
      return entier(m.n) ? { t: m.t, n: m.n } : null;
    case "refus":
      return entier(m.n) ? { t: m.t, n: m.n, raison: String(m.raison ?? "Photo refusée.").slice(0, 200) } : null;
    case "fin":
      return { t: m.t };
    default:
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
      return "Pointo ne répond pas. Vérifiez que la fenêtre « Envoyer depuis le téléphone » est ouverte sur le PC.";
    default:
      return "La liaison avec Pointo a échoué. Réessayez.";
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
    const blob = await new Promise((ok) => toile.toBlob(ok, "image/jpeg", 0.85 - essai * 0.1));
    if (blob && (blob.size <= POIDS_VISE || essai === 3)) return new Uint8Array(await blob.arrayBuffer());
    echelle *= 0.8;
  }
  return null;
}

function demarrerPage() {
  const $ = (id) => document.getElementById(id);
  let code = null;
  let cle = null;
  let pair = null;
  let peer = null;
  let liaison = null;
  let numero = 0;
  let envoyees = 0;
  let fin = 0; // instant de fin de session (ms)
  const attentes = new Map(); // n → { ok, echec, minuterie }
  let file = Promise.resolve();
  let terminerRelier = null; // fin de la mise en relation en cours, pour les erreurs de PeerJS

  function afficher(ecran) {
    $("saisie").hidden = ecran !== "saisie";
    $("envoi").hidden = ecran !== "envoi";
  }

  function erreurConnexion(texte) {
    $("erreur-code").textContent = texte;
    $("connexion").disabled = false;
    $("connexion").textContent = "Se connecter";
    afficher("saisie");
  }

  function etat(texte, ok = true) {
    $("etat").textContent = texte;
    $("etat").className = ok ? "connecte" : "deconnecte";
  }

  function minuteur() {
    const reste = Math.max(0, Math.round((fin - Date.now()) / 1000));
    $("reste").textContent = reste > 0 ? `Session ouverte encore ${Math.ceil(reste / 60)} min.` : "";
    if (reste > 0) setTimeout(minuteur, 15000);
  }

  function repondre(n, erreur) {
    const a = attentes.get(n);
    if (!a) return;
    attentes.delete(n);
    clearTimeout(a.minuterie);
    erreur ? a.echec(erreur) : a.ok();
  }

  function toutEchouer(texte) {
    for (const n of [...attentes.keys()]) repondre(n, texte);
  }

  /** Ouvre (ou rouvre) la liaison avec Pointo ; résout quand Pointo a souhaité la bienvenue. */
  function relier() {
    return new Promise((ok, echec) => {
      let fini = false;
      const terminer = (erreur) => {
        if (fini) return;
        fini = true;
        terminerRelier = null;
        clearTimeout(minuterie);
        erreur ? echec(new Error(erreur)) : ok();
      };
      const minuterie = setTimeout(() => terminer(messageErreur("delai")), DELAI_CONNEXION_MS);
      terminerRelier = terminer;
      const ouvrir = () => {
        liaison = peer.connect(pair, { reliable: true, serialization: "binary" });
        liaison.on("data", (brut) => {
          const m = lireReponse(brut);
          if (!m) return;
          if (m.t === "bienvenue") {
            fin = Date.now() + m.restant_s * 1000;
            etat("✓ Relié à votre PC.");
            minuteur();
            terminer();
          } else if (m.t === "ok") repondre(m.n);
          else if (m.t === "refus") repondre(m.n, m.raison);
          else if (m.t === "fin") {
            fin = 0;
            etat("Pointo a arrêté la réception. Pour continuer, cliquez sur « Nouveau code » dans Pointo et scannez-le.", false);
            toutEchouer("Réception arrêtée dans Pointo.");
          }
        });
        liaison.on("close", () => {
          if (fin > Date.now()) etat("Liaison interrompue : elle se rouvrira au prochain envoi.", false);
          toutEchouer("Liaison interrompue avant la réponse de Pointo. Renvoyez la photo.");
          liaison = null;
        });
        liaison.on("error", () => terminer(messageErreur()));
      };
      if (!peer || peer.destroyed) {
        peer = new window.peerjs.Peer({ debug: 0 });
        peer.on("error", (e) => {
          terminerRelier?.(messageErreur(e.type));
          toutEchouer(messageErreur(e.type));
        });
        peer.on("disconnected", () => {
          if (!peer.destroyed) peer.reconnect();
        });
      }
      if (peer.open) ouvrir();
      else peer.once("open", ouvrir);
    });
  }

  async function connecter(saisi) {
    code = saisi;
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
    } catch (e) {
      erreurConnexion(e.message);
    }
  }

  async function envoyerUne(f) {
    const ligne = document.createElement("li");
    const vignette = document.createElement("img");
    vignette.alt = "";
    vignette.src = URL.createObjectURL(f);
    const texte = document.createElement("span");
    texte.textContent = "Préparation…";
    ligne.append(vignette, texte);
    $("liste").prepend(ligne);
    const echec = (t) => {
      texte.textContent = `✗ ${t}`;
      ligne.className = "echec";
    };
    let octets = await reduire(f);
    if (!octets && /^image\/(jpeg|png)$/.test(f.type) && f.size <= POIDS_VISE * 4) {
      octets = new Uint8Array(await f.arrayBuffer());
    }
    if (!octets) return echec("Ce fichier n'est pas une photo lisible.");
    try {
      if (!liaison || !liaison.open) {
        texte.textContent = "Reconnexion à Pointo…";
        await relier();
      }
      texte.textContent = "Envoi…";
      const chiffre = await chiffrer(cle, octets);
      const n = ++numero;
      await new Promise((ok, echec) => {
        const minuterie = setTimeout(() => repondre(n, messageErreur("delai")), DELAI_PHOTO_MS);
        attentes.set(n, { ok, echec: (t) => echec(new Error(t)), minuterie });
        liaison.send({ t: "photo", n, data: chiffre });
      });
      envoyees++;
      texte.textContent = "✓ Reçue par Pointo";
      ligne.className = "ok";
      $("statut").textContent = `${envoyees} photo${envoyees > 1 ? "s" : ""} reçue${envoyees > 1 ? "s" : ""} par Pointo. ${envoyees > 1 ? "Elles attendent" : "Elle attend"} dans « Tickets reçus », dans le registre.`;
    } catch (e) {
      echec(e.message);
    }
  }

  function envoyer(fichiers) {
    // Une photo à la fois : chacune attend la réponse de Pointo avant la suivante.
    for (const f of fichiers) file = file.then(() => envoyerUne(f));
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
  for (const id of ["photo", "galerie"]) {
    $(id).addEventListener("change", (e) => {
      envoyer([...e.target.files]);
      e.target.value = "";
    });
  }

  if (!window.peerjs || !window.RTCPeerConnection) {
    erreurConnexion(messageErreur("browser-incompatible"));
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

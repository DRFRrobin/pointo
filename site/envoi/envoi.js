// Page « Envoyer des tickets » : le téléphone chiffre chaque photo avec la clé dérivée du code
// affiché par Pointo, puis la dépose dans une boîte aux lettres ntfy. Seul le PC qui a affiché
// le code peut la déchiffrer. Rien n'est envoyé au site lui-même (GitHub Pages ne fait que
// servir cette page) : le code reste dans la partie « # » de l'adresse.
//
// Les fonctions exportées sont testées avec Node (envoi.test.js) et doivent rester identiques
// à crates/pointo-telephone (dérivation HKDF, AES-256-GCM, format des messages).

export const ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
export const LONGUEUR_CODE = 16;
export const SERVEUR_DEFAUT = "https://ntfy.sh";
export const SEL = "pointo-ticket-v1";
/** Côté long des photos envoyées (un ticket reste lisible) et poids visé. */
export const COTE_MAX = 2000;
export const POIDS_VISE = 1_500_000;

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

/** Adresse de boîte aux lettres acceptée : https://, ou http:// vers ce téléphone (essais). */
export function normaliserServeur(adresse) {
  const a = String(adresse ?? "").trim().replace(/\/+$/, "");
  const m = /^(https?):\/\/([A-Za-z0-9.-]+)(:\d+)?(\/[A-Za-z0-9._~\/-]*)?$/.exec(a);
  if (!m) return null;
  if (m[1] === "http" && !["localhost", "127.0.0.1"].includes(m[2])) return null;
  return a;
}

/** Lit `#CODE` ou `#CODE&s=https://serveur` (adresse du QR code). */
export function lireFragment(fragment) {
  const [brut, ...options] = String(fragment ?? "").replace(/^#/, "").split("&");
  const code = normaliserCode(decodeURIComponent(brut));
  let serveur = SERVEUR_DEFAUT;
  for (const o of options) {
    if (o.startsWith("s=")) serveur = normaliserServeur(decodeURIComponent(o.slice(2))) ?? serveur;
  }
  return { code, serveur };
}

const hex = (octets) => Array.from(octets, (o) => o.toString(16).padStart(2, "0")).join("");

/** Clé AES-256 (octets) et nom de la boîte aux lettres, dérivés du code par HKDF-SHA256. */
export async function deriverOctets(code) {
  const base = await crypto.subtle.importKey("raw", enc.encode(code), "HKDF", false, ["deriveBits"]);
  const bits = async (info, n) =>
    new Uint8Array(
      await crypto.subtle.deriveBits({ name: "HKDF", hash: "SHA-256", salt: enc.encode(SEL), info: enc.encode(info) }, base, n * 8),
    );
  return { cle: await bits("cle", 32), sujet: `pointo-${hex(await bits("sujet", 15))}` };
}

export async function deriver(code) {
  const { cle, sujet } = await deriverOctets(code);
  const cleAes = await crypto.subtle.importKey("raw", cle, "AES-GCM", false, ["encrypt", "decrypt"]);
  return { cle: cleAes, sujet };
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

function base64urlEnOctets(texte) {
  const b = atob(texte.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((texte.length + 3) % 4));
  return Uint8Array.from(b, (c) => c.charCodeAt(0));
}

/** Annonce publiée par Pointo dans la boîte : `{ type: "session" | "fin", expire }` chiffré. */
export async function lireAnnonce(cle, message) {
  if (typeof message !== "string" || !/^[A-Za-z0-9_-]{20,4000}$/.test(message)) return null;
  const clair = await dechiffrer(cle, base64urlEnOctets(message));
  if (!clair) return null;
  try {
    const a = JSON.parse(new TextDecoder().decode(clair));
    return a && (a.type === "session" || a.type === "fin") ? a : null;
  } catch {
    return null;
  }
}

/**
 * État de la session d'après les messages de la boîte (`GET …/json?poll=1&since=all`, une ligne
 * JSON par message) : la dernière annonce de Pointo l'emporte.
 */
export async function etatSession(cle, texteFlux, maintenant = Date.now() / 1000) {
  let annonce = null;
  for (const ligne of String(texteFlux).split("\n")) {
    let m;
    try {
      m = JSON.parse(ligne);
    } catch {
      continue;
    }
    if (m?.event !== "message" || m.attachment) continue;
    const a = await lireAnnonce(cle, m.message);
    if (a) annonce = a;
  }
  if (!annonce) return { etat: "inconnue" };
  if (annonce.type === "fin" || !(annonce.expire > maintenant)) return { etat: "terminee" };
  return { etat: "ouverte", expire: annonce.expire };
}

/** Dépose une photo chiffrée dans la boîte. Renvoie un message d'erreur lisible, ou null. */
export async function deposer(serveur, sujet, chiffre, appel = fetch) {
  // Corps sans type de contenu ni en-tête particulier : pas de requête préalable (CORS).
  const url = `${serveur}/${sujet}?filename=ticket.bin&firebase=no&message=ticket`;
  let r;
  try {
    r = await appel(url, { method: "PUT", body: chiffre });
  } catch {
    return "Pas de connexion. Vérifiez le réseau du téléphone, puis réessayez.";
  }
  if (r.ok) return null;
  if (r.status === 413) return "Photo trop lourde pour la boîte aux lettres.";
  if (r.status === 429 || r.status === 507) return "Trop d'envois d'un coup : patientez une minute, puis réessayez.";
  return `Envoi refusé (erreur ${r.status}).`;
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
  let session = null; // { cle, sujet, serveur, expire }
  let envoyees = 0;

  async function verifier(serveur, sujet, cle) {
    const r = await fetch(`${serveur}/${sujet}/json?poll=1&since=all`);
    if (!r.ok) throw new Error(`erreur ${r.status}`);
    return etatSession(cle, await r.text());
  }

  async function connecter(code, serveur) {
    $("erreur-code").textContent = "";
    $("connexion").disabled = true;
    $("connexion").textContent = "Connexion…";
    try {
      const { cle, sujet } = await deriver(code);
      const e = await verifier(serveur, sujet, cle);
      if (e.etat !== "ouverte") {
        $("erreur-code").textContent =
          e.etat === "terminee"
            ? "Cette session est terminée. Dans Pointo, cliquez sur « Nouveau code »."
            : "Code inconnu. Vérifiez le code affiché par Pointo (fenêtre « Envoyer depuis le téléphone »).";
        afficher("saisie");
        return;
      }
      session = { cle, sujet, serveur, expire: e.expire };
      try {
        sessionStorage.setItem("pointo-code", code + (serveur === SERVEUR_DEFAUT ? "" : `&s=${serveur}`));
      } catch {}
      afficher("envoi");
      minuteur();
    } catch {
      $("erreur-code").textContent = "Impossible de joindre la boîte aux lettres. Vérifiez la connexion du téléphone.";
      afficher("saisie");
    } finally {
      $("connexion").disabled = false;
      $("connexion").textContent = "Se connecter";
    }
  }

  function afficher(ecran) {
    $("saisie").hidden = ecran !== "saisie";
    $("envoi").hidden = ecran !== "envoi";
  }

  function minuteur() {
    const reste = Math.max(0, Math.round(session.expire - Date.now() / 1000));
    $("reste").textContent = reste > 0 ? `Session ouverte encore ${Math.ceil(reste / 60)} min.` : "Session terminée.";
    if (reste > 0) setTimeout(minuteur, 15000);
  }

  async function envoyer(fichiers) {
    if (!session || !fichiers.length) return;
    try {
      const e = await verifier(session.serveur, session.sujet, session.cle);
      if (e.etat !== "ouverte") {
        $("statut").textContent = "Pointo a arrêté la réception. Dans Pointo, cliquez sur « Nouveau code » et scannez-le.";
        return;
      }
    } catch {
      /* hors ligne : l'envoi dira ce qui ne va pas */
    }
    for (const f of fichiers) {
      const ligne = document.createElement("li");
      const vignette = document.createElement("img");
      vignette.alt = "";
      vignette.src = URL.createObjectURL(f);
      const texte = document.createElement("span");
      texte.textContent = "Préparation…";
      ligne.append(vignette, texte);
      $("liste").prepend(ligne);
      let octets = await reduire(f);
      if (!octets && /^image\/(jpeg|png)$/.test(f.type) && f.size <= POIDS_VISE * 4) {
        octets = new Uint8Array(await f.arrayBuffer());
      }
      if (!octets) {
        texte.textContent = "✗ Ce fichier n'est pas une photo lisible.";
        ligne.className = "echec";
        continue;
      }
      texte.textContent = "Envoi…";
      const erreur = await deposer(session.serveur, session.sujet, await chiffrer(session.cle, octets));
      if (erreur) {
        texte.textContent = `✗ ${erreur}`;
        ligne.className = "echec";
      } else {
        envoyees++;
        texte.textContent = "✓ Envoyée à Pointo";
        ligne.className = "ok";
        $("statut").textContent = `${envoyees} photo${envoyees > 1 ? "s" : ""} envoyée${envoyees > 1 ? "s" : ""}. Elles attendent dans Pointo, bouton « Tickets reçus ».`;
      }
    }
  }

  $("form-code").addEventListener("submit", (e) => {
    e.preventDefault();
    const code = normaliserCode($("code").value);
    if (!code) {
      $("erreur-code").textContent = "Le code fait 16 caractères, par exemple K7QM-2XPA-9FDT-H4NC.";
      return;
    }
    connecter(code, SERVEUR_DEFAUT);
  });
  for (const id of ["photo", "galerie"]) {
    $(id).addEventListener("change", (e) => {
      envoyer([...e.target.files]);
      e.target.value = "";
    });
  }

  // Le code du QR code est lu puis effacé de la barre d'adresse (et de l'historique).
  let depart = location.hash;
  if (depart.length > 1) history.replaceState(null, "", location.pathname);
  else {
    try {
      depart = sessionStorage.getItem("pointo-code") ?? "";
    } catch {}
  }
  const { code, serveur } = lireFragment(depart);
  if (code) connecter(code, serveur);
  else afficher("saisie");
}

if (typeof document !== "undefined") demarrerPage();

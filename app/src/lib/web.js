// Version navigateur (prototype) : les commandes partent au moteur WebAssembly (app/web), qui
// tient le fichier .pointo en mémoire. Ce module choisit, lit et enregistre les fichiers sur
// le disque (API d'accès aux fichiers de Chrome et Edge ; ailleurs, envoi et téléchargement).

/* global __POINTO_WEB__ */
import { estIos } from "./installer.js";
import { garderCopie, listerCopies, oublierCopie } from "./reprise.js";

export const versionWeb = typeof __POINTO_WEB__ !== "undefined" && __POINTO_WEB__;

let moteur = null;
async function charger() {
  if (!moteur) {
    const url = new URL("moteur/pointo_web.js", document.baseURI).href;
    const m = await import(/* @vite-ignore */ url);
    await m.default();
    moteur = m;
  }
  return moteur;
}

// Fichiers choisis : « chemin » factice → { nom, poignee?, fichier? }.
const choisis = new Map();
let numero = 0;
let courant = null; // fichier ouvert : { nom, poignee?, id } ; id : sa copie de reprise
let modifie = false;
let minuterie = null;
let prevenir = () => {};
/** Prévient quand des modifications attendent d'être enregistrées dans un fichier. */
export const surEtatFichier = (fn) => (prevenir = fn);
let version = 0; // change à chaque modification : une saisie faite pendant un enregistrement reste à enregistrer
function marquer(v) {
  modifie = v;
  if (v) version++;
  prevenir(v && !courant?.poignee?.createWritable);
}

const FILTRE = [{ description: "Fichier de comptes Pointo", accept: { "application/octet-stream": [".pointo"] } }];
const pickers = typeof window !== "undefined" && "showOpenFilePicker" in window;
const ios = typeof navigator !== "undefined" && estIos(navigator);
const tactile = typeof matchMedia === "function" && matchMedia("(pointer: coarse)").matches;

function retenir(entree) {
  // Des « / » : les écrans montrent la fin du chemin, donc le nom du fichier.
  const chemin = `navigateur/${++numero}/${entree.nom}`;
  choisis.set(chemin, entree);
  return chemin;
}

/** Boîte « Ouvrir » : rend un chemin à passer à ouvrir_fichier, ou null. */
export async function choisirFichierWeb() {
  if (pickers) {
    try {
      const [poignee] = await window.showOpenFilePicker({ types: FILTRE, multiple: false });
      return retenir({ nom: poignee.name, poignee });
    } catch {
      return null;
    }
  }
  return new Promise((ok) => {
    // Un téléphone ne connaît pas l'extension .pointo et griserait tous les fichiers.
    const champ = Object.assign(document.createElement("input"), { type: "file", accept: tactile ? "" : ".pointo" });
    champ.onchange = () => ok(champ.files?.[0] ? retenir({ nom: champ.files[0].name, fichier: champ.files[0] }) : null);
    champ.oncancel = () => ok(null);
    champ.click();
  });
}

/** Boîte « Ouvrir » pour une pièce jointe ou un relevé : rend un chemin, ou null. */
export async function choisirAutreWeb(extensions) {
  return new Promise((ok) => {
    const champ = Object.assign(document.createElement("input"), { type: "file", accept: (extensions ?? []).map((e) => "." + e).join(",") });
    champ.onchange = () => ok(champ.files?.[0] ? retenir({ nom: champ.files[0].name, fichier: champ.files[0] }) : null);
    champ.oncancel = () => ok(null);
    champ.click();
  });
}

/** Boîte « Enregistrer sous » pour un nouveau fichier : rend un chemin, ou null. */
export async function choisirNouveauWeb(nomParDefaut = "Mes comptes.pointo") {
  if (pickers) {
    try {
      const poignee = await window.showSaveFilePicker({ suggestedName: nomParDefaut, types: FILTRE });
      return retenir({ nom: poignee.name, poignee });
    } catch {
      return null;
    }
  }
  return retenir({ nom: nomParDefaut });
}

async function ecrire(entree, octets) {
  if (entree?.poignee?.createWritable) {
    const flux = await entree.poignee.createWritable();
    await flux.write(octets);
    await flux.close();
    return;
  }
  // iPhone et iPad : la feuille de partage propose « Enregistrer dans Fichiers ».
  const fichier = new File([octets], entree?.nom ?? "Mes comptes.pointo", { type: "application/octet-stream" });
  if (ios && navigator.canShare?.({ files: [fichier] })) {
    try {
      return await navigator.share({ files: [fichier] });
    } catch (e) {
      if (e?.name === "AbortError") throw new Error("Enregistrement annulé.");
    }
  }
  // Sans accès aux fichiers : téléchargement.
  const lien = Object.assign(document.createElement("a"), {
    href: URL.createObjectURL(new Blob([octets], { type: "application/octet-stream" })),
    download: entree?.nom ?? "Mes comptes.pointo",
  });
  lien.click();
  setTimeout(() => URL.revokeObjectURL(lien.href), 10000);
}

/** Pièce jointe enregistrée par le navigateur, sous son nom. */
export async function telechargerPieceWeb(id, nom) {
  const m = await charger();
  await ecrire({ nom }, m.piece(BigInt(id)));
}

// Enregistrements l'un après l'autre : sinon une copie plus ancienne pouvait remplacer la dernière.
let file = Promise.resolve();
const enFile = (agir) => (file = file.then(agir, agir));

const enregistrer = () => enFile(ecrireFichier);
async function ecrireFichier() {
  const m = await charger();
  if (!courant) throw new Error("La démonstration ne s'enregistre pas : créez ou ouvrez un fichier.");
  const entree = courant;
  const v = version;
  const octets = m.exporter();
  await ecrire(entree, octets);
  if (courant === entree && version === v) marquer(false);
  if (!entree.poignee) await garderCopie({ id: entree.id, nom: entree.nom, octets, enregistre: version === v }).catch(() => {});
  else if (entree.copie) await oublierCopie(entree.id).catch(() => {});
}

/** Garde dans le navigateur une copie du fichier ouvert, pour le reprendre si la page se ferme. */
const garder = (enregistre) => enFile(() => ecrireCopie(enregistre));
async function ecrireCopie(enregistre) {
  const m = await charger();
  if (!courant) return;
  courant.copie = true;
  await garderCopie({ id: courant.id, nom: courant.nom, octets: m.exporter(), enregistre });
}
/** Enregistre ce qui attend : dans le fichier si le navigateur le permet, sinon dans la copie. */
const sauver = () => {
  clearTimeout(minuterie);
  return enFile(async () => {
    if (!courant || !modifie) return;
    if (!courant.poignee?.createWritable) return ecrireCopie(false);
    await ecrireFichier().catch(() => ecrireCopie(false));
  });
};

/** Copies de reprise à proposer au démarrage : { id, nom, date, enregistre }. */
export async function reprises() {
  return (await listerCopies().catch(() => [])).map(({ id, nom, date, enregistre }) => ({ id, nom, date, enregistre }));
}
/** Chemin à passer à ouvrir_fichier pour reprendre une copie. */
export async function reprendre(id) {
  const copie = (await listerCopies()).find((c) => c.id === id);
  if (!copie) throw new Error("Cette copie n'est plus dans le navigateur.");
  return retenir({ nom: copie.nom, octets: copie.octets, id, aEnregistrer: !copie.enregistre });
}
export const oublierReprise = (id) => oublierCopie(id);

// Commandes qui changent le fichier : enregistrement automatique si le fichier a une poignée.
const ECRITURE = /^(enregistrer_(?!fichier|copie|et_quitter)|supprimer|creer|modifier|definir|fusionner|renommer|basculer|pointer|valider|ignorer|annuler$|refaire$|ajouter|tourner|ecarter|retablir|rejeter|ranger|terminer|demarrer|abandonner|inscrire|generer|traiter|fermer_compte)/;
function noterModification() {
  if (!courant) return;
  marquer(true);
  clearTimeout(minuterie);
  // Page déjà à l'arrière-plan : elle peut disparaître, on n'attend pas.
  minuterie = setTimeout(() => sauver().catch(() => {}), document.hidden ? 0 : 1500);
}
if (typeof window !== "undefined") {
  window.addEventListener("beforeunload", (e) => {
    if (modifie) e.preventDefault();
  });
  // Un téléphone ferme la page sans prévenir : on garde tout dès qu'elle passe à l'arrière-plan.
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) sauver().catch(() => {});
  });
}

const message = (e) => String(e?.message ?? e);
function traduire(e) {
  const m = message(e);
  if (m === "MOT_DE_PASSE_REQUIS") return "Ce fichier est protégé par un mot de passe : saisissez-le.";
  if (m === "MOT_DE_PASSE_INCORRECT") return "Mot de passe incorrect.";
  return m;
}

// Commandes de l'application sans objet dans le navigateur : réponse neutre.
const NEUTRES = {
  demarrage_pret: null, verifier_mise_a_jour: null, rechercher_maj_module_ocr: null, etat_ressources: null,
  liste_discussions: [], lister_discussions: [], reglages_ia: null, etat_mcp: null, etat_telephone: null, fichiers_recents: [],
  liste_profils_import: [], taux_bce_actifs: false, actualiser_taux_bce: null,
};

/** Exécute une commande dans le navigateur ; lève une erreur lisible sinon. */
export async function appelerWeb(commande, args) {
  const m = await charger();
  switch (commande) {
    case "ouvrir_fichier": {
      const entree = choisis.get(args?.chemin);
      if (!entree) throw new Error("Rouvrez le fichier avec « Ouvrir un fichier… » : le navigateur ne garde pas l'accès aux fichiers.");
      await sauver();
      const octets = entree.octets ?? new Uint8Array(await (entree.fichier ?? (await entree.poignee.getFile())).arrayBuffer());
      try {
        const etat = JSON.parse(m.charger(entree.nom, octets, args?.secret?.mot_de_passe || undefined));
        courant = entree;
        courant.id ??= crypto.randomUUID();
        marquer(!!entree.aEnregistrer);
        if (!entree.poignee && !entree.octets) garder(true).catch(() => {});
        return etat;
      } catch (e) {
        throw new Error(traduire(e));
      }
    }
    case "nouveau_fichier_guide": {
      await sauver();
      const entree = choisis.get(args?.fichier?.chemin) ?? { nom: "Mes comptes.pointo" };
      const etat = JSON.parse(m.appeler(commande, JSON.stringify({ fichier: { ...args.fichier, chemin: entree.nom } })));
      courant = entree;
      courant.id ??= crypto.randomUUID();
      // Sur un téléphone, le fichier s'enregistre quand on le demande : une copie est gardée ici.
      if (entree.poignee || !tactile) await enregistrer();
      else {
        marquer(true);
        await garder(false).catch(() => enregistrer());
      }
      return etat;
    }
    case "contenu_piece":
      return m.piece(BigInt(args.id)).buffer;
    case "image_piece": {
      const type = m.type_piece(BigInt(args.id));
      if (!type.startsWith("image/")) throw new Error("Cette pièce jointe n'est pas une photo.");
      return URL.createObjectURL(new Blob([m.piece(BigInt(args.id))], { type }));
    }
    case "ajouter_piece": {
      const entree = choisis.get(args?.chemin);
      if (!entree?.fichier) throw new Error("Choisissez de nouveau la photo ou le PDF.");
      const id = Number(m.ajouter_piece(BigInt(args.operationId), entree.nom, new Uint8Array(await entree.fichier.arrayBuffer())));
      noterModification();
      return id;
    }
    case "enregistrer_fichier":
      return enregistrer();
    case "enregistrer_copie": {
      const entree = choisis.get(args?.chemin);
      return ecrire(entree, m.exporter());
    }
    case "ouvrir_demo":
    case "fermer_fichier":
      await sauver();
      courant = null;
      marquer(false);
      break;
  }
  if (!m.connait(commande)) {
    console.warn("[Pointo web] commande absente :", commande);
    if (commande in NEUTRES) return structuredClone(NEUTRES[commande]);
    throw new Error(`« ${commande} » n'est pas encore disponible dans la version navigateur.`);
  }
  let r;
  try {
    r = JSON.parse(m.appeler(commande, args == null ? "" : JSON.stringify(args)));
  } catch (e) {
    throw new Error(traduire(e));
  }
  if (ECRITURE.test(commande)) noterModification();
  return r;
}

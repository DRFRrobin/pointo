// Version navigateur (prototype) : les commandes partent au moteur WebAssembly (app/web), qui
// tient le fichier .pointo en mémoire. Ce module choisit, lit et enregistre les fichiers sur
// le disque (API d'accès aux fichiers de Chrome et Edge ; ailleurs, envoi et téléchargement).

/* global __POINTO_WEB__ */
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
let courant = null; // fichier ouvert : { nom, poignee? }
let modifie = false;
let minuterie = null;

const FILTRE = [{ description: "Fichier de comptes Pointo", accept: { "application/octet-stream": [".pointo"] } }];
const pickers = typeof window !== "undefined" && "showOpenFilePicker" in window;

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
    const champ = Object.assign(document.createElement("input"), { type: "file", accept: ".pointo" });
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

async function enregistrer() {
  const m = await charger();
  if (!courant) throw new Error("La démonstration ne s'enregistre pas : créez ou ouvrez un fichier.");
  await ecrire(courant, m.exporter());
  modifie = false;
}

// Commandes qui changent le fichier : enregistrement automatique si le fichier a une poignée.
const ECRITURE = /^(enregistrer_(?!fichier|copie|et_quitter)|supprimer|creer|modifier|definir|fusionner|renommer|basculer|pointer|valider|ignorer|annuler$|refaire$|ajouter|tourner|ecarter|retablir|rejeter|ranger|terminer|demarrer|abandonner|inscrire|generer|traiter|fermer_compte)/;
function noterModification() {
  if (!courant) return;
  modifie = true;
  if (!courant.poignee?.createWritable) return;
  clearTimeout(minuterie);
  minuterie = setTimeout(() => enregistrer().catch(() => {}), 1500);
}
if (typeof window !== "undefined") {
  window.addEventListener("beforeunload", (e) => {
    if (modifie) e.preventDefault();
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
      const fichier = entree.fichier ?? (await entree.poignee.getFile());
      const octets = new Uint8Array(await fichier.arrayBuffer());
      try {
        const etat = JSON.parse(m.charger(entree.nom, octets, args?.secret?.mot_de_passe || undefined));
        courant = entree;
        modifie = false;
        return etat;
      } catch (e) {
        throw new Error(traduire(e));
      }
    }
    case "nouveau_fichier_guide": {
      const entree = choisis.get(args?.fichier?.chemin) ?? { nom: "Mes comptes.pointo" };
      const etat = JSON.parse(m.appeler(commande, JSON.stringify({ fichier: { ...args.fichier, chemin: entree.nom } })));
      courant = entree;
      await enregistrer();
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
      courant = null;
      modifie = false;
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

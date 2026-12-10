// Traduction de l'interface. Les écrans sont écrits en français ; dans une autre langue, chaque
// texte affiché (nœuds texte, et attributs title, placeholder, aria-label, alt) est remplacé par
// sa traduction au moment où il apparaît ou change, grâce à un MutationObserver. Les composants
// n'ont donc rien à changer, et un texte sans traduction reste en français.
//
// Clés des dictionnaires : le texte français, espaces resserrés ; les morceaux variables
// (expressions Svelte, ${…}) y sont notés {0}, {1}… (« {0} opérations » → « {0} transactions »).
// Les morceaux variables reconnus sont traduits à leur tour s'ils figurent au dictionnaire.
//
// Les zones marquées translate="no" (noms de comptes, tiers, mémos, réponses de l'IA…) ne sont
// jamais traduites : ce sont les données de l'utilisateur.

import { LANGUES, langueValide } from "./langues/index.js";
import { definirLangue } from "./api.js";
import { preparer, traduireAvec } from "./traduction-noyau.js";

export { preparer, traduireAvec };

const ATTRIBUTS = ["title", "placeholder", "aria-label", "alt"];
const IGNORES = new Set(["SCRIPT", "STYLE", "TEXTAREA", "CODE", "PRE", "NOSCRIPT"]);

// --- Langue en cours ---------------------------------------------------------------------------

const chargeurs = import.meta.glob("./langues/*.json");
let langue = "fr";
let dico = null;

export const langueCourante = () => langue;

/** Traduit un texte dans la langue en cours (pour du code qui construit un texte hors du DOM). */
export const t = (texte) => (dico ? traduireAvec(dico, texte) : texte);

async function chargerDictionnaire(code) {
  if (code === "fr") return null;
  const chargeur = chargeurs[`./langues/${code}.json`];
  if (!chargeur) return null;
  const module = await chargeur();
  return preparer(module.default ?? module);
}

// --- Traduction du document --------------------------------------------------------------------

// Nœud texte → { origine, traduit } ; élément → { attribut: { origine, traduit } }.
const textes = new WeakMap();
const attributs = new WeakMap();
let observateur = null;

function exclu(element) {
  for (let e = element; e; e = e.parentElement) {
    if (IGNORES.has(e.tagName) || e.isContentEditable) return true;
    if (e.getAttribute?.("translate") === "no") return true;
  }
  return false;
}

function traduireTexte(noeud) {
  const actuel = noeud.nodeValue;
  const memo = textes.get(noeud);
  // Texte remis par Svelte depuis la dernière traduction : c'est la nouvelle origine.
  const origine = memo && memo.traduit === actuel ? memo.origine : actuel;
  const traduit = dico ? traduireAvec(dico, origine) : origine;
  if (traduit !== actuel) noeud.nodeValue = traduit;
  if (traduit !== origine) textes.set(noeud, { origine, traduit });
  else textes.delete(noeud);
}

function traduireAttribut(element, nom) {
  const actuel = element.getAttribute(nom);
  if (actuel === null) return;
  let parElement = attributs.get(element);
  const memo = parElement?.[nom];
  const origine = memo && memo.traduit === actuel ? memo.origine : actuel;
  const traduit = dico ? traduireAvec(dico, origine) : origine;
  if (traduit !== actuel) element.setAttribute(nom, traduit);
  if (traduit !== origine) {
    if (!parElement) attributs.set(element, (parElement = {}));
    parElement[nom] = { origine, traduit };
  } else if (memo) delete parElement[nom];
}

function traduireElement(element) {
  for (const nom of ATTRIBUTS) if (element.hasAttribute(nom)) traduireAttribut(element, nom);
}

/** Traduit tout un sous-arbre (zones translate="no" exclues). */
function traduireArbre(racine) {
  if (racine.nodeType === Node.TEXT_NODE) {
    if (!exclu(racine.parentElement)) traduireTexte(racine);
    return;
  }
  if (racine.nodeType !== Node.ELEMENT_NODE && racine.nodeType !== Node.DOCUMENT_FRAGMENT_NODE) return;
  if (racine.nodeType === Node.ELEMENT_NODE) {
    if (exclu(racine)) return;
    traduireElement(racine);
  }
  const parcours = document.createTreeWalker(racine, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
    acceptNode(n) {
      if (n.nodeType === Node.ELEMENT_NODE) {
        if (IGNORES.has(n.tagName) || n.getAttribute("translate") === "no" || n.isContentEditable) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      }
      return NodeFilter.FILTER_ACCEPT;
    },
  });
  for (let n = parcours.nextNode(); n; n = parcours.nextNode()) {
    if (n.nodeType === Node.TEXT_NODE) traduireTexte(n);
    else traduireElement(n);
  }
}

function surMutations(liste) {
  for (const m of liste) {
    if (m.type === "characterData") {
      if (!exclu(m.target.parentElement)) traduireTexte(m.target);
    } else if (m.type === "attributes") {
      if (!exclu(m.target)) traduireAttribut(m.target, m.attributeName);
    } else for (const n of m.addedNodes) if (n.isConnected) traduireArbre(n);
  }
}

function observer() {
  if (observateur || typeof MutationObserver === "undefined") return;
  observateur = new MutationObserver(surMutations);
  observateur.observe(document.documentElement, {
    subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRIBUTS,
  });
}

/**
 * Passe l'interface dans la langue `code` : charge le dictionnaire, retraduit tout ce qui est
 * affiché (à partir des textes français d'origine) et suit les changements à venir.
 */
export async function changerLangue(code) {
  const voulu = langueValide(code);
  const nouveau = await chargerDictionnaire(voulu);
  langue = voulu;
  dico = nouveau;
  // L'IA (assistant, titres des discussions) répond dans la langue de l'interface.
  definirLangue(voulu).catch(() => {});
  if (typeof document === "undefined") return;
  document.documentElement.lang = langue;
  // En français, rien à surveiller : on remet seulement les textes déjà traduits.
  if (!dico && observateur) {
    observateur.disconnect();
    observateur = null;
  }
  traduireArbre(document.body);
  if (dico) observer();
}

/** Nom de la langue dans la langue elle-même. */
export const nomLangue = (code) => LANGUES.find((l) => l.code === code)?.nom ?? code;

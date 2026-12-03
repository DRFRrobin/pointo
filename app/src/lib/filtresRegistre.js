// Filtres du registre mémorisés par compte (vue rapide, filtres avancés, tri), sur ce PC :
// on les retrouve en revenant sur le compte et au prochain démarrage. La recherche texte n'est
// pas gardée (elle sert ponctuellement). Les vues « 60 derniers jours » et « Ce mois-ci » sont
// recalculées à partir de la date du jour, pour rester justes d'un jour à l'autre.

import { decalerJours } from "./saisie.js";

const CLE = "pointo.registre.filtres";

export const FILTRE_VIDE = { texte: "", montant_min: "", montant_max: "", du: "", au: "", categorie_id: null, etat: null };
export const VUE_PAR_DEFAUT = { vue: "toutes", filtre: { ...FILTRE_VIDE }, tri: "date", decroissant: true };
// Par défaut, les opérations les plus récentes en haut.
const TRIS = ["date", "tiers", "categorie", "montant", "etat"];
const VUES = ["toutes", "60j", "mois", "non_pointees", null];


/** Dates et pointage d'une vue rapide (null = vue personnalisée : on garde ce qui est saisi). */
export function filtreDeVue(vue, aujourdhui) {
  if (vue === null) return {};
  return {
    du: vue === "60j" ? decalerJours(aujourdhui, -60) : vue === "mois" ? `${aujourdhui.slice(0, 8)}01` : "",
    au: "",
    etat: vue === "non_pointees" ? "non_pointe" : null,
  };
}

/** Clé d'un compte dans un fichier (deux fichiers peuvent avoir des comptes de même numéro). */
export const cleCompte = (fichier, compteId) => `${fichier ?? ""}#${compteId}`;

function tout(stockage) {
  try {
    const brut = JSON.parse(stockage?.getItem(CLE) ?? "{}");
    return brut && typeof brut === "object" && !Array.isArray(brut) ? brut : {};
  } catch {
    return {};
  }
}

/** Vue mémorisée d'un compte, nettoyée (valeurs inconnues ignorées), ou la vue par défaut. */
export function lireFiltres(stockage, cle, aujourdhui) {
  const v = tout(stockage)[cle];
  if (!v || typeof v !== "object") return structuredClone(VUE_PAR_DEFAUT);
  const filtre = { ...FILTRE_VIDE };
  for (const k of ["montant_min", "montant_max", "du", "au"]) if (typeof v.filtre?.[k] === "string") filtre[k] = v.filtre[k];
  if (Number.isInteger(v.filtre?.categorie_id)) filtre.categorie_id = v.filtre.categorie_id;
  if (["non_pointe", "pointe", "rapproche"].includes(v.filtre?.etat)) filtre.etat = v.filtre.etat;
  const vue = VUES.includes(v.vue) ? v.vue : "toutes";
  Object.assign(filtre, filtreDeVue(vue, aujourdhui));
  return {
    vue,
    filtre,
    tri: TRIS.includes(v.tri) ? v.tri : "date",
    decroissant: typeof v.decroissant === "boolean" ? v.decroissant : VUE_PAR_DEFAUT.decroissant,
  };
}

/** Mémorise la vue d'un compte ; une vue par défaut efface l'entrée (rien à retenir). */
export function ecrireFiltres(stockage, cle, { vue, filtre, tri, decroissant }) {
  const toutes = tout(stockage);
  const { texte: _texte, ...reste } = filtre;
  const parDefaut =
    vue === "toutes" && tri === "date" && decroissant === VUE_PAR_DEFAUT.decroissant &&
    Object.entries(reste).every(([k, val]) => val === FILTRE_VIDE[k]);
  if (parDefaut) delete toutes[cle];
  else toutes[cle] = { vue, filtre: reste, tri, decroissant };
  try {
    stockage?.setItem(CLE, JSON.stringify(toutes));
  } catch {
    // Stockage indisponible (navigation privée, quota) : les filtres valent pour la séance.
  }
}

/** Vue d'un compte différente de la vue par défaut (pour proposer « Réinitialiser »). */
export const estPersonnalisee = ({ vue, filtre, tri, decroissant }) =>
  vue !== "toutes" || tri !== "date" || decroissant !== VUE_PAR_DEFAUT.decroissant ||
  Object.entries(filtre).some(([k, val]) => k !== "texte" && val !== FILTRE_VIDE[k]);

const sansAccents = (t) => t.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLocaleLowerCase("fr");

/**
 * Échéances à venir encore affichées avec les filtres en cours (une ligne par échéance, déjà
 * calculée par la prévision). Elles sont par nature non pointées et à venir : « Ce mois-ci »,
 * « 60 derniers jours » et « Non pointées » les laissent toutes visibles (même celles du mois
 * suivant). La recherche garde celles dont le libellé ou la catégorie correspond. Les autres
 * filtres (pointées, rapprochées, montant, catégorie, date de fin) les masquent.
 */
export function prevuesFiltrees(lignes, filtre, aujourdhui) {
  if (!lignes?.length) return [];
  if (filtre.etat && filtre.etat !== "non_pointe") return [];
  if (filtre.au || filtre.montant_min || filtre.montant_max || filtre.categorie_id !== null) return [];
  const texte = sansAccents(filtre.texte.trim());
  return lignes.filter(
    (l) =>
      // Une date de début dans le futur (vue personnalisée) écarte les échéances d'avant.
      !(filtre.du > aujourdhui && l.date < filtre.du) &&
      (!texte || sansAccents(`${l.libelle ?? ""} ${l.categorie ?? ""}`).includes(texte)),
  );
}

// Ergonomie du registre : aller à une date, total de la sélection. Fonctions pures, testées par
// `npm test` (registre.test.js).

/**
 * Index de la ligne à montrer pour une date ISO.
 * Liste triée par date : la première ligne de ce jour, sinon la première qui suit dans l'ordre
 * d'affichage (le jour d'après en ordre croissant, le jour d'avant en ordre décroissant) ; au-delà
 * de la liste, la dernière ligne. Autre tri : la ligne la plus proche de la date.
 * Renvoie -1 si la liste est vide.
 */
export function indexPourDate(lignes, date, tri = "date", decroissant = false) {
  if (!lignes?.length || !date) return -1;
  if (tri === "date") {
    const i = lignes.findIndex((l) => (decroissant ? l.date <= date : l.date >= date));
    return i < 0 ? lignes.length - 1 : i;
  }
  const jour = (d) => Date.UTC(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8, 10));
  const cible = jour(date);
  let meilleur = 0;
  let ecart = Infinity;
  lignes.forEach((l, i) => {
    const e = Math.abs(jour(l.date) - cible);
    if (e < ecart) [meilleur, ecart] = [i, e];
  });
  return meilleur;
}

/**
 * Fenêtre trop basse pour montrer à la fois la courbe, les échéances à venir et assez
 * d'opérations : les deux premières sont alors repliées d'origine. `taille` : taille du texte en
 * % (un texte agrandi prend autant de place qu'une fenêtre plus basse).
 */
export function fenetreBasse(hauteur, taille = 100) {
  return hauteur > 0 && hauteur < 9 * taille;
}

/** Nombre de lignes et total (centimes, débits négatifs) des lignes sélectionnées. */
export function totalSelection(lignes, ids) {
  let n = 0;
  let centimes = 0;
  for (const l of lignes ?? []) {
    if (!ids.has(l.id)) continue;
    n += 1;
    centimes += l.centimes;
  }
  return { n, centimes };
}

/** Une touche tapée dans un champ (ou une liste déroulante) ne doit pas déclencher de raccourci. */
export function dansChamp(cible) {
  return /^(INPUT|TEXTAREA|SELECT)$/.test(cible?.tagName ?? "") || !!cible?.isContentEditable;
}

// --- Affichage par fenêtre des gros registres ------------------------------------------------
// Au-delà de SEUIL_FENETRE lignes, seules celles autour de l'écran sont dans la page (des lignes
// vides de même hauteur remplacent les autres) : 15 000 opérations créaient ~190 000 éléments,
// plusieurs secondes à l'ouverture et à chaque changement de thème. En dessous, rien ne change.

export const SEUIL_FENETRE = 1000;
/** Lignes gardées de part et d'autre de l'écran, et marge avant de déplacer la fenêtre. */
export const AVANT_FENETRE = 120;
export const MARGE_FENETRE = 40;

/**
 * Fenêtre [début, fin) à afficher pour `n` lignes, quand la ligne `index` est en haut de l'écran
 * et que `visibles` lignes tiennent dans l'écran. `actuelle` est gardée tant qu'elle couvre l'écran
 * avec au moins MARGE_FENETRE lignes de chaque côté (ou le bord de la liste).
 */
export function fenetrePour(n, index, visibles, actuelle = null) {
  if (n <= 0) return [0, 0];
  const i = Math.max(0, Math.min(n - 1, Math.floor(index)));
  const v = Math.max(1, Math.ceil(visibles));
  if (actuelle) {
    const [d, f] = actuelle;
    const okHaut = d === 0 || i - d >= MARGE_FENETRE;
    const okBas = f >= n || f - (i + v) >= MARGE_FENETRE;
    if (d <= i && i + v <= f && okHaut && okBas && f <= n) return actuelle;
  }
  const taille = v + 2 * AVANT_FENETRE;
  let debut = Math.max(0, i - AVANT_FENETRE);
  const fin = Math.min(n, debut + taille);
  debut = Math.max(0, fin - taille);
  return [debut, fin];
}

/**
 * Texte de la colonne Tiers : pour un virement, « compte source → compte destination », suivi
 * du tiers s'il y en a un ; sinon le tiers. Virement externe : le bénéficiaire est déjà dans le trajet.
 */
export function texteTiers(l) {
  if (l.virement_de && l.virement_vers) return `${l.virement_de} → ${l.virement_vers}${l.tiers && !l.externe ? ` · ${l.tiers}` : ""}`;
  return l.tiers ?? "";
}

/**
 * Lignes qui décident de la largeur des colonnes : pour chaque texte (date, tiers, mémo,
 * catégorie, montants, solde), les plus larges en entier et celles qui ont le mot le plus long.
 * Gardées dans le tableau, invisibles et sans hauteur, elles donnent aux colonnes la même largeur
 * que si toutes les lignes étaient affichées : rien ne bouge pendant le défilement.
 * `largeur(texte)` mesure un texte (par défaut, son nombre de caractères) ; elle doit être rapide,
 * car elle est appelée pour chaque texte de chaque ligne (voir largeurParCaracteres).
 */
export function lignesLarges(lignes, largeur = (t) => t.length, parTexte = 6) {
  const champs = [
    (l) => (l.date ?? "").split("-").reverse().join("/"),
    (l) => `${texteTiers(l)}${l.virement || l.externe ? " (virement)" : ""}${l.moyen_paiement === "cheque" && l.numero ? ` n° ${l.numero}` : ""}${l.ventilee ? " (ventilée)" : ""}${l.pieces ? " 00" : ""}`,
    (l) => l.memo ?? "",
    (l) => l.categorie ?? "",
    (l) => `${l.montant ?? ""}${l.devise_origine ? ` (${l.devise_origine})` : ""}`,
    (l) => l.solde ?? "",
  ];
  const motLePlusLong = (t) => t.split(/\s+/).reduce((a, m) => (m.length > a.length ? m : a), "");
  /** Les `k` lignes de plus grande valeur, sans trier toute la liste. */
  const plusGrandes = (liste, valeur, k) => {
    const meilleurs = [];
    for (const l of liste) {
      const v = valeur(l);
      if (meilleurs.length === k && v <= meilleurs[k - 1][0]) continue;
      meilleurs.push([v, l]);
      meilleurs.sort((a, b) => b[0] - a[0]);
      if (meilleurs.length > k) meilleurs.pop();
    }
    return meilleurs.map(([, l]) => l);
  };
  const ids = new Set();
  for (const champ of champs) {
    for (const texte of [champ, (l) => motLePlusLong(champ(l))]) {
      for (const l of plusGrandes(lignes, (l) => largeur(texte(l)), parTexte)) ids.add(l.id);
    }
  }
  return lignes.filter((l) => ids.has(l.id));
}

/**
 * Largeur approchée d'un texte : somme des largeurs de ses caractères, chacun mesuré une seule fois
 * par `mesurer` (canvas). Mesurer chaque texte entier d'un gros registre prenait ~300 ms.
 */
export function largeurParCaracteres(mesurer) {
  const cache = new Map();
  return (texte) => {
    let total = 0;
    for (const c of texte) {
      let l = cache.get(c);
      if (l === undefined) cache.set(c, (l = mesurer(c)));
      total += l;
    }
    return total;
  };
}

/**
 * Ce que montre la boîte « Supprimer N opérations ? » : identifiants, total des montants et
 * nombre d'opérations rapprochées (qui demandent la case « Je confirme »).
 */
export function resumeSuppression(lignes) {
  let centimes = 0;
  let rapprochees = 0;
  for (const l of lignes ?? []) {
    centimes += l.centimes;
    if (l.etat === "rapproche") rapprochees += 1;
  }
  return { ids: (lignes ?? []).map((l) => l.id), centimes, rapprochees };
}

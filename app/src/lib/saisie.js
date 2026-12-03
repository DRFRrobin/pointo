// Saisie rapide au clavier (formulaire du registre) : dates tapées en abrégé et raccourcis
// + / − / T, petits calculs dans le montant. Fonctions pures, testées par `npm test`.

const p2 = (n) => String(n).padStart(2, "0");

/** Date ISO « AAAA-MM-JJ » d'un objet Date (fuseau local). */
export function iso(d) {
  return `${d.getFullYear()}-${p2(d.getMonth() + 1)}-${p2(d.getDate())}`;
}

function depuisIso(texte) {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(texte ?? "");
  if (!m) return null;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return d.getMonth() === Number(m[2]) - 1 ? d : null;
}

/** « 2026-11-27 » → « 27/11/2026 » (vide si la date est invalide). */
export function versFr(texteIso) {
  const d = depuisIso(texteIso);
  return d ? `${p2(d.getDate())}/${p2(d.getMonth() + 1)}/${d.getFullYear()}` : "";
}

/**
 * Comprend une date tapée en abrégé, par rapport à `reference` (ISO, en général la date du
 * champ ou aujourd'hui) : « 27 » (jour du même mois), « 27/11 », « 27/11/26 », « 27/11/2026 »,
 * « 27.11 », « 27-11-2026 » ou « 2026-11-27 ». Renvoie l'ISO, ou null si la date n'existe pas.
 */
export function interpreterDate(texte, reference) {
  const t = String(texte ?? "").trim();
  if (!t) return null;
  if (/^\d{4}-\d{2}-\d{2}$/.test(t)) return depuisIso(t) ? t : null;
  const ref = depuisIso(reference) ?? new Date();
  const m = /^(\d{1,2})(?:[/.\-\s](\d{1,2})(?:[/.\-\s](\d{2}|\d{4}))?)?$/.exec(t);
  if (!m) return null;
  const jour = Number(m[1]);
  const mois = m[2] ? Number(m[2]) : ref.getMonth() + 1;
  let annee = m[3] ? Number(m[3]) : ref.getFullYear();
  if (m[3] && m[3].length === 2) annee += 2000;
  const d = new Date(annee, mois - 1, jour);
  if (d.getFullYear() !== annee || d.getMonth() !== mois - 1 || d.getDate() !== jour) return null;
  return iso(d);
}

/** Décale une date ISO de `jours` jours. */
export function decalerJours(texteIso, jours) {
  const d = depuisIso(texteIso);
  if (!d) return texteIso;
  d.setDate(d.getDate() + jours);
  return iso(d);
}

/** Décale une date ISO de `n` mois, en restant au dernier jour si le jour n'existe pas. */
export function decalerMois(texteIso, n) {
  const d = depuisIso(texteIso);
  if (!d) return texteIso;
  const jour = d.getDate();
  const cible = new Date(d.getFullYear(), d.getMonth() + n, 1);
  const dernier = new Date(cible.getFullYear(), cible.getMonth() + 1, 0).getDate();
  cible.setDate(Math.min(jour, dernier));
  return iso(cible);
}

/**
 * Raccourci clavier dans un champ de date (comme dans Money) : + ou = (jour suivant),
 * − (jour précédent), Page suivante / précédente (± 1 mois), T ou A (aujourd'hui).
 * Renvoie la nouvelle date ISO, ou null si la touche n'est pas un raccourci.
 */
export function raccourciDate(touche, texteIso, aujourdhui) {
  switch (touche) {
    case "+":
    case "=":
      return decalerJours(texteIso || aujourdhui, 1);
    case "-":
    case "−":
      return decalerJours(texteIso || aujourdhui, -1);
    case "PageUp":
      return decalerMois(texteIso || aujourdhui, 1);
    case "PageDown":
      return decalerMois(texteIso || aujourdhui, -1);
    case "t":
    case "T":
    case "a":
    case "A":
      return aujourdhui;
    default:
      return null;
  }
}

/** Centimes → « 1234,56 » (signe moins devant si négatif), pour un champ de saisie. */
export function formaterCentimes(c) {
  const signe = c < 0 ? "-" : "";
  const a = Math.abs(c);
  return `${signe}${Math.floor(a / 100)},${p2(a % 100)}`;
}

/**
 * Calcule un montant tapé avec des opérations simples : « 12,50+3,20 », « 3*4,99 »,
 * « (100-12,5)/2 ». Les nombres sont convertis en centimes (entiers) ; un produit ou un
 * quotient est arrondi au centime. Renvoie les centimes, ou null si l'expression est invalide.
 * Un simple nombre (« 42 », « -8,90 », « 1 234,56 € ») est aussi accepté.
 */
export function calculerMontant(texte) {
  const t = String(texte ?? "")
    .replace(/[\s  €]/g, "")
    .replace(/−/g, "-")
    .replace(/[x×]/gi, "*")
    .replace(/÷/g, "/");
  if (!t) return null;
  let i = 0;
  const nombre = () => {
    const m = /^\d+(?:[.,]\d{0,2})?/.exec(t.slice(i));
    if (!m) return null;
    i += m[0].length;
    const [ent, dec = ""] = m[0].split(/[.,]/);
    return Number(ent) * 100 + Number((dec + "00").slice(0, 2));
  };
  // facteur : nombre, (expression), ou signe devant
  const facteur = () => {
    if (t[i] === "-") {
      i++;
      const v = facteur();
      return v === null ? null : -v;
    }
    if (t[i] === "+") {
      i++;
      return facteur();
    }
    if (t[i] === "(") {
      i++;
      const v = somme();
      if (v === null || t[i] !== ")") return null;
      i++;
      return v;
    }
    return nombre();
  };
  // Arrondi au centime le plus proche, le demi-centime loin de zéro : une dépense
  // (-0,05/2 = -0,03) s'arrondit comme la recette correspondante (0,05/2 = 0,03).
  const arrondi = (x) => Math.sign(x) * Math.round(Math.abs(x));
  const produit = () => {
    let v = facteur();
    while (v !== null && (t[i] === "*" || t[i] === "/")) {
      const op = t[i++];
      const w = facteur();
      if (w === null) return null;
      if (op === "*") v = arrondi((v * w) / 100);
      else {
        if (w === 0) return null;
        v = arrondi((v * 100) / w);
      }
    }
    return v;
  };
  const somme = () => {
    let v = produit();
    while (v !== null && (t[i] === "+" || t[i] === "-")) {
      const op = t[i++];
      const w = produit();
      if (w === null) return null;
      v = op === "+" ? v + w : v - w;
    }
    return v;
  };
  const resultat = somme();
  return resultat !== null && i === t.length && Number.isSafeInteger(resultat) ? resultat : null;
}

/** Vrai si le texte contient un calcul (et pas seulement un nombre). */
export function estCalcul(texte) {
  return /\d\s*[-+*/x×÷]\s*[\d(]/i.test(String(texte ?? "").replace(/^\s*[-+−]/, ""));
}

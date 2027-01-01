// Mise en forme pour l'affichage (les données restent en ISO « AAAA-MM-JJ »).

/** « 2026-11-24 » → « 24/11/2026 » ; toute autre valeur est rendue telle quelle. */
export function dateFr(iso) {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso ?? "");
  return m ? `${m[3]}/${m[2]}/${m[1]}` : (iso ?? "");
}

/**
 * Motif de règle tiré d'un libellé de relevé : on retire les préfixes bancaires (CB, PRLV SEPA,
 * VIR…), les nombres et dates, et on garde les deux premiers mots significatifs.
 * « CB CARREF MKT 2411 LYON 3 » → « CARREF MKT ».
 */
export function motifLibelle(libelle) {
  const PREFIXES = /^(CB|CARTE|PRLV|PRELEVEMENT|SEPA|VIR|VIREMENT|INST|RECU|EMIS|DE|EN|FAVEUR|PAIEMENT|PAR|RETRAIT|DAB|ECH|ECHEANCE|X\d+)$/i;
  const mots = (libelle ?? "")
    .toUpperCase()
    .split(/[\s*/]+/)
    .filter((m) => m && !/\d/.test(m) && !PREFIXES.test(m));
  return mots.slice(0, 2).join(" ") || (libelle ?? "").trim();
}

/** Kio → « 412 Ko », « 35 Mo » ou « 1,4 Go ». */
export function tailleLisible(ko) {
  const n = Number(ko ?? 0);
  if (n < 1024) return `${n} Ko`;
  if (n < 1024 * 1000) return `${Math.round(n / 1024)} Mo`;
  return `${(n / 1024 / 1024).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} Go`;
}

/** Symbole usuel d'une devise, comme côté Rust (Devise::symbole) ; le code reste tel quel sinon. */
export const symbole = (code) => ({ EUR: "€", USD: "$", GBP: "£", JPY: "¥" })[code] ?? code;

/** Centimes et code de devise → « 1 234,56 € ». */
export const montantDevise = (centimes, code) => `${montantCourt(centimes)} ${symbole(code)}`;

/** Centimes → « 1 234,56 » (séparateur des milliers fin, comme le reste de l'application). */
export function montantCourt(centimes, decimales = true) {
  const n = Number(centimes ?? 0) / 100;
  return n.toLocaleString("fr-FR", { minimumFractionDigits: decimales ? 2 : 0, maximumFractionDigits: decimales ? 2 : 0 }).replace(/\s/g, " ");
}

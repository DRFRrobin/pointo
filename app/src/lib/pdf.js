// Affichage des PDF (factures, tickets) dans Pointo, sans autre programme et hors ligne :
// pdf.js est embarqué dans l'application (aucun envoi sur Internet). Il n'est chargé qu'à la
// première ouverture d'un PDF, pour ne pas alourdir le démarrage.

/** Polices standard et tables de caractères livrées avec Pointo (voir vite.config.js). */
export const RESSOURCES_PDF = "pdfjs/";

let chargement = null;

/** Module pdf.js, chargé une seule fois, avec son « worker » local. */
export function pdfjs() {
  chargement ??= Promise.all([
    import("pdfjs-dist"),
    import("pdfjs-dist/build/pdf.worker.min.mjs?url"),
  ]).then(([pdf, worker]) => {
    pdf.GlobalWorkerOptions.workerSrc = worker.default;
    return pdf;
  });
  return chargement;
}

/** Vrai si le chemin (ou le nom) désigne un PDF. */
export const estPdf = (nom) => /\.pdf$/i.test(String(nom ?? ""));

/** Vrai si les octets commencent comme un PDF (`%PDF`). */
export function octetsPdf(octets) {
  const o = new Uint8Array(octets.buffer ?? octets, octets.byteOffset ?? 0, 4);
  return o.length === 4 && o[0] === 0x25 && o[1] === 0x50 && o[2] === 0x44 && o[3] === 0x46;
}

/** Message clair pour une erreur de pdf.js. */
export function messagePdf(e) {
  const nom = e?.name ?? "";
  if (nom === "PasswordException") return "Ce PDF est protégé par un mot de passe : ouvrez-le avec votre lecteur PDF habituel.";
  if (nom === "InvalidPDFException") return "Ce fichier PDF est abîmé ou incomplet : Pointo ne peut pas l'afficher.";
  return `Le PDF n'a pas pu être affiché (${e?.message ?? e}).`;
}

/**
 * Ouvre un PDF à partir de ses octets. Une copie est passée à pdf.js, qui la transfère à son
 * worker : les octets d'origine restent utilisables (enregistrement, nouvel affichage).
 */
export async function ouvrirPdf(octets) {
  const pdf = await pdfjs();
  const base = new URL(RESSOURCES_PDF, document.baseURI).href;
  return pdf.getDocument({
    data: new Uint8Array(octets).slice(),
    isEvalSupported: false,
    enableXfa: false,
    standardFontDataUrl: `${base}standard_fonts/`,
    cMapUrl: `${base}cmaps/`,
    cMapPacked: true,
  }).promise;
}

/**
 * Dessine une page dans un canevas, à l'échelle demandée (1 = 100 %), net sur les écrans à
 * haute densité. Renvoie la tâche de rendu (annulable) ; `rotation` en degrés.
 */
export function dessinerPage(page, canevas, echelle, rotation = 0) {
  const ratio = Math.min(window.devicePixelRatio || 1, 3);
  const vue = page.getViewport({ scale: echelle, rotation });
  // Un canevas trop grand échoue sans bruit : on plafonne à environ 16 millions de pixels.
  const plafond = Math.sqrt(16_000_000 / Math.max(1, vue.width * vue.height));
  const densite = Math.min(ratio, plafond);
  canevas.width = Math.floor(vue.width * densite);
  canevas.height = Math.floor(vue.height * densite);
  canevas.style.width = `${Math.floor(vue.width)}px`;
  canevas.style.height = `${Math.floor(vue.height)}px`;
  const contexte = canevas.getContext("2d");
  return page.render({
    canvasContext: contexte,
    viewport: vue,
    transform: densite !== 1 ? [densite, 0, 0, densite, 0, 0] : undefined,
    background: "#ffffff",
  });
}

/**
 * Première page d'un PDF en image PNG (URL `data:`), de `largeur` pixels : aperçu d'un ticket,
 * miniature, ou image à lire par l'OCR local ou l'IA.
 */
export async function premierePage(octets, largeur = 1600) {
  const doc = await ouvrirPdf(octets);
  try {
    const page = await doc.getPage(1);
    const echelle = largeur / page.getViewport({ scale: 1 }).width;
    const vue = page.getViewport({ scale: echelle });
    const canevas = document.createElement("canvas");
    canevas.width = Math.floor(vue.width);
    canevas.height = Math.floor(vue.height);
    await page.render({ canvasContext: canevas.getContext("2d"), viewport: vue, background: "#ffffff" }).promise;
    return canevas.toDataURL("image/png");
  } finally {
    doc.destroy();
  }
}

/** Échelle pour que la page tienne en largeur (`largeur` px disponibles) ou en entier. */
export function echelleAjustee(page, largeur, hauteur, mode, rotation = 0) {
  const vue = page.getViewport({ scale: 1, rotation });
  const enLargeur = Math.max(0.1, (largeur - 32) / vue.width);
  if (mode === "largeur") return Math.min(enLargeur, 4);
  return Math.max(0.1, Math.min(enLargeur, (hauteur - 32) / vue.height));
}

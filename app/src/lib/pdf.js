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
    return await pageEnImage(await doc.getPage(1), largeur);
  } finally {
    doc.destroy();
  }
}

/** Une page en image PNG (URL `data:`) de `largeur` pixels. */
async function pageEnImage(page, largeur) {
  const echelle = largeur / page.getViewport({ scale: 1 }).width;
  const vue = page.getViewport({ scale: echelle });
  const canevas = document.createElement("canvas");
  canevas.width = Math.floor(vue.width);
  canevas.height = Math.floor(vue.height);
  await page.render({ canvasContext: canevas.getContext("2d"), viewport: vue, background: "#ffffff" }).promise;
  return canevas.toDataURL("image/png");
}

/** Limites d'un PDF joint à l'assistant : pages lues, pages scannées envoyées en image. */
export const PAGES_PDF_MAX = 40;
export const PAGES_SCANNEES_MAX = 5;

/**
 * Texte d'une page à partir des morceaux de pdf.js (`getTextContent().items`) : un retour à la
 * ligne quand la ligne de base change ou que pdf.js l'indique, une espace entre deux morceaux
 * écartés sur la même ligne.
 */
export function texteDesMorceaux(morceaux) {
  let texte = "";
  let y = null;
  let finX = null;
  for (const m of morceaux) {
    if (typeof m?.str !== "string") continue;
    const [, , , , x, yM] = m.transform ?? [0, 0, 0, 0, 0, 0];
    if (y !== null && Math.abs(yM - y) > Math.max(2, (m.height || 0) / 2)) {
      if (!texte.endsWith("\n")) texte += "\n";
    } else if (finX !== null && texte && !/\s$/.test(texte) && m.str && !/^\s/.test(m.str) && x - finX > 1.5) {
      texte += " ";
    }
    texte += m.str;
    y = yM;
    finX = x + (m.width || 0);
    if (m.hasEOL) {
      texte += "\n";
      finX = null;
    }
  }
  return texte.replace(/[ \t]+\n/g, "\n").replace(/\n{3,}/g, "\n\n").trim();
}

/** Une page sans texte sélectionnable (ou presque) est une page scannée, à lire en image. */
export const pageScannee = (texte) => texte.replace(/\s+/g, "").length < 20;

/**
 * Prépare un PDF pour l'assistant, sur le PC : le texte de chaque page (« --- Page n --- »),
 * et l'image des pages scannées (les `PAGES_SCANNEES_MAX` premières), que l'IA recopiera.
 * Renvoie { pages, pagesLues, texte, scannees: [[n, png]], scanneesIgnorees: [n] }.
 */
export async function extrairePdf(octets, { pagesMax = PAGES_PDF_MAX, scanneesMax = PAGES_SCANNEES_MAX, largeur = 1600 } = {}) {
  const doc = await ouvrirPdf(octets);
  try {
    const pages = doc.numPages;
    const pagesLues = Math.min(pages, pagesMax);
    const morceaux = [];
    const scannees = [];
    const scanneesIgnorees = [];
    for (let n = 1; n <= pagesLues; n++) {
      const page = await doc.getPage(n);
      const t = texteDesMorceaux((await page.getTextContent()).items);
      if (!pageScannee(t)) morceaux.push(`--- Page ${n} ---\n${t}`);
      else if (scannees.length < scanneesMax) scannees.push([n, await pageEnImage(page, largeur)]);
      else scanneesIgnorees.push(n);
      page.cleanup();
    }
    return { pages, pagesLues, texte: morceaux.join("\n\n"), scannees, scanneesIgnorees };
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

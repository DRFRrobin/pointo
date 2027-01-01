// PDF d'une discussion de l'assistant (bouton « Partager en PDF »), aux couleurs de Pointo.
//
// Le document est composé ici, sans navigateur (testé par node --test) : bandeau bleu et logo
// en première page, questions dans des bulles à droite, réponses (Markdown : titres, listes,
// tableaux, citations, code, gras, italique) à côté du logo, modifications faites par l'IA et
// opérations consultées. Les pièces jointes sont affichées en petit, mais en pleine définition :
// - une photo JPEG est recopiée telle quelle (aucune réduction, aucun réencodage), une photo
//   PNG garde tous ses pixels ; on zoome dans le lecteur de PDF pour la lire ;
// - un PDF joint est intégré page par page en vectoriel (texte net à tout zoom).
// Les polices (Inter) sont intégrées, réduites aux caractères employés.

import { PDFDocument, rgb, degrees, LineCapStyle } from "pdf-lib";
import fontkit from "@pdf-lib/fontkit";
import { enLigne } from "./markdown.js";

const LARGEUR = 595.28;
const HAUTEUR = 841.89;
const MARGE = 48;
const BAS = 58; // au-dessous : pied de page
const LARGEUR_UTILE = LARGEUR - 2 * MARGE;
const TAILLE = 10;
const INTERLIGNE = 1.45;
const RETRAIT_REPONSE = 28;
/** Pages d'un PDF joint montrées en vignettes, au plus. */
export const PAGES_PDF_MAX = 12;

const hex = (h) => rgb(parseInt(h.slice(1, 3), 16) / 255, parseInt(h.slice(3, 5), 16) / 255, parseInt(h.slice(5, 7), 16) / 255);
const C = {
  encre: hex("#1d3bd1"),
  encreFonce: hex("#152c9e"),
  texte: hex("#1b1f2a"),
  doux: hex("#5b6275"),
  bordure: hex("#dfe3ee"),
  bulle: hex("#e9edfc"),
  fondCode: hex("#f2f4f9"),
  rouge: hex("#ff4d4d"),
  blanc: rgb(1, 1, 1),
  vert: hex("#1f8a4c"),
  orange: hex("#b86e00"),
  erreur: hex("#c43c3c"),
};
const COULEUR_STATUT = { appliquee: C.vert, proposee: C.encre, refusee: C.doux, annulee: C.doux, echec: C.erreur };

// --- Markdown → blocs ---------------------------------------------------------------------------

const desechapper = (t) => t.replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&amp;/g, "&");

/** Morceaux de texte d'une ligne Markdown, avec leur style (même lecture que l'écran). */
export function morceaux(ligne) {
  const style = { gras: false, italique: false, code: false, barre: false };
  const noms = { strong: "gras", em: "italique", code: "code", del: "barre" };
  const sortie = [];
  for (const part of enLigne(ligne).split(/(<\/?(?:strong|em|code|del)>)/)) {
    if (!part) continue;
    const balise = /^<(\/?)(strong|em|code|del)>$/.exec(part);
    if (balise) style[noms[balise[2]]] = !balise[1];
    else sortie.push({ texte: desechapper(part), ...style });
  }
  return sortie;
}

/** Lignes jointes par un retour à la ligne forcé. */
const avecSauts = (lignes) => lignes.flatMap((l, i) => (i ? [{ saut: true }, ...morceaux(l)] : morceaux(l)));

const PUCE = /^\s*[-*+•]\s+(.*)$/;
const NUMERO = /^\s*(\d{1,3})[.)]\s+(.*)$/;
const LIGNE_TABLEAU = /^\s*\|.*\|\s*$/;
const SEPARATEUR_TABLEAU = /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/;
const cellules = (l) => l.trim().replace(/^\|/, "").replace(/\|$/, "").split("|").map((c) => c.trim());

/** Découpe une réponse en blocs (mêmes règles que lib/markdown.js). */
export function blocsMarkdown(source) {
  const lignes = String(source ?? "").replace(/\r\n?/g, "\n").split("\n");
  const blocs = [];
  let i = 0;
  while (i < lignes.length) {
    const l = lignes[i];
    if (!l.trim()) { i++; continue; }
    const cloture = /^\s*(```|~~~)/.exec(l);
    if (cloture) {
      const code = [];
      i++;
      while (i < lignes.length && !lignes[i].trim().startsWith(cloture[1])) code.push(lignes[i++]);
      i++;
      blocs.push({ type: "code", lignes: code });
      continue;
    }
    const titre = /^\s*(#{1,6})\s+(.*?)\s*#*\s*$/.exec(l);
    if (titre) { blocs.push({ type: "titre", niveau: titre[1].length, morceaux: morceaux(titre[2]) }); i++; continue; }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(l)) { blocs.push({ type: "trait" }); i++; continue; }
    if (LIGNE_TABLEAU.test(l) && SEPARATEUR_TABLEAU.test(lignes[i + 1] ?? "")) {
      const entete = cellules(l);
      const aligner = cellules(lignes[i + 1]).map((c) => (c.endsWith(":") ? (c.startsWith(":") ? "centre" : "droite") : "gauche"));
      i += 2;
      const corps = [];
      while (i < lignes.length && LIGNE_TABLEAU.test(lignes[i])) corps.push(cellules(lignes[i++]));
      blocs.push({ type: "tableau", aligner, entete: entete.map(morceaux), corps: corps.map((r) => entete.map((_, k) => morceaux(r[k] ?? ""))) });
      continue;
    }
    if (/^\s*>/.test(l)) {
      const cite = [];
      while (i < lignes.length && /^\s*>/.test(lignes[i])) cite.push(lignes[i++].replace(/^\s*>\s?/, ""));
      blocs.push({ type: "citation", blocs: blocsMarkdown(cite.join("\n")) });
      continue;
    }
    const puce = PUCE.test(l);
    if (puce || NUMERO.test(l)) {
      const motif = puce ? PUCE : NUMERO;
      const elements = [];
      const debut = puce ? 1 : +NUMERO.exec(l)[1];
      while (i < lignes.length) {
        const m = motif.exec(lignes[i]);
        if (m) { elements.push([puce ? m[1] : m[2]]); i++; continue; }
        if (elements.length && /^\s{2,}\S/.test(lignes[i]) && !PUCE.test(lignes[i]) && !NUMERO.test(lignes[i])) {
          elements[elements.length - 1].push(lignes[i].trim());
          i++;
          continue;
        }
        break;
      }
      blocs.push({ type: "liste", ordonnee: !puce, debut, elements: elements.map(avecSauts) });
      continue;
    }
    const para = [];
    while (
      i < lignes.length && lignes[i].trim() &&
      !/^\s*(```|~~~|#{1,6}\s|>)/.test(lignes[i]) && !PUCE.test(lignes[i]) && !NUMERO.test(lignes[i]) &&
      !(LIGNE_TABLEAU.test(lignes[i]) && SEPARATEUR_TABLEAU.test(lignes[i + 1] ?? ""))
    ) para.push(lignes[i++]);
    if (!para.length) para.push(lignes[i++]);
    blocs.push({ type: "paragraphe", morceaux: avecSauts(para) });
  }
  return blocs;
}

// --- Photos -------------------------------------------------------------------------------------

/** Orientation EXIF d'un JPEG (1 à 8 ; 1 si absente). Le PDF montre l'image telle qu'enregistrée. */
export function orientationJpeg(o) {
  if (!(o[0] === 0xff && o[1] === 0xd8)) return 1;
  let i = 2;
  while (i + 4 < o.length && o[i] === 0xff) {
    const marque = o[i + 1];
    const long = (o[i + 2] << 8) | o[i + 3];
    if (marque === 0xda) break;
    if (marque === 0xe1 && o[i + 4] === 0x45 && o[i + 5] === 0x78 && o[i + 6] === 0x69 && o[i + 7] === 0x66) {
      const t = i + 10; // début de l'en-tête TIFF
      const ii = o[t] === 0x49;
      const u16 = (p) => (ii ? o[p] | (o[p + 1] << 8) : (o[p] << 8) | o[p + 1]);
      const u32 = (p) => (ii ? (o[p] | (o[p + 1] << 8) | (o[p + 2] << 16)) + o[p + 3] * 2 ** 24 : o[p] * 2 ** 24 + ((o[p + 1] << 16) | (o[p + 2] << 8) | o[p + 3]));
      const ifd = t + u32(t + 4);
      const n = u16(ifd);
      for (let k = 0; k < n; k++) {
        const e = ifd + 2 + k * 12;
        if (e + 12 > o.length) break;
        if (u16(e) === 0x0112) {
          const v = u16(e + 8);
          return v >= 1 && v <= 8 ? v : 1;
        }
      }
      return 1;
    }
    i += 2 + long;
  }
  return 1;
}

const estPng = (o) => o[0] === 0x89 && o[1] === 0x50 && o[2] === 0x4e && o[3] === 0x47;

// --- Mise en page --------------------------------------------------------------------------------

class Composition {
  constructor(doc, polices, textes) {
    this.doc = doc;
    this.p = polices;
    this.t = textes;
    this.pages = [];
  }

  /** Remplace les caractères absents des polices (émojis…) : le PDF n'affiche jamais de carré vide. */
  propre(texte) {
    const font = this.p.regulier.embedder?.font;
    // eslint-disable-next-line no-misleading-character-class -- caractères invisibles, retirés un à un
    let s = String(texte ?? "").replace(/\t/g, "    ").replace(/[​-‍️]/g, "");
    if (!font?.hasGlyphForCodePoint) return s;
    let sortie = "";
    for (const c of s) {
      const cp = c.codePointAt(0);
      if (cp < 32) sortie += " ";
      else if (font.hasGlyphForCodePoint(cp)) sortie += c;
      else if (cp === 0x202f || cp === 0xa0) sortie += " ";
      else if (cp >= 0x2190 && cp <= 0x21ff) sortie += "→";
    }
    return sortie;
  }

  police(m) {
    if (m.gras) return this.p.gras;
    if (m.italique) return this.p.italique;
    return this.p.regulier;
  }

  largeur(texte, police, taille) {
    return police.widthOfTextAtSize(texte, taille);
  }

  // --- Pages ---

  nouvellePage() {
    const page = this.doc.addPage([LARGEUR, HAUTEUR]);
    this.pages.push(page);
    this.page = page;
    if (this.pages.length === 1) {
      this.y = HAUTEUR - this.dessinerBandeau(page);
    } else {
      this.dessinerEnteteSuite(page);
      this.y = HAUTEUR - 70;
    }
  }

  /** Assure `h` points de hauteur libre ; sinon, page suivante. Renvoie vrai si la page a changé. */
  place(h) {
    if (this.y - h >= BAS) return false;
    this.nouvellePage();
    return true;
  }

  logo(page, x, y, taille, inverse = false) {
    const k = taille / 64;
    const r = 15 * k;
    page.drawSvgPath(rectangleArrondi(taille, taille, r), { x, y: y + taille, color: inverse ? C.blanc : C.encre });
    page.drawSvgPath("M13 33 L24 45 L41 17 C45 9 57 10 55 19 C53 27 44 29 37 26", {
      x, y: y + taille, scale: k, borderColor: inverse ? C.encre : C.blanc, borderWidth: 6.5, borderLineCap: LineCapStyle.Round,
    });
    page.drawCircle({ x: x + 50 * k, y: y + taille - 47 * k, size: 4.5 * k, color: C.rouge });
  }

  dessinerBandeau(page) {
    const h = 118;
    page.drawRectangle({ x: 0, y: HAUTEUR - h, width: LARGEUR, height: h, color: C.encre });
    // Liseré plus foncé, rappel des boutons de l'application.
    page.drawRectangle({ x: 0, y: HAUTEUR - h, width: LARGEUR, height: 3, color: C.encreFonce });
    this.logo(page, MARGE, HAUTEUR - 64, 34, true);
    page.drawText("Pointo", { x: MARGE + 46, y: HAUTEUR - 54, size: 22, font: this.p.titre, color: C.blanc });
    const sous = this.propre(this.t.sousTitre);
    page.drawText(sous, { x: MARGE + 46, y: HAUTEUR - 71, size: 9.5, font: this.p.regulier, color: rgb(0.85, 0.88, 1) });
    // Titre de la discussion, puis date et nombre d'échanges.
    let y = HAUTEUR - h - 34;
    const lignesTitre = this.couper(this.propre(this.t.titre), this.p.titre, 19, LARGEUR_UTILE).slice(0, 3);
    for (const l of lignesTitre) {
      page.drawText(l, { x: MARGE, y, size: 19, font: this.p.titre, color: C.texte });
      y -= 24;
    }
    page.drawText(this.propre(this.t.details), { x: MARGE, y: y + 4, size: 9, font: this.p.regulier, color: C.doux });
    y -= 12;
    page.drawLine({ start: { x: MARGE, y }, end: { x: LARGEUR - MARGE, y }, thickness: 0.6, color: C.bordure });
    return HAUTEUR - y + 22;
  }

  dessinerEnteteSuite(page) {
    this.logo(page, MARGE, HAUTEUR - 40, 14);
    page.drawText("Pointo", { x: MARGE + 20, y: HAUTEUR - 36, size: 10, font: this.p.titre, color: C.encre });
    const titre = this.tronquer(this.propre(this.t.titre), this.p.regulier, 8.5, LARGEUR_UTILE - 90);
    page.drawText(titre, { x: LARGEUR - MARGE - this.largeur(titre, this.p.regulier, 8.5), y: HAUTEUR - 35, size: 8.5, font: this.p.regulier, color: C.doux });
    page.drawLine({ start: { x: MARGE, y: HAUTEUR - 48 }, end: { x: LARGEUR - MARGE, y: HAUTEUR - 48 }, thickness: 0.6, color: C.bordure });
  }

  piedsDePage() {
    const n = this.pages.length;
    this.pages.forEach((page, i) => {
      page.drawLine({ start: { x: MARGE, y: 40 }, end: { x: LARGEUR - MARGE, y: 40 }, thickness: 0.6, color: C.bordure });
      const gauche = this.propre(this.t.pied);
      page.drawText(gauche, { x: MARGE, y: 26, size: 8, font: this.p.regulier, color: C.doux });
      const droite = this.propre(this.t.page(i + 1, n));
      page.drawText(droite, { x: LARGEUR - MARGE - this.largeur(droite, this.p.regulier, 8), y: 26, size: 8, font: this.p.regulier, color: C.doux });
    });
  }

  // --- Texte ---

  /** Texte simple coupé en lignes. */
  couper(texte, police, taille, largeur) {
    return this.lignesRiches([{ texte }], largeur, taille, police).map((l) => l.map((m) => m.texte).join(""));
  }

  tronquer(texte, police, taille, largeur) {
    if (this.largeur(texte, police, taille) <= largeur) return texte;
    let t = texte;
    while (t.length > 1 && this.largeur(`${t}…`, police, taille) > largeur) t = t.slice(0, -1);
    return `${t.trimEnd()}…`;
  }

  /** Coupe des morceaux stylés en lignes de `largeur` au plus. Chaque ligne : [{ texte, police, x, … }]. */
  lignesRiches(morceauxSource, largeur, taille, policeImposee = null) {
    const lignes = [];
    let ligne = [];
    let x = 0;
    const finir = () => {
      // Espaces de fin retirés.
      while (ligne.length && !ligne[ligne.length - 1].texte.trim()) x -= ligne.pop().largeur;
      if (ligne.length) {
        const d = ligne[ligne.length - 1];
        const sans = d.texte.replace(/\s+$/, "");
        if (sans !== d.texte) { d.texte = sans; d.largeur = this.largeur(sans, d.police, taille); }
      }
      lignes.push(ligne);
      ligne = [];
      x = 0;
    };
    const ajouter = (mot, m, police) => {
      const l = this.largeur(mot, police, taille);
      const precedent = ligne[ligne.length - 1];
      if (precedent && precedent.style === m && precedent.police === police) {
        precedent.texte += mot;
        precedent.largeur += l;
      } else ligne.push({ texte: mot, police, largeur: l, style: m, code: m.code, barre: m.barre, x });
      x += l;
    };
    for (const m of morceauxSource) {
      if (m.saut) { finir(); continue; }
      const police = policeImposee ?? this.police(m);
      for (const mot of this.propre(m.texte).split(/(\s+)/)) {
        if (!mot) continue;
        const espace = !mot.trim();
        if (espace) {
          if (ligne.length) ajouter(" ", m, police);
          continue;
        }
        let l = this.largeur(mot, police, taille);
        if (x + l > largeur && ligne.length) finir();
        if (l <= largeur) { ajouter(mot, m, police); continue; }
        // Mot plus long que la ligne (adresse, numéro) : coupé où il faut.
        let reste = mot;
        while (reste) {
          let n = reste.length;
          while (n > 1 && this.largeur(reste.slice(0, n), police, taille) > largeur - x) n--;
          ajouter(reste.slice(0, n), m, police);
          reste = reste.slice(n);
          if (reste) finir();
        }
        l = 0;
      }
    }
    if (ligne.length || !lignes.length) finir();
    // Abscisses recalculées après fusion des morceaux.
    for (const l of lignes) {
      let xx = 0;
      for (const m of l) { m.x = xx; xx += m.largeur; }
    }
    return lignes;
  }

  dessinerLigne(ligne, x, y, taille, couleur) {
    for (const m of ligne) {
      if (m.code) {
        this.page.drawRectangle({ x: x + m.x - 1.5, y: y - taille * 0.28, width: m.largeur + 3, height: taille * 1.22, color: C.fondCode });
      }
      this.page.drawText(m.texte, { x: x + m.x, y, size: taille, font: m.police, color: m.code ? C.encreFonce : couleur });
      if (m.barre) {
        this.page.drawLine({ start: { x: x + m.x, y: y + taille * 0.3 }, end: { x: x + m.x + m.largeur, y: y + taille * 0.3 }, thickness: 0.6, color: couleur });
      }
    }
  }

  /** Paragraphe : lignes dessinées à partir de this.y, page suivante si besoin. */
  paragraphe(morceauxSource, x, largeur, { taille = TAILLE, couleur = C.texte, police = null } = {}) {
    const pas = taille * INTERLIGNE;
    for (const ligne of this.lignesRiches(morceauxSource, largeur, taille, police)) {
      this.place(pas);
      this.dessinerLigne(ligne, x, this.y - taille, taille, couleur);
      this.y -= pas;
    }
  }

  // --- Blocs Markdown ---

  blocs(blocs, x, largeur) {
    blocs.forEach((b, i) => {
      if (i) this.y -= 6;
      this.bloc(b, x, largeur);
    });
  }

  bloc(b, x, largeur) {
    switch (b.type) {
      case "titre": {
        const taille = [15, 13.5, 12, 11, 10.5, 10][b.niveau - 1] ?? 10.5;
        this.y -= 4;
        this.place(taille * 3);
        this.paragraphe(b.morceaux.map((m) => ({ ...m, gras: true })), x, largeur, { taille });
        break;
      }
      case "paragraphe":
        this.paragraphe(b.morceaux, x, largeur);
        break;
      case "liste": {
        b.elements.forEach((el, k) => {
          const marque = b.ordonnee ? `${b.debut + k}.` : "•";
          const retrait = b.ordonnee ? 18 : 13;
          const lignes = this.lignesRiches(el, largeur - retrait, TAILLE);
          const pas = TAILLE * INTERLIGNE;
          lignes.forEach((ligne, n) => {
            this.place(pas);
            if (n === 0) {
              const police = b.ordonnee ? this.p.gras : this.p.regulier;
              this.page.drawText(marque, { x: x + (b.ordonnee ? retrait - 4 - this.largeur(marque, police, TAILLE) : 2), y: this.y - TAILLE, size: TAILLE, font: police, color: b.ordonnee ? C.encre : C.doux });
            }
            this.dessinerLigne(ligne, x + retrait, this.y - TAILLE, TAILLE, C.texte);
            this.y -= pas;
          });
          this.y -= 2;
        });
        break;
      }
      case "citation": {
        const debut = { page: this.page, y: this.y };
        this.blocs(b.blocs, x + 12, largeur - 12);
        this.barreVerticale(debut, x, C.bordure);
        break;
      }
      case "code": {
        const taille = 8.5;
        const pas = taille * 1.4;
        const lignes = b.lignes.flatMap((l) => this.couper(l || " ", this.p.regulier, taille, largeur - 16));
        let k = 0;
        while (k < lignes.length) {
          this.place(pas + 10);
          const tient = Math.max(1, Math.min(lignes.length - k, Math.floor((this.y - BAS - 10) / pas)));
          const h = tient * pas + 10;
          dessinerRectangleArrondi(this.page, x, this.y - h, largeur, h, 5, { color: C.fondCode });
          for (let n = 0; n < tient; n++) {
            this.page.drawText(lignes[k + n], { x: x + 8, y: this.y - 5 - taille - n * pas, size: taille, font: this.p.regulier, color: C.texte });
          }
          this.y -= h;
          k += tient;
        }
        break;
      }
      case "trait":
        this.place(10);
        this.y -= 4;
        this.page.drawLine({ start: { x, y: this.y }, end: { x: x + largeur, y: this.y }, thickness: 0.6, color: C.bordure });
        this.y -= 4;
        break;
      case "tableau":
        this.tableau(b, x, largeur);
        break;
      default:
    }
  }

  /** Barre verticale à gauche d'un bloc (citation), sur chaque page qu'il occupe. */
  barreVerticale(debut, x, couleur) {
    const i0 = this.pages.indexOf(debut.page);
    for (let i = i0; i < this.pages.length; i++) {
      const haut = i === i0 ? debut.y : HAUTEUR - 70;
      const bas = i === this.pages.length - 1 ? this.y : BAS;
      if (haut > bas) this.pages[i].drawRectangle({ x, y: bas, width: 2.5, height: haut - bas, color: couleur });
    }
  }

  tableau(b, x, largeur) {
    const taille = 8.8;
    const pas = taille * 1.4;
    const remp = 5;
    const n = b.entete.length;
    const naturelle = (cellule, gras) =>
      cellule.reduce((t, m) => t + this.largeur(this.propre(m.texte), gras ? this.p.gras : this.police(m), taille), 0) + 2 * remp + 1;
    const voulues = b.entete.map((e, k) => Math.max(naturelle(e, true), ...b.corps.map((r) => naturelle(r[k], false)), 28));
    const total = voulues.reduce((a, v) => a + v, 0);
    let largeurs = voulues;
    if (total > largeur) {
      // Trop large : chaque colonne garde un minimum, le reste est partagé selon le contenu.
      const minimum = Math.min(60, largeur / n);
      const surplus = voulues.map((v) => Math.max(0, v - minimum));
      const somme = surplus.reduce((a, v) => a + v, 0) || 1;
      largeurs = voulues.map((v, k) => Math.min(v, minimum + (surplus[k] / somme) * (largeur - minimum * n)));
    }
    const rangee = (cellules, entete) => {
      const lignes = cellules.map((c, k) => this.lignesRiches(entete ? c.map((m) => ({ ...m, gras: true })) : c, largeurs[k] - 2 * remp, taille));
      const h = Math.max(...lignes.map((l) => l.length)) * pas + 2 * remp - 2;
      if (this.place(h)) this.y -= 2;
      if (entete) this.page.drawRectangle({ x, y: this.y - h, width: largeurs.reduce((a, v) => a + v, 0), height: h, color: C.fondCode });
      let xx = x;
      lignes.forEach((ls, k) => {
        ls.forEach((ligne, j) => {
          const lt = ligne.reduce((a, m) => a + m.largeur, 0);
          const dx = b.aligner[k] === "droite" ? largeurs[k] - 2 * remp - lt : b.aligner[k] === "centre" ? (largeurs[k] - 2 * remp - lt) / 2 : 0;
          this.dessinerLigne(ligne, xx + remp + dx, this.y - remp - taille + 1 - j * pas, taille, C.texte);
        });
        xx += largeurs[k];
      });
      this.y -= h;
      this.page.drawLine({ start: { x, y: this.y }, end: { x: xx, y: this.y }, thickness: entete ? 0.9 : 0.5, color: entete ? C.doux : C.bordure });
    };
    rangee(b.entete, true);
    for (const r of b.corps) rangee(r, false);
  }

  // --- Pièces jointes ---

  /** Vignettes d'une pièce jointe, alignées à droite. */
  async piece(piece, ticket) {
    const legende = (texte, couleur = C.doux, police = this.p.regulier) => {
      const lignes = this.couper(this.propre(texte), police, 8, LARGEUR_UTILE * 0.7);
      for (const l of lignes) {
        this.place(11);
        this.page.drawText(l, { x: LARGEUR - MARGE - this.largeur(l, police, 8), y: this.y - 8, size: 8, font: police, color: couleur });
        this.y -= 11;
      }
    };
    if (piece?.pdf) {
      const montrees = piece.pages;
      const l = 104;
      const ecart = 8;
      const parRangee = Math.max(1, Math.floor((LARGEUR_UTILE * 0.8 + ecart) / (l + ecart)));
      for (let r = 0; r < montrees.length; r += parRangee) {
        const rangee = montrees.slice(r, r + parRangee);
        const hs = rangee.map((p) => (l * p.height) / p.width);
        const h = Math.max(...hs);
        this.place(r + parRangee >= montrees.length ? Math.min(h + 60, HAUTEUR - 140) : h + 4);
        let x = LARGEUR - MARGE - rangee.length * l - (rangee.length - 1) * ecart;
        rangee.forEach((p, k) => {
          const y = this.y - hs[k];
          this.page.drawRectangle({ x, y, width: l, height: hs[k], color: C.blanc });
          if (!p.vide) this.page.drawPage(p, { x, y, width: l, height: hs[k] });
          this.page.drawRectangle({ x, y, width: l, height: hs[k], borderColor: C.bordure, borderWidth: 0.8 });
          x += l + ecart;
        });
        this.y -= h + ecart;
      }
      legende(this.t.legendePdf(ticket.nom, piece.total, piece.total - montrees.length));
    } else if (piece?.image) {
      const { image, orientation } = piece;
      const couchee = orientation >= 5;
      const [lv, hv] = couchee ? [image.height, image.width] : [image.width, image.height];
      const echelle = Math.min(190 / lv, 230 / hv);
      const bw = lv * echelle;
      const bh = hv * echelle;
      // La photo reste sur la même page que la question qui la suit.
      this.place(Math.min(bh + 60, HAUTEUR - 140));
      const bx = LARGEUR - MARGE - bw;
      const by = this.y - bh;
      this.page.drawRectangle({ x: bx - 3, y: by - 3, width: bw + 6, height: bh + 6, color: C.blanc, borderColor: C.bordure, borderWidth: 0.8 });
      let o = { x: bx, y: by, width: bw, height: bh };
      if (orientation === 3 || orientation === 4) o = { x: bx + bw, y: by + bh, width: bw, height: bh, rotate: degrees(180) };
      else if (orientation === 6 || orientation === 7) o = { x: bx, y: by + bh, width: bh, height: bw, rotate: degrees(-90) };
      else if (orientation === 5 || orientation === 8) o = { x: bx + bw, y: by, width: bh, height: bw, rotate: degrees(90) };
      this.page.drawImage(image, o);
      this.y -= bh + 8;
      legende(this.t.legendeImage(ticket.nom, lv, hv));
    } else {
      legende(`${ticket.nom} ${this.t.introuvable}`);
    }
    if (ticket.erreur) legende(this.t.nonLue(ticket.erreur), C.erreur);
    this.y -= 4;
  }

  // --- Messages ---

  question(texte) {
    const taille = TAILLE;
    const pas = taille * INTERLIGNE;
    const remp = 9;
    const max = LARGEUR_UTILE * 0.74;
    const lignes = this.lignesRiches([{ texte }].flatMap((m) => m.texte.split("\n").flatMap((l, i) => (i ? [{ saut: true }, { texte: l }] : [{ texte: l }]))), max - 2 * remp, taille, this.p.regulier);
    const large = Math.max(...lignes.map((l) => l.reduce((a, m) => a + m.largeur, 0)), 10) + 2 * remp;
    this.place(14);
    const vous = this.propre(this.t.vous);
    this.page.drawText(vous, { x: LARGEUR - MARGE - this.largeur(vous, this.p.gras, 8), y: this.y - 8, size: 8, font: this.p.gras, color: C.doux });
    this.y -= 13;
    let k = 0;
    while (k < lignes.length) {
      this.place(pas + 2 * remp);
      const tient = Math.max(1, Math.min(lignes.length - k, Math.floor((this.y - BAS - 2 * remp) / pas)));
      const h = tient * pas + 2 * remp - 3;
      const x = LARGEUR - MARGE - large;
      dessinerRectangleArrondi(this.page, x, this.y - h, large, h, 11, { color: C.bulle });
      for (let n = 0; n < tient; n++) this.dessinerLigne(lignes[k + n], x + remp, this.y - remp - taille + 1 - n * pas, taille, C.texte);
      this.y -= h + 4;
      k += tient;
    }
  }

  reponse(m) {
    const x = MARGE + RETRAIT_REPONSE;
    const largeur = LARGEUR_UTILE - RETRAIT_REPONSE;
    this.place(40);
    this.logo(this.page, MARGE, this.y - 18, 18);
    this.page.drawText("Pointo", { x, y: this.y - 8, size: 8, font: this.p.gras, color: C.encre });
    this.y -= 14;
    this.blocs(blocsMarkdown(m.reponse || this.t.rienRepondu), x, largeur);

    for (const a of m.actions ?? []) {
      this.y -= 8;
      // Carte d'une modification : gardée d'un seul tenant si elle tient sur une page.
      const lignes = 2 + this.lignesRiches([{ texte: a.preparee?.resume ?? "" }], largeur - 10, 9.5).length + (a.detail && a.statut !== "proposee" ? this.lignesRiches([{ texte: a.detail }], largeur - 10, 8.5).length : 0);
      this.place(lignes * 14 + 10);
      const debut = { page: this.page, y: this.y };
      this.y -= 6;
      const couleur = COULEUR_STATUT[a.statut] ?? C.doux;
      this.paragraphe([{ texte: `${this.t.statut(a.statut)} · ${this.t.modification(a.numero)}`, gras: true }], x + 10, largeur - 10, { taille: 8.5, couleur });
      this.paragraphe([{ texte: a.preparee?.resume ?? "" }], x + 10, largeur - 10, { taille: 9.5 });
      if (a.detail && a.statut !== "proposee") this.paragraphe([{ texte: a.detail }], x + 10, largeur - 10, { taille: 8.5, couleur: C.doux });
      this.y -= 4;
      this.barreVerticale(debut, x, couleur);
    }

    if (m.brouillon_ajoute) {
      this.y -= 6;
      this.paragraphe([{ texte: this.t.brouillon, italique: true }], x, largeur, { taille: 8.5, couleur: C.doux });
    }

    const ops = m.operations ?? [];
    if (ops.length) {
      this.y -= 8;
      this.paragraphe([{ texte: this.t.consultees(ops.length), gras: true }], x, largeur, { taille: 8.5, couleur: C.doux });
      for (const o of ops) {
        const pas = 12;
        this.place(pas);
        const yy = this.y - 8.5;
        const montant = this.propre(o.montant ?? "");
        this.page.drawText(this.propre(this.t.date(o.date)), { x: x + 4, y: yy, size: 8.5, font: this.p.regulier, color: C.doux });
        const tiers = this.tronquer(this.propre(o.tiers || o.memo || "—"), this.p.regulier, 8.5, largeur - 170);
        this.page.drawText(tiers, { x: x + 70, y: yy, size: 8.5, font: this.p.regulier, color: C.texte });
        this.page.drawText(montant, { x: x + largeur - this.largeur(montant, this.p.gras, 8.5), y: yy, size: 8.5, font: this.p.gras, color: montant.startsWith("-") ? C.erreur : C.texte });
        this.y -= pas;
      }
    }
  }
}

/** Chemin SVG d'un rectangle aux coins arrondis (origine en haut à gauche, y vers le bas). */
function rectangleArrondi(l, h, r) {
  const k = 0.5523 * r;
  return `M ${r} 0 H ${l - r} C ${l - r + k} 0 ${l} ${r - k} ${l} ${r} V ${h - r} C ${l} ${h - r + k} ${l - r + k} ${h} ${l - r} ${h} H ${r} C ${r - k} ${h} 0 ${h - r + k} 0 ${h - r} V ${r} C 0 ${r - k} ${r - k} 0 ${r} 0 Z`;
}

function dessinerRectangleArrondi(page, x, y, l, h, r, options) {
  page.drawSvgPath(rectangleArrondi(l, h, Math.min(r, h / 2, l / 2)), { x, y: y + h, ...options });
}

// --- Entrée ---------------------------------------------------------------------------------------

// traduction: ignorer (les versions traduites sont dans partageDiscussion.js)
const TEXTES_FR = {
  sousTitre: "Discussion avec l'assistant",
  vous: "Vous",
  introuvable: "(introuvable)",
  rienRepondu: "Le modèle n'a rien répondu.",
  brouillon: "Une opération attend votre validation dans « À valider ».",
  nonLue: (raison) => `Pointo n'a pas pu lire cette image : ${raison}`,
  statut: (s) => ({ proposee: "À confirmer", appliquee: "Appliquée", refusee: "Refusée", annulee: "Annulée", echec: "Échec" })[s] ?? s,
  modification: (n) => `Modification n°${n}`,
  consultees: (n) => `${n} opération${n > 1 ? "s" : ""} consultée${n > 1 ? "s" : ""}`,
  legendeImage: (nom, l, h) => `${nom} · ${l} × ${h} px, pleine définition : zoomez pour la lire`,
  legendePdf: (nom, n, cachees) => `${nom} · ${n} page${n > 1 ? "s" : ""}${cachees ? `, ${PAGES_PDF_MAX} premières montrées` : ""} · zoomez pour lire`,
  page: (i, n) => `Page ${i} sur ${n}`,
  date: (d) => (/^\d{4}-\d{2}-\d{2}$/.test(d ?? "") ? `${d.slice(8)}/${d.slice(5, 7)}/${d.slice(0, 4)}` : d ?? ""),
};
// traduction: reprendre

/**
 * Compose le PDF d'une discussion.
 * @param {object} p
 * @param {{ titre: string, messages: object[] }} p.discussion
 * @param {{ regulier, gras, italique, titre }} p.polices  octets des polices TrueType
 * @param {(ticket) => Promise<{ pdf: boolean, octets: Uint8Array } | null>} p.lirePiece
 * @param {string} p.details  ligne sous le titre (date d'export, nombre d'échanges)
 * @param {string} p.pied  texte du pied de page
 * @param {object} [p.textes]  textes traduits (voir TEXTES_FR)
 * @returns {Promise<Uint8Array>}
 */
export async function genererPdfDiscussion(parametres) {
  try {
    return await composer(parametres, true);
  } catch (e) {
    // Un PDF joint mal formé peut faire échouer l'enregistrement : la discussion est alors
    // partagée sans ses vignettes de PDF (les photos restent).
    if (!(parametres.discussion?.messages ?? []).some((m) => /\.pdf$/i.test(m.ticket?.chemin ?? m.ticket?.nom ?? ""))) throw e;
    return composer(parametres, false);
  }
}

async function composer({ discussion, polices, lirePiece, details = "", pied = "Pointo", textes = {}, langue = "fr", date = new Date() }, avecPdf) {
  const doc = await PDFDocument.create();
  doc.registerFontkit(fontkit);
  const charger = (o) => doc.embedFont(o, { subset: true });
  const p = {
    regulier: await charger(polices.regulier),
    gras: await charger(polices.gras),
    italique: await charger(polices.italique),
    titre: await charger(polices.titre),
  };
  const titre = discussion.titre || "Discussion";
  const c = new Composition(doc, p, { ...TEXTES_FR, ...textes, titre, details, pied });
  doc.setTitle(`Pointo – ${titre}`, { showInWindowTitleBar: true });
  doc.setCreator("Pointo");
  doc.setProducer("Pointo");
  doc.setLanguage(langue);
  doc.setCreationDate(date);
  doc.setModificationDate(date);

  // Pièces jointes lues et intégrées d'abord (une même pièce n'est intégrée qu'une fois).
  const pieces = new Map();
  for (const m of discussion.messages ?? []) {
    const t = m.ticket;
    if (!t) continue;
    const cle = t.chemin || t.nom;
    if (pieces.has(cle)) continue;
    let piece = null;
    try {
      const lu = await lirePiece(t);
      if (lu?.pdf && !avecPdf) piece = null;
      else if (lu?.pdf) {
        const source = await PDFDocument.load(new Uint8Array(lu.octets), { ignoreEncryption: true, updateMetadata: false });
        const n = source.getPageCount();
        // Page sans contenu (page blanche) : pdf-lib ne sait pas l'intégrer, elle reste blanche.
        const sources = source.getPages().slice(0, PAGES_PDF_MAX);
        const pleines = sources.filter((pg) => pg.node.Contents());
        const integrees = pleines.length ? await doc.embedPages(pleines) : [];
        const pages = sources.map((pg) => {
          const k = pleines.indexOf(pg);
          if (k >= 0) return integrees[k];
          const { width, height } = pg.getSize();
          return { vide: true, width, height };
        });
        piece = { pdf: true, pages, total: n };
      } else if (lu?.octets) {
        // Copie dans un tampon à soi : pdf-lib lit le tampon entier, sans tenir compte du
        // décalage d'une vue (Buffer de Node, sous-tableau).
        const o = new Uint8Array(lu.octets);
        piece = estPng(o)
          ? { image: await doc.embedPng(o), orientation: 1 }
          : { image: await doc.embedJpg(o), orientation: orientationJpeg(o) };
      }
    } catch {
      piece = null; // fichier déplacé, PDF protégé… : la pièce reste citée par son nom
    }
    pieces.set(cle, piece);
  }

  c.nouvellePage();
  for (const [i, m] of (discussion.messages ?? []).entries()) {
    if (i) c.y -= 16;
    if (m.ticket) await c.piece(pieces.get(m.ticket.chemin || m.ticket.nom) ?? null, m.ticket);
    c.question(m.question ?? "");
    c.y -= 8;
    c.reponse(m);
  }
  c.piedsDePage();
  return doc.save();
}

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { PDFDocument } from "pdf-lib";
import { blocsMarkdown, morceaux, orientationJpeg, genererPdfDiscussion, PAGES_PDF_MAX } from "./pdfDiscussion.js";

const police = (nom) => readFileSync(new URL(`../polices/${nom}`, import.meta.url));
const polices = { regulier: police("Inter-Regular.ttf"), gras: police("Inter-SemiBold.ttf"), italique: police("Inter-Italic.ttf"), titre: police("InterDisplay-Bold.ttf") };

// Petite image JPEG (2 × 2 pixels gris), précédée d'un bloc EXIF « orientation 6 ».
const JPEG = Buffer.from(
  "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDABALDA4MChAODQ4SERATGCgaGBYWGDEjJR0oOjM9PDkzODdASFxOQERXRTc4UG1RV19iZ2hnPk1xeXBkeFxlZ2P/2wBDARESEhgVGC8aGi9jQjhCY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2P/wAARCAACAAIDASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwAooooA/9k=",
  "base64",
);
const EXIF6 = Buffer.from([0xff, 0xe1, 0x00, 0x22, 0x45, 0x78, 0x69, 0x66, 0x00, 0x00, 0x4d, 0x4d, 0x00, 0x2a, 0x00, 0x00, 0x00, 0x08, 0x00, 0x01, 0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
const JPEG_COUCHE = Buffer.concat([JPEG.subarray(0, 2), EXIF6, JPEG.subarray(2)]);

test("lecture du Markdown : mêmes blocs qu'à l'écran", () => {
  const b = blocsMarkdown("# Titre\n\nUn **gras** et `code`.\n\n- un\n- deux\n\n| A | B |\n|---|--:|\n| 1 | 2 |\n\n> cité\n\n```\nx = 1\n```");
  assert.deepEqual(b.map((x) => x.type), ["titre", "paragraphe", "liste", "tableau", "citation", "code"]);
  assert.deepEqual(b[3].aligner, ["gauche", "droite"]);
  assert.deepEqual(morceaux("a **b** <c> & `d`").map((m) => [m.texte, m.gras, m.code]), [["a ", false, false], ["b", true, false], [" <c> & ", false, false], ["d", false, true]]);
});

test("orientation EXIF d'une photo", () => {
  assert.equal(orientationJpeg(JPEG), 1);
  assert.equal(orientationJpeg(JPEG_COUCHE), 6);
  assert.equal(orientationJpeg(Buffer.from("pas une image")), 1);
});

test("PDF de la discussion : photo recopiée telle quelle, PDF joint intégré, pièce manquante citée", async () => {
  const joint = await PDFDocument.create();
  for (let i = 0; i < PAGES_PDF_MAX + 3; i++) joint.addPage([300, 400]);
  const octetsJoint = await joint.save();
  const lus = [];
  const pdf = await genererPdfDiscussion({
    discussion: {
      titre: "Ticket et facture 🧾",
      messages: [
        { question: "Voici un ticket", ticket: { chemin: "C:\\t.jpg", nom: "t.jpg" }, reponse: "Lu : **18,00 €**.\n\n| A | B |\n|---|---|\n| x | y |", actions: [{ numero: 1, statut: "appliquee", preparee: { resume: "Ajouter 18,00 €" }, detail: "Fait." }], operations: [{ id: 1, date: "2026-12-08", tiers: "Carrefour", montant: "-18,00 €" }] },
        { question: "Et ça ?", ticket: { chemin: "C:\\f.pdf", nom: "f.pdf" }, reponse: "Une facture.", actions: [], operations: [] },
        { question: "Et celle-ci ?", ticket: { chemin: "C:\\absente.png", nom: "absente.png", erreur: "délai dépassé" }, reponse: "", actions: [], operations: [] },
      ],
    },
    polices,
    lirePiece: async (t) => {
      lus.push(t.chemin);
      if (t.chemin.endsWith(".pdf")) return { pdf: true, octets: octetsJoint };
      if (t.chemin.endsWith(".jpg")) return { pdf: false, octets: JPEG_COUCHE };
      throw new Error("introuvable");
    },
    details: "Exportée le 10 décembre 2026",
  });
  assert.deepEqual(lus, ["C:\\t.jpg", "C:\\f.pdf", "C:\\absente.png"]);
  assert.equal(Buffer.from(pdf.subarray(0, 5)).toString(), "%PDF-");
  // La photo est intégrée octet pour octet : aucune réduction, aucun réencodage.
  assert.ok(Buffer.from(pdf).indexOf(JPEG_COUCHE) > 0);
  const relu = await PDFDocument.load(pdf);
  assert.ok(relu.getPageCount() >= 1);
  assert.equal(relu.getTitle(), "Pointo – Ticket et facture 🧾");
});

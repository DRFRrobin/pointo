// « Partager en PDF » (onglet Questions) : boîte « Enregistrer sous » de Windows, PDF composé par
// lib/pdfDiscussion.js (chargé seulement à ce moment-là, avec ses polices), écrit par Pointo.

import { choisirEnregistrement, contenuPdf, photoDiscussion, enregistrerPdfDiscussion } from "./api.js";
import { iconePiece, nomPiece } from "./assistant.js";
import { t, langueCourante } from "./traduction.js";
import regulier from "../polices/Inter-Regular.ttf?url";
import gras from "../polices/Inter-SemiBold.ttf?url";
import italique from "../polices/Inter-Italic.ttf?url";
import titre from "../polices/InterDisplay-Bold.ttf?url";

/** Nom de fichier proposé : le titre de la discussion, sans caractère interdit par Windows. */
export function nomFichierPdf(titreDiscussion) {
  const propre = String(titreDiscussion ?? "")
    .replace(/[<>:"/\\|?*\u0000-\u001f]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/[. ]+$/, "")
    .slice(0, 80)
    .trim();
  return `${propre || t("Discussion")} - Pointo.pdf`;
}

const octets = async (url) => new Uint8Array(await (await fetch(url)).arrayBuffer());

/** Textes du PDF, dans la langue de l'interface. */
function textesTraduits() {
  const remplir = (modele, ...v) => t(modele).replace(/\{(\d+)\}/g, (_, n) => v[+n]);
  return {
    sousTitre: t("Discussion avec l'assistant"),
    vous: t("Vous"),
    introuvable: t("(introuvable)"),
    rienRepondu: t("Le modèle n'a rien répondu."),
    brouillon: t("Une opération attend votre validation dans « À valider »."),
    nonLue: (raison) => `${t("Pointo n'a pas pu lire cette image :")} ${raison}`,
    statut: (s) => t({ proposee: "À confirmer", appliquee: "Appliquée", refusee: "Refusée", annulee: "Annulée", echec: "Échec" }[s] ?? s),
    modification: (n) => remplir("Modification n°{0}", n),
    consultees: (n) => remplir(n > 1 ? "{0} opérations consultées" : "{0} opération consultée", n),
    legendeImage: (nom, l, h) => `${nom} · ${remplir("{0} × {1} px, pleine définition : zoomez pour la lire", l, h)}`,
    legendePdf: (nom, n, cachees) =>
      `${nom} · ${remplir(n > 1 ? "{0} pages" : "{0} page", n)}${cachees ? ` (${remplir("{0} premières montrées", n - cachees)})` : ""} · ${t("zoomez pour lire")}`,
    page: (i, n) => remplir("Page {0} sur {1}", i, n),
    date: (d) => new Date(`${d}T12:00:00`).toLocaleDateString(langueCourante()),
  };
}

/**
 * Demande où enregistrer, compose le PDF de la discussion et l'écrit.
 * Renvoie le chemin du PDF, ou null si l'utilisateur a annulé.
 */
export async function partagerEnPdf(discussion) {
  const nom = nomFichierPdf(discussion.titre);
  const dansTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  const chemin = dansTauri ? await choisirEnregistrement(t("Partager la discussion en PDF"), nom, t("Document PDF"), "pdf") : nom;
  if (!chemin) return null;
  const [{ genererPdfDiscussion }, ...polices] = await Promise.all([
    import("./pdfDiscussion.js"),
    octets(regulier), octets(gras), octets(italique), octets(titre),
  ]);
  const langue = langueCourante();
  const maintenant = new Date();
  const quand = maintenant.toLocaleString(langue, { dateStyle: "long", timeStyle: "short" });
  const n = discussion.messages.length;
  const pdf = await genererPdfDiscussion({
    discussion: {
      ...discussion,
      messages: discussion.messages.map((m) => (m.ticket ? { ...m, ticket: { ...m.ticket, nom: nomPiece(m.ticket.nom) } } : m)),
    },
    polices: { regulier: polices[0], gras: polices[1], italique: polices[2], titre: polices[3] },
    lirePiece: async (ticket) => {
      const source = ticket.chemin || ticket.nom;
      if (iconePiece(source) === "document") return { pdf: true, octets: new Uint8Array(await contenuPdf(source)) };
      return { pdf: false, octets: new Uint8Array(await photoDiscussion(source)) };
    },
    details: `${t("Exportée le")} ${quand} · ${t(n > 1 ? "{0} échanges" : "{0} échange").replace("{0}", n)}`,
    pied: `Pointo · ${t("Discussion avec l'assistant")}`,
    textes: textesTraduits(),
    langue,
    date: maintenant,
  });
  await enregistrerPdfDiscussion(chemin, pdf);
  return chemin;
}

// Pont vers les commandes Rust (app/src-tauri/src/main.rs). Hors de la fenêtre Tauri
// (par exemple `npm run dev` dans un navigateur), on renvoie des données factices.
import { commencer, avancer } from "./chargement.svelte.js";
import { premierePage, estPdf, extrairePdf, messagePdf } from "./pdf.js";

const dansTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
import { versionWeb, appelerWeb, choisirFichierWeb, choisirNouveauWeb, choisirAutreWeb, telechargerPieceWeb } from "./web.js";
export const MESSAGE_MAJ = "Téléchargement de la mise à jour…";

// Erreurs techniques fréquentes (Windows, SQLite, réseau) traduites en phrases utiles ; le détail
// d'origine reste à la fin, entre parenthèses, pour un éventuel signalement de bug.
const TRADUCTIONS = [
  [/database is locked|SQLITE_BUSY/i, "Le fichier de comptes est occupé par une autre opération. Réessayez dans un instant."],
  [/os error 32\b|being used by another process/i, "Le fichier est utilisé par un autre programme (OneDrive, antivirus, Excel…). Fermez-le ou attendez la fin de la synchronisation, puis réessayez."],
  [/os error 5\b|Permission denied|Accès refusé/i, "Windows refuse l'accès à ce fichier ou à ce dossier. Vérifiez qu'il n'est pas en lecture seule, ou choisissez un autre emplacement."],
  [/os error 112\b|No space left|disk full/i, "Le disque est plein : libérez de la place, puis réessayez."],
  [/os error 3\b|os error 2\b|No such file|cannot find the (file|path)/i, "Fichier ou dossier introuvable : il a peut-être été déplacé, renommé ou supprimé."],
  [/os error 10061\b|Connection refused|error sending request|dns error|timed out|connexion refusée/i, "Impossible de joindre le service. Vérifiez votre connexion Internet, ou que LM Studio ou Ollama est bien démarré (Paramètres › Intelligence artificielle)."],
  [/file is not a database|malformed/i, "Ce fichier n'est pas un fichier de comptes Pointo lisible. S'il s'agit d'un de vos fichiers, ouvrez plutôt une sauvegarde récente (dossier « Sauvegardes »)."],
];

/** Message d'erreur lisible : jamais de « Error: » en tête, et une phrase claire si possible. */
export function messageErreur(e) {
  const brut = (e instanceof Error ? e.message : String(e ?? "")).replace(/^(Uncaught )?Error:\s*/, "").trim();
  const trouve = TRADUCTIONS.find(([motif]) => motif.test(brut));
  if (!trouve) return brut || "Une erreur inattendue s'est produite.";
  return `${trouve[1]} (Détail : ${brut})`;
}

/** Erreur renvoyée aux écrans : `String(erreur)` donne directement le message lisible. */
class ErreurPointo extends Error {
  toString() {
    return this.message;
  }
}

// Commandes qui peuvent prendre du temps : une fenêtre avec une barre de chargement s'affiche si
// elles durent plus d'une demi-seconde (voir Chargement.svelte). Une fonction reçoit les arguments
// et peut renvoyer null pour rester discrète (actualisation automatique des taux, par exemple).
const LENTES = {
  nouveau_fichier: "Création du fichier de comptes…",
  nouveau_fichier_guide: "Création du fichier de comptes…",
  definir_chiffrement: "Chiffrement du fichier…",
  ouvrir_fichier: "Ouverture du fichier de comptes…",
  ouvrir_demo: "Ouverture du fichier de démonstration…",
  fermer_fichier: "Enregistrement et fermeture du fichier…",
  enregistrer_fichier: "Enregistrement du fichier…",
  enregistrer_copie: "Enregistrement de la copie…",
  enregistrer_et_quitter: "Enregistrement du fichier avant de quitter…",
  apercu_fichier: "Lecture du relevé…",
  analyser_import: "Analyse du relevé…",
  valider_import: "Import des opérations…",
  lire_money: "Lecture du fichier Money…",
  reprendre_money: "Reprise du fichier Money…",
  categoriser_import: "Classement des opérations par l'IA…",
  lire_ticket: "Lecture du ticket…",
  ajouter_piece: "Ajout de la pièce jointe…",
  terminer_rapprochement: "Clôture du rapprochement…",
  exporter_recap_pdf: "Création du PDF…",
  exporter_operations: "Export des opérations…",
  exporter_archive: "Création de l'archive…",
  restaurer_sauvegarde: "Restauration de la sauvegarde…",
  installer_mise_a_jour: MESSAGE_MAJ,
  actualiser_taux_bce: (args) => (args?.forcer ? "Mise à jour des taux de change…" : null),
  tester_ia: "Connexion à l'intelligence artificielle…",
  installer_node: "Installation de Node.js par winget… Windows peut demander votre autorisation.",
  fusionner_categories: "Fusion des catégories…",
  generer_prelevements_carte: "Création des prélèvements de carte…",
};

// Commandes lentes qu'on peut arrêter depuis la fenêtre de chargement (bouton « Annuler », Échap).
const ANNULABLES = {
  lire_ticket: (args) => () => executer("arreter_lecture_ticket", { chemin: args.chemin }).catch(() => {}),
};

async function appeler(commande, args) {
  const lente = LENTES[commande];
  const message = typeof lente === "function" ? lente(args) : lente;
  const fin = message ? commencer(message, ANNULABLES[commande]?.(args) ?? null) : null;
  try {
    return await executer(commande, args);
  } finally {
    fin?.();
  }
}

// Journal d'erreurs local (app/src-tauri/src/journal_erreurs.rs) : le Rust ne garde que la cause
// technique reconnue, jamais le message. Appel direct : un échec ici ne doit pas se noter lui-même.
const messageBrut = (e) => String(e?.message ?? e ?? "").slice(0, 2000);
function noterErreurCommande(commande, e) {
  if (/annulée|arrêtée/i.test(messageBrut(e))) return; // arrêt voulu par l'utilisateur
  window.__TAURI__.core.invoke("noter_erreur_commande", { commande, message: messageBrut(e) }).catch(() => {});
}
/** Note une erreur JavaScript non traitée (main.js) ; celles des commandes le sont déjà. */
export function noterErreurInterface(e) {
  if (!dansTauri || e instanceof ErreurPointo) return;
  const erreur = { nature: String(e?.name ?? ""), message: messageBrut(e), pile: String(e?.stack ?? "").slice(0, 8000) };
  window.__TAURI__.core.invoke("noter_erreur_interface", erreur).catch(() => {});
}

async function executer(commande, args) {
  if (versionWeb) {
    try {
      return await appelerWeb(commande, args);
    } catch (e) {
      throw new ErreurPointo(messageErreur(e?.message ?? e));
    }
  }
  if (dansTauri) {
    try {
      return await window.__TAURI__.core.invoke(commande, args);
    } catch (e) {
      noterErreurCommande(commande, e);
      throw new ErreurPointo(messageErreur(e));
    }
  }
  if (commande in factice) {
    // Aperçu navigateur : les réponses de l'assistant prennent un peu de temps, comme en vrai.
    if (DELAIS_FACTICES[commande]) await attendreFactice(DELAIS_FACTICES[commande], commande === "lire_ticket" ? "Lecture annulée." : undefined);
    const v = factice[commande];
    return typeof v === "function" ? v(args) : structuredClone(v);
  }
  throw new ErreurPointo(`« ${commande} » n'est disponible que dans l'application Pointo (aperçu dans un navigateur).`);
}
// traduction: ignorer (données factices de l'aperçu navigateur, jamais traduites)

const discussionFactice = { id: 1, titre: "Restaurants cette année", modifie: false, brouillon_ajoute: false,
    messages: [{ question: "Combien ai-je dépensé en restaurants cette année ?", ticket: null, historique_avant: 0,
      reponse: "Vous avez dépensé 186,40 € en restaurants depuis le 1er janvier, en 7 fois. La plus grosse addition : 48,50 € au Petit Bistrot le 14 novembre.",
      outils: ["lister_categories", "total_operations"], brouillon_ajoute: false,
      operations: [
        { id: 2, compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-14", tiers: "Le Petit Bistrot", memo: "", montant: "-48,50 €" },
        { id: 5, compte_id: 1, compte: "Compte courant (factice)", date: "2026-10-03", tiers: "Le Petit Bistrot", memo: "Déjeuner", montant: "-22,90 €" },
      ],
      actions: [{ numero: 1, statut: "proposee", detail: "", appliquee: null, operation: null, signalee: true,
        preparee: { resume: "Classer 1 opération en « Loisirs : Restaurants »\n• 14/11/2026, Le Petit Bistrot, -48,50 € (avant : sans catégorie)", action: { type: "changer_categorie" } } }] }] };

/** Discussion « Virement » de l'aperçu navigateur : un vrai virement de Pointo, appliqué. */
const discussionVirementFactice = { id: 6, titre: "Virement vers le livret A", modifie: true, brouillon_ajoute: false,
  messages: [
    { question: "verse 100 € sur mon livret A", ticket: null, outils: ["lister_comptes", "faire_virement"], brouillon_ajoute: false, operations: [],
      reponse: "C'est fait : virement de **100,00 €** du compte courant vers le Livret A, le 10/12/2026. Les deux opérations sont liées : modifier ou supprimer l'une change l'autre.",
      actions: [{ numero: 1, statut: "appliquee", detail: "Virement fait (10/12/2026, 100,00 € de « Compte courant (factice) » vers « Livret A (factice) »)", signalee: false,
        appliquee: { message: "", annulation: { type: "supprimer_virement" }, operation_id: 5 },
        operation: { id: 5, compte_id: 1, compte: "Compte courant (factice)", date: "2026-12-10", tiers: "", memo: "", montant: "-100,00 €" },
        preparee: { resume: "Virement du 10/12/2026 : 100,00 € du compte « Compte courant (factice) » vers le compte « Livret A (factice) »", action: { type: "faire_virement" } } }] },
  ] };

/** Discussion « Ajouts » de l'aperçu navigateur : cartes de dépense, d'entrée d'argent,
 *  d'échéance, puis une question avec des réponses toutes prêtes. */
const carteFactice = (numero, statut, resume, carte) => ({ numero, statut, detail: statut === "appliquee" ? "Opération ajoutée" : "", appliquee: null, operation: null, signalee: true,
  preparee: { resume, action: { type: carte.genre === "echeance" ? "creer_echeance" : carte.genre === "virement" ? "faire_virement" : "ajouter_operation" }, carte } });
const discussionAjoutsFactice = { id: 7, titre: "Ticket Carrefour et abonnement", modifie: false, brouillon_ajoute: false,
  messages: [
    { question: "Ajoute mon ticket Carrefour et mon salaire", ticket: null, outils: ["lister_comptes", "ajouter_operation"], brouillon_ajoute: false, operations: [], choix: [],
      reponse: "Je vous propose d'ajouter ces deux opérations au compte par défaut :",
      actions: [
        carteFactice(1, "proposee", "Ajouter au compte « Compte courant (factice) » : 28/11/2026, Carrefour, -45,20 €", { genre: "operation", centimes: -4520, montant: "-45,20 €", date: "2026-11-28", titre: "Carrefour", compte: "Compte courant (factice)", destination: null, categorie: "Alimentation : Courses", parts: [], moyen_paiement: "carte", memo: "courses de la semaine", piece: "photo", frequence: null, fin: null, occurrences: null, mode: null, prochaines: [] }),
        carteFactice(2, "proposee", "Ajouter au compte « Compte courant (factice) » : 05/12/2026, Entreprise Exemple, 2 450,00 €", { genre: "operation", centimes: 245000, montant: "2 450,00 €", date: "2026-12-05", titre: "Entreprise Exemple", compte: "Compte courant (factice)", destination: null, categorie: "Salaires", parts: [], moyen_paiement: "virement", memo: null, piece: null, frequence: null, fin: null, occurrences: null, mode: null, prochaines: [] }),
      ] },
    { question: "Et Netflix tous les mois, et 100 € vers le livret chaque mois", ticket: null, outils: ["creer_echeance"], brouillon_ajoute: false, operations: [], choix: [],
      reponse: "Voici les deux échéances, à confirmer :",
      actions: [
        carteFactice(3, "proposee", "Opération récurrente : Netflix, -13,99 €, tous les mois", { genre: "echeance", centimes: -1399, montant: "-13,99 €", date: "2026-12-12", titre: "Netflix", compte: "Compte courant (factice)", destination: null, categorie: "Loisirs", parts: [], moyen_paiement: null, memo: null, piece: null, frequence: { periode: "mois", intervalle: 1 }, fin: null, occurrences: null, mode: "rappel", prochaines: ["2026-12-12", "2027-01-12", "2027-02-12"] }),
        carteFactice(4, "appliquee", "Virement récurrent de 100,00 €", { genre: "echeance", centimes: 10000, montant: "100,00 €", date: "2026-12-15", titre: "Épargne mensuelle", compte: "Compte courant (factice)", destination: "Livret A (factice)", categorie: null, parts: [], moyen_paiement: null, memo: "Épargne mensuelle", piece: null, frequence: { periode: "mois", intervalle: 1 }, fin: null, occurrences: 12, mode: "automatique", prochaines: ["2026-12-15", "2027-01-15", "2027-02-15"] }),
      ] },
    { question: "Ajoute 12 € de pain", ticket: null, outils: ["lister_comptes", "proposer_reponses"], brouillon_ajoute: false, operations: [], actions: [],
      choix: ["Compte courant (factice)", "Livret A (factice)", "PEA (factice)"],
      reponse: "Sur quel compte voulez-vous ajouter ces **12,00 €** de pain ?" },
  ] };

/** Discussion « Ticket Carrefour » de l'aperçu navigateur : une photo de ticket puis un PDF. */
const discussionTicketFactice = { id: 2, titre: "Ticket Carrefour du 28 novembre", modifie: false, brouillon_ajoute: false,
  messages: [
    { question: "Voici un ticket de caisse : ajoute-le à mes comptes.", outils: ["lister_comptes"], brouillon_ajoute: true, operations: [], actions: [],
      ticket: { chemin: "C:\\Users\\Exemple\\Pointo\\ticket-telephone-20261128-101402-1.jpg", nom: "ticket-telephone-20261128-101402-1.jpg", lecture: "" },
      reponse: "J'ai lu le ticket **Carrefour Market** du 28/11/2026 : **42,17 €** payés par carte. Je l'ai ajouté aux opérations à valider, en « Alimentation : Courses »." },
    { question: "Et cette facture, elle est déjà prélevée ?", outils: ["chercher_operations"], brouillon_ajoute: false, operations: [], actions: [],
      ticket: { chemin: "C:\\Users\\Exemple\\Documents\\Facture EDF novembre 2026.pdf", nom: "Facture EDF novembre 2026.pdf", lecture: "" },
      reponse: "Oui : la facture EDF de **89,00 €** a été prélevée le 25/11/2026 sur le compte courant." },
    { question: "Et cette commande en ligne ?", outils: [], brouillon_ajoute: false, operations: [], actions: [],
      ticket: { chemin: "C:\\Users\\Exemple\\Pointo\\ticket-telephone-20261210-174102-1.jpg", nom: "ticket-telephone-20261210-174102-1.jpg", lecture: "", erreur: "délai dépassé (120 s)" },
      reponse: "Je ne peux pas voir cette image : Pointo n'a pas pu la lire (délai dépassé). Indiquez-moi le montant et la date, et je l'inscris." },
  ] };

const detailEdfFactice = { id: 2, compte_id: 1, date: "2026-11-25", tiers: "EDF", montant: "-89,00", moyen_paiement: "prelevement", numero: "", memo: "Novembre",
  categorie_id: 4, ventilation: [], etat: "non_pointe", virement_id: null, origine_devise: "", origine_montant: "", origine_taux: "" };
const detailCarrefourFactice = { ...detailEdfFactice, id: 1, date: "2026-11-24", tiers: "Carrefour Market", montant: "-42,10", moyen_paiement: "carte", memo: "", categorie_id: 1, etat: "pointe" };
// Photo du ticket Carrefour joint dans le registre factice : prise « couchée » (un quart de
// tour à gauche) ; « Tourner » la remet droite.
let sensPhotoFactice = 3;

/** Photo de ticket dessinée pour l'aperçu navigateur (miniature et visionneuse), tournée de
 *  `quarts` quarts de tour vers la droite. */
function photoTicketFactice(quarts = 0) {
  const lignes = [["CARREFOUR MARKET", 34, 700], ["12 rue des Lilas - Paris", 22, 400], ["28/11/2026  10:14", 22, 400], ["", 0, 0],
    ["Lait demi-écrémé x2      2,38", 22, 400], ["Pain de campagne         2,10", 22, 400], ["Pommes Golden 1,2 kg     3,59", 22, 400],
    ["Poulet fermier          11,90", 22, 400], ["Café moulu               5,45", 22, 400], ["Fromage râpé             2,25", 22, 400],
    ["Yaourts nature x8        3,20", 22, 400], ["Lessive                 11,30", 22, 400], ["", 0, 0], ["TOTAL           42,17 EUR", 30, 700], ["CB  ************4521", 22, 400]];
  let y = 90;
  const textes = lignes.map(([t, taille, poids]) => {
    y += taille ? taille * 1.7 : 24;
    return t ? `<text x="${taille > 25 ? 260 : 50}" y="${y}" font-family="monospace" font-size="${taille}" font-weight="${poids}"${taille > 25 ? ' text-anchor="middle"' : ""}>${t}</text>` : "";
  }).join("");
  const couche = quarts % 2 === 1;
  const [l, h] = couche ? [900, 520] : [520, 900];
  const tour = `translate(${l / 2} ${h / 2}) rotate(${quarts * 90}) translate(-260 -450)`;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${l}" height="${h}" viewBox="0 0 ${l} ${h}"><g transform="${tour}"><rect width="520" height="900" fill="#8a7a66"/><rect x="20" y="30" width="480" height="840" fill="#fbfaf6" transform="rotate(-1.2 260 450)"/><g fill="#222" transform="rotate(-1.2 260 450)">${textes}</g></g></svg>`;
  return `data:image/svg+xml;base64,${btoa(unescape(encodeURIComponent(svg)))}`;
}

/** Chèque dessiné pour l'aperçu navigateur (écran de validation d'un chèque). */
function photoChequeFactice() {
  const t = (x, y, taille, texte, extra = "") => `<text x="${x}" y="${y}" font-size="${taille}" ${extra}>${texte}</text>`;
  const main = 'font-family="cursive" fill="#1a3a8a"';
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="900" height="400" viewBox="0 0 900 400"><rect width="900" height="400" fill="#8a7a66"/>
<g transform="rotate(-1 450 200)"><rect x="20" y="20" width="860" height="360" rx="6" fill="#eef4f8"/><g font-family="sans-serif" fill="#334">
${t(40, 60, 20, "BANQUE EXEMPLE", 'font-weight="700"')}${t(640, 60, 15, "Chèque n° 8123456")}
${t(40, 110, 14, "Payez contre ce chèque")}${t(200, 110, 22, "cent vingt-cinq euros cinquante", main)}
<rect x="680" y="85" width="170" height="40" fill="#fff" stroke="#99a"/>${t(690, 113, 22, "€ 125,50", main)}
${t(40, 160, 14, "à")}${t(70, 160, 24, "Garage Martin", main)}
${t(40, 210, 12, "Payable à Agence Centre")}${t(560, 210, 14, "À")}${t(585, 210, 20, "Lyon", main)}${t(660, 210, 14, "le")}${t(690, 210, 20, "10/12/2026", main)}
${t(40, 250, 13, "M. Jean Exemple")}${t(40, 268, 12, "12 rue des Lilas 69002 Lyon")}${t(40, 300, 10, "Chèque non endossable sauf au profit d'une banque")}
${t(40, 350, 20, "⑈8123456⑈ 069001234567⑆ 012345678901⑉", 'font-family="monospace"')}</g></g></svg>`;
  return `data:image/svg+xml;base64,${btoa(unescape(encodeURIComponent(svg)))}`;
}

/** Photo factice en PNG (octets), comme une photo jointe lue sur le disque. */
async function photoFacticeEnOctets() {
  const image = new Image();
  image.src = photoTicketFactice();
  await image.decode();
  const toile = document.createElement("canvas");
  [toile.width, toile.height] = [image.naturalWidth * 2, image.naturalHeight * 2];
  toile.getContext("2d").drawImage(image, 0, 0, toile.width, toile.height);
  const blob = await new Promise((ok) => toile.toBlob(ok, "image/png"));
  return new Uint8Array(await blob.arrayBuffer());
}

/** Petite facture PDF de deux pages (aperçu navigateur de la visionneuse). */
function pdfFactice() {
  const latin = (t) => t.replace(/[\\()]/g, (c) => `\\${c}`).replace(/[^\x20-\x7e]/g, (c) => `\\${c.charCodeAt(0).toString(8)}`);
  const texte = (lignes) => lignes.map(([x, y, taille, t, gras]) => `BT /${gras ? "F2" : "F1"} ${taille} Tf ${x} ${y} Td (${latin(t)}) Tj ET`).join("\n");
  const page1 = [
    "0.13 0.27 0.75 rg 50 760 495 40 re f 1 1 1 rg",
    texte([[62, 773, 20, "EDF - Facture d'électricité", true]]),
    "0 0 0 rg",
    texte([
      [50, 720, 11, "Facture n° 2026-11-4521 du 25/11/2026"], [50, 702, 11, "Client : M. Exemple - 12 rue des Lilas, 75011 Paris"],
      [50, 660, 13, "Détail de la consommation", true], [50, 636, 11, "Abonnement (1 mois)"], [440, 636, 11, "15,80 EUR"],
      [50, 618, 11, "Consommation : 312 kWh x 0,2016"], [440, 618, 11, "62,90 EUR"], [50, 600, 11, "Taxes et contributions"], [440, 600, 11, "10,30 EUR"],
      [50, 566, 13, "Total TTC prélevé le 25/11/2026", true], [430, 566, 13, "89,00 EUR", true],
      [50, 120, 9, "Document d'exemple affiché par l'aperçu navigateur de Pointo."],
    ]),
    "0.6 0.6 0.6 RG 50 585 m 545 585 l S",
  ].join("\n");
  const page2 = texte([[50, 760, 13, "Conditions générales (page 2)", true], [50, 736, 11, "Paiement par prélèvement automatique à l'échéance."]]);
  const objets = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> /Contents 7 0 R >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> /Contents 8 0 R >>",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
    `<< /Length ${page1.length} >>\nstream\n${page1}\nendstream`,
    `<< /Length ${page2.length} >>\nstream\n${page2}\nendstream`,
  ];
  let sortie = "%PDF-1.4\n";
  const positions = objets.map((o, i) => {
    const p = sortie.length;
    sortie += `${i + 1} 0 obj\n${o}\nendobj\n`;
    return p;
  });
  const xref = sortie.length;
  sortie += `xref\n0 ${objets.length + 1}\n0000000000 65535 f \n${positions.map((p) => `${String(p).padStart(10, "0")} 00000 n \n`).join("")}`;
  sortie += `trailer\n<< /Size ${objets.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF`;
  return Uint8Array.from(sortie, (c) => c.charCodeAt(0)).buffer;
}

// Titre automatique de l'aperçu navigateur : quelques mots tirés de la première question.
let premiereQuestionFactice = null;
function titreFactice(q) {
  if (!q) return null;
  if (!q.question?.trim()) return q.pdf ? "Analyse d'une facture PDF" : "Ticket de caisse à ajouter";
  const mots = q.question.replace(/[?!.]+$/, "").replace(/^(combien|est-ce que|quel(le)?s?|peux-tu|pourrais-tu)\s+/i, "").split(/\s+/).slice(0, 6).join(" ");
  return mots.charAt(0).toUpperCase() + mots.slice(1);
}

const DELAIS_FACTICES = { poser_question: 3500, regenerer_reponse: 2500, modifier_question: 2500, lire_ticket: 8000, titrer_discussion: 1200 };
let arretFactice = null;
function attendreFactice(ms, arret = "Réponse arrêtée.") {
  return new Promise((ok, ko) => {
    const t = setTimeout(ok, ms);
    arretFactice = () => { clearTimeout(t); ko(new ErreurPointo(arret)); };
  });
}

/** Réponse factice de l'assistant (aperçu navigateur) : montre le rendu Markdown. */
function reponseFactice(question) {
  return {
    question, ticket: null, outils: ["recapitulatif"], brouillon_ajoute: false, operations: [], actions: [], historique_avant: 2,
    reponse: "Voici vos **plus grosses dépenses** de novembre :\n\n| Catégorie | Montant |\n|---|---:|\n| Logement : Loyer | 750,00 € |\n| Alimentation : Courses | 312,45 € |\n| Loisirs : Restaurants | 71,40 € |\n\nEn résumé :\n- le loyer pèse **62 %** des dépenses ;\n- les courses sont stables par rapport à octobre.",
  };
}

/** Réponse de l'aperçu navigateur à un PDF joint (le texte vient vraiment de pdf.js). */
function reponsePdfFactice(question, chemin, nom, pdf) {
  const lu = /89,00/.test(pdf.texte);
  return {
    question: question || "Voici un document PDF : analyse-le et dis-moi ce qu'il contient d'utile pour mes comptes.",
    ticket: { chemin, nom, lecture: "" }, outils: ["chercher_operations"], brouillon_ajoute: false, actions: [], historique_avant: 2,
    operations: [{ id: 2, compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-25", tiers: "EDF", memo: "Novembre", montant: "-89,00 €" }],
    reponse: lu
      ? `C'est une **facture EDF d'électricité** (n° 2026-11-4521, ${pdf.pages} pages) :\n\n| Poste | Montant |\n|---|---:|\n| Abonnement (1 mois) | 15,80 € |\n| Consommation (312 kWh) | 62,90 € |\n| Taxes et contributions | 10,30 € |\n| **Total TTC** | **89,00 €** |\n\nLe prélèvement de **89,00 €** du 25/11/2026 est bien dans votre registre (Compte courant, EDF) : la facture correspond.`
      : "Je n'ai trouvé aucun texte dans ce PDF.",
  };
}

const comptesFactices = [
  {
    id: 1, nom: "Compte courant (factice)", type_compte: "compte_courant", libelle_type: "Compte courant",
    banque: "", numero: "", numero_masque: "", devise: "EUR", solde_ouverture: "1 500,00",
    date_ouverture: "2026-11-01", taux_interet: "", plafond: "", compte_lie: null,
    jour_prelevement: null, groupe: "courants", couleur: "", notes: "", ferme: false,
  },
  {
    id: 2, nom: "Livret A (factice)", type_compte: "livret_a", libelle_type: "Livret A",
    banque: "", numero: "", numero_masque: "", devise: "EUR", solde_ouverture: "8 650,00",
    date_ouverture: "2026-11-01", taux_interet: "3,00", plafond: "", compte_lie: null,
    jour_prelevement: null, groupe: "epargne", couleur: "", notes: "", ferme: false,
  },
  {
    id: 3, nom: "Prêt immobilier (factice)", type_compte: "pret_immobilier", libelle_type: "Prêt immobilier",
    banque: "", numero: "", numero_masque: "", devise: "EUR", solde_ouverture: "-100 000,00",
    date_ouverture: "2024-01-10", taux_interet: "3,00", plafond: "", compte_lie: null,
    jour_prelevement: null, groupe: "credits", couleur: "", notes: "", ferme: false,
  },
  {
    id: 4, nom: "PEA (factice)", type_compte: "pea", libelle_type: "PEA",
    banque: "", numero: "", numero_masque: "", devise: "EUR", solde_ouverture: "8 000,00",
    date_ouverture: "2026-01-01", taux_interet: "", plafond: "", compte_lie: null,
    jour_prelevement: null, groupe: "placements", couleur: "", notes: "", ferme: false,
  },
];

// Aperçu navigateur : rangement des comptes modifiable (catégories, ordre, tri), comme dans le fichier.
const resumesFactices = {
  1: { id: 1, nom: "Compte courant (factice)", type_compte: "compte_courant", libelle_type: "Compte courant", banque: "Banque Exemple", numero_masque: "•••• 4521", devise: "EUR",
    solde_actuel: "3 762,50 €", actuel_centimes: 376250, solde_pointe: "1 457,90 €", solde_a_venir: "3 762,50 €", solde_fin_de_mois: "3 694,50 €", fin_de_mois_centimes: 369450,
    dernier_import: "2026-11-28", rapprochement_en_cours: false, dernier_rapprochement: "2026-10-31", activite: "2026-11-28" },
  2: { id: 2, nom: "Livret A (factice)", type_compte: "livret_a", libelle_type: "Livret A", banque: "Banque Exemple", numero_masque: "", devise: "EUR",
    solde_actuel: "8 650,00 €", actuel_centimes: 865000, solde_pointe: "8 650,00 €", solde_a_venir: "8 650,00 €", solde_fin_de_mois: "8 650,00 €", fin_de_mois_centimes: 865000,
    dernier_import: null, rapprochement_en_cours: false, dernier_rapprochement: null, activite: "2026-11-15" },
  3: { id: 3, nom: "Prêt immobilier (factice)", type_compte: "pret_immobilier", libelle_type: "Prêt immobilier", banque: "Banque Exemple", numero_masque: "", devise: "EUR",
    solde_actuel: "-98 420,00 €", actuel_centimes: -9842000, solde_pointe: "-98 420,00 €", solde_a_venir: "-98 420,00 €", solde_fin_de_mois: "-98 420,00 €", fin_de_mois_centimes: -9842000,
    dernier_import: null, rapprochement_en_cours: false, dernier_rapprochement: null, activite: "2026-11-05" },
  4: { id: 4, nom: "PEA (factice)", type_compte: "pea", libelle_type: "PEA", banque: "Banque Exemple", numero_masque: "", devise: "EUR",
    solde_actuel: "9 120,00 €", actuel_centimes: 912000, solde_pointe: "9 120,00 €", solde_a_venir: "9 120,00 €", solde_fin_de_mois: "9 120,00 €", fin_de_mois_centimes: 912000,
    dernier_import: null, rapprochement_en_cours: false, dernier_rapprochement: null, activite: "2026-10-02" },
};
const rangementFactice = {
  tri: "manuel",
  rubriques: [
    { id: 1, nom: "Comptes courants", comptes: [1] },
    { id: 2, nom: "Épargne", comptes: [2] },
    { id: 3, nom: "Placements", comptes: [4] },
    { id: 4, nom: "Crédits", comptes: [3] },
    { id: 5, nom: "Biens", comptes: [] },
  ],
};
const ORDRE_TYPES = ["compte_courant", "carte_debit_differe", "especes", "livret_a", "ldds", "lep", "livret_jeune", "compte_sur_livret", "pel", "cel", "assurance_vie", "pea", "compte_titres", "per", "pret_immobilier", "pret_consommation", "bien", "autre_actif", "autre_passif"];
function vueRangementFactice() {
  return structuredClone({
    tri: rangementFactice.tri,
    defaut: rangementFactice.defaut ?? null,
    rubriques: rangementFactice.rubriques.map((r) => ({
      id: r.id, nom: r.nom,
      comptes: r.comptes.map((id) => ({ id, nom: resumesFactices[id].nom, libelle_type: resumesFactices[id].libelle_type, ferme: false })),
    })),
  });
}
function resumeFactice() {
  const { tri } = rangementFactice;
  const nom = (c) => c.nom.toLowerCase();
  const trier = {
    manuel: () => 0,
    nom: (a, b) => nom(a).localeCompare(nom(b)),
    solde: (a, b) => b.actuel_centimes - a.actuel_centimes,
    type: (a, b) => ORDRE_TYPES.indexOf(a.type_compte) - ORDRE_TYPES.indexOf(b.type_compte) || nom(a).localeCompare(nom(b)),
    activite: (a, b) => (b.activite ?? "").localeCompare(a.activite ?? ""),
  }[tri];
  const groupes = rangementFactice.rubriques
    .filter((r) => r.comptes.length)
    .map((r) => ({ id: r.id, titre: r.nom, comptes: r.comptes.map((id) => structuredClone(resumesFactices[id])).sort(trier) }));
  const total = Object.values(resumesFactices).reduce((t, c) => t + c.actuel_centimes, 0);
  return {
    groupes, tri,
    patrimoine: (total / 100).toLocaleString("fr-FR", { minimumFractionDigits: 2 }).replace(/\u202f|\u00a0/g, " ") + " €",
    patrimoine_centimes: total, echeances_en_retard: 1, echeances_a_valider: 1,
  };
}

function jetonFactice() {
  return Array.from(crypto.getRandomValues(new Uint8Array(32)), (o) => o.toString(16).padStart(2, "0")).join("");
}
const vueMcpFactice = {
  reglages: { actif: true, port: 7311, mode: "confirmation" },
  jeton: "3f9a1c7e5b2d48e6a0c4f1b9d7e2a5c83b6f0e1d9a4c7b2e5f8a1d3c6b9e0f27", fichier: "Comptes du foyer", jeton_absent: null,
  en_marche: true, erreur: null, executable: "C:\\Program Files\\Pointo\\Pointo.exe", arguments: ["--mcp"],
  claude_desktop: { installe: true, connecte: true, jeton_a_jour: true }, refus: 0, dernier_refus: null,
};

const associationFactice = {
  disponible: true, portable: true, exe: "D:\\Pointo\\pointo.exe", enregistre: null,
  ce_pointo: false, par_defaut: false, version_installee: false,
};

// Réglages IA de l'aperçu navigateur, gardés dans le navigateur (localStorage) pour survivre au
// rechargement de la page.
const vueIaFactice = (() => {
  const base = { reglages: { fournisseur: "desactivee" }, secours: { bascule: false, secours: [] }, cles_enregistrees: [], fichier_ouvert: true, fichier_protege: false };
  try {
    return { ...base, ...JSON.parse(localStorage.getItem("pointo.apercu.ia") ?? "{}") };
  } catch {
    return base;
  }
})();
function sauverIaFactice() {
  try {
    localStorage.setItem("pointo.apercu.ia", JSON.stringify(vueIaFactice));
  } catch {
    // Aperçu seulement.
  }
}

const nodeFactice = () => (typeof localStorage !== "undefined" && localStorage.getItem("pointo.apercu.node") === "absent" ? null : "22.12.0");
const fauteNodeFactice = () => {
  throw new ErreurPointo(
    "Node.js est introuvable : l'agent ACP se lance avec « npx », fourni avec Node.js. Installez Node.js (version LTS, nodejs.org) depuis Paramètres › Intelligence artificielle › Agent ACP, puis réessayez.",
  );
};

// Profil d'usage des ressources (aperçu navigateur) : un PC de 16 Go, réglé sur Automatique.
const RESSOURCES_FACTICES = { choix: "automatique", profil: "equilibre", auto: "equilibre", penurie: false, affichage_leger: false, machine: { ram_totale_mo: 16_256, ram_libre_mo: 9_830, coeurs: 8 } };
const ressourcesFactices = (choix) => {
  const profil = choix === "automatique" ? RESSOURCES_FACTICES.auto : choix;
  return Object.assign(RESSOURCES_FACTICES, { choix, profil, affichage_leger: profil === "econome" });
};

const factice = {
  version: "dev",
  etat_ressources: () => ({ ...RESSOURCES_FACTICES }),
  regler_ressources: ({ choix } = {}) => ({ ...ressourcesFactices(choix) }),
  // Paramètres › Fichiers .pointo (version portable).
  association_fichiers: () => structuredClone(associationFactice),
  associer_fichiers: () => {
    Object.assign(associationFactice, { enregistre: associationFactice.exe, ce_pointo: true, par_defaut: true });
    return { etat: structuredClone(associationFactice), page_ouverte: false };
  },
  dissocier_fichiers: () => {
    Object.assign(associationFactice, { enregistre: null, ce_pointo: false, par_defaut: false });
    return structuredClone(associationFactice);
  },
  ouvrir_applications_par_defaut: null,
  // Paramètres › assistants (MCP) : de quoi voir la carte dans l'aperçu navigateur.
  reglages_mcp: () => structuredClone(vueMcpFactice),
  enregistrer_reglages_mcp: ({ reglages }) => {
    Object.assign(vueMcpFactice.reglages, reglages);
    vueMcpFactice.en_marche = reglages.actif;
    return structuredClone(vueMcpFactice);
  },
  regenerer_jeton_mcp: () => {
    vueMcpFactice.jeton = jetonFactice();
    return structuredClone(vueMcpFactice);
  },
  liste_echeances: [
    {
      id: 1, compte_id: 1, compte_destination: null, tiers: "Propriétaire", categorie_id: null, montant: "-750,00",
      memo: "Loyer", frequence: { periode: "mois", intervalle: 1 }, jour: { fixe: 5 }, date_debut: "2026-09-05",
      duree: "sans_fin", mode: "rappel", report_jour_ouvre: false, prochaine: "2026-12-05",
      compte_nom: "Compte courant (factice)", destination_nom: null,
    },
  ],
  traiter_echeances: { creees: 0, a_valider: [
    { echeance_id: 2, date: "2026-11-28", compte: "Compte courant (factice)", compte_destination: null, libelle: "EDF", montant: "-68,00", centimes: -6800, mode: "rappel", nombre: 1 },
  ], nombre: 1, en_retard: 1 },
  echeances_a_venir: [
    { echeance_id: 1, date: "2026-12-05", compte: "Compte courant (factice)", compte_destination: null, libelle: "Propriétaire", montant: "-750,00", centimes: -75000, mode: "rappel", nombre: 1 },
    { echeance_id: 3, date: "2026-12-06", compte: "Compte courant (factice)", compte_destination: null, libelle: "Entreprise Exemple", montant: "2 450,00", centimes: 245000, mode: "automatique", nombre: 1 },
    { echeance_id: 4, date: "2026-12-10", compte: "Compte courant (factice)", compte_destination: null, libelle: "Netflix", montant: "-13,99", centimes: -1399, mode: "automatique", nombre: 1 },
    { echeance_id: 5, date: "2026-12-15", compte: "Compte courant (factice)", compte_destination: "Livret A (factice)", libelle: "Épargne mensuelle", montant: "200,00", centimes: 20000, mode: "automatique", nombre: 1 },
  ],
  canal_mise_a_jour: "stable",
  regler_canal_mise_a_jour: ({ canal } = {}) => canal,
  verifier_mise_a_jour: { statut: "inactive", version: null, notes: null },
  etat_fichier: { ouvert: true, nom: "Aperçu navigateur", chemin: null, lecture_seule: false, occupant: null, demo: true },
  fichiers_recents: [],
  erreur_lancement: null,
  etat_module_ocr: { module: { etat: "absent" }, actif: false, taille: 31_000_000, en_cours: false, version: 1, redemarrage: false, maj: null },
  // Aperçu : un faux code (le QR est un simple motif), la liaison ne s'ouvre pas.
  demarrer_envoi_telephone: {
    en_marche: true, code: "K7QM-2XPA-9FDT-H4NC", url: "https://drfrrobin.github.io/pointo/envoi", pair: "pointo-apercu",
    qr: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 29 29"><path d="M1 1h7v7H1zM21 1h7v7h-7zM1 21h7v7H1zM3 3v3h3V3zM23 3v3h3V3zM3 23v3h3v-3zM10 2h2v2h-2zM14 4h3v2h-3zM10 10h4v2h-4zM16 12h3v3h-3zM12 16h2v4h-2zM20 18h4v2h-4zM22 22h3v3h-3zM16 24h3v2h-3z"/></svg>',
    restant_s: 600, recues: 0, refusees: 0, photos_max: 50, en_attente: [],
  },
  etat_envoi_telephone: { en_marche: false, code: null, url: null, qr: null, pair: null, restant_s: 0, recues: 0, refusees: 0, photos_max: 50, en_attente: [] },
  rechercher_maj_module_ocr: { module: { etat: "absent" }, actif: false, taille: 31_000_000, en_cours: false, version: 1, redemarrage: false, maj: null },
  ouverture_en_cours: null,
  // IA (Paramètres › Intelligence artificielle) : gardée pendant la session de l'aperçu.
  reglages_ia: () => structuredClone(vueIaFactice),
  enregistrer_reglages_ia: ({ reglages }) => {
    vueIaFactice.reglages = reglages;
    sauverIaFactice();
  },
  enregistrer_secours_ia: ({ reglages }) => {
    vueIaFactice.secours = reglages;
    sauverIaFactice();
  },
  // Node.js (agent ACP) : absent dans l'aperçu si localStorage « pointo.apercu.node » vaut « absent ».
  etat_node: () => ({ version: nodeFactice(), winget: true }),
  installer_node: () => {
    localStorage.removeItem("pointo.apercu.node");
    return "22.12.0";
  },
  ouvrir_page_aide: null,
  diagnostic: "Pointo 0.0.0 (aperçu)\nSystème : Windows 11 (x86_64)\nWebView : 143.0.3650.96\nMémoire : 16076 Mo, dont 7210 Mo libres\n\nJournal (heures UTC) :\n2026-12-22T18:04:11Z  démarrage 0.0.0\n2026-12-22T18:06:40Z  COMMANDE enregistrer_copie : erreur système 32\n2026-12-22T18:31:02Z  arrêt normal\n",
  tester_ia: ({ reglages } = {}) => (reglages?.fournisseur === "agent_acp" && !nodeFactice() ? fauteNodeFactice() : reglages?.fournisseur === "agent_acp" ? {
    message: "L'agent ACP répond (@agentclientprotocol/claude-agent-acp 0.115.1) et Claude accepte la connexion (clé d'API ou abonnement).",
    modeles: ["default", "opus", "sonnet", "haiku"].map((id) => ({ id, vision: null, charge: null })),
    modele_propose: reglages.modele || "default",
  } : {
    message: "LM Studio répond : 3 modèles disponibles, dont 2 qui lisent les images.",
    modeles: [
      { id: "qwen2.5-vl-7b-instruct", vision: true, charge: true },
      { id: "gemma-3-12b", vision: true, charge: false },
      { id: "llama-3.2-3b-instruct", vision: false, charge: true },
    ],
    modele_propose: "qwen2.5-vl-7b-instruct",
  }),
  liste_comptes: comptesFactices,
  liste_categories: [
    { id: 1, parent_id: null, nom: "Boulangerie", nature: "depense", libelle: "Alimentation : Boulangerie", usages: 4 },
    { id: 2, parent_id: null, nom: "Courses", nature: "depense", libelle: "Alimentation : Courses", usages: 31 },
    { id: 3, parent_id: null, nom: "Restaurant", nature: "depense", libelle: "Alimentation : Restaurant", usages: 6 },
    { id: 4, parent_id: null, nom: "Électricité", nature: "depense", libelle: "Logement : Électricité", usages: 12 },
    { id: 5, parent_id: null, nom: "Loyer", nature: "depense", libelle: "Logement : Loyer", usages: 12 },
    { id: 6, parent_id: null, nom: "Loisirs", nature: "depense", libelle: "Loisirs", usages: 3 },
    { id: 7, parent_id: null, nom: "Retraits d'espèces", nature: "depense", libelle: "Retraits d'espèces", usages: 8 },
    { id: 8, parent_id: null, nom: "Salaire", nature: "depense", libelle: "Salaire", usages: 12 },
    { id: 9, parent_id: null, nom: "Pharmacie", nature: "depense", libelle: "Santé : Pharmacie", usages: 2 },
    { id: 10, parent_id: null, nom: "Carburant", nature: "depense", libelle: "Transports : Carburant", usages: 9 },
    { id: 11, parent_id: null, nom: "Train", nature: "depense", libelle: "Transports : Train", usages: 4 },
  ],
  registre: [
    { id: 1, date: "2026-11-24", tiers: "Carrefour Market", categorie: "Alimentation : Courses", memo: "", montant: "-42,10", centimes: -4210, solde: "1 457,90", solde_centimes: 145790, etat: "pointe", symbole: "C", moyen_paiement: "carte", pieces: 1, pdf: null },
    { id: 2, date: "2026-11-25", tiers: "EDF", categorie: "Logement : Électricité", memo: "Novembre", montant: "-89,00", centimes: -8900, solde: "1 368,90", solde_centimes: 136890, etat: "non_pointe", symbole: "", moyen_paiement: "prelevement", pieces: 1, pdf: 7 },
    { id: 3, date: "2026-11-26", tiers: "SNCF", categorie: "Transports : Train", memo: "", montant: "-56,40", centimes: -5640, solde: "1 312,50", solde_centimes: 131250, etat: "non_pointe", symbole: "", moyen_paiement: "carte" },
    { id: 4, date: "2026-11-27", tiers: "Entreprise Exemple", categorie: "Salaire", memo: "", montant: "2 450,00", centimes: 245000, solde: "3 762,50", solde_centimes: 376250, etat: "rapproche", symbole: "R", moyen_paiement: "virement" },
    { id: 5, date: "2026-11-28", tiers: "", categorie: "", memo: "Épargne", montant: "-200,00", centimes: -20000, solde: "3 562,50", solde_centimes: 356250, etat: "non_pointe", symbole: "", moyen_paiement: "virement",
      virement: true, virement_de: "Compte courant (factice)", virement_vers: "Livret A (factice)" },
    { id: 6, date: "2026-11-29", tiers: "Élise Exemple", categorie: "", memo: "Cadeau commun", montant: "-50,00", centimes: -5000, solde: "3 512,50", solde_centimes: 351250, etat: "non_pointe", symbole: "", moyen_paiement: "virement",
      externe: true, virement_de: "Compte courant (factice)", virement_vers: "Élise Exemple" },
  ],
  // Aperçu navigateur : la suppression en lot retire les lignes du registre factice.
  supprimer_operations: ({ ids }) => {
    factice.registre = factice.registre.filter((l) => !ids.includes(l.id));
    return ids.length;
  },
  classer_operations: ({ ids, categorieId, tiers }) => {
    const libelle = factice.liste_categories.find((c) => c.id === categorieId)?.libelle;
    const choisies = factice.registre.filter((l) => ids.includes(l.id));
    const fixes = choisies.filter((l) => l.virement).length;
    factice.registre = factice.registre.map((l) =>
      ids.includes(l.id) && !l.virement ? { ...l, categorie: libelle ?? l.categorie, tiers: tiers.trim() || l.tiers } : l);
    return { modifiees: choisies.length - fixes, ignorees: fixes };
  },
  suggestions_tiers: [],
  // Variantes regroupées comme le fait Pointo : « SOCIETE GENERALE » et « Societe generale »
  // ne font qu'une entrée, « Société Générale ».
  tiers_du_compte: [
    { nom: "Carrefour Market", usages: 14, pointees: 12, variantes: ["CARREFOUR MARKET", "Carrefour market."], categorie_id: 1, montant: "-42,10", moyen_paiement: "carte" },
    { nom: "EDF", usages: 11, pointees: 10, variantes: ["E.D.F."], categorie_id: null, montant: "-89,00", moyen_paiement: "prelevement" },
    { nom: "Entreprise Exemple", usages: 11, pointees: 10, variantes: [], categorie_id: null, montant: "2 450,00", moyen_paiement: "virement" },
    { nom: "Société Générale", usages: 9, pointees: 7, variantes: ["SOCIETE GENERALE", "Societe generale"], categorie_id: null, montant: "-7,50", moyen_paiement: "prelevement" },
    { nom: "Boulangerie Paul", usages: 8, pointees: 5, variantes: [], categorie_id: 1, montant: "-4,20", moyen_paiement: "carte" },
    { nom: "SNCF", usages: 4, pointees: 3, variantes: [], categorie_id: 11, montant: "-56,40", moyen_paiement: "carte" },
    { nom: "Pharmacie de la Gare", usages: 3, pointees: 0, variantes: ["PHARMACIE DE LA GARE"], categorie_id: null, montant: "-12,90", moyen_paiement: "carte" },
    { nom: "Amazon", usages: 2, pointees: 0, variantes: [], categorie_id: null, montant: "-23,99", moyen_paiement: "carte" },
    { nom: "Garage Martin", usages: 0, pointees: 0, variantes: [], categorie_id: null, montant: "-310,00", moyen_paiement: "cheque" },
    { nom: "Mutuelle Exemple", usages: 0, pointees: 0, variantes: [], categorie_id: null, montant: "35,00", moyen_paiement: "virement" },
  ],
  resume_comptes: () => resumeFactice(),
  rangement_comptes: () => vueRangementFactice(),
  ranger_comptes: ({ plan }) => {
    const parId = new Map(rangementFactice.rubriques.map((r) => [r.id, r]));
    rangementFactice.rubriques = plan.map((p) => ({ ...parId.get(p.rubrique), comptes: [...p.comptes] }));
    return vueRangementFactice();
  },
  creer_rubrique: ({ nom }) => {
    if (!nom.trim()) throw new ErreurPointo("donnée invalide dans le fichier : le nom de la catégorie est vide");
    const id = Math.max(0, ...rangementFactice.rubriques.map((r) => r.id)) + 1;
    rangementFactice.rubriques.push({ id, nom: nom.trim(), comptes: [] });
    return vueRangementFactice();
  },
  renommer_rubrique: ({ id, nom }) => {
    if (!nom.trim()) throw new ErreurPointo("donnée invalide dans le fichier : le nom de la catégorie est vide");
    rangementFactice.rubriques.find((r) => r.id === id).nom = nom.trim();
    return vueRangementFactice();
  },
  supprimer_rubrique: ({ id, destination }) => {
    const r = rangementFactice.rubriques.find((x) => x.id === id);
    if (rangementFactice.rubriques.length <= 1) throw new ErreurPointo("donnée invalide dans le fichier : il faut garder au moins une catégorie de comptes");
    if (r.comptes.length) rangementFactice.rubriques.find((x) => x.id === destination).comptes.push(...r.comptes);
    rangementFactice.rubriques = rangementFactice.rubriques.filter((x) => x.id !== id);
    return vueRangementFactice();
  },
  definir_tri_comptes: ({ tri }) => { rangementFactice.tri = tri; },
  definir_compte_par_defaut: ({ id }) => { rangementFactice.defaut = id; return vueRangementFactice(); },
  rechercher_operations: [
    { id: 2, compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-25", tiers: "EDF", categorie: "Logement : Électricité", memo: "Novembre", montant: "-89,00 €", centimes: -8900 },
  ],
  prevision_compte: {
    devise: "EUR",
    lignes: [
      { echeance_id: 2, date: "2026-11-28", libelle: "EDF", categorie: "Logement : Électricité", montant: "-68,00", centimes: -6800, solde: "3 694,50", solde_centimes: 369450, en_retard: true, rappel: true, virement: false },
      { echeance_id: 1, date: "2026-12-05", libelle: "Propriétaire", categorie: "Logement : Loyer", montant: "-750,00", centimes: -75000, solde: "2 944,50", solde_centimes: 294450, en_retard: false, rappel: true, virement: false },
      { echeance_id: 3, date: "2026-12-06", libelle: "Entreprise Exemple", categorie: "Salaire", montant: "2 450,00", centimes: 245000, solde: "5 394,50", solde_centimes: 539450, en_retard: false, rappel: false, virement: false },
      { echeance_id: 5, date: "2026-12-15", libelle: "Épargne mensuelle", categorie: "Virement", montant: "-200,00", centimes: -20000, solde: "5 194,50", solde_centimes: 519450, en_retard: false, rappel: false, virement: true },
    ],
    points: Array.from({ length: 61 }, (_, i) => {
      const d = new Date(2026, 10, 30 + i);
      const p = (n) => String(n).padStart(2, "0");
      const c = 369450 - (i >= 5 ? 75000 : 0) + (i >= 6 ? 245000 : 0) - (i >= 15 ? 20000 : 0) - (i >= 35 ? 75000 : 0) + (i >= 36 ? 245000 : 0) - i * 900;
      return { date: `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`, centimes: c };
    }),
    point_bas: { date: "2026-12-05", centimes: 289950 }, point_bas_texte: "2 899,50 €", solde_fin: "7 402,50 €", solde_fin_centimes: 740250,
  },
  rapport_mensuel: { devise: "EUR", total_depenses: "-21 350,00 €", total_revenus: "29 400,00 €", moyenne_depenses: "-1 779,17 €", moyenne_revenus: "2 450,00 €",
    mois: ["déc. 2025", "janv. 2026", "févr. 2026", "mars 2026", "avr. 2026", "mai 2026", "juin 2026", "juil. 2026", "août 2026", "sept. 2026", "oct. 2026", "nov. 2026"].map((libelle, i) => {
      const dep = -(150000 + ((i * 37) % 9) * 9000);
      const categories = [["Logement", 0.45], ["Alimentation", 0.3], ["Transport", 0.12], ["Loisirs", 0.08], ["Santé", 0.05]].map(([l, k]) => ({ libelle: l, centimes: Math.round(dep * (k + (i % 3) * 0.01 * (l === "Loisirs" ? 3 : 0))) }));
      return { categories, annee: i === 0 ? 2025 : 2026, mois: i === 0 ? 12 : i, libelle, depenses: `${(dep / 100).toFixed(2).replace(".", ",")} €`, depenses_centimes: dep, revenus: "2 450,00 €", revenus_centimes: 245000, solde: `${((245000 + dep) / 100).toFixed(2).replace(".", ",")} €`, solde_centimes: 245000 + dep };
    }) },
  rapport_tiers: { devise: "EUR", debut: "2025-11-21", fin: "2026-11-20", total_depenses: "-11 432,10 €", total_revenus: "29 400,00 €", lignes: [
    { tiers_id: 1, nom: "Propriétaire", total: "-9 000,00 €", centimes: -900000, nombre: 12 },
    { tiers_id: 2, nom: "Carrefour Market", total: "-1 210,40 €", centimes: -121040, nombre: 31 },
    { tiers_id: 3, nom: "EDF", total: "-1 068,00 €", centimes: -106800, nombre: 12 },
    { tiers_id: 4, nom: "SNCF", total: "-153,70 €", centimes: -15370, nombre: 4 },
    { tiers_id: 5, nom: "Entreprise Exemple", total: "29 400,00 €", centimes: 2940000, nombre: 12 },
  ] },
  detail_operation: ({ id }) => structuredClone(id === 1 ? detailCarrefourFactice : detailEdfFactice),
  image_piece: () => photoTicketFactice(sensPhotoFactice),
  copie_piece: ({ id }) => (id === 8 ? "C:\\Temp\\Pointo\\pieces\\8\\IMG_7360.jpg" : "C:\\Temp\\Pointo\\pieces\\7\\Facture EDF novembre 2026.pdf"),
  tourner_piece: ({ quarts }) => { sensPhotoFactice = (sensPhotoFactice + quarts + 4) % 4; return null; },
  contenu_piece: () => pdfFactice(),
  contenu_pdf: () => pdfFactice(),
  lire_ticket: ({ chemin }) => /cheque/i.test(chemin ?? "")
    ? { date: "2026-12-10", commercant: "Garage Martin", total: "125,50 €", total_centimes: 12550, devise: "EUR", moyen_paiement: "Chèque", cheque: true, numero_cheque: "8123456", emetteur_cheque: "M. Jean Exemple", articles: [], confiance: [["total", 95], ["date", 80], ["commercant", 55], ["numero", 85]], alertes: [], texte: [], source: "local", duree_ms: 1600, image: [900, 400] }
    : /IMG_7360/.test(chemin ?? "")
    ? { date: "2026-11-28", commercant: "Carrefour Market", total: "42,17", total_centimes: 4217, devise: "EUR", moyen_paiement: "CB", articles: [], confiance: [], alertes: [], texte: [], source: "ia", duree_ms: 2400, image: [900, 520] }
    : { date: "2026-11-25", commercant: "EDF", total_centimes: 8900, moyen_paiement: "prelevement", articles: [], confiance: [], alertes: [], texte: [], source: "local", duree_ms: 1800, image: [1600, 2263] },
  arreter_lecture_ticket: () => { arretFactice?.(); return null; },
  ouvrir_piece: null,
  liste_pieces: ({ operationId }) => operationId === 1
    ? [{ id: 8, nom: "IMG_7360.jpg", type_mime: "image/jpeg", taille: 207000, miniature: photoTicketFactice(sensPhotoFactice) }]
    : [{ id: 7, nom: "Facture EDF novembre 2026.pdf", type_mime: "application/pdf", taille: 2214, miniature: null }],
  detail_virement: { id: 1, date: "2026-11-15", compte_source: 1, compte_destination: 2, montant_debite: "200,00", montant_credite: "200,00", memo: "Épargne" },
  operations_rapport: [
    { id: 2, compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-25", tiers: "EDF", memo: "Novembre", montant: "-89,00 €", centimes: -8900 },
  ],
  rapport_patrimoine: { devise: "EUR", devises_sans_taux: [], evolution: "+2 912,50 €", evolution_centimes: 291250,
    mois: ["déc. 2025", "janv. 2026", "févr. 2026", "mars 2026", "avr. 2026", "mai 2026", "juin 2026", "juil. 2026", "août 2026", "sept. 2026", "oct. 2026", "nov. 2026"].map((libelle, i) => {
      const c = 950000 + i * 26000 + ((i * 53) % 7) * 4000;
      return { annee: 2026, mois: i + 1, libelle, total: `${(c / 100).toFixed(2).replace(".", ",")} €`, centimes: c, groupes: [] };
    }) },
  // Prêt factice : 100 000 € à 3 % sur 20 ans (calcul approché, pour l'aperçu seulement).
  pret_compte: (() => {
    const fr = (c) => (c / 100).toLocaleString("fr-FR", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    const lignes = [];
    const points = [{ date: "2024-01-10", centimes: 10000000 }];
    let reste = 10000000;
    for (let n = 1; n <= 240; n++) {
      const d = new Date(2024, n, 10);
      const date = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-10`;
      const interets = Math.round(reste * 0.0025);
      const capital = n === 240 ? reste : 55460 - interets;
      reste -= capital;
      lignes.push({ numero: n, date, mensualite: fr(interets + capital), interets: fr(interets), capital: fr(capital), assurance: "30,00", restant_du: fr(reste), passee: date <= "2026-11-30" });
      points.push({ date, centimes: reste });
    }
    const annees = [...new Set(lignes.map((l) => Number(l.date.slice(0, 4))))].map((annee) => {
      const ls = lignes.filter((l) => l.date.startsWith(String(annee)));
      const somme = (k) => fr(ls.reduce((t, l) => t + Math.round(Number(l[k].replace(/\s/g, "").replace(",", ".")) * 100), 0));
      return { annee, echeances: ls.length, interets: somme("interets"), capital: somme("capital"), assurance: somme("assurance"), restant_du: ls[ls.length - 1].restant_du };
    });
    return {
      compte_id: 3, compte: "Prêt immobilier (factice)", devise: "EUR", solde_compte: "-91 080,70 €", enregistre: true,
      parametres: { capital: "100 000,00", taux: "3,00", duree_mois: 240, assurance_mode: "taux", assurance_valeur: "0,36", premiere_echeance: "2024-02-10", compte_payeur: 1 },
      inscription_auto: true, generees: 34, en_attente: 0, payeur: "Compte courant (factice)",
      resume: { mensualite: "554,60 €", assurance: "30,00 €", total_mensuel: "584,60 €", interets_total: "33 103,91 €", assurance_total: "7 200,00 €", cout_total: "40 303,91 €",
        restant_du: "91 080,70 €", restant_du_centimes: 9108070, echeances_payees: 34, echeances_restantes: 206, derniere_echeance: "2044-01-10", ecart: "0,00 €", ecart_centimes: 0 },
      annees, lignes, points,
    };
  })(),
  definir_pret: null,
  inscrire_echeances_pret: 0,
  placements_compte: { compte_id: 4, compte: "PEA (factice)", devise: "EUR", especes: "412,30 €", valeur_titres: "8 940,00 €", total: "9 352,30 €", plus_value: "+1 027,50 €", plus_value_centimes: 102750,
    positions: [
      { titre_id: 1, nom: "Fonds Monde (factice)", isin: "LU0000000001", quantite: "18,5", pru: "362,30 €", prix_revient: "6 702,55 €", cours: "410,00 €", date_cours: "2026-11-28", valorisation: "7 585,00 €", plus_value: "+882,45 €", plus_value_centimes: 88245, plus_value_pct: "+13,2 %", realisee: "0,00 €", dividendes: "0,00 €", soldee: false },
      { titre_id: 2, nom: "Action Exemple", isin: "", quantite: "10", pru: "121,00 €", prix_revient: "1 210,00 €", cours: "135,50 €", date_cours: "2026-11-28", valorisation: "1 355,00 €", plus_value: "+145,00 €", plus_value_centimes: 14500, plus_value_pct: "+12,0 %", realisee: "+38,00 €", dividendes: "24,60 €", soldee: false },
    ],
    mouvements: [
      { id: 3, date: "2026-10-02", nature: "dividende", libelle: "Dividende", titre: "Action Exemple", quantite: "", montant: "24,60 €" },
      { id: 2, date: "2026-06-12", nature: "achat", libelle: "Achat", titre: "Action Exemple", quantite: "10", montant: "-1 210,00 €" },
      { id: 1, date: "2026-02-03", nature: "achat", libelle: "Achat", titre: "Fonds Monde (factice)", quantite: "18,5", montant: "-6 702,55 €" },
    ],
    titres: [{ id: 2, nom: "Action Exemple", isin: "" }, { id: 1, nom: "Fonds Monde (factice)", isin: "LU0000000001" }] },
  ajouter_mouvement: 4,
  etat_chiffrement: { chiffre: false, memorise: false, coffre_disponible: true, demo: false, lecture_seule: false },
  definir_chiffrement: null,
  creer_fichier_cle: null,
  copier_fichier_cle: null,
  fichier_protege_en_attente: null,
  poser_question: ({ discussionId, question, ticket, pdf }) => {
    const nom = ticket?.split(/[\\/]/).pop();
    if (discussionId == null) premiereQuestionFactice = { question, pdf: !!pdf, ticket: !!ticket };
    const m = pdf ? reponsePdfFactice(question, ticket, nom, pdf) : { ...reponseFactice(question), ticket: ticket ? { chemin: ticket, nom, lecture: "" } : null };
    if (discussionId === 1) {
      const v = structuredClone(discussionFactice);
      v.messages.push(m);
      return v;
    }
    return { id: 3, titre: (m.question || nom).slice(0, 60), modifie: false, brouillon_ajoute: false, messages: [m] };
  },
  lister_discussions: [
    { id: 7, titre: "Ticket Carrefour et abonnement", cree_le: "2026-12-10 20:40:00", modifie_le: "2026-12-10 20:41:00" },
    { id: 6, titre: "Virement vers le livret A", cree_le: "2026-12-10 09:40:00", modifie_le: "2026-12-10 09:40:30" },
    { id: 1, titre: "Restaurants cette année", cree_le: "2026-12-01 18:02:11", modifie_le: "2026-12-01 18:03:40" },
    { id: 2, titre: "Ticket Carrefour du 28 novembre", cree_le: "2026-11-28 10:15:00", modifie_le: "2026-11-28 10:16:20" },
    { id: 4, titre: "Abonnements à résilier", cree_le: "2026-11-15 20:10:00", modifie_le: "2026-11-15 20:12:00" },
    { id: 5, titre: "Taxe foncière 2026", cree_le: "2026-10-05 09:00:00", modifie_le: "2026-10-05 09:03:00" },
  ],
  ouvrir_discussion: ({ id }) => structuredClone(id === 2 ? discussionTicketFactice : id === 6 ? discussionVirementFactice : id === 7 ? discussionAjoutsFactice : discussionFactice),
  apercu_ticket: ({ chemin }) => (/cheque/i.test(chemin ?? "") ? photoChequeFactice() : photoTicketFactice()),
  image_ticket: ({ chemin }) => (/cheque/i.test(chemin ?? "") ? photoChequeFactice() : photoTicketFactice()),
  photo_discussion: () => photoFacticeEnOctets(),
  ouvrir_pdf_discussion: null,
  arreter_question: () => { arretFactice?.(); return null; },
  regenerer_reponse: () => {
    const v = structuredClone(discussionFactice);
    v.messages[v.messages.length - 1] = { ...reponseFactice(v.messages.at(-1).question), reponse: "Autre formulation : vous avez dépensé **186,40 €** en restaurants depuis le 1er janvier, en 7 fois." };
    return v;
  },
  modifier_question: ({ index, question }) => {
    const v = structuredClone(discussionFactice);
    v.messages = [...v.messages.slice(0, index), { ...reponseFactice(question), ticket: v.messages[index]?.ticket ?? null }];
    return v;
  },
  renommer_discussion: null,
  titrer_discussion: () => titreFactice(premiereQuestionFactice),
  supprimer_discussion: null,
  mode_assistant: "manuel",
  enregistrer_mode_assistant: null,
  supprimer_mouvement: null,
  definir_cours: null,
  ignorer_echeances_pret: null,
  rapport_prevision: { devise: "EUR", comptes: ["Compte courant (factice)"], depart: "3 762,50 €", point_bas: { date: "2026-12-05", centimes: 289950 }, point_bas_texte: "2 899,50 €", solde_fin: "7 402,50 €",
    points: Array.from({ length: 61 }, (_, i) => {
      const d = new Date(2026, 10, 30 + i);
      const p = (n) => String(n).padStart(2, "0");
      const c = 376250 - (i >= 5 ? 75000 : 0) + (i >= 6 ? 245000 : 0) - (i >= 15 ? 20000 : 0) - (i >= 35 ? 75000 : 0) + (i >= 36 ? 245000 : 0) - i * 900;
      return { date: `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`, centimes: c };
    }), evenements: [
      { date: "2026-12-05", compte: "Compte courant (factice)", libelle: "Propriétaire", montant: "-750,00 €", centimes: -75000, en_retard: false, nombre: 1 },
      { date: "2026-12-06", compte: "Compte courant (factice)", libelle: "Entreprise Exemple", montant: "2 450,00 €", centimes: 245000, en_retard: false, nombre: 1 },
    ], avec_budgets: true, total_budgets: "540,00 €", budgets: [
      { categorie: "Alimentation", montant: "400,00 €", centimes: 40000 },
      { categorie: "Loisirs : Sorties", montant: "140,00 €", centimes: 14000 },
    ] },
  rapports_favoris: [],
  enregistrer_rapports_favoris: null,
  liste_tiers: [
    { id: 1, nom: "Propriétaire", categorie_id: 5, categorie: "Logement : Loyer", usages: 12, libelles: ["VIR LOYER"], beneficiaire: true },
    { id: 2, nom: "Carrefour Market", categorie_id: 2, categorie: "Alimentation : Courses", usages: 31, libelles: ["CB CARREFOUR MKT"] },
    { id: 3, nom: "EDF", categorie_id: 4, categorie: "Logement : Électricité", usages: 12, libelles: [] },
    { id: 4, nom: "SNCF", categorie_id: 11, categorie: "Transports : Train", usages: 4, libelles: [] },
    { id: 5, nom: "Élise Exemple", categorie_id: null, categorie: "", usages: 1, libelles: [], beneficiaire: true },
  ],
  creer_beneficiaire: ({ nom }) => {
    factice.liste_tiers = [...factice.liste_tiers, { id: 99, nom, categorie_id: null, categorie: "", usages: 0, libelles: [], beneficiaire: true }];
    return 99;
  },
  definir_beneficiaire: ({ id, beneficiaire }) => {
    factice.liste_tiers = factice.liste_tiers.map((t) => (t.id === id ? { ...t, beneficiaire } : t));
    return null;
  },
  fiche_categorie: { titre: "Alimentation : Courses", devise: "EUR", total_mois: "-312,40 €", total_annee: "-3 610,20 €", moyenne_12_mois: "-298,10 €", budget: "350,00 € par mois", nombre_operations: 31,
    details: [], serie: ["déc. 2025", "janv. 2026", "févr. 2026", "mars 2026", "avr. 2026", "mai 2026", "juin 2026", "juil. 2026", "août 2026", "sept. 2026", "oct. 2026", "nov. 2026"].map((libelle, i) => ({ libelle, montant: "", centimes: -(25000 + ((i * 41) % 11) * 1200) })),
    dernieres: [{ id: 1, compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-24", tiers: "Carrefour Market", categorie: "Alimentation : Courses", memo: "", montant: "-42,10 €", centimes: -4210 }] },
  fiche_tiers: { titre: "Carrefour Market", devise: "EUR", total_mois: "-142,10 €", total_annee: "-1 210,40 €", moyenne_12_mois: "-100,90 €", budget: null, nombre_operations: 31,
    details: ["Catégorie par défaut : Alimentation : Courses"], serie: [], dernieres: [] },

  vue_rapprochement: { libelle_releve: "Relevé bancaire", devise: "EUR", solde_debut: "1 500,00", en_cours: null, historique: [], releve_propose: { date: "2026-11-28", solde: "1 457,90" } },
  journal_audit: [],
  recapitulatif: { titre: "Récapitulatif – aperçu", devise: "EUR", comparaisons: true, total_depenses: "-100,00", total_revenus: "250,00",
    lignes: [
      { categorie_id: 1, libelle: "Alimentation : Courses", total: "-45,00", centimes: -4500, mois_precedent: "-38,00", moyenne_12_mois: "-41,00", moyenne_12_mois_centimes: -4100 },
      { categorie_id: 4, libelle: "Alimentation : Restaurant", total: "-18,00", centimes: -1800, mois_precedent: "-30,00", moyenne_12_mois: "-25,00", moyenne_12_mois_centimes: -2500 },
      { categorie_id: 2, libelle: "Loisirs", total: "-20,00", centimes: -2000, mois_precedent: "0,00", moyenne_12_mois: "-12,00", moyenne_12_mois_centimes: -1200 },
      { categorie_id: 5, libelle: "Transport : Carburant", total: "-9,00", centimes: -900, mois_precedent: "-60,00", moyenne_12_mois: "-55,00", moyenne_12_mois_centimes: -5500 },
      { categorie_id: 7, libelle: "Logement : Électricité", total: "-8,00", centimes: -800, mois_precedent: "-89,00", moyenne_12_mois: "-80,00", moyenne_12_mois_centimes: -8000 },
      { categorie_id: 3, libelle: "Salaire", total: "250,00", centimes: 25000, mois_precedent: "250,00", moyenne_12_mois: "250,00" },
    ] },
  operations_recap: [],
  plus_grosses_depenses: [
    { id: 1, compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-14", tiers: "Hypermarché", memo: "", montant: "-219,49 €", centimes: -21949 },
    { id: 2, compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-25", tiers: "EDF", memo: "Novembre", montant: "-89,00 €", centimes: -8900 },
    { id: 3, compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-13", tiers: "Le Petit Bistrot", memo: "", montant: "-81,61 €", centimes: -8161 },
  ],
  budgets: { titre: "Budgets – aperçu", devise: "EUR", mois_ecoule: 40, total_budget: "450,00", total_realise: "268,40", total_reste: "181,60", total_reste_centimes: 18160, hors_budget: "56,40", nombre_depasses: 1,
    lignes: [
      { categorie_id: 1, parent_id: null, nom: "Alimentation", libelle: "Alimentation", budget: "350,00", budget_saisie: "350,00", periode: "mensuel", report_actif: false, report: null, report_centimes: 0, realise: "143,40", realise_centimes: 14340, reste: "206,60", reste_centimes: 20660, pourcent: 40, etat: "dans_le_budget", proposition: "380,00" },
      { categorie_id: 2, parent_id: 1, nom: "Restaurant", libelle: "Alimentation : Restaurant", budget: "60,00", budget_saisie: "50,00", periode: "mensuel", report_actif: true, report: "10,00", report_centimes: 1000, realise: "52,00", realise_centimes: 5200, reste: "8,00", reste_centimes: 800, pourcent: 86, etat: "bientot_atteint", proposition: "55,00" },
      { categorie_id: 6, parent_id: null, nom: "Loisirs", libelle: "Loisirs", budget: "100,00", budget_saisie: "100,00", periode: "mensuel", report_actif: false, report: null, report_centimes: 0, realise: "125,00", realise_centimes: 12500, reste: "-25,00", reste_centimes: -2500, pourcent: 125, etat: "depasse", proposition: "90,00" },
      { categorie_id: 10, parent_id: null, nom: "Transports", libelle: "Transports", budget: null, budget_saisie: "", periode: null, report_actif: false, report: null, report_centimes: 0, realise: "56,40", realise_centimes: 5640, reste: null, reste_centimes: null, pourcent: null, etat: null, proposition: "70,00" },
    ] },
  operations_budget: [],
  abonnements_detectes: { total_annuel: "347,88 €", devise_reference: "EUR", nombre_ecartes: 1, abonnements: [
    { cle: "1:20", compte: "Compte courant (factice)", tiers: "Assurance auto", categorie: "Transports : Assurance", rythme: "annuel", rythme_libelle: "par an", montant: "-180,00 €", nombre_paiements: 2, premier_paiement: "2025-03-14", dernier_paiement: "2026-03-14", prochain_paiement: "2027-03-14", cout_annuel: "180,00 €", cout_annuel_centimes: 18000, devise: "EUR" },
    { cle: "1:21", compte: "Compte courant (factice)", tiers: "Netflix", categorie: "Loisirs : Abonnements", rythme: "mensuel", rythme_libelle: "par mois", montant: "-13,99 €", nombre_paiements: 4, premier_paiement: "2026-08-05", dernier_paiement: "2026-11-05", prochain_paiement: "2026-12-05", cout_annuel: "167,88 €", cout_annuel_centimes: 16788, devise: "EUR" },
  ] },
  creer_echeance_abonnement: 0,
  ecarter_abonnement: null,
  retablir_abonnements: null,
  ecarter_anomalie: null,
  retablir_anomalies: null,
  bilan_budget: { libelle: "Alimentation : Restaurant", periode: "mensuel", annee: 2026, mois: [
    { mois: "janvier", budget: "50,00", report: "0,00", report_centimes: 0, realise: "40,00", reste: "10,00", reste_centimes: 1000, pourcent: 80, etat: "bientot_atteint" },
    { mois: "février", budget: "60,00", report: "10,00", report_centimes: 1000, realise: "52,00", reste: "8,00", reste_centimes: 800, pourcent: 86, etat: "bientot_atteint" },
  ] },
  definir_budget: null,
  objectifs: [
    { id: 1, nom: "Vacances d'été", compte_id: 2, compte: "Livret A (factice)", date_cible: "2027-07-01", montant: "5 000,00 €", montant_saisie: "5 000,00", solde: "3 200,00 €", reste: "1 800,00 €", par_mois: "300,00 €", pourcent: 64, etat: "en_cours" },
    { id: 2, nom: "Ordinateur", compte_id: 99, compte: "Livret jeune (factice)", date_cible: "2026-12-01", montant: "900,00 €", montant_saisie: "900,00", solde: "900,00 €", reste: "0,00 €", par_mois: null, pourcent: 100, etat: "atteint" },
  ],
  enregistrer_objectif: 3,
  supprimer_objectif: null,
  liste_sauvegardes: [
    { chemin: "C:\\Comptes\\Sauvegardes\\a.pointo", date: "18/12/2026 09:12", taille_ko: 412, secours: false },
    { chemin: "C:\\Comptes\\Sauvegardes\\b.pointo", date: "17/12/2026 21:40", taille_ko: 410, secours: true },
  ],
  place_sauvegardes: {
    limite_mo: null,
    dossiers: [
      { chemin: "C:\\Comptes\\Sauvegardes", secours: false, nombre: 18, taille_ko: 1_480_000, a_retirer: 7, a_retirer_ko: 560_000 },
      { chemin: "C:\\Users\\Moi\\AppData\\Roaming\\Pointo\\Sauvegardes\\Comptes-1a2b3c4d", secours: true, nombre: 18, taille_ko: 1_480_000, a_retirer: 7, a_retirer_ko: 560_000 },
    ],
  },
  definir_limite_sauvegardes: null,
  liste_regles: [
    { id: 1, champ: "libelle", operateur: "contient", valeur: "CARREFOUR", categorie_id: 1, tiers: "Carrefour Market", priorite: 100 },
    { id: 2, champ: "libelle", operateur: "commence_par", valeur: "PRLV EDF", categorie_id: 4, tiers: "EDF", priorite: 100, montant_min: "20,00", montant_max: "150,00", compte_id: 1 },
  ],
  apercu_regles: [
    { id: 11, date: "2026-12-12", compte: "Compte courant", libelle: "CARREFOUR MKT LYON", montant_centimes: -4210, devise: "EUR", categorie_avant: null, categorie_apres: 2, tiers_avant: "", tiers_apres: "Carrefour Market", remplace: false, rapprochee: false },
    { id: 12, date: "2026-11-28", compte: "Compte courant", libelle: "CARREFOUR CITY", montant_centimes: -1835, devise: "EUR", categorie_avant: null, categorie_apres: 2, tiers_avant: "", tiers_apres: "", remplace: false, rapprochee: true },
    { id: 13, date: "2026-11-03", compte: "Compte joint", libelle: "Carrefour Market", montant_centimes: -6790, devise: "EUR", categorie_avant: 3, categorie_apres: 2, tiers_avant: "Carrefour Market", tiers_apres: "", remplace: true, rapprochee: true },
  ],
  appliquer_regles_historique: ({ operations }) => operations.length,
  liste_taux: { reference: "EUR", taux: [{ devise: "USD", date: "2026-12-01", taux: "0,92" }] },
  etat_taux_bce: { actif: true, dernier: null, devises: [] },
  actualiser_taux_bce: null,
  types_de_compte: [
    { code: "compte_courant", libelle: "Compte courant", groupe: "courants" },
    { code: "livret_a", libelle: "Livret A", groupe: "epargne" },
  ],
  accueil: {
    groupes: [
      {
        titre: "Comptes courants",
        comptes: [
          { id: 1, nom: "Compte courant (factice)", type_compte: "Compte courant", devise: "EUR",
            solde_actuel: "684,81 €", solde_pointe: "704,80 €", solde_a_venir: "934,81 €", solde_prevu: "934,81 €", actuel_centimes: 68481 },
        ],
      },
    ],
    totaux: [{ devise: "EUR", actuel: "684,81 €", pointe: "704,80 €", a_venir: "934,81 €" }],
    devises_sans_taux: [],
    a_venir: [],
    anomalies: { nombre_ecartees: 1, anomalies: [
      { cle: "frais:31", genre: "frais_nouveaux", titre: "Nouveaux frais bancaires : COMMISSION INTERVENTION", detail: "8,00 €, jamais prélevés ces 12 derniers mois", compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-12" },
      { cle: "montant:30", genre: "montant_inhabituel", titre: "Montant inhabituel : EDF", detail: "270,00 € au lieu de 89,50 € d'habitude", compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-10" },
      { cle: "echeance:3:2026-11-05", genre: "echeance_en_retard", titre: "Échéance non validée : Propriétaire", detail: "750,00 € attendus le 05/11/2026, toujours en attente", compte_id: 1, compte: "Compte courant (factice)", date: "2026-11-05" },
    ] },
    budgets: [
      { categorie_id: 6, libelle: "Loisirs", motif: "depasse", budget: "100,00 €", realise: "125,00 €", reste: "-25,00 €", reste_centimes: -2500, pourcent: 125, attendu_a_ce_jour: "33,33 €", devise: "EUR" },
      { categorie_id: 2, libelle: "Alimentation : Restaurant", motif: "bientot_atteint", budget: "60,00 €", realise: "52,00 €", reste: "8,00 €", reste_centimes: 800, pourcent: 86, attendu_a_ce_jour: "20,00 €", devise: "EUR" },
      { categorie_id: 10, libelle: "Transports", motif: "en_avance", budget: "100,00 €", realise: "56,40 €", reste: "43,60 €", reste_centimes: 4360, pourcent: 56, attendu_a_ce_jour: "33,33 €", devise: "EUR" },
    ],
  },
};
// traduction: reprendre

export const version = () => appeler("version");
/** Texte à joindre à un signalement de bug : versions et journal d'erreurs, sans donnée des comptes. */
export const diagnostic = () => appeler("diagnostic");
// Langue de l'interface, transmise à l'IA pour qu'elle réponde dans la même langue.
export const definirLangue = (code) => (dansTauri ? appeler("definir_langue", { code }) : Promise.resolve());
// Profil d'usage de la mémoire et du processeur (Paramètres › Mémoire et processeur).
export const etatRessources = () => appeler("etat_ressources");
export const reglerRessources = (choix) => appeler("regler_ressources", { choix });
/** Profil en vigueur changé (pénurie de mémoire, autre réglage) : renvoie l'arrêt de l'écoute. */
export async function ecouterRessources(rappel) {
  if (!dansTauri) return () => {};
  return window.__TAURI__.event.listen("ressources", (e) => rappel(e.payload));
}
/** Interface prête : l'écran de démarrage peut céder la place à la fenêtre principale. */
export const demarragePret = () => (dansTauri ? appeler("demarrage_pret") : Promise.resolve());
export const verifierMiseAJour = () => appeler("verifier_mise_a_jour");
/** Canal des mises à jour de ce PC : « stable » ou « beta ». */
export const canalMiseAJour = () => appeler("canal_mise_a_jour");
export const reglerCanalMiseAJour = (canal) => appeler("regler_canal_mise_a_jour", { canal });
export async function installerMiseAJour() {
  // Avancement réel du téléchargement (événement « maj-progression » envoyé par maj.rs).
  const arret = dansTauri
    ? window.__TAURI__.event.listen("maj-progression", (e) => avancer(MESSAGE_MAJ, e.payload.recus, e.payload.total))
    : null;
  try {
    return await appeler("installer_mise_a_jour");
  } finally {
    arret?.then((f) => f());
  }
}
export const accueil = () => appeler("accueil");
export const etatFichier = () => appeler("etat_fichier");
export const fichiersRecents = () => appeler("fichiers_recents");
// Retirer un fichier de la liste, ou la vider : les fichiers eux-mêmes restent sur le disque.
export const oublierFichierRecent = (chemin) => appeler("oublier_fichier_recent", { chemin });
export const viderFichiersRecents = () => appeler("vider_fichiers_recents");
export const nouveauFichier = (chemin) => appeler("nouveau_fichier", { chemin });
export const ouvrirFichier = (chemin, forcer = false, secret = null) => appeler("ouvrir_fichier", { chemin, forcer, secret });
// Assistant de nouveau fichier : { chemin, devise, methode, secret, comptes }.
export const nouveauFichierGuide = (fichier) => appeler("nouveau_fichier_guide", { fichier });
// Chiffrement du fichier ouvert (Gérer › Chiffrement).
export const etatChiffrement = () => appeler("etat_chiffrement");
export const definirChiffrement = (actuel, methode, nouveau) => appeler("definir_chiffrement", { actuel, methode, nouveau });
export const creerFichierCle = (chemin) => appeler("creer_fichier_cle", { chemin });
export const fichierProtegeEnAttente = () => appeler("fichier_protege_en_attente");
/** Choisit un fichier-clé existant ; renvoie son chemin ou null. */
export async function choisirFichierCle() {
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.open({ title: "Choisir le fichier-clé", multiple: false });
}
/** Où créer un nouveau fichier-clé ; renvoie le chemin ou null. */
export const copierFichierCle = (source, cible) => appeler("copier_fichier_cle", { source, cible });
/** Où enregistrer la copie de secours d'un fichier-clé ; renvoie le chemin ou null. */
export async function choisirCopieFichierCle() {
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.save({ title: "Copie de secours du fichier-clé (sur un autre support)", defaultPath: "Pointo-secours.cle" });
}
export async function choisirNouveauFichierCle() {
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.save({ title: "Créer un fichier-clé (sur une clé USB, par exemple)", defaultPath: "Pointo.cle" });
}
// Double-clic sur un fichier .pointo dans Windows : erreur éventuelle au lancement, puis
// ouvertures suivantes relayées à la fenêtre déjà ouverte ({ etat, erreur }).
export const erreurLancement = () => appeler("erreur_lancement");
// Nom du fichier passé au lancement, tant qu'il s'ouvre en arrière-plan (sinon null).
export const ouvertureEnCours = () => appeler("ouverture_en_cours");
// Résolue une fois l'écoute en place : à attendre avant de lire l'état, pour ne manquer aucun
// événement. Renvoie la fonction qui arrête l'écoute.
export async function ecouterOuvertureExterne(rappel) {
  if (!dansTauri) return () => {};
  return window.__TAURI__.event.listen("ouverture-externe", (e) => rappel(e.payload));
}
export const ouvrirDemo = () => appeler("ouvrir_demo");
export const fermerFichier = () => appeler("fermer_fichier");
// Bouton « Enregistrer » (Ctrl+S) : tout est recopié dans le fichier .pointo lui-même.
export const enregistrerFichier = () => appeler("enregistrer_fichier");
// Menu Fichier › « Enregistrer sous… » : copie complète du fichier ouvert (même protection) ;
// Pointo reste sur le fichier ouvert.
export const enregistrerCopie = (chemin) => appeler("enregistrer_copie", { chemin });
/** Boîte « Enregistrer sous » pour la copie ; renvoie le chemin choisi ou null. */
export async function choisirCopieFichier(nom) {
  if (versionWeb) return choisirNouveauWeb(`${nom} (copie).pointo`);
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.save({ title: "Enregistrer une copie du fichier de comptes", defaultPath: `${nom} (copie).pointo`, filters: FILTRE });
}
// Menu Fichier › « Enregistrer et quitter » : enregistre, ferme le fichier puis quitte Pointo.
export const enregistrerEtQuitter = () => appeler("enregistrer_et_quitter");
// Mise à jour : le fichier a été enregistré et fermé juste avant l'installation.
export function ecouterFermeturePourMaj(rappel) {
  if (!dansTauri) return () => {};
  const arret = window.__TAURI__.event.listen("fichier-ferme-pour-maj", () => rappel());
  return () => arret.then((f) => f());
}
// Un autre PC a repris la main sur le fichier ouvert : il vient de passer en lecture seule.
export function ecouterVerrouPerdu(rappel) {
  if (!dansTauri) return () => {};
  const arret = window.__TAURI__.event.listen("verrou-perdu", () => rappel());
  return () => arret.then((f) => f());
}
export const typesDeCompte = () => appeler("types_de_compte");
export const listeComptes = () => appeler("liste_comptes");
export const enregistrerCompte = (compte) => appeler("enregistrer_compte", { compte });
export const fermerCompte = (id, ferme) => appeler("fermer_compte", { id, ferme });
export const supprimerCompte = (id) => appeler("supprimer_compte", { id });
// Rangement des comptes : catégories (nom, ordre), place des comptes, tri de la barre latérale.
export const rangementComptes = () => appeler("rangement_comptes");
export const rangerComptes = (plan) => appeler("ranger_comptes", { plan });
export const creerRubrique = (nom) => appeler("creer_rubrique", { nom });
export const renommerRubrique = (id, nom) => appeler("renommer_rubrique", { id, nom });
export const supprimerRubrique = (id, destination = null) => appeler("supprimer_rubrique", { id, destination });
export const definirTriComptes = (tri) => appeler("definir_tri_comptes", { tri });
export const definirCompteParDefaut = (id) => appeler("definir_compte_par_defaut", { id });

const FILTRE = [{ name: "Fichier de comptes Pointo", extensions: ["pointo"] }];

/** Boîte « Enregistrer sous » ; renvoie le chemin choisi ou null. */
export async function choisirNouveauFichier() {
  if (versionWeb) return choisirNouveauWeb();
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.save({ title: "Nouveau fichier de comptes", defaultPath: "Mes comptes.pointo", filters: FILTRE });
}

/** Boîte « Ouvrir » ; renvoie le chemin choisi ou null. */
export async function choisirFichierExistant() {
  if (versionWeb) return choisirFichierWeb();
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.open({ title: "Ouvrir un fichier de comptes", multiple: false, filters: FILTRE });
}

// --- Étape 1a : registre et référentiels ---------------------------------------------------
export const registre = (compte_id, filtre, tri, decroissant) =>
  appeler("registre", { compteId: compte_id, filtre, tri, decroissant });
export const detailOperation = (id) => appeler("detail_operation", { id });
export const enregistrerOperation = (operation, confirme = false) =>
  appeler("enregistrer_operation", { operation, confirme });
export const supprimerOperation = (id, confirme = false) => appeler("supprimer_operation", { id, confirme });
export const supprimerOperations = (ids, confirme = false) => appeler("supprimer_operations", { ids, confirme });
/** Change la catégorie et / ou le tiers d'une sélection (null, "" : inchangé), en un seul Ctrl+Z. */
export const classerOperations = (ids, { categorie_id = null, tiers = "" }, confirme = false) =>
  appeler("classer_operations", { ids, categorieId: categorie_id, tiers, confirme });
export const suggestionsTiers = (saisie, compte_id) => appeler("suggestions_tiers", { saisie, compteId: compte_id });
export const tiersDuCompte = (compte_id) => appeler("tiers_du_compte", { compteId: compte_id });
export const listeCategories = () => appeler("liste_categories");
export const creerCategorie = (parent_id, nom, nature) => appeler("creer_categorie", { parentId: parent_id, nom, nature });
export const renommerCategorie = (id, nom) => appeler("renommer_categorie", { id, nom });
export const fusionnerCategories = (source, cible) => appeler("fusionner_categories", { source, cible });
export const supprimerCategorie = (id) => appeler("supprimer_categorie", { id });
export const listeRegles = () => appeler("liste_regles");
export const enregistrerRegle = (regle) => appeler("enregistrer_regle", { regle });
/** Opérations que les règles changeraient (`regle` : une seule règle, sinon toutes). */
export const apercuRegles = (regle = null) => appeler("apercu_regles", { regle });
export const appliquerReglesHistorique = (regle, operations) => appeler("appliquer_regles_historique", { regle, operations });
export const supprimerRegle = (id) => appeler("supprimer_regle", { id });
export const listeTaux = () => appeler("liste_taux");
export const definirTaux = (devise, date, taux) => appeler("definir_taux", { devise, date, taux });
export const supprimerTaux = (devise, date) => appeler("supprimer_taux", { devise, date });
export const enregistrerVirement = (virement, confirme = false) => appeler("enregistrer_virement", { virement, confirme });
export const detailVirement = (id) => appeler("detail_virement", { id });
export const supprimerVirement = (id, confirme = false) => appeler("supprimer_virement", { id, confirme });
export const genererPrelevementsCarte = (annee, mois) => appeler("generer_prelevements_carte", { annee, mois });
export const etatAnnuler = () => appeler("etat_annuler");
export const annuler = () => appeler("annuler");
export const refaire = () => appeler("refaire");
export const listePieces = (operation_id) => appeler("liste_pieces", { operationId: operation_id });
/** Copie temporaire d'une pièce jointe (chemin), pour la relire comme un ticket (« Réanalyser »). */
export const copiePiece = (id) => appeler("copie_piece", { id });
/** Tourne une photo jointe d'un quart de tour (1 : à droite, -1 : à gauche), enregistrée ainsi. */
export const tournerPiece = (id, quarts) => appeler("tourner_piece", { id, quarts });
export const ajouterPiece = (operation_id, chemin) => appeler("ajouter_piece", { operationId: operation_id, chemin });
export const supprimerPiece = (id) => appeler("supprimer_piece", { id });
/** Octets d'une pièce jointe (ArrayBuffer), pour la visionneuse PDF. */
export const contenuPiece = (id) => appeler("contenu_piece", { id });
/** Octets d'un PDF choisi sur le disque (ticket ou facture à lire). */
export const contenuPdf = (chemin) => appeler("contenu_pdf", { chemin });
export const enregistrerPiece = (id, chemin) => appeler("enregistrer_piece", { id, chemin });
/** Ouvre la pièce jointe avec le lecteur habituel de Windows (copie temporaire). */
export const ouvrirPiece = (id) => appeler("ouvrir_piece", { id });
/** « Enregistrer sous… » d'une pièce jointe ; renvoie le chemin choisi ou null. */
export async function enregistrerPieceSous(piece) {
  if (versionWeb) return telechargerPieceWeb(piece.id, piece.nom);
  const pdf = /\.pdf$/i.test(piece.nom);
  // Une pièce est un PDF ou une photo JPEG. Le nom vient du fichier de comptes, qui peut venir de
  // quelqu'un d'autre : « facture.hta » ne doit pas être proposé tel quel.
  const extension = pdf ? "pdf" : "jpg";
  const nom = /\.(pdf|jpe?g)$/i.test(piece.nom) ? piece.nom : `${piece.nom.replace(/\.[^.]*$/, "") || "piece"}.${extension}`;
  const chemin = await choisirEnregistrement("Enregistrer une copie", nom, pdf ? "Document PDF" : "Image", extension);
  if (chemin) await enregistrerPiece(piece.id, chemin);
  return chemin;
}

// --- Étape 1b : import ---------------------------------------------------------------------
export const apercuFichier = (chemin, separateur = null) => appeler("apercu_fichier", { chemin, separateur });
export const analyserImport = (compte_id, chemin, options) =>
  appeler("analyser_import", { compteId: compte_id, chemin, options });
export const validerImport = (compte_id, chemin, options, decisions, pointer) =>
  appeler("valider_import", { compteId: compte_id, chemin, options, decisions, pointer });
export const enregistrerProfilImport = (profil) => appeler("enregistrer_profil_import", { profil });
export const supprimerProfilImport = (nom) => appeler("supprimer_profil_import", { nom });
// 2.7 : reprise d'un fichier Microsoft Money. Le mot de passe n'est jamais enregistré.
export const lireMoney = (chemin, mot_de_passe) => appeler("lire_money", { chemin, motDePasse: mot_de_passe });
export const reprendreMoney = (chemin, mot_de_passe, comptes) =>
  appeler("reprendre_money", { chemin, motDePasse: mot_de_passe, comptes });

/** Boîte « Ouvrir » pour un relevé ou une pièce jointe ; renvoie le chemin ou null. */
export async function choisirFichier(titre, extensions) {
  if (versionWeb) return choisirAutreWeb(extensions);
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.open({
    title: titre,
    multiple: false,
    filters: extensions ? [{ name: titre, extensions }] : undefined,
  });
}

/** Date du jour au format AAAA-MM-JJ (fuseau local). */
export function aujourdHui() {
  const d = new Date();
  const p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

// --- Échéances (étape 1c) ---
export const listeEcheances = () => appeler("liste_echeances");
export const enregistrerEcheance = (echeance) => appeler("enregistrer_echeance", { echeance });
export const supprimerEcheance = (id) => appeler("supprimer_echeance", { id });
export const traiterEcheances = () => appeler("traiter_echeances");
export const validerOccurrence = (echeance_id, date, montant = null) =>
  appeler("valider_occurrence", { echeanceId: echeance_id, date, montant });
export const ignorerOccurrence = (echeance_id, date) => appeler("ignorer_occurrence", { echeanceId: echeance_id, date });
export const echeancesAVenir = (jours = null, avecAujourdHui = false) => appeler("echeances_a_venir", { jours, avecAujourdHui });
// Rappels dans Windows (application seulement) : voir lib/rappels.js.
export const planifierRappels = ({ actif, chemin = null, jours = 1, heure = 9, rappels = [] }) =>
  dansTauri ? appeler("planifier_rappels", { actif, chemin, jours, heure, rappels }) : Promise.resolve(0);
export const rappelsAutorises = () => (dansTauri ? appeler("rappels_autorises") : Promise.resolve(true));
export const essayerRappel = (titre, corps) => (dansTauri ? appeler("essayer_rappel", { titre, corps }) : Promise.resolve());

// --- Pointage et rapprochement (étape 1c) ---
export const basculerPointage = (id) => appeler("basculer_pointage", { id });
/** Pointe (pointe = true) ou dépointe une sélection d'opérations, en un seul Ctrl+Z. */
export const pointerOperations = (ids, pointe) => appeler("pointer_operations", { ids, pointe });
export const vueRapprochement = (compte_id) => appeler("vue_rapprochement", { compteId: compte_id });
export const demarrerRapprochement = (compte_id, date_releve, solde_fin) =>
  appeler("demarrer_rapprochement", { compteId: compte_id, dateReleve: date_releve, soldeFin: solde_fin });
export const modifierRapprochement = (compte_id, id, date_releve, solde_fin) =>
  appeler("modifier_rapprochement", { compteId: compte_id, id, dateReleve: date_releve, soldeFin: solde_fin });
export const abandonnerRapprochement = (id) => appeler("abandonner_rapprochement", { id });
export const terminerRapprochement = (id, ajuster) => appeler("terminer_rapprochement", { id, ajuster });
export const annulerDernierRapprochement = (compte_id) =>
  appeler("annuler_dernier_rapprochement", { compteId: compte_id });
export const journalAudit = () => appeler("journal_audit");

// --- Récapitulatif (étape 1d) ---
export const recapitulatif = (param) => appeler("recapitulatif", { param });
export const operationsRecap = (param, categorie_id) =>
  appeler("operations_recap", { param, categorieId: categorie_id });
export const exporterRecapPdf = (param, chemin) => appeler("exporter_recap_pdf", { param, chemin });

// --- Objectifs d'épargne ---
export const objectifs = () => appeler("objectifs");
/** objectif : { id (0 : nouveau), nom, compte_id, montant, date_cible }. */
export const enregistrerObjectif = (objectif) => appeler("enregistrer_objectif", { objectif });
export const supprimerObjectif = (id) => appeler("supprimer_objectif", { id });

// --- Budgets (étape 3) ---
export const budgets = (param) => appeler("budgets", { param });
export const operationsBudget = (param, categorie_id) =>
  appeler("operations_budget", { param, categorieId: categorie_id });
/** Fixe le budget d'une catégorie (periode : "mensuel" ou "annuel") ; un texte vide le retire. */
export const definirBudget = (categorie_id, devise, montant, periode = "mensuel", report = false) =>
  appeler("definir_budget", { categorieId: categorie_id, devise, montant, periode, report });
export const bilanBudget = (param, categorie_id) =>
  appeler("bilan_budget", { param, categorieId: categorie_id });

// --- Abonnements détectés (étape 3) ---
export const abonnementsDetectes = () => appeler("abonnements_detectes");
export const creerEcheanceAbonnement = (cle) => appeler("creer_echeance_abonnement", { cle });
export const ecarterAbonnement = (cle) => appeler("ecarter_abonnement", { cle });
export const retablirAbonnements = () => appeler("retablir_abonnements");

// --- Alertes d'anomalies (étape 3) ---
export const ecarterAnomalie = (cle) => appeler("ecarter_anomalie", { cle });
export const retablirAnomalies = () => appeler("retablir_anomalies");

/** Boîte « Enregistrer sous » pour un PDF ; renvoie le chemin choisi ou null. */
export async function choisirEnregistrementPdf(nomParDefaut) {
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.save({
    title: "Enregistrer le récapitulatif",
    defaultPath: nomParDefaut,
    filters: [{ name: "Document PDF", extensions: ["pdf"] }],
  });
}

// --- Exports et sauvegardes (étape 1d) ---
export const exporterOperations = (compte_id, format, chemin, du, au) =>
  appeler("exporter_operations", { compteId: compte_id, format, chemin, du, au });
export const exporterArchive = (chemin) => appeler("exporter_archive", { chemin });
export const listeSauvegardes = () => appeler("liste_sauvegardes");
// Place occupée dans chaque dossier, et ce que supprimerait la limite `essaiMo` (rien n'est supprimé).
export const placeSauvegardes = (essaiMo = null) => appeler("place_sauvegardes", { essaiMo });
export const definirLimiteSauvegardes = (limiteMo) => appeler("definir_limite_sauvegardes", { limiteMo });
// `secret` : celui de la sauvegarde, quand elle date d'avant un changement de mot de passe.
export const restaurerSauvegarde = (chemin, secret = null) => appeler("restaurer_sauvegarde", { chemin, secret });

/** Boîte « Enregistrer sous » générique ; renvoie le chemin choisi ou null. */
export async function choisirEnregistrement(titre, nomParDefaut, nomFiltre, extension) {
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.save({
    title: titre,
    defaultPath: nomParDefaut,
    filters: [{ name: nomFiltre, extensions: [extension] }],
  });
}

// --- Taux BCE (étape 1d) ---
export const actualiserTauxBce = (forcer = false) => appeler("actualiser_taux_bce", { forcer });
export const etatTauxBce = () => appeler("etat_taux_bce");
export const activerTauxBce = (actif) => appeler("activer_taux_bce", { actif });

// Intelligence artificielle (étape 2) : réglages sur ce PC, clé dans le coffre de Windows.
export const reglagesIa = () => appeler("reglages_ia");
export const enregistrerReglagesIa = (reglages) => appeler("enregistrer_reglages_ia", { reglages });
export const enregistrerSecoursIa = (reglages) => appeler("enregistrer_secours_ia", { reglages });
export const enregistrerCleIa = (reglages, cle) => appeler("enregistrer_cle_ia", { reglages, cle });
export const testerIa = (reglages) => appeler("tester_ia", { reglages });
/** Node.js sur ce PC (agent ACP) : { version (null si absent), winget }. */
export const etatNode = () => appeler("etat_node");
/** Installe Node.js LTS par winget, après confirmation ; renvoie la version installée. */
export const installerNode = () => appeler("installer_node");
/** Ouvre une page officielle dans le navigateur : "node" (téléchargement), "cles_claude", "claude_code" (installation, connexion) ou "signaler_bug". */
export const ouvrirPageAide = (page) => appeler("ouvrir_page_aide", { page });
/**
 * Lit un ticket (photo ou PDF). Pour un PDF, la première page est dessinée ici (pdf.js, sur le
 * PC) et c'est cette image qui est lue ; le PDF sera joint tel quel à l'opération.
 */
export async function lireTicket(chemin) {
  let image = null;
  if (/\.pdf$/i.test(chemin)) {
    image = await premierePage(await contenuPdf(chemin), 1600);
  }
  return appeler("lire_ticket", { chemin, image });
}
/** Arrête la lecture du ticket `chemin` (Échap, « Annuler »), ou toutes si `null`. */
export const arreterLectureTicket = (chemin = null) => appeler("arreter_lecture_ticket", { chemin });
// Module de lecture locale des tickets (facultatif, téléchargé depuis les Paramètres).
export const etatModuleOcr = () => appeler("etat_module_ocr");
export const telechargerModuleOcr = () => appeler("telecharger_module_ocr");
export const annulerModuleOcr = () => appeler("annuler_module_ocr");
export const activerModuleOcr = (actif) => appeler("activer_module_ocr", { actif });
export const supprimerModuleOcr = () => appeler("supprimer_module_ocr");
// Mise à jour du module : `forcer` vaut false au lancement (au plus une fois par jour, en
// silence si hors ligne), true pour le bouton « Rechercher une mise à jour ».
export const rechercherMajModuleOcr = (forcer) => appeler("rechercher_maj_module_ocr", { forcer });
export const MESSAGE_MAJ_OCR = "Mise à jour du module de lecture…";
/** Installe la mise à jour trouvée, avec la fenêtre de chargement et son avancement. */
export async function mettreAJourModuleOcr() {
  const fin = commencer(MESSAGE_MAJ_OCR);
  const arret = ecouterModuleOcr((p) => avancer(MESSAGE_MAJ_OCR, p.recus, p.total));
  try {
    return await executer("telecharger_module_ocr");
  } finally {
    arret();
    fin();
  }
}
export function ecouterModuleOcr(rappel) {
  if (!dansTauri) return () => {};
  const arret = window.__TAURI__.event.listen("module-ocr-progression", (e) => rappel(e.payload));
  return () => arret.then((f) => f());
}
// 2.6 : tiers lisible et catégorie proposés pour des lignes d'import ({ index, libelle, centimes }).
export const categoriserImport = (lignes) => appeler("categoriser_import", { lignes });
// --- Étape 2.5 : serveur MCP et boîte « À valider » -------------------------------------------
// Version portable : ouvrir les fichiers .pointo avec ce pointo.exe (Paramètres › Fichiers .pointo).
export const associationFichiers = () => appeler("association_fichiers");
export const associerFichiers = () => appeler("associer_fichiers");
export const dissocierFichiers = () => appeler("dissocier_fichiers");
export const ouvrirApplicationsParDefaut = () => appeler("ouvrir_applications_par_defaut");

export const reglagesMcp = () => appeler("reglages_mcp");
export const enregistrerReglagesMcp = (reglages) => appeler("enregistrer_reglages_mcp", { reglages });
// Claude Desktop : écrit (ou retire) Pointo dans sa configuration.
export const connecterClaudeDesktop = () => appeler("connecter_claude_desktop");
export const deconnecterClaudeDesktop = () => appeler("deconnecter_claude_desktop");
export const regenererJetonMcp = () => appeler("regenerer_jeton_mcp");
// Modifications demandées par un assistant MCP : confirmation et annulation.
export const confirmationsMcp = () => appeler("confirmations_mcp");
export const repondreConfirmationMcp = (numero, accepte) => appeler("repondre_confirmation_mcp", { numero, accepte });
export const annulerActionMcp = (numero) => appeler("annuler_action_mcp", { numero });
export function ecouterMcp(rappels) {
  if (!dansTauri) return () => {};
  const arrets = Object.entries(rappels).map(([evenement, rappel]) =>
    window.__TAURI__.event.listen(evenement, (e) => rappel(e.payload)),
  );
  return () => arrets.forEach((a) => a.then((f) => f()));
}
export const listeBrouillons = () => appeler("liste_brouillons");
export const validerBrouillon = (id, operation) => appeler("valider_brouillon", { id, operation });
export const rejeterBrouillon = (id) => appeler("rejeter_brouillon", { id });
export function ecouterBrouillons(rappel) {
  if (!dansTauri) return () => {};
  const arret = window.__TAURI__.event.listen("brouillons-modifies", () => rappel());
  return () => arret.then((f) => f());
}
export const apercuTicket = (chemin) => appeler("apercu_ticket", { chemin });
// Photo en grand pour la visionneuse (zoom, plein écran).
export const imageTicket = (chemin) => appeler("image_ticket", { chemin });
export const imagePiece = (id) => appeler("image_piece", { id });
export const candidatsTicket = (compte_id, centimes, date) =>
  appeler("candidats_ticket", { compteId: compte_id, centimes, date });
export const validerTicket = (chemin, operation, rattacher, exemple = null) =>
  appeler("valider_ticket", { chemin, operation, rattacher, exemple });
// Envoi de photos de tickets depuis le téléphone (QR code ou code, liaison directe, voir
// lib/telephone.svelte.js).
export const demarrerEnvoiTelephone = () => appeler("demarrer_envoi_telephone");
export const etatEnvoiTelephone = () => appeler("etat_envoi_telephone");
export const arreterEnvoiTelephone = () => appeler("arreter_envoi_telephone");
/** Photo chiffrée reçue (Uint8Array), passée telle quelle à Rust (corps brut de l'appel), avec
 *  son identifiant (en-tête) pour qu'un renvoi ne soit pas rangé deux fois. */
export async function recevoirPhotoTelephone(id, octets) {
  if (!dansTauri) throw new ErreurPointo("Disponible seulement dans l'application Pointo.");
  try {
    return await window.__TAURI__.core.invoke("recevoir_photo_telephone", octets, { headers: { "x-photo": id } });
  } catch (e) {
    throw new ErreurPointo(messageErreur(e));
  }
}
export const retirerPhotoTelephone = (chemin) => appeler("retirer_photo_telephone", { chemin });
/** Photo reçue pour la discussion avec l'IA : elle quitte la file du registre. Renvoie son
 *  nouveau chemin, à joindre à la question. */
export const prendrePhotoTelephone = (chemin) => appeler("prendre_photo_telephone", { chemin });
export async function choisirPhotos(titre) {
  // Aperçu navigateur : photos factices posées par les captures d'écran, sinon aucune.
  if (!dansTauri) return window.__photosFactices ?? [];
  const r = await window.__TAURI__.dialog.open({
    title: titre, multiple: true, filters: [{ name: titre, extensions: ["jpg", "jpeg", "png", "pdf"] }],
  });
  return r ? (Array.isArray(r) ? r : [r]) : [];
}

// --- Ergonomie « Money moderne » : barre latérale, recherche, prévision, rapports, tiers ------
/** Comptes groupés avec soldes (barre latérale, en-tête du registre) et badge de l'Échéancier. */
export const resumeComptes = () => appeler("resume_comptes");
/** Recherche d'opérations dans tous les comptes (Ctrl+K). */
export const rechercherOperations = (texte) => appeler("rechercher_operations", { texte });
/** Échéances attendues d'un compte (lignes grises du registre) et courbe de prévision. */
export const previsionCompte = (compte_id, jours = 60) => appeler("prevision_compte", { compteId: compte_id, jours });
export const rapportMensuel = (param) => appeler("rapport_mensuel", { param });
export const rapportTiers = (param) => appeler("rapport_tiers", { param });
export const plusGrossesDepenses = (param, nombre) => appeler("plus_grosses_depenses", { param, nombre });
export const operationsRapport = (param, tiers_id) => appeler("operations_rapport", { param, tiersId: tiers_id });
export const rapportPatrimoine = (param) => appeler("rapport_patrimoine", { param });
export const rapportPrevision = (param) => appeler("rapport_prevision", { param });
export const pretCompte = (compte_id, param = null) => appeler("pret_compte", { compteId: compte_id, param });
export const definirPret = (compte_id, param) => appeler("definir_pret", { compteId: compte_id, param });
// Assistant (onglet « Questions ») : discussions enregistrées dans le fichier ouvert, actions
// proposées ou appliquées selon le mode choisi dans les Paramètres.
/** Pose une question, avec éventuellement un ticket (photo) ou un PDF joint. Un PDF est lu ici,
 *  sur le PC (pdf.js) : son texte part avec la question, et l'image de ses pages scannées, que
 *  l'IA recopie. */
export async function poserQuestion(discussion_id, question, ticket = null) {
  let pdf = null;
  if (estPdf(ticket)) {
    try {
      pdf = await extrairePdf(await contenuPdf(ticket));
    } catch (e) {
      throw new ErreurPointo(e?.name ? messagePdf(e) : messageErreur(e));
    }
  }
  return appeler("poser_question", { discussionId: discussion_id, question, ticket, pdf });
}
/** Une autre réponse à la dernière question (remplace l'ancienne). */
export const regenererReponse = (discussion_id) => appeler("regenerer_reponse", { discussionId: discussion_id });
/** « Modifier » un message envoyé : la question n° `index` est remplacée, la suite retirée et l'IA répond à nouveau. */
export const modifierQuestion = (discussion_id, index, question) =>
  appeler("modifier_question", { discussionId: discussion_id, index, question });
/** Bouton « Stop » : interrompt la question en cours. */
export const arreterQuestion = () => appeler("arreter_question");
export const listerDiscussions = () => appeler("lister_discussions");
/** Photo jointe à la discussion, en octets bruts (pleine définition), pour le PDF partagé. */
export const photoDiscussion = (chemin) => appeler("photo_discussion", { chemin });
export const ouvrirPdfDiscussion = (chemin) => appeler("ouvrir_pdf_discussion", { chemin });
/** Écrit le PDF d'une discussion (octets passés tels quels, chemin dans un en-tête). Dans
 *  l'aperçu navigateur, le PDF est téléchargé. */
export async function enregistrerPdfDiscussion(chemin, octets) {
  if (!dansTauri) {
    const lien = document.createElement("a");
    lien.href = URL.createObjectURL(new Blob([octets], { type: "application/pdf" }));
    lien.download = chemin;
    lien.click();
    setTimeout(() => URL.revokeObjectURL(lien.href), 10_000);
    return;
  }
  try {
    await window.__TAURI__.core.invoke("enregistrer_pdf_discussion", octets, { headers: { "x-chemin": encodeURIComponent(chemin) } });
  } catch (e) {
    throw new ErreurPointo(messageErreur(e));
  }
}
export const ouvrirDiscussion = (id) => appeler("ouvrir_discussion", { id });
export const renommerDiscussion = (id, titre) => appeler("renommer_discussion", { id, titre });
/** Titre court proposé par l'IA après la première réponse (null : titre inchangé). */
export const titrerDiscussion = (id) => appeler("titrer_discussion", { id });
export const supprimerDiscussion = (id) => appeler("supprimer_discussion", { id });
export const deciderAction = (discussion_id, numero, appliquer) =>
  appeler("decider_action", { discussionId: discussion_id, numero, appliquer });
export const annulerActionAssistant = (discussion_id, numero) =>
  appeler("annuler_action_assistant", { discussionId: discussion_id, numero });
export const modeAssistant = () => appeler("mode_assistant");
export const enregistrerModeAssistant = (mode) => appeler("enregistrer_mode_assistant", { mode });
export const placementsCompte = (compte_id) => appeler("placements_compte", { compteId: compte_id });
export const ajouterMouvement = (compte_id, mouvement) => appeler("ajouter_mouvement", { compteId: compte_id, mouvement });
export const supprimerMouvement = (id) => appeler("supprimer_mouvement", { id });
export const definirCours = (titre_id, date, prix) => appeler("definir_cours", { titreId: titre_id, date, prix });
export const inscrireEcheancesPret = (compte_id) => appeler("inscrire_echeances_pret", { compteId: compte_id });
export const ignorerEcheancesPret = (compte_id) => appeler("ignorer_echeances_pret", { compteId: compte_id });
export const rapportsFavoris = () => appeler("rapports_favoris");
export const enregistrerRapportsFavoris = (favoris) => appeler("enregistrer_rapports_favoris", { favoris });
export const listeTiers = () => appeler("liste_tiers");
export const renommerTiers = (id, nom) => appeler("renommer_tiers", { id, nom });
export const fusionnerTiers = (source, cible) => appeler("fusionner_tiers", { source, cible });
export const supprimerTiers = (id) => appeler("supprimer_tiers", { id });
export const definirCategorieTiers = (id, categorie_id) => appeler("definir_categorie_tiers", { id, categorieId: categorie_id });
export const creerBeneficiaire = (nom) => appeler("creer_beneficiaire", { nom });
export const definirBeneficiaire = (id, beneficiaire) => appeler("definir_beneficiaire", { id, beneficiaire });
export const ficheCategorie = (id) => appeler("fiche_categorie", { id });
export const ficheTiers = (id) => appeler("fiche_tiers", { id });

// --- Fenêtre (boutons Réduire / Agrandir / Fermer de la barre bleue) -------------------------
// La fenêtre n'a pas de barre de titre Windows (tauri.conf.json, decorations: false). Dans
// l'aperçu navigateur, ces fonctions ne font rien.
const fenetreTauri = () => (dansTauri ? window.__TAURI__?.window?.getCurrentWindow?.() : null);
export const reduireFenetre = () => fenetreTauri()?.minimize().catch(() => {});
export const basculerAgrandissement = () => fenetreTauri()?.toggleMaximize().catch(() => {});
export const fermerFenetre = () => fenetreTauri()?.close().catch(() => {});
/** Agrandit (`true`) ou restaure (`false`) la fenêtre. */
export const agrandirFenetre = (oui) => fenetreTauri()?.[oui ? "maximize" : "unmaximize"]().catch(() => {});
/** Vrai si la fenêtre est agrandie (toujours faux dans l'aperçu navigateur). */
export const fenetreAgrandie = async () => !!(await fenetreTauri()?.isMaximized().catch(() => false));
/** Appelle `rappel(agrandie, active)` maintenant puis à chaque changement ; renvoie la fonction qui arrête. */
export async function suivreFenetre(rappel) {
  const f = fenetreTauri();
  if (!f) return () => {};
  let agrandie = false;
  let active = true;
  const lire = async () => {
    agrandie = await f.isMaximized().catch(() => agrandie);
    rappel(agrandie, active);
  };
  await lire();
  const arrets = await Promise.all([
    f.onResized(lire),
    f.onFocusChanged(({ payload }) => { active = payload; rappel(agrandie, active); }),
  ]);
  return () => arrets.forEach((a) => a());
}
/** Menu de la fenêtre (Restaurer, Réduire, Agrandir, Fermer) à la position du pointeur. */
export const menuFenetre = (x, y, libelles) =>
  dansTauri ? appeler("menu_fenetre", { x, y, libelles }).catch(() => {}) : Promise.resolve();

// État de l'assistant (onglet « Questions »), gardé hors de l'écran : on peut changer d'onglet
// pendant que l'IA travaille. La réponse continue d'arriver, la discussion et le brouillon sont
// conservés, et la barre latérale montre un indicateur (travail en cours, puis réponse non lue).
import {
  poserQuestion, regenererReponse, modifierQuestion, arreterQuestion, listerDiscussions, ouvrirDiscussion,
  renommerDiscussion, supprimerDiscussion, deciderAction, annulerActionAssistant, modeAssistant,
  enregistrerModeAssistant, prendrePhotoTelephone, titrerDiscussion,
} from "./api.js";
import { questionParDefaut } from "./assistant.js";
export { etatModification } from "./assistant.js";

export const ARRETEE = "Réponse arrêtée.";

export const chat = $state({
  /** Fichier de comptes auquel appartiennent ces discussions. */
  fichier: null,
  discussions: [],
  /** Discussion affichée ({ id, titre, messages }), ou null pour une nouvelle. */
  courante: null,
  /** Question en cours : { discussionId, question, ticket, debut, regeneration, modification }
   *  (`modification` : numéro du message envoyé que l'on modifie, `piece` : sa pièce jointe). */
  envoi: null,
  /** Message envoyé en cours de modification : { discussionId, index, texte }, ou null. */
  edition: null,
  /** Brouillon de la zone de saisie et photo de ticket jointe. */
  brouillon: "",
  ticket: null,
  /** Autres photos reçues du téléphone : chacune sera jointe au message suivant. */
  suivants: [],
  /** Dernier échec : { texte, discussionId, question, ticket, regeneration }. */
  erreur: null,
  mode: "manuel",
  /** Une réponse est arrivée pendant que l'onglet était fermé (pastille dans la barre latérale). */
  nonLue: false,
  /** Discussions avec une réponse pas encore vue. */
  nonLues: [],
  /** L'onglet « Questions » est affiché. */
  visible: false,
  actionEnCours: null,
});

let rappels = { onmodifie: () => {} };
/** App.svelte branche ici le rafraîchissement des écrans après une modification par l'IA. */
export function brancherAssistant(r) {
  rappels = { ...rappels, ...r };
}

const texte = (e) => String(e?.message ?? e);
const idCourant = () => chat.courante?.id ?? null;

/** Change de fichier de comptes : on repart d'une liste vide (sauf si une réponse est en cours). */
export function changerFichier(cle) {
  if (chat.fichier === cle) return;
  chat.fichier = cle;
  chat.discussions = [];
  chat.courante = null;
  chat.erreur = null;
  chat.edition = null;
  chat.nonLues = [];
  chat.nonLue = false;
}

export async function charger() {
  try {
    chat.mode = await modeAssistant();
  } catch {
    // Réglage illisible : « à confirmer » par défaut.
  }
  await rafraichirListe();
}

export async function rafraichirListe() {
  try {
    chat.discussions = await listerDiscussions();
  } catch (e) {
    chat.erreur = { texte: texte(e) };
  }
}

export function nouvelle() {
  chat.courante = null;
  chat.erreur = null;
  chat.edition = null;
}

export async function ouvrir(id) {
  chat.erreur = null;
  if (chat.edition?.discussionId !== id) chat.edition = null;
  chat.nonLues = chat.nonLues.filter((n) => n !== id);
  try {
    chat.courante = await ouvrirDiscussion(id);
  } catch (e) {
    chat.erreur = { texte: texte(e) };
  }
}

function apresReponse(v) {
  if (v.modifie || v.brouillon_ajoute) rappels.onmodifie();
}

/** Titre automatique (sans bloquer : en cas d'échec, le titre tiré de la question reste). */
export async function titrerEnFond(id, titrer = titrerDiscussion) {
  let titre = null;
  try {
    titre = await titrer(id);
  } catch {
    return null;
  }
  if (!titre) return null;
  if (chat.courante?.id === id) chat.courante.titre = titre;
  chat.discussions = chat.discussions.map((d) => (d.id === id ? { ...d, titre } : d));
  return titre;
}

/** La question en cours concerne-t-elle la discussion affichée ? */
export const envoiIci = () => !!chat.envoi && chat.envoi.discussionId === idCourant();

async function lancer(envoi, appel) {
  chat.erreur = null;
  chat.envoi = { ...envoi, debut: Date.now() };
  try {
    const v = await appel();
    apresReponse(v);
    // Toujours sur cette discussion (ou sur « Nouvelle discussion ») : on l'affiche.
    if (idCourant() === envoi.discussionId) chat.courante = v;
    else if (!chat.nonLues.includes(v.id)) chat.nonLues = [...chat.nonLues, v.id];
    if (!chat.visible) chat.nonLue = true;
    await rafraichirListe();
    // Première réponse d'une nouvelle discussion : l'IA lui donne un titre court, en fond.
    if (envoi.discussionId == null && !envoi.regeneration) titrerEnFond(v.id);
    return true;
  } catch (e) {
    const t = texte(e);
    if (idCourant() === envoi.discussionId) {
      chat.erreur = t === ARRETEE ? null : { texte: t, ...envoi };
      // Message modifié, arrêté ou en échec : la discussion n'a pas changé, et le texte modifié
      // revient dans sa bulle, encore en modification, pour le corriger ou l'abandonner.
      if (envoi.modification != null) {
        chat.edition = { discussionId: envoi.discussionId, index: envoi.modification, texte: envoi.question };
      } else if (!envoi.regeneration && !chat.brouillon.trim()) {
        // Question arrêtée ou en échec : elle revient dans la zone de saisie, pour la corriger.
        chat.brouillon = envoi.question;
        chat.ticket ??= envoi.ticket;
      }
    }
    return false;
  } finally {
    chat.envoi = null;
  }
}

export async function envoyer(q = chat.brouillon, ticket = chat.ticket) {
  const question = q.trim();
  if ((!question && !ticket) || chat.envoi) return;
  const discussionId = idCourant();
  if (q === chat.brouillon) chat.brouillon = "";
  if (ticket === chat.ticket) retirerTicket();
  await lancer(
    { discussionId, question: question || questionParDefaut(ticket), ticket, saisie: question },
    () => poserQuestion(discussionId, question, ticket),
  );
}

/** Retire le ticket joint ; la photo suivante reçue du téléphone prend sa place. */
export function retirerTicket() {
  chat.ticket = chat.suivants[0] ?? null;
  chat.suivants = chat.suivants.slice(1);
}

/** Photo arrivée du téléphone pendant que la discussion l'attendait : elle quitte la file du
 *  registre et se joint au message en cours (ou au suivant, si un ticket est déjà joint). */
export async function joindreDuTelephone(chemin) {
  const pris = await prendrePhotoTelephone(chemin);
  if (pris === chat.ticket || chat.suivants.includes(pris)) return;
  if (chat.ticket) chat.suivants = [...chat.suivants, pris];
  else chat.ticket = pris;
}

/** Nouvelle réponse à la dernière question (remplace l'ancienne). */
export async function regenerer() {
  const c = chat.courante;
  if (!c || chat.envoi) return;
  const dernier = c.messages[c.messages.length - 1];
  await lancer(
    { discussionId: c.id, question: dernier.question, ticket: null, regeneration: true },
    () => regenererReponse(c.id),
  );
}

/** Ouvre la bulle du message n° `index` en modification. */
export function commencerModification(index) {
  const m = chat.courante?.messages[index];
  if (!m || chat.envoi) return;
  chat.erreur = null;
  chat.edition = { discussionId: chat.courante.id, index, texte: m.question };
}

export function abandonnerModification() {
  chat.edition = null;
}

/** Envoie le message modifié : il remplace l'ancien, les réponses qui suivaient sont retirées
 *  et l'IA répond à nouveau. */
export async function validerModification(texteModifie = chat.edition?.texte) {
  const c = chat.courante;
  const ed = chat.edition;
  if (!c || !ed || chat.envoi || ed.discussionId !== c.id) return;
  const m = c.messages[ed.index];
  const question = (texteModifie ?? "").trim();
  if (!m || (!question && !m.ticket)) return;
  // Rien de changé : on referme simplement la bulle.
  if (question === m.question.trim()) {
    chat.edition = null;
    return;
  }
  chat.edition = null;
  const piece = m.ticket ? { chemin: m.ticket.chemin || m.ticket.nom, nom: m.ticket.nom } : null;
  await lancer(
    { discussionId: c.id, question: question || m.question, ticket: null, piece, modification: ed.index, saisie: question },
    () => modifierQuestion(c.id, ed.index, question),
  );
}

/** Réessayer après un échec. */
export function reessayer() {
  const e = chat.erreur;
  if (!e?.question) return;
  chat.erreur = null;
  if (e.regeneration) return regenerer();
  if (e.modification != null) {
    chat.edition = { discussionId: e.discussionId, index: e.modification, texte: e.saisie ?? e.question };
    return validerModification();
  }
  if (chat.brouillon === e.saisie) chat.brouillon = "";
  if (chat.ticket === e.ticket) chat.ticket = null;
  return envoyer(e.saisie ?? e.question, e.ticket);
}

export async function arreter() {
  try {
    await arreterQuestion();
  } catch {
    // Déjà terminée.
  }
}

async function surAction(numero, appel) {
  chat.actionEnCours = numero;
  chat.erreur = null;
  try {
    const v = await appel();
    apresReponse(v);
    if (idCourant() === v.id) chat.courante = v;
  } catch (e) {
    chat.erreur = { texte: texte(e) };
  } finally {
    chat.actionEnCours = null;
  }
}

export const decider = (numero, appliquer) =>
  surAction(numero, () => deciderAction(chat.courante.id, numero, appliquer));
export const annulerAction = (numero) =>
  surAction(numero, () => annulerActionAssistant(chat.courante.id, numero));

export async function renommer(id, titre) {
  if (!titre.trim()) return;
  try {
    await renommerDiscussion(id, titre);
    if (chat.courante?.id === id) chat.courante.titre = titre.trim();
    await rafraichirListe();
  } catch (e) {
    chat.erreur = { texte: texte(e) };
  }
}

export async function supprimer(id) {
  try {
    await supprimerDiscussion(id);
    if (chat.courante?.id === id) nouvelle();
    await rafraichirListe();
  } catch (e) {
    chat.erreur = { texte: texte(e) };
  }
}

export async function changerMode(m) {
  const avant = chat.mode;
  chat.mode = m;
  try {
    await enregistrerModeAssistant(m);
  } catch (e) {
    chat.mode = avant;
    chat.erreur = { texte: texte(e) };
  }
}

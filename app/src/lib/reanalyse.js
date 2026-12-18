// « Réanalyser » une pièce jointe (photo de ticket ou facture PDF) depuis la fenêtre de
// modification d'une opération : ce que l'IA a relu, comparé à l'opération, champ par champ.

import { calculerMontant } from "./saisie.js";

const MOYENS = [
  [/carte|\bcb\b|visa|mastercard|sans contact/i, "carte"],
  [/esp[eè]ce|cash/i, "especes"],
  [/ch[eè]que/i, "cheque"],
  [/pr[eé]l[eè]vement/i, "prelevement"],
  [/virement/i, "virement"],
];

/** Moyen de paiement de Pointo d'après ce qui est imprimé (« CB », « Espèces »…), ou null. */
export function moyenLu(texte) {
  if (!texte) return null;
  return MOYENS.find(([re]) => re.test(texte))?.[1] ?? null;
}

const enTexte = (centimes) => (Math.abs(centimes) / 100).toFixed(2).replace(".", ",");
// Même lecture que le formulaire du registre : « 1 234,56 € », « −12 », vide → null.
const centimesDe = (t) => calculerMontant(t);
const dateFr = (iso) => (/^\d{4}-\d{2}-\d{2}$/.test(iso ?? "") ? iso.split("-").reverse().join("/") : iso);
const LIBELLES_MOYENS = { carte: "Carte", especes: "Espèces", cheque: "Chèque", prelevement: "Prélèvement", virement: "Virement", tip: "TIP" };

/**
 * Différences entre l'opération et la lecture de la pièce : [{ champ, libelle, avant, apres, valeur }].
 * Le montant garde le sens de l'opération (une dépense reste une dépense). Un champ illisible
 * ou identique n'est pas proposé.
 */
export function differences(op, lecture) {
  const liste = [];
  if (lecture.date && lecture.date !== op.date) {
    liste.push({ champ: "date", libelle: "Date", avant: dateFr(op.date), apres: dateFr(lecture.date), valeur: lecture.date });
  }
  const tiers = lecture.commercant?.trim();
  if (tiers && tiers.toLowerCase() !== String(op.tiers ?? "").trim().toLowerCase()) {
    liste.push({ champ: "tiers", libelle: "Tiers", avant: op.tiers || "(vide)", apres: tiers, valeur: tiers });
  }
  const total = lecture.total_centimes;
  if (Number.isInteger(total) && total > 0) {
    const actuel = centimesDe(op.montant);
    const credit = actuel !== null && actuel > 0;
    const valeur = credit ? total : -total;
    if (actuel !== valeur) {
      liste.push({
        champ: "montant", libelle: "Montant", avant: actuel === null ? "(vide)" : enTexte(actuel),
        apres: enTexte(total), valeur: `${credit ? "" : "-"}${enTexte(total)}`,
      });
    }
  }
  const moyen = moyenLu(lecture.moyen_paiement);
  if (moyen && moyen !== op.moyen_paiement) {
    liste.push({ champ: "moyen_paiement", libelle: "Moyen de paiement", avant: LIBELLES_MOYENS[op.moyen_paiement] ?? "(aucun)", apres: LIBELLES_MOYENS[moyen], valeur: moyen });
  }
  return liste;
}

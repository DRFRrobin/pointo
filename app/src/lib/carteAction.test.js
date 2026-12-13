import { test } from "node:test";
import assert from "node:assert/strict";
import { sens, genre, symbole, montantAffiche, frequence, fin, champs, sousTitre, boutonAppliquer } from "./carteAction.js";

const depense = { genre: "operation", centimes: -4520, montant: "-45,20 €", date: "2026-11-28", titre: "Carrefour", compte: "Courant", categorie: "Alimentation : Courses", moyen_paiement: "carte", memo: "semaine" };
const salaire = { genre: "operation", centimes: 245000, montant: "2 450,00 €", date: "2026-12-05", titre: "Exemple", compte: "Courant" };
const virement = { genre: "virement", centimes: 10000, montant: "100,00 €", date: "2026-12-10", compte: "Courant", destination: "Livret" };
const echeance = { genre: "echeance", centimes: -1399, montant: "-13,99 €", date: "2026-12-12", titre: "Netflix", compte: "Courant", frequence: { periode: "mois", intervalle: 1 }, mode: "rappel" };

test("couleur et symbole selon le sens", () => {
  assert.equal(sens(depense), "negatif");
  assert.equal(sens(salaire), "positif");
  assert.equal(sens(virement), "neutre");
  assert.deepEqual([depense, salaire, virement, echeance].map(symbole), ["−", "+", "⇄", "↻"]);
  assert.equal(montantAffiche(depense), "−45,20 €");
  assert.equal(montantAffiche(salaire), "+2 450,00 €");
  assert.equal(montantAffiche(virement), "100,00 €");
});

test("titres, cases et bouton", () => {
  assert.equal(genre(depense), "Nouvelle dépense");
  assert.equal(genre(salaire), "Nouvelle entrée d'argent");
  assert.equal(genre({ ...echeance, destination: "Livret" }), "Nouveau virement récurrent");
  assert.equal(sousTitre(depense), "Dépense · 28/11/2026");
  assert.deepEqual(champs(depense).map((c) => c[0]), ["Compte", "Catégorie", "Paiement", "Mémo"]);
  const cheque = { ...depense, moyen_paiement: "cheque", numero: "8123456" };
  assert.deepEqual(champs(cheque).find((c) => c[0] === "N° de chèque"), ["N° de chèque", "8123456", true]);
  assert.equal(champs(cheque).find((c) => c[0] === "Paiement")[1], "Chèque");
  assert.equal(champs(depense)[2][1], "Carte");
  assert.deepEqual(champs(virement), []);
  assert.deepEqual(champs(echeance).map((c) => c[0]), ["Compte", "Fréquence", "Fin", "Inscription"]);
  assert.equal(boutonAppliquer(echeance), "Créer l'échéance");
  assert.equal(boutonAppliquer(undefined), "Appliquer");
});

test("fréquence et fin d'une échéance", () => {
  assert.equal(frequence({ periode: "mois", intervalle: 1 }), "Tous les mois");
  assert.equal(frequence({ periode: "mois", intervalle: 12 }), "Tous les ans");
  assert.equal(frequence({ periode: "semaines", intervalle: 2 }), "Toutes les 2 semaines");
  assert.equal(fin(echeance), "Sans fin");
  assert.equal(fin({ occurrences: 4 }), "4 fois");
  assert.equal(fin({ fin: "2027-12-31" }), "Jusqu'au 31/12/2027");
});

// Protocole par morceaux : envoi complet, reprise après coupure, morceaux en double ou
// inattendus, messages piégés. Expedition (téléphone) parle à Receptions (Pointo).
import { test } from "node:test";
import assert from "node:assert/strict";
import { Receptions, lireDuTelephone, lireDePointo, nombreMorceaux, MORCEAU, FENETRE, ACCUSE_TOUS_LES, TAILLE_MAX, RECEPTIONS_MAX } from "./protocole.js";
import { Expedition } from "./envoi.js";

const ID = "0123456789abcdef0123456789abcdef";
const photo = (n) => Uint8Array.from({ length: n }, (_, i) => (i * 31 + 7) & 255);

/** Pointo simulé : ce que fait app/src/lib/telephone.svelte.js avec les messages. */
function pointo(receptions, versTelephone, rangees) {
  return (brut) => {
    const m = lireDuTelephone(brut);
    if (!m) return;
    if (m.t === "debut") versTelephone({ t: "pret", id: m.id, recus: receptions.debut(m) });
    else if (m.t === "morceau") {
      const r = receptions.ajouter(m);
      if (!r) versTelephone({ t: "pret", id: m.id, recus: 0 });
      else if (r.octets) {
        rangees.push(r.octets);
        versTelephone({ t: "ok", id: m.id });
      } else if (r.hors_ordre) versTelephone({ t: "pret", id: m.id, recus: r.recus });
      else if (r.recus % ACCUSE_TOUS_LES === 0) versTelephone({ t: "recu", id: m.id, recus: r.recus });
    }
  };
}

/** Liaison simulée, message par message ; `coupure(n)` la casse après n messages du téléphone. */
function liaison(expedition, cote, { coupureApres = Infinity } = {}) {
  const file = [];
  let envoyes = 0;
  let coupee = false;
  let issue = null;
  expedition.envoyer = (m) => {
    if (coupee) return;
    if (++envoyes > coupureApres) {
      coupee = true;
      return;
    }
    file.push(["pc", structuredClone(m)]);
  };
  const versTelephone = (m) => !coupee && file.push(["tel", m]);
  const recevoirPc = cote(versTelephone);
  expedition.demarrer();
  while (file.length && !issue) {
    const [ou, m] = file.shift();
    if (ou === "pc") recevoirPc(m);
    else issue = expedition.recevoir(lireDePointo(m));
  }
  return issue ?? "coupure";
}

test("photo envoyée en entier, morceaux en fenêtre glissante", () => {
  const donnees = photo(MORCEAU * 100 + 123);
  const r = new Receptions();
  const rangees = [];
  const e = new Expedition(ID, donnees, null);
  let enVol = 0;
  const issue = liaison(e, (v) => {
    const p = pointo(r, v, rangees);
    return (m) => {
      enVol = Math.max(enVol, e.envoyes - e.acquittes);
      p(m);
    };
  });
  assert.equal(issue, "ok");
  assert.deepEqual(rangees[0], donnees);
  assert.ok(enVol <= FENETRE);
  assert.equal(e.total, 101);
});

test("reprise après coupure, là où Pointo s'était arrêté", () => {
  const donnees = photo(MORCEAU * 50 + 9);
  const r = new Receptions();
  const rangees = [];
  // Première liaison coupée après 20 messages : Pointo a reçu une partie des morceaux.
  const e1 = new Expedition(ID, donnees, null);
  assert.equal(liaison(e1, (v) => pointo(r, v, rangees), { coupureApres: 20 }), "coupure");
  assert.equal(rangees.length, 0);
  const dejaRecus = r.enCours.get(ID).recus;
  assert.ok(dejaRecus > 0 && dejaRecus < 51);
  // Nouvelle liaison : le téléphone recommence, Pointo répond « pret » au bon endroit.
  const e2 = new Expedition(ID, donnees, null);
  let premierMorceau = null;
  const issue = liaison(e2, (v) => {
    const p = pointo(r, v, rangees);
    return (m) => {
      if (m.t === "morceau" && premierMorceau === null) premierMorceau = m.i;
      p(m);
    };
  });
  assert.equal(issue, "ok");
  assert.equal(premierMorceau, dejaRecus);
  assert.deepEqual(rangees[0], donnees);
});

test("Pointo redémarré : la photo inconnue repart de zéro", () => {
  const donnees = photo(MORCEAU * 3);
  const rangees = [];
  const e = new Expedition(ID, donnees, null);
  // Le téléphone croit en être au morceau 2, mais Pointo ne connaît pas la photo.
  const r = new Receptions();
  e.pret = true;
  e.envoyes = e.acquittes = 2;
  assert.equal(r.ajouter({ id: ID, i: 2, data: donnees.subarray(2 * MORCEAU) }), null);
  assert.equal(liaison(e, (v) => pointo(r, v, rangees)), "ok");
  assert.deepEqual(rangees[0], donnees);
});

test("morceaux en double, hors d'ordre ou de mauvaise taille", () => {
  const donnees = photo(MORCEAU * 2 + 5);
  const r = new Receptions();
  assert.equal(r.debut({ id: ID, taille: donnees.length, total: 3 }), 0);
  assert.deepEqual(r.ajouter({ id: ID, i: 1, data: donnees.subarray(MORCEAU, 2 * MORCEAU) }), { recus: 0, hors_ordre: true });
  assert.deepEqual(r.ajouter({ id: ID, i: 0, data: donnees.subarray(0, MORCEAU) }), { recus: 1 });
  assert.deepEqual(r.ajouter({ id: ID, i: 0, data: donnees.subarray(0, MORCEAU) }), { recus: 1, hors_ordre: true });
  assert.deepEqual(r.ajouter({ id: ID, i: 1, data: donnees.subarray(0, 10) }), { recus: 1, hors_ordre: true });
  assert.deepEqual(r.ajouter({ id: ID, i: 1, data: donnees.subarray(MORCEAU, 2 * MORCEAU) }), { recus: 2 });
  const fin = r.ajouter({ id: ID, i: 2, data: donnees.subarray(2 * MORCEAU) });
  assert.deepEqual(fin.octets, donnees);
  assert.equal(r.enCours.size, 0);
  // Reprise annoncée avec une autre taille : on repart de zéro.
  r.debut({ id: ID, taille: 10, total: 1 });
  assert.equal(r.debut({ id: ID, taille: 20, total: 1 }), 0);
});

test("réceptions abandonnées oubliées (place et durée)", () => {
  let t = 0;
  const r = new Receptions(() => t);
  for (let i = 0; i < RECEPTIONS_MAX + 2; i++) r.debut({ id: `${ID.slice(0, 30)}${String(i).padStart(2, "0")}`, taille: 10, total: 1 });
  assert.equal(r.enCours.size, RECEPTIONS_MAX);
  t = 4_000_000;
  r.nettoyer();
  assert.equal(r.enCours.size, 0);
});

test("messages piégés écartés", () => {
  assert.equal(lireDuTelephone({ t: "debut", id: ID, taille: TAILLE_MAX + 1, total: nombreMorceaux(TAILLE_MAX + 1) }), null);
  assert.equal(lireDuTelephone({ t: "debut", id: ID, taille: 100, total: 7 }), null);
  assert.equal(lireDuTelephone({ t: "debut", id: "../x", taille: 100, total: 1 }), null);
  assert.equal(lireDuTelephone({ t: "morceau", id: ID, i: 0, data: new Uint8Array(MORCEAU + 1) }), null);
  assert.equal(lireDuTelephone({ t: "morceau", id: ID, i: 0, data: "texte" }), null);
  assert.equal(lireDuTelephone({ t: "morceau", id: ID, i: -1, data: new Uint8Array(1) }), null);
  assert.equal(lireDuTelephone("ping"), null);
  assert.deepEqual(lireDuTelephone({ t: "ping", x: 1 }), { t: "ping" });
  assert.equal(lireDePointo({ t: "ok", id: "<script>" }), null);
  assert.equal(lireDePointo({ t: "refus", id: ID, raison: "x".repeat(500) }).raison.length, 200);
  assert.deepEqual(lireDePointo({ t: "bienvenue", restant_s: 10, restantes: 3 }), { t: "bienvenue", restant_s: 10, restantes: 3 });
  assert.equal(lireDePointo({ t: "bienvenue", restant_s: "10", restantes: 3 }), null);
});

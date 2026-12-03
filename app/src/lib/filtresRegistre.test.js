import { test } from "node:test";
import assert from "node:assert/strict";
import { FILTRE_VIDE, cleCompte, lireFiltres, ecrireFiltres, estPersonnalisee, filtreDeVue, prevuesFiltrees } from "./filtresRegistre.js";

function memoire() {
  const m = new Map();
  return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => m.set(k, String(v)), m };
}
const AUJ = "2026-12-02";

test("sans mémoire : vue par défaut, plus récentes en haut", () => {
  const v = lireFiltres(memoire(), cleCompte("a.pointo", 1), AUJ);
  assert.deepEqual(v, { vue: "toutes", filtre: { ...FILTRE_VIDE }, tri: "date", decroissant: true });
});

test("plus anciennes en haut : choix mémorisé", () => {
  const s = memoire();
  ecrireFiltres(s, "k", { vue: "toutes", filtre: { ...FILTRE_VIDE }, tri: "date", decroissant: false });
  assert.equal(lireFiltres(s, "k", AUJ).decroissant, false);
  ecrireFiltres(s, "k", { vue: "toutes", filtre: { ...FILTRE_VIDE }, tri: "date", decroissant: true });
  assert.equal(s.m.get("pointo.registre.filtres"), "{}");
});

test("filtres mémorisés par compte et par fichier, recherche non gardée", () => {
  const s = memoire();
  const f = { ...FILTRE_VIDE, texte: "boulangerie", montant_min: "10", categorie_id: 4, etat: "pointe" };
  ecrireFiltres(s, cleCompte("a.pointo", 1), { vue: null, filtre: f, tri: "montant", decroissant: true });
  const v = lireFiltres(s, cleCompte("a.pointo", 1), AUJ);
  assert.equal(v.vue, null);
  assert.equal(v.filtre.texte, "");
  assert.equal(v.filtre.montant_min, "10");
  assert.equal(v.filtre.categorie_id, 4);
  assert.equal(v.filtre.etat, "pointe");
  assert.equal(v.tri, "montant");
  assert.equal(v.decroissant, true);
  // Un autre compte, ou le même numéro dans un autre fichier, n'en hérite pas.
  assert.equal(lireFiltres(s, cleCompte("a.pointo", 2), AUJ).tri, "date");
  assert.equal(lireFiltres(s, cleCompte("b.pointo", 1), AUJ).tri, "date");
});

test("vues relatives recalculées à la date du jour", () => {
  const s = memoire();
  ecrireFiltres(s, "k", { vue: "mois", filtre: { ...FILTRE_VIDE, du: "2026-01-01" }, tri: "date", decroissant: false });
  assert.equal(lireFiltres(s, "k", AUJ).filtre.du, "2026-12-01");
  ecrireFiltres(s, "k", { vue: "60j", filtre: { ...FILTRE_VIDE }, tri: "date", decroissant: false });
  assert.equal(lireFiltres(s, "k", AUJ).filtre.du, "2026-10-03");
  ecrireFiltres(s, "k", { vue: "non_pointees", filtre: { ...FILTRE_VIDE }, tri: "date", decroissant: false });
  assert.equal(lireFiltres(s, "k", AUJ).filtre.etat, "non_pointe");
});

test("revenir à la vue par défaut efface l'entrée ; données abîmées ignorées", () => {
  const s = memoire();
  ecrireFiltres(s, "k", { vue: "mois", filtre: { ...FILTRE_VIDE }, tri: "tiers", decroissant: false });
  ecrireFiltres(s, "k", { vue: "toutes", filtre: { ...FILTRE_VIDE, texte: "x" }, tri: "date", decroissant: true });
  assert.equal(s.m.get("pointo.registre.filtres"), "{}");
  s.setItem("pointo.registre.filtres", '{"k":{"vue":"bizarre","tri":"drop table","filtre":{"etat":"x","categorie_id":"3"}}}');
  assert.deepEqual(lireFiltres(s, "k", AUJ), { vue: "toutes", filtre: { ...FILTRE_VIDE }, tri: "date", decroissant: true });
  s.setItem("pointo.registre.filtres", "pas du json");
  assert.equal(lireFiltres(s, "k", AUJ).vue, "toutes");
  assert.equal(lireFiltres(null, "k", AUJ).vue, "toutes");
});

test("vue personnalisée détectée (la recherche seule ne compte pas)", () => {
  const base = { vue: "toutes", filtre: { ...FILTRE_VIDE }, tri: "date", decroissant: true };
  assert.equal(estPersonnalisee(base), false);
  assert.equal(estPersonnalisee({ ...base, filtre: { ...FILTRE_VIDE, texte: "x" } }), false);
  assert.equal(estPersonnalisee({ ...base, decroissant: false }), true);
  assert.equal(estPersonnalisee({ ...base, vue: "mois" }), true);
});

test("échéances à venir gardées avec « Ce mois-ci », « 60 derniers jours », « Non pointées »", () => {
  const lignes = [
    { echeance_id: 1, date: "2026-11-28", libelle: "Loyer", categorie: "Logement", en_retard: true },
    { echeance_id: 2, date: "2026-12-14", libelle: "Apple Inc", categorie: "Loisirs : Abonnements" },
    { echeance_id: 3, date: "2027-01-05", libelle: "Téléphone", categorie: "Télécom" },
  ];
  for (const vue of ["toutes", "mois", "60j", "non_pointees"]) {
    const filtre = { ...FILTRE_VIDE, ...filtreDeVue(vue, AUJ) };
    assert.deepEqual(prevuesFiltrees(lignes, filtre, AUJ).map((l) => l.echeance_id), [1, 2, 3], vue);
  }
  // Recherche : libellé ou catégorie, sans tenir compte des accents ni de la casse.
  assert.deepEqual(prevuesFiltrees(lignes, { ...FILTRE_VIDE, texte: "apple" }, AUJ).map((l) => l.echeance_id), [2]);
  assert.deepEqual(prevuesFiltrees(lignes, { ...FILTRE_VIDE, texte: "telecom" }, AUJ).map((l) => l.echeance_id), [3]);
  // Avec « Ce mois-ci » et une recherche.
  const mois = { ...FILTRE_VIDE, ...filtreDeVue("mois", AUJ), texte: "loyer" };
  assert.deepEqual(prevuesFiltrees(lignes, mois, AUJ).map((l) => l.echeance_id), [1]);
  // Début dans le futur : les échéances d'avant sont écartées.
  assert.deepEqual(prevuesFiltrees(lignes, { ...FILTRE_VIDE, du: "2027-01-01" }, AUJ).map((l) => l.echeance_id), [3]);
});

test("échéances à venir masquées par les filtres qui ne peuvent pas les concerner", () => {
  const lignes = [{ echeance_id: 1, date: "2026-12-14", libelle: "Apple Inc", categorie: "" }];
  for (const f of [{ etat: "pointe" }, { etat: "rapproche" }, { au: "2026-12-31" }, { montant_min: "5" }, { montant_max: "5" }, { categorie_id: 3 }]) {
    assert.deepEqual(prevuesFiltrees(lignes, { ...FILTRE_VIDE, ...f }, AUJ), [], JSON.stringify(f));
  }
  assert.deepEqual(prevuesFiltrees(undefined, { ...FILTRE_VIDE }, AUJ), []);
});

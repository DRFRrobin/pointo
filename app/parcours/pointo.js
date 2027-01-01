// Pointo pour les parcours : l'interface de l'application, reliée au vrai moteur Rust
// (`moteur-parcours`) à la place de Tauri. Chaque parcours a son propre moteur, donc son propre
// fichier de comptes, en mémoire.
import { test as base, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

const binaire = fileURLToPath(new URL(`../web/target/debug/moteur-parcours${process.platform === "win32" ? ".exe" : ""}`, import.meta.url));
const DONNEES = new URL("../../crates/pointo-import/tests/donnees/", import.meta.url);

/** Chemin d'un relevé de test (anonymisé). */
export const releve = (nom) => fileURLToPath(new URL(nom, DONNEES));

function demarrerMoteur() {
  if (!existsSync(binaire)) throw new Error("Moteur absent : lancez « npm run moteur » dans app/parcours.");
  const processus = spawn(binaire, { stdio: ["pipe", "pipe", "inherit"] });
  const attentes = []; // le moteur répond dans l'ordre des demandes
  createInterface({ input: processus.stdout }).on("line", (l) => attentes.shift()?.ok(JSON.parse(l)));
  processus.on("exit", () => attentes.splice(0).forEach((a) => a.ko(new Error("Le moteur s'est arrêté."))));
  return {
    appeler: (commande, args) =>
      new Promise((ok, ko) => {
        attentes.push({ ok, ko });
        processus.stdin.write(`${JSON.stringify({ commande, args: args ?? {} })}\n`);
      }),
    arreter: () => processus.kill(),
  };
}

/** Le minimum de Tauri dont l'interface a besoin, posé avant son chargement. */
function poserTauri() {
  localStorage.setItem("pointo.visite", "vue");
  const sansEffet = async () => () => {};
  window.__TAURI_INTERNALS__ = {};
  window.__TAURI__ = {
    core: {
      async invoke(commande, args) {
        const r = await window.__moteur(commande, args);
        if ("erreur" in r) throw r.erreur;
        return r.ok;
      },
    },
    event: { listen: sansEffet },
    dialog: { open: () => window.__fichierChoisi(), save: () => window.__fichierChoisi() },
  };
}

export const test = base.extend({
  pointo: async ({ page }, use) => {
    const moteur = demarrerMoteur();
    let fichierChoisi = null;
    const erreurs = [];
    page.on("pageerror", (e) => erreurs.push(String(e)));
    await page.exposeFunction("__moteur", moteur.appeler);
    await page.exposeFunction("__fichierChoisi", () => fichierChoisi);
    await page.addInitScript(poserTauri);

    const principale = page.getByRole("navigation", { name: "Navigation principale" });
    await use({
      /** Fichier que rendra la prochaine boîte « Ouvrir » ou « Enregistrer sous » de Windows. */
      choisira: (chemin) => (fichierChoisi = chemin),
      /** Ouvre Pointo sur un fichier neuf qui contient ces comptes : [nom, solde d'ouverture]. */
      async ouvrir(...comptes) {
        const r = await moteur.appeler("nouveau_fichier_guide", {
          fichier: {
            chemin: "Essai.pointo",
            devise: "EUR",
            comptes: comptes.map(([nom, solde_ouverture]) => ({ nom, type_compte: "compte_courant", solde_ouverture, date_ouverture: "2025-01-01" })),
          },
        });
        expect(r).not.toHaveProperty("erreur");
        await page.goto("/");
      },
      aller: (ecran) => principale.getByRole("button", { name: ecran }).click(),
      /** Ligne du registre qui contient ce texte. */
      ligne: (texte) => page.locator("table.registre tbody:not(.mesure) tr").filter({ hasText: texte }),
      solde: page.locator(".soldes div").filter({ hasText: "Solde actuel" }).locator("dd"),
      formulaire: page.locator("section.formulaire"),
      /** Saisit une opération au clavier dans le formulaire du registre. */
      async saisir({ onglet = "Dépense", date, tiers, montant }) {
        const f = page.locator("section.formulaire");
        await f.getByRole("tab", { name: onglet }).click();
        await f.getByLabel("Date").fill(date);
        if (tiers) await f.getByLabel(onglet === "Recette" ? "Reçu de" : "Payé à").fill(tiers);
        await f.getByLabel("Montant").fill(montant);
        await f.getByLabel("Montant").press("Enter");
      },
    });
    moteur.arreter();
    expect(erreurs, "erreurs JavaScript pendant le parcours").toEqual([]);
  },
});

export { expect };

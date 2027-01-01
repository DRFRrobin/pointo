import { test, expect, releve } from "./pointo.js";

async function choisirReleve(page, pointo, nom) {
  await pointo.aller("Importer un relevé");
  pointo.choisira(releve(nom));
  await page.getByRole("button", { name: "Choisir un fichier…" }).click();
}

test("importer un relevé OFX, puis le même : aucun doublon", async ({ page, pointo }) => {
  await pointo.ouvrir(["Courant", "187,75"]);
  await choisirReleve(page, pointo, "cm_compte.ofx");
  await expect(page.getByText("5 à créer, 0 à fusionner, 0 ignorée")).toBeVisible();
  await page.getByRole("button", { name: "Valider l'import" }).click();
  await expect(page.getByText("Import terminé.")).toBeVisible();

  await pointo.aller("Courant");
  await expect(pointo.ligne("INTERETS 2024 LIVRET BLEU")).toContainText("12,34");
  await expect(pointo.solde).toHaveText("4 700,09 €");

  await choisirReleve(page, pointo, "cm_compte.ofx");
  await expect(page.getByRole("alert")).toContainText("déjà été importé");
  await expect(page.getByText("0 à créer, 0 à fusionner, 5 ignorées")).toBeVisible();
});

test("une opération déjà saisie est fusionnée avec la ligne du relevé", async ({ page, pointo }) => {
  await pointo.ouvrir(["Courant", "187,75"]);
  await pointo.aller("Courant");
  await pointo.saisir({ onglet: "Recette", date: "13/03/2025", tiers: "M Dupont Jean", montant: "850" });
  await expect(pointo.solde).toHaveText("1 037,75 €");

  await choisirReleve(page, pointo, "cm_compte.ofx");
  await expect(page.getByText("4 à créer, 1 à fusionner, 0 ignorée")).toBeVisible();
  await page.getByRole("button", { name: "Valider l'import" }).click();
  await expect(page.getByText("Import terminé.")).toBeVisible();
  await pointo.aller("Courant");
  await expect(pointo.solde).toHaveText("4 700,09 €");
});

test("un import entier s'annule d'un coup", async ({ page, pointo }) => {
  await pointo.ouvrir(["Courant", "187,75"]);
  await choisirReleve(page, pointo, "cm_compte.ofx");
  await page.getByRole("button", { name: "Valider l'import" }).click();
  await page.getByRole("button", { name: "Annuler cet import" }).click();
  await pointo.aller("Courant");
  await expect(pointo.solde).toHaveText("187,75 €");
  await expect(pointo.ligne("DUPONT")).toHaveCount(0);
});

import { test, expect } from "./pointo.js";

test("créer un fichier, puis saisir une dépense et une recette", async ({ page, pointo }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Nouveau fichier de comptes" }).click();
  pointo.choisira("C:\\Comptes\\Maison.pointo");
  await page.getByRole("button", { name: "Choisir l'emplacement…" }).click();
  await expect(page.getByText("Maison.pointo")).toBeVisible();
  await page.getByRole("button", { name: "Suivant" }).click();
  await page.getByRole("button", { name: "Suivant" }).click();
  await page.getByLabel("Solde d'ouverture").fill("1000");
  await page.getByLabel("Au", { exact: true }).fill("2025-01-01");
  await page.getByRole("button", { name: "Suivant" }).click();
  await page.getByRole("button", { name: "Créer le fichier" }).click();

  await pointo.aller("Compte courant");
  await expect(pointo.solde).toHaveText("1 000,00 €");
  await pointo.saisir({ date: "10/03/2025", tiers: "Boulangerie", montant: "12,50+3,20" });
  await expect(pointo.ligne("Boulangerie")).toContainText("15,70");
  await expect(pointo.solde).toHaveText("984,30 €");
  await pointo.saisir({ onglet: "Recette", date: "11/03/2025", tiers: "Employeur", montant: "2000" });
  await expect(pointo.ligne("Employeur")).toContainText("11/03/2025");
  await expect(pointo.solde).toHaveText("2 984,30 €");
});

test("corriger une opération, puis annuler la correction", async ({ page, pointo }) => {
  await pointo.ouvrir(["Courant", "100"]);
  await pointo.aller("Courant");
  await pointo.saisir({ date: "10/03/2025", tiers: "Pharmacie", montant: "20" });
  await expect(pointo.solde).toHaveText("80,00 €");

  await pointo.ligne("Pharmacie").click();
  await expect(pointo.formulaire).toContainText("Correction");
  await expect(pointo.formulaire.getByLabel("Montant")).toHaveValue("20,00");
  await pointo.formulaire.getByLabel("Montant").fill("25");
  await pointo.formulaire.getByRole("button", { name: "Enregistrer" }).click();
  await expect(pointo.solde).toHaveText("75,00 €");
  await expect(pointo.ligne("Pharmacie")).toHaveCount(1);

  await page.getByRole("status").getByRole("button", { name: "Annuler" }).click();
  await expect(pointo.solde).toHaveText("80,00 €");
});

test("un montant incompréhensible est refusé et rien n'est enregistré", async ({ pointo }) => {
  await pointo.ouvrir(["Courant", "100"]);
  await pointo.aller("Courant");
  await pointo.saisir({ date: "10/03/2025", tiers: "Erreur", montant: "douze" });
  await expect(pointo.formulaire.getByRole("alert")).toContainText("Montant incompris");
  await expect(pointo.ligne("Erreur")).toHaveCount(0);
  await expect(pointo.solde).toHaveText("100,00 €");
});

test("un virement débite un compte et crédite l'autre", async ({ pointo }) => {
  await pointo.ouvrir(["Courant", "500"], ["Vacances", "50"]);
  await pointo.aller("Courant");
  await pointo.saisir({ onglet: "Virement", date: "10/03/2025", montant: "120" });
  await expect(pointo.ligne("Courant → Vacances")).toContainText("120,00");
  await expect(pointo.solde).toHaveText("380,00 €");
  await pointo.aller("Vacances");
  await expect(pointo.ligne("Courant → Vacances")).toHaveCount(1);
  await expect(pointo.solde).toHaveText("170,00 €");
});

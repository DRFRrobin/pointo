import { test, expect, releve } from "./pointo.js";

test("rapprocher : bloqué tant qu'il reste un écart, puis opérations verrouillées", async ({ page, pointo }) => {
  await pointo.ouvrir(["Courant", "100"]);
  await pointo.aller("Courant");
  await pointo.saisir({ date: "10/03/2025", tiers: "Pharmacie", montant: "20" });
  await expect(pointo.ligne("Pharmacie")).toBeVisible();
  await pointo.saisir({ date: "12/03/2025", tiers: "Cinéma", montant: "9" });
  await expect(pointo.ligne("Cinéma")).toBeVisible();

  await page.getByRole("button", { name: "Rapprocher…" }).click();
  const boite = page.getByRole("dialog", { name: "Rapprocher Courant" });
  await boite.getByLabel("Date du relevé").fill("2025-03-31");
  await boite.getByLabel("solde final").fill("80");
  await boite.getByRole("button", { name: "Commencer" }).click();

  const bande = page.getByRole("region", { name: "Rapprochement en cours" });
  const terminer = bande.getByRole("button", { name: "Terminer", exact: true });
  await expect(terminer).toBeDisabled();
  await pointo.ligne("Pharmacie").getByRole("button", { name: "Non pointée" }).click();
  await expect(terminer).toBeEnabled();
  await terminer.click();
  await expect(bande).toHaveCount(0);

  await expect(pointo.ligne("Pharmacie").getByRole("button", { name: "Rapprochée" })).toBeDisabled();
  await expect(pointo.ligne("Cinéma").getByRole("button", { name: "Non pointée" })).toBeEnabled();
  await pointo.aller("Rapprochements");
  await expect(page.getByRole("row", { name: /31\/03\/2025.*100,00.*80,00/ })).toBeVisible();
});

test("après un import, le rapprochement est pré-rempli et tombe juste", async ({ page, pointo }) => {
  await pointo.ouvrir(["Courant", "187,75"]);
  await pointo.aller("Importer un relevé");
  pointo.choisira(releve("cm_compte.ofx"));
  await page.getByRole("button", { name: "Choisir un fichier…" }).click();
  await page.getByLabel("Pointer les opérations importées").check();
  await page.getByRole("button", { name: "Valider l'import" }).click();
  await expect(page.getByText("Import terminé.")).toBeVisible();

  await pointo.aller("Courant");
  await page.getByRole("button", { name: "Rapprocher…" }).click();
  const boite = page.getByRole("dialog", { name: "Rapprocher Courant" });
  await expect(boite.getByLabel("Date du relevé")).toHaveValue("2025-05-28");
  await expect(boite.getByLabel("solde final")).toHaveValue(/^4\s700,09$/);
  await boite.getByRole("button", { name: "Commencer" }).click();
  await page.getByRole("region", { name: "Rapprochement en cours" }).getByRole("button", { name: "Terminer", exact: true }).click();
  await expect(pointo.ligne("INTERETS").getByRole("button", { name: "Rapprochée" })).toBeVisible();
});

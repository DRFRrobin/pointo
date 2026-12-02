import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { readFileSync, readdirSync, existsSync, statSync } from "node:fs";
import { join, dirname, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";

// Visionneuse PDF (pdf.js) : polices standard et tables de caractères livrées avec l'application,
// sous `pdfjs/`, pour afficher hors ligne les PDF qui n'embarquent pas leurs polices.
const racinePdf = join(dirname(fileURLToPath(import.meta.url)), "node_modules", "pdfjs-dist");
const DOSSIERS_PDF = ["standard_fonts", "cmaps"];

function ressourcesPdf() {
  return {
    name: "pointo-ressources-pdf",
    // `npm run dev` : servies directement depuis node_modules.
    configureServer(serveur) {
      serveur.middlewares.use("/pdfjs/", (req, res, suite) => {
        const relatif = decodeURIComponent((req.url ?? "").split("?")[0]).replace(/^\/+/, "");
        const chemin = normalize(join(racinePdf, relatif));
        const permis = DOSSIERS_PDF.some((d) => chemin.startsWith(join(racinePdf, d) + sep));
        if (!permis || !existsSync(chemin) || !statSync(chemin).isFile()) return suite();
        res.setHeader("Content-Type", "application/octet-stream");
        res.end(readFileSync(chemin));
      });
    },
    // Construction : copiées dans dist/pdfjs/.
    generateBundle() {
      for (const dossier of DOSSIERS_PDF) {
        for (const nom of readdirSync(join(racinePdf, dossier))) {
          if (nom.startsWith("LICENSE")) continue;
          this.emitFile({ type: "asset", fileName: `pdfjs/${dossier}/${nom}`, source: readFileSync(join(racinePdf, dossier, nom)) });
        }
      }
    },
  };
}

// Tauri attend l'interface sur le port 1420 en développement et dans `dist` à la construction.
export default defineConfig({
  plugins: [svelte(), ressourcesPdf()],
  clearScreen: false,
  // `fs.allow` : le protocole de la liaison avec le téléphone est partagé avec site/envoi.
  server: { port: 1420, strictPort: true, fs: { allow: [".."] } },
  build: { outDir: "dist", emptyOutDir: true, target: "es2021" },
});

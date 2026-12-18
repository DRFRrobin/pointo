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
// Version navigateur (`--mode web`) : le moteur WebAssembly d'app/web/pkg est servi et copié
// sous moteur/ ; l'interface s'adresse à lui au lieu de Tauri.
const racineMoteur = join(dirname(fileURLToPath(import.meta.url)), "web", "pkg");
function moteurWeb() {
  return {
    name: "pointo-moteur-web",
    configureServer(serveur) {
      serveur.middlewares.use("/moteur/", (req, res, suite) => {
        const chemin = normalize(join(racineMoteur, decodeURIComponent((req.url ?? "").split("?")[0]).replace(/^\/+/, "")));
        if (!chemin.startsWith(racineMoteur + sep) || !existsSync(chemin) || !statSync(chemin).isFile()) return suite();
        res.setHeader("Content-Type", chemin.endsWith(".wasm") ? "application/wasm" : "text/javascript");
        res.end(readFileSync(chemin));
      });
    },
    generateBundle() {
      for (const nom of ["pointo_web.js", "pointo_web_bg.wasm"]) {
        this.emitFile({ type: "asset", fileName: `moteur/${nom}`, source: readFileSync(join(racineMoteur, nom)) });
      }
    },
  };
}

export default defineConfig(({ mode }) => ({
  plugins: [svelte(), ressourcesPdf(), ...(mode === "web" ? [moteurWeb()] : [])],
  define: { __POINTO_WEB__: JSON.stringify(mode === "web") },
  base: mode === "web" ? "./" : "/",
  clearScreen: false,
  // `fs.allow` : le protocole de la liaison avec le téléphone est partagé avec site/envoi.
  server: { port: 1420, strictPort: true, fs: { allow: [".."] } },
  build: { outDir: mode === "web" ? "dist-web" : "dist", emptyOutDir: true, target: "es2021" },
}));

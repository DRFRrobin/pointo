import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { readFileSync, readdirSync, existsSync, statSync } from "node:fs";
import { join, dirname, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";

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

// Version navigateur : pas de Tauri pour poser la politique de sécurité de la page. Seuls le code
// de Pointo et son moteur s'exécutent, et la page ne peut joindre que son propre site et le relais
// de la liaison avec le téléphone : un script glissé dans la page ne pourrait pas envoyer les comptes.
const CSP_WEB = [
  "default-src 'self'",
  "script-src 'self' 'wasm-unsafe-eval'",
  "style-src 'self' 'unsafe-inline'",
  "img-src 'self' data: blob:",
  "connect-src 'self' https://0.peerjs.com wss://0.peerjs.com",
  "object-src 'none'",
  "frame-src 'none'",
  "base-uri 'none'",
  "form-action 'none'",
].join("; ");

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
    // Installable comme une application (Chrome, Edge) : manifeste et couleur de la barre.
    transformIndexHtml(html, { server }) {
      return html
        // Pas en développement : Vite y injecte ses propres scripts dans la page.
        .replace('<meta charset="utf-8" />', (m) => (server ? m : `${m}\n    <meta http-equiv="Content-Security-Policy" content="${CSP_WEB}" />`))
        .replace('content="width=device-width, initial-scale=1"', 'content="width=device-width, initial-scale=1, viewport-fit=cover"')
        .replace("</head>", `    <link rel="manifest" href="manifest.webmanifest" />
    <link rel="apple-touch-icon" href="icone-180.png" />
    <meta name="theme-color" content="#1d3bd1" />
    <meta name="mobile-web-app-capable" content="yes" />
    <meta name="apple-mobile-web-app-title" content="Pointo" />
    <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent" />
  </head>`);
    },
    generateBundle() {
      this.emitFile({
        type: "asset",
        fileName: "manifest.webmanifest",
        source: JSON.stringify({
          id: "./",
          name: "Pointo",
          short_name: "Pointo",
          description: "Tenir ses comptes, pointer, rapprocher. Vos fichiers restent sur votre ordinateur.",
          lang: "fr",
          start_url: "./",
          scope: "./",
          display: "standalone",
          background_color: "#12151d",
          theme_color: "#1d3bd1",
          categories: ["finance", "productivity"],
          icons: [
            { src: "icone-192.png", sizes: "192x192", type: "image/png", purpose: "any" },
            { src: "icone-512.png", sizes: "512x512", type: "image/png", purpose: "any" },
            { src: "icone-pleine-512.png", sizes: "512x512", type: "image/png", purpose: "maskable" },
            { src: "logo.svg", sizes: "any", type: "image/svg+xml", purpose: "any" },
          ],
          // Montrées par Chrome et Edge dans la fenêtre d'installation.
          screenshots: [
            { src: "capture-telephone.png", sizes: "780x1688", type: "image/png", form_factor: "narrow", label: "L'Accueil sur un téléphone" },
            { src: "capture-ordinateur.png", sizes: "1400x900", type: "image/png", form_factor: "wide", label: "L'Accueil sur un ordinateur" },
          ],
        }, null, 2),
      });
      // Icônes d'installation et captures, dessinées depuis logo.svg et la démonstration.
      const images = join(racineMoteur, "..", "images");
      for (const nom of readdirSync(images)) this.emitFile({ type: "asset", fileName: nom, source: readFileSync(join(images, nom)) });
      for (const nom of ["pointo_web.js", "pointo_web_bg.wasm"]) {
        this.emitFile({ type: "asset", fileName: `moteur/${nom}`, source: readFileSync(join(racineMoteur, nom)) });
      }
    },
  };
}

// Hors ligne : un service worker garde toute l'application (interface, moteur, polices, pdf.js)
// dans le navigateur ; la liste est celle des fichiers produits, et change avec eux.
function horsLigne() {
  const dossierPublic = join(dirname(fileURLToPath(import.meta.url)), "public");
  return {
    name: "pointo-hors-ligne",
    enforce: "post",
    generateBundle(_options, bundle) {
      const fichiers = ["./", ...Object.keys(bundle), ...readdirSync(dossierPublic)].filter((f) => f !== "hors-ligne.js" && !f.startsWith("capture-"));
      const version = createHash("sha256").update(JSON.stringify(Object.values(bundle).map((b) => b.fileName + (b.code ?? b.source?.length ?? "")))).digest("hex").slice(0, 12);
      this.emitFile({
        type: "asset",
        fileName: "hors-ligne.js",
        source: `// Généré à la construction (vite.config.js) : Pointo en ligne sans connexion.
const CACHE = "pointo-${version}";
const FICHIERS = ${JSON.stringify(fichiers)};
self.addEventListener("install", (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(FICHIERS)).then(() => self.skipWaiting()));
});
self.addEventListener("activate", (e) => {
  e.waitUntil(caches.keys().then((cles) => Promise.all(cles.filter((k) => k.startsWith("pointo-") && k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim()));
});
self.addEventListener("fetch", (e) => {
  if (e.request.method !== "GET" || new URL(e.request.url).origin !== location.origin) return;
  e.respondWith(caches.match(e.request, { ignoreSearch: true }).then((r) => r ?? fetch(e.request)));
});
`,
      });
    },
  };
}

export default defineConfig(({ mode }) => ({
  plugins: [svelte(), ressourcesPdf(), ...(mode === "web" ? [moteurWeb(), horsLigne()] : [])],
  define: { __POINTO_WEB__: JSON.stringify(mode === "web") },
  base: mode === "web" ? "./" : "/",
  clearScreen: false,
  // `fs.allow` : le protocole de la liaison avec le téléphone est partagé avec site/envoi.
  server: { port: 1420, strictPort: true, fs: { allow: [".."] } },
  build: { outDir: mode === "web" ? "dist-web" : "dist", emptyOutDir: true, target: "es2021" },
}));

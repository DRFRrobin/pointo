import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Tauri attend l'interface sur le port 1420 en développement et dans `dist` à la construction.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // `fs.allow` : le protocole de la liaison avec le téléphone est partagé avec site/envoi.
  server: { port: 1420, strictPort: true, fs: { allow: [".."] } },
  build: { outDir: "dist", emptyOutDir: true, target: "es2021" },
});

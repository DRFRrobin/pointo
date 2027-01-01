// ESLint (« npm run lint ») : erreurs de code dans l'interface, noms inconnus, variables
// inutiles, code mort. Les règles coupées ci-dessous le sont volontairement, avec leur raison.
import js from "@eslint/js";
import svelte from "eslint-plugin-svelte";
import globals from "globals";

export default [
  { ignores: ["dist/", "dist-web/", "web/pkg/", "web/target/", "src-tauri/"] },
  js.configs.recommended,
  ...svelte.configs["flat/recommended"],
  {
    languageOptions: { globals: { ...globals.browser, __POINTO_WEB__: "readonly" } },
    rules: {
      "no-unused-vars": ["error", { argsIgnorePattern: "^_", varsIgnorePattern: "^_" }],
      "no-empty": ["error", { allowEmptyCatch: true }],
      // Nettoyage de textes : caractères de contrôle et espaces insécables cherchés exprès.
      "no-control-regex": "off",
      "no-irregular-whitespace": ["error", { skipRegExps: true }],
      // Listes courtes et fixes pour la plupart : la clé reste à mettre quand l'ordre change.
      "svelte/require-each-key": "off",
      // Les Map et Set signalés sont des calculs internes, pas de l'état affiché.
      "svelte/prefer-svelte-reactivity": "off",
      // Liste d'exceptions du compilateur, qui varie selon ses versions.
      "svelte/no-unused-svelte-ignore": "off",
      "svelte/no-useless-mustaches": "off",
    },
  },
  {
    // Seuls écrans qui affichent du HTML : texte échappé (lib/markdown.js, lib/journal.js) ou QR
    // code dessiné par Pointo. Partout ailleurs, {@html} est refusé.
    files: ["src/Assistant.svelte", "src/Journal.svelte", "src/EnvoiTelephone.svelte"],
    rules: { "svelte/no-at-html-tags": "off" },
  },
  {
    files: ["*.js", "scripts/**", "web/**", "parcours/**", "**/*.test.js"],
    languageOptions: { globals: globals.node },
  },
];

import { mount } from "svelte";
// Polices embarquées (licence SIL OFL) : l'application fonctionne hors connexion.
import "@fontsource-variable/inter/wght.css";
import "@fontsource-variable/archivo/wght.css";
import "./app.css";
import "./noel.css";
import App from "./App.svelte";
import MenuContextuel from "./MenuContextuel.svelte";
import { hoteMenu } from "./lib/menuContextuel.svelte.js";
import { brancherGardeZoomPage } from "./lib/zoomPage.js";
import { reglages, appliquer } from "./lib/reglages.svelte.js";
import { langueDuSysteme, langueValide } from "./lib/langues/index.js";
import { changerLangue } from "./lib/traduction.js";

// Langue de l'interface : au premier lancement, celle de Windows si Pointo la parle, sinon le
// français ; ensuite, celle choisie dans Paramètres › Apparence.
if (!reglages.langue) {
  reglages.langue = langueDuSysteme(typeof navigator !== "undefined" ? navigator.languages ?? [navigator.language] : []);
  appliquer();
}

function demarrer() {
  mount(App, { target: document.getElementById("app") });
  // Menu contextuel monté à part : son hôte passe dans la fenêtre modale ouverte, s'il y en a une
  // (sinon le reste de la page est inerte et le menu ne réagirait pas aux clics).
  mount(MenuContextuel, { target: hoteMenu() });
  // Pincement du pavé tactile et Ctrl+molette : seules les visionneuses zooment, jamais la page
  // entière (branché après App, pour que ses raccourcis clavier passent d'abord).
  brancherGardeZoomPage(window);
}

// Le dictionnaire est chargé avant le premier affichage, pour ne pas montrer le français un instant.
changerLangue(langueValide(reglages.langue))
  .catch(() => {})
  .then(demarrer);

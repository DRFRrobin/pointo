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
import { brancherBandeauModal, menuFenetreAuClic } from "./lib/bandeauModal.js";
import BoutonsFenetre from "./BoutonsFenetre.svelte";
import { demarragePret, noterErreurInterface } from "./lib/api.js";
import { versionWeb } from "./lib/web.js";

// Pointo en ligne : tout est gardé dans le navigateur pour fonctionner sans connexion.
if (versionWeb && "serviceWorker" in navigator) {
  navigator.serviceWorker.register("./hors-ligne.js").catch(() => {});
}

// Erreurs que rien n'a traitées : notées dans le journal local (Paramètres › Diagnostic).
window.addEventListener("error", (e) => e.error && noterErreurInterface(e.error));
window.addEventListener("unhandledrejection", (e) => noterErreurInterface(e.reason));

// Langue de l'interface : au premier lancement, celle de Windows si Pointo la parle, sinon le
// français ; ensuite, celle choisie dans Paramètres › Apparence.
if (!reglages.langue) {
  reglages.langue = langueDuSysteme(typeof navigator !== "undefined" ? navigator.languages ?? [navigator.language] : []);
  appliquer();
}

/**
 * Secours si l'interface ne peut pas s'afficher : la fenêtre n'a pas de barre de titre Windows,
 * on garde donc au moins un bandeau qu'on peut déplacer, avec Réduire / Agrandir / Fermer.
 */
function bandeauDeSecours(erreur) {
  const app = document.getElementById("app");
  app.replaceChildren();
  const bandeau = document.createElement("header");
  bandeau.className = "bandeau-secours";
  bandeau.setAttribute("data-tauri-drag-region", "deep");
  bandeau.addEventListener("contextmenu", menuFenetreAuClic);
  const titre = document.createElement("strong");
  titre.textContent = "Pointo";
  bandeau.append(titre);
  const message = document.createElement("p");
  message.className = "message-secours";
  message.translate = false; // Message d'erreur d'origine : la traduction automatique le déformerait.
  message.textContent = `Pointo n'a pas pu s'afficher. Fermez la fenêtre puis relancez Pointo. (Détail : ${erreur?.message ?? erreur})`;
  app.append(bandeau, message);
  mount(BoutonsFenetre, { target: bandeau });
  demarragePret().catch(() => {});
}

function demarrer() {
  // Chaque fenêtre modale garde les boutons de la fenêtre utilisables (lib/bandeauModal.js) ; dans
  // un navigateur, il n'y en a pas.
  if (!versionWeb) brancherBandeauModal();
  try {
    mount(App, { target: document.getElementById("app") });
  } catch (e) {
    console.error(e);
    noterErreurInterface(e);
    bandeauDeSecours(e);
    return;
  }
  // Menu contextuel monté à part : son hôte passe dans la fenêtre modale ouverte, s'il y en a une
  // (sinon le reste de la page est inerte et le menu ne réagirait pas aux clics).
  mount(MenuContextuel, { target: hoteMenu() });
  // Pincement du pavé tactile et Ctrl+molette : seules les visionneuses zooment, jamais la page
  // entière (branché après App, pour que ses raccourcis clavier passent d'abord).
  brancherGardeZoomPage(window);
}

// Le dictionnaire est chargé avant le premier affichage, pour ne pas montrer le français un instant.
Promise.all([changerLangue(langueValide(reglages.langue)), versionWeb ? import("./web.css") : null])
  .catch(() => {})
  .then(demarrer);

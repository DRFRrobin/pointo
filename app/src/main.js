import { mount } from "svelte";
// Polices embarquées (licence SIL OFL) : l'application fonctionne hors connexion.
import "@fontsource-variable/inter/wght.css";
import "@fontsource-variable/archivo/wght.css";
import "./app.css";
import "./noel.css";
import App from "./App.svelte";
import MenuContextuel from "./MenuContextuel.svelte";
import { hoteMenu } from "./lib/menuContextuel.svelte.js";

export default mount(App, { target: document.getElementById("app") });
// Menu contextuel monté à part : son hôte passe dans la fenêtre modale ouverte, s'il y en a une
// (sinon le reste de la page est inerte et le menu ne réagirait pas aux clics).
mount(MenuContextuel, { target: hoteMenu() });

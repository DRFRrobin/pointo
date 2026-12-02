import { mount } from "svelte";
// Polices embarquées (licence SIL OFL) : l'application fonctionne hors connexion.
import "@fontsource-variable/inter/wght.css";
import "@fontsource-variable/archivo/wght.css";
import "./app.css";
import "./noel.css";
import App from "./App.svelte";

export default mount(App, { target: document.getElementById("app") });

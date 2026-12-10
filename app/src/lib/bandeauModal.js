// Le bandeau du haut (barre bleue d'App.svelte) reste visible et utilisable en toute situation.
//
// La fenêtre n'a pas de barre de titre Windows : c'est ce bandeau qui porte Réduire, Agrandir et
// Fermer, et qu'on fait glisser pour déplacer la fenêtre. Il ne doit donc jamais être caché, ni
// devenir impossible à utiliser :
//
// - Sa hauteur réelle est publiée dans la variable CSS --haut-bandeau : fenêtres modales, fonds
//   assombris, visionneuses et guide commencent juste dessous (app.css et chaque composant).
// - Une fenêtre modale (<dialog> ouverte par showModal()) rend tout le reste de la page inerte :
//   les boutons du bandeau ne réagiraient plus. On pose alors dans la fenêtre modale un double
//   transparent du bandeau (popover, donc dans la « couche du dessus », au-dessus de tout) : une
//   zone qu'on fait glisser, avec ses propres boutons Réduire / Agrandir / Fermer, exactement par-
//   dessus les vrais. Il disparaît quand la fenêtre modale se referme.
import { mount, unmount } from "svelte";
import BoutonsFenetre from "../BoutonsFenetre.svelte";
import { menuFenetre } from "./api.js";
import { libellesFenetre } from "./fenetre.js";
import { reglages } from "./reglages.svelte.js";

/** Bas du bandeau du haut, en pixels depuis le haut de la fenêtre (0 s'il n'existe pas). */
export function basBandeau() {
  if (typeof document === "undefined") return 0;
  return Math.max(0, Math.round(document.querySelector("body > #app > header")?.getBoundingClientRect().bottom ?? 0));
}

/** Attache Svelte du bandeau : tient --haut-bandeau à jour (taille du texte, densité, langue…). */
export function suivreHauteurBandeau(bandeau) {
  const racine = document.documentElement;
  const publier = () => racine.style.setProperty("--haut-bandeau", `${bandeau.offsetHeight}px`);
  publier();
  const observateur = new ResizeObserver(publier);
  observateur.observe(bandeau);
  return () => {
    observateur.disconnect();
    racine.style.removeProperty("--haut-bandeau");
  };
}

/** Clic droit sur une zone libre du bandeau : menu de la fenêtre (Restaurer, Réduire…), comme dans Windows. */
export function menuFenetreAuClic(e) {
  if (e.target.closest("button, a, input, select, textarea, [role=button]")) return;
  e.preventDefault();
  e.stopPropagation();
  const { restaurer, reduire, agrandir, fermer } = libellesFenetre(reglages.langue);
  menuFenetre(e.clientX, e.clientY, { restaurer, reduire, agrandir, fermer });
}

/** Fenêtres modales qui portent un double du bandeau → fonction qui le retire. */
const poses = new Map();

function retirerOrphelins() {
  for (const [dialogue, retirer] of poses) if (!dialogue.isConnected || !dialogue.open) retirer();
}

/** Pose le double du bandeau dans une fenêtre modale qui vient de s'ouvrir. */
export function poserBandeau(dialogue) {
  retirerOrphelins();
  if (poses.has(dialogue) || !dialogue.matches(":modal") || typeof dialogue.showPopover !== "function") return;
  const bande = document.createElement("div");
  bande.className = "bandeau-modal";
  bande.setAttribute("popover", "manual");
  // Zone qu'on fait glisser pour déplacer la fenêtre ; double-clic : agrandir ou restaurer.
  bande.setAttribute("data-tauri-drag-region", "");
  bande.addEventListener("contextmenu", menuFenetreAuClic);
  const boutons = mount(BoutonsFenetre, { target: bande, props: { copie: true } });
  dialogue.append(bande);
  try {
    bande.showPopover();
  } catch {
    // Popover refusé (fenêtre déjà refermée) : rien à montrer.
  }
  const retirer = () => {
    poses.delete(dialogue);
    dialogue.removeEventListener("close", retirer);
    unmount(boutons);
    bande.remove();
  };
  dialogue.addEventListener("close", retirer);
  poses.set(dialogue, retirer);
}

/** À appeler une fois au démarrage : chaque fenêtre modale reçoit le double du bandeau. */
export function brancherBandeauModal() {
  if (typeof HTMLDialogElement === "undefined") return;
  const proto = HTMLDialogElement.prototype;
  if (proto.showModal.bandeau) return;
  const origine = proto.showModal;
  function showModal(...args) {
    origine.apply(this, args);
    poserBandeau(this);
  }
  showModal.bandeau = true;
  proto.showModal = showModal;
}

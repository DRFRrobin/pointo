// Écran de démarrage : affiche la version, attend que la fenêtre principale soit prête,
// laisse l'animation se jouer en entier (environ 2 s) puis s'efface.

(() => {
  const racine = document.documentElement;
  // Pas de menu du navigateur au clic droit sur l'écran de démarrage.
  document.addEventListener("contextmenu", (e) => e.preventDefault());
  let animations = true;
  let noel = "auto";
  try {
    const r = JSON.parse(localStorage.getItem("pointo.reglages") ?? "{}");
    animations = r.animations !== false;
    if (typeof r.noel === "string") noel = r.noel;
  } catch {
    // Réglages illisibles : valeurs par défaut.
  }
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) animations = false;
  racine.dataset.animations = animations ? "oui" : "non";

  // Thème de Noël : même règle que src/lib/noel.js (du 1er décembre au 6 janvier en
  // automatique). Quelques flocons légers et un bonnet sur le logo, rien d'autre.
  const aujourdhui = new Date();
  const periode = aujourdhui.getMonth() === 11 || (aujourdhui.getMonth() === 0 && aujourdhui.getDate() <= 6);
  if (noel === "toujours" || (noel !== "jamais" && periode)) {
    racine.dataset.noel = "oui";
    const ciel = document.createElement("div");
    ciel.className = "neige";
    ciel.setAttribute("aria-hidden", "true");
    for (let i = 0; i < 18; i++) {
      const f = document.createElement("i");
      // Répartition régulière (pas de hasard) : l'écran reste le même d'un lancement à l'autre.
      f.style.left = `${(i * 37 + 7) % 100}%`;
      f.style.top = `${(i * 53 + 11) % 100}%`;
      f.style.setProperty("--taille", `${2 + (i % 3)}px`);
      f.style.setProperty("--duree", `${6 + (i % 5)}s`);
      f.style.setProperty("--delai", `${-((i * 0.9) % 6)}s`);
      ciel.append(f);
    }
    document.addEventListener("DOMContentLoaded", () => document.querySelector(".carte")?.prepend(ciel));
  }

  const tauri = window.__TAURI__;
  const debut = performance.now();
  const DUREE_MINIMALE = animations ? 2000 : 0;
  const SORTIE = animations ? 320 : 0;
  let fini = false;

  if (tauri) {
    tauri.core.invoke("version").then((v) => {
      document.getElementById("version").textContent = `Version ${v}`;
    }).catch(() => {});
  }

  function terminer() {
    if (fini) return;
    fini = true;
    const attente = Math.max(0, DUREE_MINIMALE - (performance.now() - debut));
    setTimeout(() => {
      racine.classList.add("sortie");
      setTimeout(() => tauri?.core.invoke("fermer_demarrage"), SORTIE);
    }, attente);
  }

  if (tauri) tauri.event.listen("demarrage-fini", terminer);
})();

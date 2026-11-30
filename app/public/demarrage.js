// Écran de démarrage : affiche la version, attend que la fenêtre principale soit prête,
// laisse l'animation se jouer en entier (environ 2 s) puis s'efface.

(() => {
  const racine = document.documentElement;
  let animations = true;
  try {
    const r = JSON.parse(localStorage.getItem("pointo.reglages") ?? "{}");
    animations = r.animations !== false;
  } catch {
    // Réglages illisibles : valeurs par défaut.
  }
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) animations = false;
  racine.dataset.animations = animations ? "oui" : "non";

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

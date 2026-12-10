<script>
  // Visionneuse plein écran d'une photo (ticket, pièce jointe) : zoom à la molette ou aux boutons,
  // déplacement en glissant, rotation par quarts de tour, « Ajuster à la fenêtre », Échap pour
  // fermer. À droite, facultatif, un panneau (`children`) pour comparer avec les champs lus et les
  // corriger sans fermer la photo.
  import { onMount } from "svelte";
  import { ouvrirMenu } from "./lib/menuContextuel.svelte.js";
  import { facteurMolette, brancherPincement } from "./lib/pincement.js";

  // `charger` : fonction qui renvoie l'URL de l'image en grand ; `src` : image déjà prête,
  // affichée en attendant (ou seule si `charger` manque).
  // `onsens(quarts)` (facultatif) : enregistre la photo tournée de `quarts` quarts de tour à
  // droite ; un bouton « Garder ce sens » apparaît alors dès qu'on la tourne.
  let { charger = null, src = null, titre = "Photo", onfermer, children = null, onsens = null } = $props();

  const ZOOM_MIN = 0.05;
  const ZOOM_MAX = 8;
  const PAS = 1.25;

  let dialogue;
  let scene = $state(null);
  let largeurScene = $state(0);
  let hauteurScene = $state(0);
  let grande = $state(null);
  const url = $derived(grande ?? src);
  let erreur = $state("");
  let naturel = $state(null); // { l, h } de l'image affichée
  let base = null; // taille de la première image affichée : sert d'unité, même si une plus grande la remplace
  let echelle = $state(1);
  let rotation = $state(0); // 0, 90, 180, 270
  let dx = $state(0);
  let dy = $state(0);
  let ajuste = $state(true);
  let glisse = $state(null); // { x, y, dx, dy, id }
  let panneau = $state(true);

  const pourcent = $derived(Math.round(echelle * 100));
  const couche = $derived(rotation % 180 !== 0);

  // Écouteur non passif : la molette zoome au lieu de faire défiler la page.
  $effect(() => {
    if (!scene) return;
    scene.addEventListener("wheel", molette, { passive: false });
    // Pincement à deux doigts (écran tactile) : zoom autour des doigts.
    const debrancher = brancherPincement(scene, {
      debut: () => (glisse = null),
      zoom: (f, x, y) => zoomer(f, ...pointDeScene({ clientX: x, clientY: y })),
    });
    return () => {
      scene.removeEventListener("wheel", molette);
      debrancher();
    };
  });

  onMount(() => {
    dialogue.showModal();
    if (charger) {
      charger()
        .then((u) => (grande = u))
        .catch((e) => {
          if (!url) erreur = String(e);
        });
    }
  });

  // Clic droit sur la photo : zoom et rotation (au lieu de « Enregistrer l'image sous… »).
  function menuPhoto(e) {
    ouvrirMenu(e, [
      { libelle: "Agrandir", icone: "plus", raccourci: "+", desactive: echelle >= ZOOM_MAX, action: () => zoomer(PAS) },
      { libelle: "Réduire", raccourci: "−", desactive: echelle <= ZOOM_MIN, action: () => zoomer(1 / PAS) },
      { libelle: "Ajuster à la fenêtre", raccourci: "0", action: ajuster },
      { libelle: "Taille d'origine", raccourci: "1", action: taille100 },
      "-",
      { libelle: "Tourner à droite", icone: "regenerer", raccourci: "R", action: () => tourner(1) },
      { libelle: "Tourner à gauche", raccourci: "Maj+R", action: () => tourner(-1) },
      "-",
      { libelle: "Fermer", icone: "fermer", raccourci: "Échap", action: () => dialogue.close() },
    ], titre);
  }

  function charge(e) {
    const img = e.currentTarget;
    naturel = { l: img.naturalWidth, h: img.naturalHeight };
    if (!base) {
      base = naturel;
      ajuster();
    }
  }

  // Le cadre de l'image garde la taille de la première image chargée : une version plus nette
  // qui arrive ensuite prend sa place sans faire sauter le zoom.
  const taille = $derived(base ? base : naturel);

  function ajuster() {
    if (!base || !largeurScene || !hauteurScene) return;
    const [l, h] = couche ? [base.h, base.l] : [base.l, base.h];
    echelle = Math.min(largeurScene / l, hauteurScene / h) * 0.96;
    dx = 0;
    dy = 0;
    ajuste = true;
  }

  // La fenêtre change de taille : l'image reste ajustée si elle l'était.
  $effect(() => {
    largeurScene;
    hauteurScene;
    if (ajuste) ajuster();
  });

  /** Zoom d'un facteur autour d'un point de la scène (par rapport à son centre). */
  function zoomer(facteur, px = 0, py = 0) {
    const nouvelle = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, echelle * facteur));
    const r = nouvelle / echelle;
    dx = px - (px - dx) * r;
    dy = py - (py - dy) * r;
    echelle = nouvelle;
    ajuste = false;
  }

  function pointDeScene(e) {
    const r = scene.getBoundingClientRect();
    return [e.clientX - r.left - r.width / 2, e.clientY - r.top - r.height / 2];
  }

  function molette(e) {
    e.preventDefault();
    const [px, py] = pointDeScene(e);
    // Molette : un cran ; pavé tactile (pincement, Ctrl+molette à petits pas) : en continu.
    zoomer(facteurMolette(e, PAS), px, py);
  }

  // « Garder ce sens » : la photo est enregistrée tournée, puis rechargée droite.
  let enregistrementSens = $state(false);
  async function garderSens() {
    if (!onsens || !rotation) return;
    enregistrementSens = true;
    try {
      await onsens(rotation === 270 ? -1 : rotation / 90);
      rotation = 0;
      base = null;
      naturel = null;
      ajuste = true;
      if (charger) grande = await charger();
    } catch (e) {
      erreur = String(e);
    } finally {
      enregistrementSens = false;
    }
  }

  function tourner(sens) {
    rotation = (rotation + (sens > 0 ? 90 : 270)) % 360;
    // La partie regardée reste au centre : le décalage tourne avec l'image.
    [dx, dy] = sens > 0 ? [-dy, dx] : [dy, -dx];
    if (ajuste) ajuster();
  }

  function taille100() {
    echelle = 1;
    dx = 0;
    dy = 0;
    ajuste = false;
  }

  function appui(e) {
    // Un second doigt ne déplace pas : il pince (zoom).
    if (e.button !== 0 || !e.isPrimary) return;
    glisse = { x: e.clientX, y: e.clientY, dx, dy, id: e.pointerId };
    scene.setPointerCapture(e.pointerId);
  }
  function deplacement(e) {
    if (!glisse || e.pointerId !== glisse.id) return;
    dx = glisse.dx + e.clientX - glisse.x;
    dy = glisse.dy + e.clientY - glisse.y;
    ajuste = false;
  }
  function relache(e) {
    if (glisse && e.pointerId === glisse.id) glisse = null;
  }

  // Double-clic : grossir à cet endroit, ou revenir à l'image entière.
  function doubleClic(e) {
    if (ajuste) {
      const [px, py] = pointDeScene(e);
      zoomer(2.5, px, py);
    } else {
      ajuster();
    }
  }

  function touche(e) {
    // Les champs du panneau gardent leurs touches.
    if (e.target.closest?.("input, select, textarea, [contenteditable]")) return;
    const pas = 60;
    const actions = {
      "+": () => zoomer(PAS),
      "=": () => zoomer(PAS),
      "-": () => zoomer(1 / PAS),
      "0": ajuster,
      "1": taille100,
      r: () => tourner(1),
      R: () => tourner(-1),
      ArrowLeft: () => ((dx += pas), (ajuste = false)),
      ArrowRight: () => ((dx -= pas), (ajuste = false)),
      ArrowUp: () => ((dy += pas), (ajuste = false)),
      ArrowDown: () => ((dy -= pas), (ajuste = false)),
    };
    const action = actions[e.key];
    if (action && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      action();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialogue} class="visionneuse" aria-label={titre} onclose={onfermer} onkeydown={touche}>
  <div class="barre-outils" role="toolbar" aria-label="Affichage de la photo">
    <strong class="titre">{titre}</strong>
    <button onclick={() => zoomer(1 / PAS)} disabled={echelle <= ZOOM_MIN} title="Réduire (−)" aria-label="Réduire">−</button>
    <span class="zoom" aria-live="polite">{pourcent} %</span>
    <button onclick={() => zoomer(PAS)} disabled={echelle >= ZOOM_MAX} title="Agrandir (+)" aria-label="Agrandir">+</button>
    <button onclick={ajuster} class:actif={ajuste} title="Ajuster à la fenêtre (0)">Ajuster</button>
    <button onclick={taille100} title="Taille d'origine (1)">100 %</button>
    <button onclick={() => tourner(-1)} title="Tourner à gauche (Maj+R)" aria-label="Tourner à gauche">⟲</button>
    <button onclick={() => tourner(1)} title="Tourner à droite (R)" aria-label="Tourner à droite">⟳</button>
    {#if onsens && rotation}
      <button class="garder" onclick={garderSens} disabled={enregistrementSens} title="Enregistrer la photo tournée ainsi (miniature, lecture par l'IA)">Garder ce sens</button>
    {/if}
    <span class="espace"></span>
    {#if children}
      <button onclick={() => (panneau = !panneau)} aria-pressed={panneau}>{panneau ? "Masquer les champs" : "Afficher les champs"}</button>
    {/if}
    <button class="fermer" onclick={() => dialogue.close()} title="Fermer (Échap)">Fermer</button>
  </div>

  <div class="corps" class:avec-panneau={children && panneau}>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="scene"
      class:glisse={glisse !== null}
      bind:this={scene}
      bind:clientWidth={largeurScene}
      bind:clientHeight={hauteurScene}
      onpointerdown={appui}
      onpointermove={deplacement}
      onpointerup={relache}
      onpointercancel={relache}
      ondblclick={doubleClic}
      oncontextmenu={menuPhoto}
    >
      {#if erreur}
        <p class="message">{erreur}</p>
      {:else if url}
        <img
          src={url}
          alt={titre}
          draggable="false"
          onload={charge}
          style:width={taille ? `${taille.l}px` : null}
          style:height={taille ? `${taille.h}px` : null}
          style:visibility={taille ? "visible" : "hidden"}
          style:transform="translate(-50%, -50%) translate({dx}px, {dy}px) rotate({rotation}deg) scale({echelle})"
        />
      {:else}
        <p class="message">Chargement de la photo…</p>
      {/if}
      <p class="aide">Molette ou deux doigts : zoom · Glisser : déplacer · Double-clic : agrandir ou ajuster</p>
    </div>
    {#if children && panneau}
      <aside class="panneau">{@render children()}</aside>
    {/if}
  </div>
</dialog>

<style>
  dialog.visionneuse {
    /* Toute la fenêtre sous le bandeau du haut, qui reste visible (lib/bandeauModal.js). */
    top: var(--haut-bandeau); width: 100vw; height: calc(100vh - var(--haut-bandeau));
    max-width: 100vw; max-height: calc(100vh - var(--haut-bandeau)); margin: 0; padding: 0;
    border: none; border-radius: 0; display: flex; flex-direction: column; background: var(--surface);
  }
  dialog.visionneuse:not([open]) { display: none; }
  .barre-outils {
    display: flex; align-items: center; gap: 0.4rem; flex-wrap: wrap; padding: 0.5rem 0.75rem;
    border-bottom: 1px solid var(--bordure);
  }
  .barre-outils button { min-width: 2.2rem; }
  .barre-outils .actif { border-color: var(--encre); color: var(--encre-texte); }
  .barre-outils .garder { border-color: var(--encre); background: var(--encre); color: #fff; }
  .titre { margin-right: 0.5rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 30ch; }
  .zoom { min-width: 4ch; text-align: center; font-variant-numeric: tabular-nums; color: var(--texte-doux); }
  .espace { flex: 1; }
  .corps { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr; }
  .corps.avec-panneau { grid-template-columns: 1fr minmax(18rem, 24rem); }
  @media (max-width: 760px) {
    .corps.avec-panneau { grid-template-columns: 1fr; grid-template-rows: 1fr auto; }
  }
  .scene {
    position: relative; overflow: hidden; background: #1f2328; cursor: grab; touch-action: none;
    user-select: none;
  }
  .scene.glisse { cursor: grabbing; }
  .scene img {
    position: absolute; left: 50%; top: 50%; max-width: none; transform-origin: center;
    box-shadow: 0 2px 12px rgba(0, 0, 0, 0.5); background: #fff;
  }
  .message { color: #e6e6e6; text-align: center; margin-top: 30vh; }
  .aide {
    position: absolute; bottom: 0.5rem; left: 50%; transform: translateX(-50%); margin: 0;
    padding: 0.2rem 0.6rem; border-radius: 999px; background: rgba(0, 0, 0, 0.55); color: #f0f0f0;
    font-size: 0.8rem; pointer-events: none; white-space: nowrap;
  }
  .panneau { overflow: auto; padding: 0.75rem 1rem; border-left: 1px solid var(--bordure); }
  @media (max-width: 760px) {
    .panneau { border-left: none; border-top: 1px solid var(--bordure); max-height: 40vh; }
  }
</style>

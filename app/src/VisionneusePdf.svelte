<script>
  // Visionneuse PDF intégrée (facture, ticket ou justificatif joint à une opération) : toutes les
  // pages à la suite, zoom (boutons, Ctrl+molette, + et −), « Largeur » ou « Page entière »,
  // rotation, plein écran, aller à une page. Le PDF est dessiné par pdf.js, embarqué dans
  // Pointo : rien n'est envoyé sur Internet. Boutons facultatifs : ouvrir avec le lecteur
  // habituel, enregistrer une copie, retirer la pièce. À droite, facultatif, un panneau
  // (`children`) pour comparer avec les champs lus d'un ticket.
  import { onMount, onDestroy, tick } from "svelte";
  import { ouvrirPdf, dessinerPage, echelleAjustee, messagePdf } from "./lib/pdf.js";
  import { ouvrirMenu } from "./lib/menuContextuel.svelte.js";
  import { facteurMolette, brancherPincement, regrouperZoom } from "./lib/pincement.js";
  import { agrandirFenetre, fenetreAgrandie } from "./lib/api.js";

  // `charger` : fonction qui renvoie les octets du PDF (ArrayBuffer).
  let {
    charger, titre = "Document PDF", onfermer, onouvrir = null, onenregistrer = null, onretirer = null, children = null,
  } = $props();

  const ZOOM_MIN = 0.25;
  const ZOOM_MAX = 5;
  const PAS = 1.2;

  let dialogue;
  let scene = $state(null);
  let largeurScene = $state(0);
  let hauteurScene = $state(0);
  let doc = null;
  let pages = $state.raw([]); // { numero, l, h } à l'échelle 1, sans rotation
  let erreur = $state("");
  let echelle = $state(1);
  let mode = $state("largeur"); // largeur | page | libre
  let rotation = $state(0);
  let courante = $state(1);
  let saisiePage = $state("1");
  let panneau = $state(true);
  let pleinEcran = $state(false);
  let confirmeRetrait = $state(false);
  let detruit = false;

  const canevas = new Map(); // numéro → élément canvas
  const dessinees = new Map(); // numéro → « échelle|rotation » déjà dessinée
  const taches = new Map(); // numéro → rendu en cours
  const visibles = new Set();
  let observateur = null;

  const pourcent = $derived(Math.round(echelle * 100));
  const total = $derived(pages.length);

  onMount(async () => {
    dialogue.showModal();
    try {
      const octets = await charger();
      if (detruit) return;
      doc = await ouvrirPdf(octets);
      if (detruit) return doc.destroy();
      const liste = [];
      for (let n = 1; n <= doc.numPages; n++) {
        const p = await doc.getPage(n);
        const v = p.getViewport({ scale: 1 });
        liste.push({ numero: n, l: v.width, h: v.height, page: p });
      }
      pages = liste;
      await tick();
      ajuster(mode);
      observer();
    } catch (e) {
      erreur = messagePdf(e);
    }
  });

  onDestroy(() => {
    detruit = true;
    quitterPleinEcran();
    observateur?.disconnect();
    for (const t of taches.values()) t.cancel();
    doc?.destroy();
  });

  // Écouteur non passif : Ctrl+molette zoome au lieu de faire défiler.
  $effect(() => {
    if (!scene) return;
    scene.addEventListener("wheel", molette, { passive: false });
    // Pincement à deux doigts (écran tactile) : zoom autour des doigts ; un seul doigt fait
    // défiler les pages.
    const debrancher = brancherPincement(scene, { zoom: (f, x, y) => zoomDoux(f, ...pointDeScene(x, y)) });
    return () => {
      scene.removeEventListener("wheel", molette);
      debrancher();
    };
  });

  // La fenêtre change de taille : la page reste ajustée si elle l'était.
  $effect(() => {
    largeurScene;
    hauteurScene;
    if (mode !== "libre" && pages.length) ajuster(mode);
  });

  // Échelle ou rotation changée : les pages visibles sont redessinées (les autres le seront en
  // arrivant à l'écran).
  $effect(() => {
    echelle;
    rotation;
    if (!pages.length) return;
    const id = setTimeout(() => visibles.forEach(dessiner), 60);
    return () => clearTimeout(id);
  });

  function taillePage(p) {
    const couche = rotation % 180 !== 0;
    const [l, h] = couche ? [p.h, p.l] : [p.l, p.h];
    return { l: Math.floor(l * echelle), h: Math.floor(h * echelle) };
  }

  function observer() {
    observateur = new IntersectionObserver(
      (entrees) => {
        for (const e of entrees) {
          const n = Number(e.target.dataset.page);
          if (e.isIntersecting) {
            visibles.add(n);
            dessiner(n);
          } else {
            visibles.delete(n);
            liberer(n);
          }
        }
      },
      { root: scene, rootMargin: "400px 0px" },
    );
    scene.querySelectorAll(".page").forEach((el) => observateur.observe(el));
  }

  async function dessiner(n) {
    const p = pages[n - 1];
    const c = canevas.get(n);
    if (!p || !c || detruit) return;
    const cle = `${echelle}|${rotation}`;
    if (dessinees.get(n) === cle) return;
    taches.get(n)?.cancel();
    const tache = dessinerPage(p.page, c, echelle, rotation);
    taches.set(n, tache);
    try {
      await tache.promise;
      dessinees.set(n, cle);
    } catch (e) {
      if (e?.name !== "RenderingCancelledException") erreur = messagePdf(e);
    } finally {
      if (taches.get(n) === tache) taches.delete(n);
    }
  }

  // Page sortie de la zone affichée (plus de 400 px hors écran) : son image est rendue à la
  // mémoire (un A4 net occupe 10 à 60 Mo), elle sera redessinée en revenant à l'écran.
  function liberer(n) {
    taches.get(n)?.cancel();
    taches.delete(n);
    dessinees.delete(n);
    const c = canevas.get(n);
    if (c && c.width) {
      c.width = 0;
      c.height = 0;
    }
    pages[n - 1]?.page.cleanup();
  }

  function enregistrerCanevas(noeud, n) {
    canevas.set(n, noeud);
    return { destroy: () => canevas.delete(n) };
  }

  function ajuster(nouveau) {
    mode = nouveau;
    const p = pages[courante - 1] ?? pages[0];
    if (!p || !largeurScene) return;
    echelle = echelleAjustee(p.page, largeurScene, hauteurScene, nouveau, rotation);
  }

  // `ax`, `ay` : point de la scène (par rapport à son coin visible) qui reste en place, le
  // curseur ou les doigts ; par défaut le centre. Le repère est la page sous ce point : le même
  // endroit de la page reste sous le curseur, même si les pages étaient centrées ou espacées.
  async function zoomer(facteur, ax = scene.clientWidth / 2, ay = scene.clientHeight / 2) {
    const avant = echelle;
    const nouvelle = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, echelle * facteur));
    if (nouvelle === avant) return;
    const boite = scene.getBoundingClientRect();
    const [x, y] = [boite.left + ax, boite.top + ay];
    const page = pageVers(y);
    const r = page?.getBoundingClientRect();
    const fx = r?.width ? (x - r.left) / r.width : 0;
    const fy = r?.height ? (y - r.top) / r.height : 0;
    echelle = nouvelle;
    mode = "libre";
    await tick();
    if (!page?.isConnected) return;
    const r2 = page.getBoundingClientRect();
    scene.scrollLeft += r2.left + fx * r2.width - x;
    scene.scrollTop += r2.top + fy * r2.height - y;
  }

  // Page affichée à la hauteur `y` (coordonnées de la fenêtre), ou la plus proche.
  function pageVers(y) {
    let meilleure = null;
    let distance = Infinity;
    for (const el of scene.querySelectorAll(".page")) {
      const r = el.getBoundingClientRect();
      const d = y < r.top ? r.top - y : y > r.bottom ? y - r.bottom : 0;
      if (d < distance) [meilleure, distance] = [el, d];
      if (!d) break;
    }
    return meilleure;
  }

  function pointDeScene(x, y) {
    const r = scene.getBoundingClientRect();
    return [x - r.left, y - r.top];
  }

  // Geste continu (pavé tactile, deux doigts) : les petits zooms sont regroupés, chaque
  // changement d'échelle redessinant les pages.
  const zoomDoux = regrouperZoom((f, ax, ay) => zoomer(f, ax, ay));

  // Ctrl+molette, ou pincement sur le pavé tactile (que Windows transmet comme Ctrl+molette) :
  // zoom autour du curseur. La molette seule fait défiler les pages.
  function molette(e) {
    if (!e.ctrlKey) return;
    e.preventDefault();
    zoomDoux(facteurMolette(e, PAS), ...pointDeScene(e.clientX, e.clientY));
  }

  // Clic droit sur le document : zoom, pages et actions du PDF (au lieu du menu du navigateur).
  function menuDocument(e) {
    ouvrirMenu(e, [
      { libelle: "Page précédente", icone: "precedent", desactive: courante <= 1, action: () => allerA(courante - 1) },
      { libelle: "Page suivante", icone: "suivant", desactive: courante >= total, action: () => allerA(courante + 1) },
      "-",
      { libelle: "Agrandir", icone: "plus", raccourci: "+", desactive: !total || echelle >= ZOOM_MAX, action: () => zoomer(PAS) },
      { libelle: "Réduire", raccourci: "−", desactive: !total || echelle <= ZOOM_MIN, action: () => zoomer(1 / PAS) },
      { libelle: "Pleine largeur", coche: mode === "largeur", desactive: !total, action: () => ajuster("largeur") },
      { libelle: "Page entière", coche: mode === "page", raccourci: "0", desactive: !total, action: () => ajuster("page") },
      { libelle: "Tourner", icone: "regenerer", raccourci: "R", desactive: !total, action: tourner },
      "-",
      onouvrir && { libelle: "Ouvrir avec le lecteur PDF de Windows", action: onouvrir },
      onenregistrer && { libelle: "Enregistrer une copie…", icone: "import", action: onenregistrer },
      "-",
      { libelle: "Fermer", icone: "fermer", raccourci: "Échap", action: fermer },
    ], titre);
  }

  function tourner() {
    rotation = (rotation + 90) % 360;
    if (mode !== "libre") ajuster(mode);
  }

  function allerA(n) {
    const cible = Math.min(Math.max(1, Math.round(Number(n) || 1)), total || 1);
    courante = cible;
    saisiePage = String(cible);
    scene?.querySelector(`[data-page="${cible}"]`)?.scrollIntoView({ block: "start" });
  }

  // Page courante : celle qui occupe le haut de la zone visible.
  function defilement() {
    if (!scene) return;
    const haut = scene.scrollTop + scene.clientHeight * 0.3;
    let n = 1;
    for (const el of scene.querySelectorAll(".page")) {
      if (el.offsetTop <= haut) n = Number(el.dataset.page);
      else break;
    }
    if (n !== courante) {
      courante = n;
      saisiePage = String(n);
    }
  }

  // « Plein écran » : la visionneuse occupe déjà toute la fenêtre sous le bandeau du haut ; on
  // agrandit la fenêtre à tout l'écran, sans passer en plein écran du navigateur, qui cacherait
  // le bandeau et ses boutons Réduire / Agrandir / Fermer. Elle reprend sa taille en sortant.
  let restaurerEnSortant = false;
  async function basculerPleinEcran() {
    if (!pleinEcran) {
      pleinEcran = true;
      restaurerEnSortant = !(await fenetreAgrandie());
      if (restaurerEnSortant) agrandirFenetre(true);
    } else {
      quitterPleinEcran();
    }
  }
  function quitterPleinEcran() {
    if (!pleinEcran) return;
    pleinEcran = false;
    if (restaurerEnSortant) agrandirFenetre(false);
    restaurerEnSortant = false;
  }

  function touche(e) {
    if (e.target.closest?.("input, select, textarea, [contenteditable]")) return;
    if (e.altKey || e.metaKey) return;
    const actions = {
      "+": () => zoomer(PAS),
      "=": () => zoomer(PAS),
      "-": () => zoomer(1 / PAS),
      "0": () => ajuster("page"),
      "1": () => { echelle = 1; mode = "libre"; },
      r: tourner,
      f: basculerPleinEcran,
      F11: basculerPleinEcran,
      PageDown: () => allerA(courante + 1),
      PageUp: () => allerA(courante - 1),
      Home: () => allerA(1),
      End: () => allerA(total),
    };
    const action = actions[e.key];
    if (action && (!e.ctrlKey || e.key === "+" || e.key === "-" || e.key === "=")) {
      e.preventDefault();
      action();
    }
  }

  function fermer() {
    dialogue.close();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialogue} class="visionneuse-pdf" aria-label={titre} onclose={() => { quitterPleinEcran(); onfermer?.(); }} onkeydown={touche}>
  <div class="barre-outils" role="toolbar" aria-label="Affichage du PDF">
    <strong class="titre" title={titre}>📄 {titre}</strong>
    <span class="groupe" aria-label="Pages">
      <button onclick={() => allerA(courante - 1)} disabled={courante <= 1} title="Page précédente (Page préc.)" aria-label="Page précédente">‹</button>
      <input
        class="numero"
        inputmode="numeric"
        aria-label="Page"
        bind:value={saisiePage}
        onchange={() => allerA(saisiePage)}
        onkeydown={(e) => e.key === "Enter" && allerA(saisiePage)}
        disabled={!total}
      />
      <span class="sur">/ {total || "…"}</span>
      <button onclick={() => allerA(courante + 1)} disabled={courante >= total} title="Page suivante (Page suiv.)" aria-label="Page suivante">›</button>
    </span>
    <span class="groupe" aria-label="Zoom">
      <button onclick={() => zoomer(1 / PAS)} disabled={!total || echelle <= ZOOM_MIN} title="Réduire (−)" aria-label="Réduire">−</button>
      <span class="zoom" aria-live="polite">{pourcent} %</span>
      <button onclick={() => zoomer(PAS)} disabled={!total || echelle >= ZOOM_MAX} title="Agrandir (+)" aria-label="Agrandir">+</button>
      <button onclick={() => ajuster("largeur")} class:actif={mode === "largeur"} disabled={!total} title="Pleine largeur">Largeur</button>
      <button onclick={() => ajuster("page")} class:actif={mode === "page"} disabled={!total} title="Page entière (0)">Page entière</button>
      <button onclick={tourner} disabled={!total} title="Tourner (R)" aria-label="Tourner d'un quart de tour">⟳</button>
    </span>
    <span class="espace"></span>
    {#if children}
      <button onclick={() => (panneau = !panneau)} aria-pressed={panneau}>{panneau ? "Masquer les champs" : "Afficher les champs"}</button>
    {/if}
    <button onclick={basculerPleinEcran} aria-pressed={pleinEcran} title={pleinEcran ? "Quitter le plein écran (F)" : "Plein écran (F)"} aria-label={pleinEcran ? "Quitter le plein écran" : "Plein écran"}>⛶</button>
    {#if onouvrir}<button onclick={onouvrir} title="Ouvrir avec le lecteur PDF de Windows">Ouvrir avec…</button>{/if}
    {#if onenregistrer}<button onclick={onenregistrer} title="Enregistrer une copie du PDF">Enregistrer…</button>{/if}
    {#if onretirer}
      {#if confirmeRetrait}
        <span class="confirmer">Retirer ce PDF ?
          <button class="danger" onclick={() => { confirmeRetrait = false; onretirer(); }}>Retirer</button>
          <button onclick={() => (confirmeRetrait = false)}>Garder</button>
        </span>
      {:else}
        <button class="danger" onclick={() => (confirmeRetrait = true)} title="Retirer ce PDF de l'opération (Ctrl+Z pour l'annuler)">Retirer</button>
      {/if}
    {/if}
    <button class="fermer" onclick={fermer} title="Fermer (Échap)">Fermer</button>
  </div>

  <div class="corps" class:avec-panneau={children && panneau}>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="scene"
      bind:this={scene}
      bind:clientWidth={largeurScene}
      bind:clientHeight={hauteurScene}
      onscroll={defilement}
      oncontextmenu={menuDocument}
      tabindex="-1"
    >
      {#if erreur}
        <div class="message">
          <p>{erreur}</p>
          {#if onouvrir}<button onclick={onouvrir}>Ouvrir avec le lecteur PDF de Windows</button>{/if}
        </div>
      {:else if !pages.length}
        <p class="message">Ouverture du PDF…</p>
      {:else}
        {#each pages as p (p.numero)}
          {@const t = taillePage(p)}
          <div class="page" data-page={p.numero} style:width="{t.l}px" style:height="{t.h}px" aria-label="Page {p.numero} sur {total}">
            <canvas use:enregistrerCanevas={p.numero}></canvas>
          </div>
        {/each}
      {/if}
    </div>
    {#if children && panneau}
      <aside class="panneau">{@render children()}</aside>
    {/if}
  </div>
  {#if total}
    <p class="aide">Ctrl+molette ou deux doigts : zoom · Page suiv./préc. : changer de page · Affiché sur ce PC, rien n'est envoyé</p>
  {/if}
</dialog>

<style>
  dialog.visionneuse-pdf {
    /* Toute la fenêtre sous le bandeau du haut, qui reste visible (lib/bandeauModal.js). */
    top: var(--haut-bandeau); width: 100vw; height: calc(100vh - var(--haut-bandeau));
    max-width: 100vw; max-height: calc(100vh - var(--haut-bandeau)); margin: 0; padding: 0;
    border: none; border-radius: 0; display: flex; flex-direction: column; background: var(--surface);
    color: var(--texte);
  }
  dialog.visionneuse-pdf:not([open]) { display: none; }
  .barre-outils {
    display: flex; align-items: center; gap: 0.4rem; flex-wrap: wrap; padding: 0.5rem 0.75rem;
    border-bottom: 1px solid var(--bordure);
  }
  .groupe { display: inline-flex; align-items: center; gap: 0.3rem; padding-left: 0.4rem; border-left: 1px solid var(--bordure); }
  .barre-outils button { min-width: 2.2rem; }
  .barre-outils .actif { border-color: var(--encre); color: var(--encre-texte); }
  .titre { margin-right: 0.3rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 24ch; }
  .numero { width: 3.2rem; text-align: center; font-variant-numeric: tabular-nums; }
  .sur, .zoom { color: var(--texte-doux); font-variant-numeric: tabular-nums; }
  .zoom { min-width: 4ch; text-align: center; }
  .espace { flex: 1; }
  .confirmer { display: inline-flex; align-items: center; gap: 0.3rem; }
  .corps { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr; }
  .corps.avec-panneau { grid-template-columns: 1fr minmax(18rem, 24rem); }
  @media (max-width: 760px) {
    .corps.avec-panneau { grid-template-columns: 1fr; grid-template-rows: 1fr auto; }
  }
  .scene {
    overflow: auto; background: #2b2f36; padding: 1rem 0 2.5rem; outline: none; touch-action: pan-x pan-y;
    /* « safe center » : zoomée plus large que la scène, la page reste visible jusqu'à son bord
       gauche (avec « center », ce bord sortait de la zone qu'on peut faire défiler). */
    display: flex; flex-direction: column; align-items: safe center; gap: 1rem;
  }
  .page { flex: none; background: #fff; box-shadow: 0 2px 12px rgba(0, 0, 0, 0.45); }
  .page canvas { display: block; }
  .message { color: #e6e6e6; text-align: center; margin-top: 25vh; max-width: 40rem; padding: 0 1rem; }
  .aide {
    position: fixed; bottom: 0.5rem; left: 50%; transform: translateX(-50%); margin: 0;
    padding: 0.2rem 0.6rem; border-radius: 999px; background: rgba(0, 0, 0, 0.55); color: #f0f0f0;
    font-size: 0.8rem; pointer-events: none; white-space: nowrap;
  }
  @media (max-width: 760px) { .aide { display: none; } }
  .panneau { overflow: auto; padding: 0.75rem 1rem; border-left: 1px solid var(--bordure); }
  @media (max-width: 760px) {
    .panneau { border-left: none; border-top: 1px solid var(--bordure); max-height: 40vh; }
  }
</style>

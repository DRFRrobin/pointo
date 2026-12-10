<script>
  // Bouton « ? » qui ouvre une petite bulle d'explication, centrée sous lui, par-dessus la page :
  // rien ne bouge autour. Elle se ferme avec Échap, un clic ailleurs, un nouveau clic sur « ? »,
  // ou quand la page défile. Au clavier : Entrée ou Espace sur le « ? ».
  import { tick } from "svelte";

  let { titre = "En savoir plus", children } = $props();
  let ouvert = $state(false);
  let bouton = $state();
  let bulle = $state();
  let position = $state({ gauche: 0, haut: 0, pointe: 0, dessus: false });
  const id = `aide-${Math.random().toString(36).slice(2, 9)}`;

  const MARGE = 8; // écart minimal avec les bords de la fenêtre
  const ECART = 9; // entre le « ? » et la bulle (la pointe s'y loge)

  /** Centre la bulle sous le « ? » (au-dessus s'il manque de place en bas), dans la fenêtre. */
  function placer() {
    if (!bouton || !bulle) return;
    const b = bouton.getBoundingClientRect();
    const largeur = bulle.offsetWidth;
    const hauteur = bulle.offsetHeight;
    const centre = b.left + b.width / 2;
    const gauche = Math.max(MARGE, Math.min(centre - largeur / 2, window.innerWidth - largeur - MARGE));
    const dessus = b.bottom + ECART + hauteur > window.innerHeight - MARGE && b.top - ECART - hauteur > MARGE;
    position = {
      gauche,
      haut: dessus ? b.top - ECART - hauteur : b.bottom + ECART,
      pointe: Math.max(12, Math.min(centre - gauche, largeur - 12)),
      dessus,
    };
  }

  async function basculer() {
    ouvert = !ouvert;
    if (ouvert) {
      await tick();
      placer();
    }
  }

  function fermer() {
    ouvert = false;
  }

  function clicAilleurs(e) {
    if (ouvert && !bulle?.contains(e.target) && !bouton?.contains(e.target)) fermer();
  }

  function clavier(e) {
    if (ouvert && e.key === "Escape") {
      e.stopPropagation();
      fermer();
      bouton?.focus();
    }
  }
</script>

<svelte:window onpointerdown={clicAilleurs} onkeydowncapture={clavier} onresize={fermer} onscrollcapture={() => ouvert && fermer()} />

<button
  type="button"
  class="q"
  class:ouvert
  bind:this={bouton}
  aria-expanded={ouvert}
  aria-controls={id}
  aria-label={titre}
  title={ouvert ? "" : titre}
  onclick={basculer}
>?</button>
{#if ouvert}
  <span
    class="bulle"
    class:dessus={position.dessus}
    {id}
    role="note"
    bind:this={bulle}
    style="left: {position.gauche}px; top: {position.haut}px; --pointe: {position.pointe}px"
  >{@render children?.()}</span>
{/if}

<style>
  .q {
    display: inline-grid; place-items: center; flex: none;
    width: 1.3rem; height: 1.3rem; min-height: 0; padding: 0; border-radius: 50%;
    border: 1px solid var(--bordure); background: var(--surface); box-shadow: none;
    color: var(--texte-doux); font-size: 0.75rem; font-weight: 700; line-height: 1; cursor: pointer;
    vertical-align: middle;
  }
  .q:hover, .q.ouvert { border-color: var(--encre-texte); color: var(--encre-texte); transform: none; }
  /* Par-dessus la page (position fixe) : la ligne du réglage ne bouge pas. */
  .bulle {
    position: fixed; z-index: 400; display: block; box-sizing: border-box;
    width: max-content; max-width: min(20rem, calc(100vw - 16px));
    padding: 0.55rem 0.8rem; border-radius: 10px;
    font-size: 0.86rem; font-weight: 400; line-height: 1.45; text-align: left;
    letter-spacing: normal; text-transform: none; white-space: normal;
    color: var(--texte); background: var(--surface); border: 1px solid var(--bordure);
    box-shadow: 0 8px 28px rgba(16, 24, 40, 0.18);
    user-select: text; cursor: auto;
    animation: apparait var(--vitesse, 0.15s) ease-out;
  }
  :global([data-theme="sombre"]) .bulle, :global([data-theme="contraste"]) .bulle { background: var(--brume); box-shadow: 0 8px 28px rgba(0, 0, 0, 0.55); }
  @media (prefers-color-scheme: dark) { :global([data-theme="systeme"]) .bulle { background: var(--brume); box-shadow: 0 8px 28px rgba(0, 0, 0, 0.55); } }
  /* Pointe centrée sur le « ? ». */
  .bulle::before {
    content: ""; position: absolute; top: -7px; left: calc(var(--pointe) - 6px);
    width: 12px; height: 12px; background: inherit; transform: rotate(45deg);
    border-left: 1px solid var(--bordure); border-top: 1px solid var(--bordure);
  }
  .bulle.dessus::before { top: auto; bottom: -7px; border: 0; border-right: 1px solid var(--bordure); border-bottom: 1px solid var(--bordure); }
  .bulle :global(p) { margin: 0 0 0.35rem; }
  .bulle :global(p:last-child) { margin: 0; }
  @keyframes apparait { from { opacity: 0; transform: translateY(-3px); } }
  @media (prefers-reduced-motion: reduce) { .bulle { animation: none; } }
</style>

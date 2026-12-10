<script>
  // Boutons de la fenêtre (Réduire, Agrandir / Niveau inférieur, Fermer), à droite de la barre
  // bleue : la fenêtre n'a plus de barre de titre Windows. Mêmes tailles, icônes et couleurs que
  // ceux de Windows 11 (Fermer rougit au survol). Sous Windows 11, le bouton Agrandir est doublé
  // d'une petite fenêtre native invisible (module tauri-plugin-snap-layout, repérée par l'id
  // « fenetre-agrandir ») : son survol ouvre les dispositions d'ancrage et c'est Windows qui
  // agrandit ou restaure au clic. Le survol arrive alors par la classe « is-hovered ».
  import { onMount } from "svelte";
  import { reduireFenetre, basculerAgrandissement, fermerFenetre, suivreFenetre } from "./lib/api.js";
  import { libellesFenetre } from "./lib/fenetre.js";
  import { reglages } from "./lib/reglages.svelte.js";

  // `copie` : double posé au-dessus d'une fenêtre modale (lib/bandeauModal.js), sans l'id que suit
  // le module des dispositions d'ancrage (le vrai bouton Agrandir reste dessous, à la même place).
  let { copie = false } = $props();

  const l = $derived(libellesFenetre(reglages.langue));

  let agrandie = $state(false);
  let active = $state(true);

  onMount(() => {
    let arret = () => {};
    let fini = false;
    suivreFenetre((a, b) => {
      agrandie = a;
      active = b;
      document.documentElement.dataset.fenetre = a ? "agrandie" : "normale";
    }).then((f) => (fini ? f() : (arret = f)));
    return () => {
      fini = true;
      arret();
    };
  });
</script>

<!-- Hors de l'ordre de tabulation, comme les boutons de Windows (le clavier a Alt+F4, Win+↑/↓). -->
<div class="fenetre" class:inactive={!active} class:copie role="group" aria-label={l.fenetre} translate="no">
  <button tabindex="-1" data-fenetre="reduire" onclick={reduireFenetre} title={l.reduire} aria-label={l.reduire}>
    <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M0 5.5h10" /></svg>
  </button>
  <button
    id={copie ? undefined : "fenetre-agrandir"}
    tabindex="-1"
    data-fenetre="agrandir"
    onclick={basculerAgrandissement}
    title={agrandie ? l.niveauInferieur : l.agrandir}
    aria-label={agrandie ? l.niveauInferieur : l.agrandir}
  >
    {#if agrandie}
      <svg viewBox="0 0 10 10" aria-hidden="true"><rect x="0.5" y="2.5" width="7" height="7" rx="1" /><path d="M2.5 2.5V1.5a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-1" /></svg>
    {:else}
      <svg viewBox="0 0 10 10" aria-hidden="true"><rect x="0.5" y="0.5" width="9" height="9" rx="1" /></svg>
    {/if}
  </button>
  <button tabindex="-1" class="fermer-fenetre" data-fenetre="fermer" onclick={fermerFenetre} title={l.fermer} aria-label={l.fermer}>
    <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M0.5 0.5l9 9M9.5 0.5l-9 9" /></svg>
  </button>
</div>

<style>
  .fenetre {
    display: flex;
    align-self: stretch;
    flex-shrink: 0;
    /* Collés au bord droit et en haut de la fenêtre, comme ceux de Windows. */
    margin-right: calc(-1 * clamp(0.75rem, 2vw, 1.5rem));
    margin-left: 0.25rem;
  }
  .fenetre.copie {
    margin: 0;
    height: 100%;
  }
  button {
    width: 46px;
    display: grid;
    place-items: center;
    padding: 0;
    margin: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    color: inherit;
    box-shadow: none;
    transform: none;
    cursor: default;
    transition: background-color 0.1s linear, color 0.1s linear;
  }
  svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1;
    shape-rendering: geometricPrecision;
  }
  button:hover,
  button:global(.is-hovered) {
    background: color-mix(in srgb, currentColor 12%, transparent);
  }
  button:active {
    background: color-mix(in srgb, currentColor 20%, transparent);
  }
  .fermer-fenetre:hover {
    background: #c42b1c;
    color: #fff;
  }
  .fermer-fenetre:active {
    background: color-mix(in srgb, #c42b1c 88%, #fff);
    color: #fff;
  }
  /* Fenêtre en arrière-plan : icônes atténuées, comme dans Windows. */
  .inactive button:not(:hover):not(:global(.is-hovered)) svg {
    opacity: 0.5;
  }
</style>

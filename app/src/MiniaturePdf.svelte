<script>
  // Miniature de la première page d'un PDF joint (dessinée sur le PC par pdf.js).
  import { onMount } from "svelte";
  import { premierePage } from "./lib/pdf.js";

  let { charger, nom = "PDF" } = $props();
  let image = $state(null);
  let echec = $state(false);

  onMount(() => {
    charger()
      .then((octets) => premierePage(octets, 240))
      .then((u) => (image = u))
      .catch(() => (echec = true));
  });
</script>

<span class="miniature-pdf">
  {#if image}
    <img src={image} alt="Première page de {nom}" />
  {:else}
    <span class="vide" aria-hidden="true">{echec ? "PDF" : "…"}</span>
  {/if}
  <span class="badge">PDF</span>
</span>

<style>
  .miniature-pdf { position: relative; display: block; width: 7rem; }
  img { display: block; width: 100%; border-radius: 4px; border: 1px solid var(--bordure); background: #fff; }
  .vide {
    display: flex; align-items: center; justify-content: center; height: 9rem; border-radius: 4px;
    border: 1px solid var(--bordure); background: var(--brume); color: var(--texte-doux); font-weight: 600;
  }
  .badge {
    position: absolute; top: 0.3rem; left: 0.3rem; padding: 0 0.35rem; border-radius: 4px;
    background: #c62828; color: #fff; font-size: 0.7rem; font-weight: 700; letter-spacing: 0.03em;
  }
</style>

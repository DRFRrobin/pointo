<script>
  // Choix exclusif en boutons accolés (vues du registre, « À payer / Calendrier », « Catégories /
  // Tiers »…). Le fond du choix glisse d'un bouton à l'autre. `options` : [[valeur, libellé, compteur?]].
  import { crossfade } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";

  let { options = [], valeur, onchoisir = () => {}, etiquette = "", large = false } = $props();
  const [envoyer, recevoir] = crossfade({ duration: () => duree(200) });
</script>

<div class="segments" class:large role="group" aria-label={etiquette}>
  {#each options as [v, libelle, nombre] (v)}
    <button type="button" class:actif={valeur === v} aria-pressed={valeur === v} onclick={() => onchoisir(v)}>
      {#if valeur === v}<span class="fond" in:recevoir={{ key: "fond" }} out:envoyer={{ key: "fond" }}></span>{/if}
      <span class="libelle">{libelle}{#if nombre != null}{" "}<small>{nombre}</small>{/if}</span>
    </button>
  {/each}
</div>

<style>
  .segments {
    display: inline-flex; max-width: 100%; padding: 2px; gap: 2px; border-radius: 9px;
    border: 1px solid var(--bordure); background: color-mix(in srgb, var(--brume) 70%, var(--surface));
  }
  .segments.large { display: flex; }
  .large button { flex: 1 1 auto; padding-inline: 0.5rem; }
  .large .libelle { display: block; overflow: hidden; text-overflow: ellipsis; }
  button {
    position: relative; isolation: isolate; border: 0; border-radius: 7px; background: transparent; box-shadow: none; transform: none;
    padding: var(--esp-bouton); font-size: 0.92rem; color: var(--texte); min-width: 0;
  }
  button:hover { transform: none; box-shadow: none; }
  button:not(.actif):hover { background: color-mix(in srgb, var(--encre) 10%, transparent); }
  button.actif { color: var(--sur-encre); }
  .fond { position: absolute; inset: 0; z-index: -1; border-radius: inherit; background: var(--encre); }
  .libelle { white-space: nowrap; }
  small { opacity: 0.75; }
</style>

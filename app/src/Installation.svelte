<script>
  // Pointo en ligne : l'installer sur l'écran d'accueil, le bureau ou le Dock.
  import Icone from "./Icone.svelte";
  import { appareil, installer } from "./lib/appareil.svelte.js";
  import { etapesInstallation, estIos } from "./lib/installer.js";

  /** `replie` : un bouton d'abord, les étapes ensuite (écran de démarrage). */
  let { replie = false } = $props();
  let ouvert = $state(false);
  const etapes = etapesInstallation(navigator);
</script>

{#if appareil.installee}
  {#if !replie}<p class="fait"><Icone nom="coche" /> Pointo est installé sur cet appareil.</p>{/if}
{:else if appareil.invite}
  <button class:primaire={!replie} class="installer" onclick={installer}><Icone nom="telephone" taille="1.3em" /> Installer Pointo sur cet appareil</button>
{:else}
  {#if replie}
    <button class="installer" aria-expanded={ouvert} onclick={() => (ouvert = !ouvert)}><Icone nom="telephone" taille="1.3em" /> {estIos(navigator) ? "Ajouter à l'écran d'accueil" : "Installer Pointo sur cet appareil"}</button>
  {/if}
  {#if ouvert || !replie}
    <ol>
      {#each etapes as e}<li>{e}</li>{/each}
    </ol>
  {/if}
{/if}

<style>
  .installer { display: inline-flex; align-items: center; gap: 0.5rem; }
  .fait { display: flex; align-items: center; gap: 0.5rem; margin: 0; color: var(--succes); font-weight: 600; }
  ol { margin: 0.8rem 0 0; padding-left: 1.4rem; display: grid; gap: 0.5rem; }
</style>

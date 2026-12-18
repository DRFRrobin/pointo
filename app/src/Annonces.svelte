<script>
  // Confirmation brève en haut de l'écran (lib/annonces.svelte.js). Elle se ferme seule, sauf tant
  // que la souris est dessus ou que son bouton a le focus ; une erreur reste plus longtemps.
  import { fly } from "svelte/transition";
  import { annonce, fermerAnnonce } from "./lib/annonces.svelte.js";
  import { duree } from "./lib/reglages.svelte.js";
  import Icone from "./Icone.svelte";

  let retenue = $state(false);
  $effect(() => {
    annonce.id;
    if (!annonce.texte || retenue) return;
    const t = setTimeout(fermerAnnonce, annonce.genre === "erreur" ? 12000 : 6000);
    return () => clearTimeout(t);
  });
  function agir() {
    const f = annonce.action?.faire;
    retenue = false;
    fermerAnnonce();
    f?.();
  }
</script>

<div class="annonces" aria-live={annonce.genre === "erreur" ? "assertive" : "polite"}>
  {#if annonce.texte}
    {#key annonce.id}
      <div
        class="annonce {annonce.genre}"
        role={annonce.genre === "erreur" ? "alert" : "status"}
        in:fly={{ y: -14, duration: duree(220) }}
        out:fly={{ y: -10, duration: duree(140) }}
        onpointerenter={() => (retenue = true)}
        onpointerleave={() => (retenue = false)}
        onfocusin={() => (retenue = true)}
        onfocusout={() => (retenue = false)}
      >
        <span class="signe" aria-hidden="true"><Icone nom={annonce.genre === "erreur" ? "alerte" : annonce.genre === "info" ? "info" : "coche"} taille="1em" /></span>
        <span class="texte">{annonce.texte}</span>
        {#if annonce.action}<button class="action" onclick={agir}>{annonce.action.libelle}</button>{/if}
        <button class="fermer" onclick={() => { retenue = false; fermerAnnonce(); }} aria-label="Fermer" title="Fermer"><Icone nom="fermer" taille="0.95em" /></button>
      </div>
    {/key}
  {/if}
</div>

<style>
  .annonces {
    position: fixed; top: calc(var(--haut-bandeau) + 0.6rem); left: 50%; transform: translateX(-50%); z-index: 75;
    display: grid; justify-items: center; pointer-events: none; width: max-content; max-width: calc(100vw - 1.5rem);
  }
  .annonce {
    grid-area: 1 / 1; pointer-events: auto; display: flex; align-items: center; gap: 0.6rem; max-width: 40rem;
    padding: 0.45rem 0.5rem 0.45rem 0.7rem; border-radius: 12px; font-size: 0.93rem;
    background: var(--surface); color: var(--texte); border: 1px solid var(--bordure);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.22);
  }
  .signe { display: grid; place-items: center; flex: none; width: 1.5rem; height: 1.5rem; border-radius: 50%; color: #fff; background: #2e7d32; }
  .info .signe { background: var(--encre); color: var(--sur-encre); }
  .erreur .signe { background: #c62828; }
  .succes .signe :global(path) { stroke-dasharray: 24; animation: dessiner calc(var(--vitesse) * 2) ease-out both; }
  @keyframes dessiner { from { stroke-dashoffset: 24; } to { stroke-dashoffset: 0; } }
  .texte { overflow-wrap: anywhere; }
  button { box-shadow: none; transform: none; }
  .action { flex: none; font-weight: 600; color: var(--encre-texte); background: color-mix(in srgb, var(--encre) 10%, transparent); border-color: transparent; }
  .fermer { flex: none; display: grid; place-items: center; padding: 0.3rem; border: 0; background: none; color: var(--texte-doux); }
</style>

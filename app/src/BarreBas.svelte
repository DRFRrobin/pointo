<script>
  // Pointo en ligne, téléphone et tablette : les écrans de tous les jours sous le pouce.
  import Icone from "./Icone.svelte";
  import { appareil } from "./lib/appareil.svelte.js";

  let { onglet, tiroirOuvert = false, lectureSeule = false, boutonMenu = $bindable(), onaller, onnouveau, onmenu } = $props();
  let boutonNouveau = $state();

  const ECRANS = {
    accueil: ["Accueil", "accueil"], registre: ["Registre", "registre"], echeances: ["Échéancier", "echeancier"],
    rapports: ["Rapports", "rapports"], budgets: ["Budgets", "budgets"],
  };
  const gauche = $derived(appareil.telephone ? ["accueil", "registre"] : ["accueil", "registre", "echeances"]);
  const droite = $derived(appareil.telephone ? ["echeances"] : ["rapports", "budgets"]);
</script>

{#snippet entree(code)}
  {@const [libelle, icone] = ECRANS[code]}
  <button class="onglet" class:actif={onglet === code && !tiroirOuvert} aria-current={onglet === code ? "page" : undefined} onclick={() => onaller(code)}>
    <Icone nom={icone} taille="1.45rem" /><span>{libelle}</span>
  </button>
{/snippet}

<nav class="barre-bas" aria-label="Écrans">
  {#each gauche as code}{@render entree(code)}{/each}
  {#if !lectureSeule}
    <button class="ajouter" bind:this={boutonNouveau} onclick={() => onnouveau(boutonNouveau)} aria-haspopup="menu" aria-label="Nouveau"><Icone nom="plus" taille="1.7rem" /></button>
  {/if}
  {#each droite as code}{@render entree(code)}{/each}
  <button class="onglet menu" class:actif={tiroirOuvert} bind:this={boutonMenu} aria-expanded={tiroirOuvert} aria-controls="navigation" onclick={onmenu}>
    <Icone nom={tiroirOuvert ? "fermer" : "gerer"} taille="1.45rem" /><span>Menu</span>
  </button>
</nav>

<style>
  .barre-bas {
    flex: none; display: flex; align-items: center; justify-content: space-around; gap: 0.2rem; z-index: 40;
    padding: 0.25rem max(0.4rem, env(safe-area-inset-right)) calc(0.25rem + env(safe-area-inset-bottom)) max(0.4rem, env(safe-area-inset-left));
    background: var(--surface); border-top: 1px solid var(--bordure);
  }
  button { box-shadow: none; transform: none; border: 0; }
  button:hover { box-shadow: none; transform: none; }
  .onglet {
    flex: 1 1 0; min-width: 0; max-width: 8rem; min-height: 3.1rem; display: grid; justify-items: center; align-content: center; gap: 0.1rem;
    padding: 0.2rem; border-radius: 10px; background: none; color: var(--texte-doux); font-size: 0.72rem;
  }
  .onglet span { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .onglet.actif { color: var(--encre-texte); font-weight: 650; background: color-mix(in srgb, var(--encre) 13%, transparent); }
  .ajouter { flex: none; display: grid; place-items: center; width: 3.2rem; height: 3.2rem; margin: 0 0.3rem; padding: 0; border-radius: 50%; background: var(--encre); color: var(--sur-encre); }
  .ajouter:active { scale: 0.94; }
</style>

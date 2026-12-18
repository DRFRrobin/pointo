<script>
  // Guide intégré (F1 ou bouton « ? ») : panneau latéral, recherche hors ligne sans accents.
  import { fly, fade } from "svelte/transition";
  import { tick } from "svelte";
  import { versionWeb } from "./lib/web.js";
  import { chercher, RUBRIQUES } from "./lib/guide.js";
  import { duree } from "./lib/reglages.svelte.js";
  import Icone from "./Icone.svelte";

  let { onglet, rubrique = null, onfermer, onvisite, onaide, onraccourcis } = $props();
  let recherche = $state("");
  let champ = $state(null);
  const resultats = $derived(chercher(recherche, onglet, versionWeb));
  const ici = $derived(new Set(RUBRIQUES.filter((r) => r.onglets.includes(onglet)).map((r) => r.id)));
  let ouverte = $state(null);
  // Rubrique demandée par la recherche universelle : dépliée et amenée à l'écran.
  $effect(() => {
    if (!rubrique) return;
    ouverte = rubrique;
    tick().then(() => document.getElementById(`guide-${rubrique}`)?.scrollIntoView({ block: "start" }));
  });
  $effect(() => {
    champ?.focus();
  });
</script>

<div class="voile" transition:fade={{ duration: duree(150) }} onclick={onfermer} aria-hidden="true"></div>
<aside class="guide" role="dialog" aria-modal="true" aria-label="Guide de Pointo" transition:fly={{ x: 40, duration: duree(220) }}>
  <div class="tete">
    <h2>Guide</h2>
    <button class="mini" onclick={onfermer} aria-label="Fermer le guide">Fermer</button>
  </div>
  <input
    type="search"
    bind:this={champ}
    bind:value={recherche}
    placeholder="Rechercher : rapprocher, échéance, devise…"
    aria-label="Rechercher dans le guide"
  />
  {#if onvisite || onaide || onraccourcis}
    <div class="lancer">
      {#if onvisite}<button class="visite" onclick={onvisite}><Icone nom="visite" taille="1.05em" /> Visite guidée</button>{/if}
      {#if onraccourcis}<button onclick={onraccourcis}><Icone nom="clavier" taille="1.05em" /> Raccourcis clavier</button>{/if}
      {#if onaide}
        <button class="ia" onclick={() => onaide(recherche.trim())} title="Poser votre question à l'IA : elle connaît ce guide et vos comptes">
          <Icone nom="assistant" taille="1.05em" /> Demander de l'aide à l'IA
        </button>
      {/if}
    </div>
  {/if}
  {#if !resultats.length}
    <p class="aide">Aucune rubrique ne contient « {recherche} ».</p>
  {/if}
  <div class="liste">
    {#each resultats as r (r.id)}
      {@const deplie = recherche.trim() !== "" || ouverte === r.id || (ouverte === null && ici.has(r.id))}
      <section id="guide-{r.id}" class:ici={ici.has(r.id)}>
        <button class="titre lien" aria-expanded={deplie} onclick={() => (ouverte = deplie ? "" : r.id)}>
          <span class="fleche" class:deplie aria-hidden="true"><Icone nom="suivant" taille="0.9em" /></span> {r.titre}
          {#if ici.has(r.id) && !recherche}<small>cet écran</small>{/if}
        </button>
        {#if deplie}
          <div transition:fly={{ y: -4, duration: duree(150) }}>
            {#each r.texte as p}<p>{p}</p>{/each}
          </div>
        {/if}
      </section>
    {/each}
  </div>
</aside>

<style>
  /* Sous le bandeau du haut, qui reste visible et utilisable (boutons de la fenêtre). */
  .voile {
    position: fixed;
    inset: var(--haut-bandeau) 0 0 0;
    z-index: 80;
    background: rgba(0, 0, 0, 0.25);
  }
  .guide {
    position: fixed;
    top: var(--haut-bandeau);
    right: 0;
    bottom: 0;
    z-index: 90;
    width: min(26rem, 100vw);
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    padding: 1rem;
    background: var(--surface);
    color: var(--texte);
    border-left: 1px solid var(--bordure);
    box-shadow: -12px 0 32px rgba(0, 0, 0, 0.2);
  }
  .tete {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h2 {
    margin: 0;
  }
  .liste {
    overflow-y: auto;
    overscroll-behavior: contain;
    flex: 1;
  }
  section {
    border-bottom: 1px solid var(--brume);
    padding: 0.3rem 0;
  }
  section.ici .titre {
    font-weight: 700;
  }
  .titre {
    width: 100%;
    text-align: left;
    color: var(--texte) !important;
    padding: 0.35rem 0.2rem !important;
    font-weight: 600;
  }
  .fleche { display: inline-grid; transition: rotate var(--vitesse); }
  .fleche.deplie { rotate: 90deg; }
  .titre small {
    margin-left: 0.4rem;
    font-weight: 500;
    color: var(--encre-texte);
  }
  p {
    margin: 0.35rem 0.2rem 0.6rem 1.2rem;
    line-height: 1.45;
  }
  .aide {
    color: var(--texte-doux);
  }
  .lancer { display: flex; flex-wrap: wrap; gap: 0.45rem; }
  .lancer button { display: inline-flex; align-items: center; gap: 0.4rem; }
</style>

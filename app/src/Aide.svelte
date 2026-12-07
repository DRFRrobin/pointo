<script>
  // Bouton « ? » qui déplie une explication sous le réglage (au clavier aussi : Entrée ou
  // Espace). Les textes longs des Paramètres sont rangés ici pour garder les pages courtes.
  let { titre = "En savoir plus", children } = $props();
  let ouvert = $state(false);
  const id = `aide-${Math.random().toString(36).slice(2, 9)}`;
</script>

<button
  type="button"
  class="q"
  class:ouvert
  aria-expanded={ouvert}
  aria-controls={id}
  aria-label={titre}
  title={titre}
  onclick={() => (ouvert = !ouvert)}
>?</button>
{#if ouvert}
  <div class="bulle" {id} role="note">{@render children?.()}</div>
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
  .bulle {
    flex-basis: 100%; width: 100%; box-sizing: border-box; margin: 0.4rem 0;
    font-size: 0.86rem; font-weight: 400; color: var(--texte-doux); line-height: 1.45;
    background: color-mix(in srgb, var(--encre) 6%, var(--surface));
    border-left: 3px solid var(--encre); border-radius: 0 6px 6px 0; padding: 0.45rem 0.7rem;
  }
  .bulle :global(p) { margin: 0 0 0.35rem; }
  .bulle :global(p:last-child) { margin: 0; }
</style>

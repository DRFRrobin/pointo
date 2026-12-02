<script>
  // Histogramme mensuel en SVG : une ou deux barres par mois (dépenses / revenus), en
  // centimes, valeurs absolues. Clic sur un mois : `onchoisir(groupe, index)`.
  import { montantCourt } from "./lib/format.js";

  let {
    groupes = [], // [{ libelle, valeurs: [centimes, …] }]
    series = ["Montant"], // noms des séries, dans l'ordre des valeurs
    hauteur = 170,
    devise = "€",
    actif = null,
    titre = "Histogramme",
    onchoisir = null,
  } = $props();

  let largeur = $state(600);
  let survol = $state(null);
  const bas = 20;
  const haut = 8;
  const max = $derived(Math.max(1, ...groupes.flatMap((g) => g.valeurs.map((v) => Math.abs(v)))));
  const pas = $derived(groupes.length ? largeur / groupes.length : largeur);
  const barre = $derived(Math.max(3, Math.min(28, (pas * 0.7) / Math.max(1, series.length))));
  const h = (v) => (Math.abs(v) * (hauteur - bas - haut)) / max;
  const courte = (l) => (largeur / Math.max(1, groupes.length) < 46 ? l.split(" ")[0].slice(0, 3) : l.split(" ")[0]);
</script>

<figure class="barres" bind:clientWidth={largeur}>
  {#if groupes.length}
    <svg width={largeur} height={hauteur} viewBox="0 0 {largeur} {hauteur}" role="img" aria-label={titre}>
      <line x1="0" x2={largeur} y1={hauteur - bas} y2={hauteur - bas} class="axe" />
      {#each groupes as g, i}
        {@const x0 = i * pas + (pas - barre * series.length) / 2}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <g
          class="groupe"
          class:actif={actif === i}
          class:cliquable={!!onchoisir}
          role={onchoisir ? "button" : undefined}
          tabindex={onchoisir ? 0 : undefined}
          aria-label="{g.libelle} : {g.valeurs.map((v, k) => `${series[k]} ${montantCourt(v)} ${devise}`).join(', ')}"
          onpointerenter={() => (survol = i)}
          onpointerleave={() => (survol = null)}
          onclick={() => onchoisir?.(g, i)}
          onkeydown={(e) => (e.key === "Enter" || e.key === " ") && onchoisir?.(g, i)}
        >
          <rect x={i * pas} y="0" width={pas} height={hauteur - bas} class="fond" />
          {#each g.valeurs as v, k}
            <rect x={x0 + k * barre} y={hauteur - bas - h(v)} width={barre - 2} height={h(v)} rx="2" class="serie-{k}" />
          {/each}
          <text x={i * pas + pas / 2} y={hauteur - 5} text-anchor="middle">{courte(g.libelle)}</text>
        </g>
      {/each}
    </svg>
    {#if survol != null}
      <div class="bulle" style:left="{Math.min(Math.max(survol * pas + pas / 2, 80), largeur - 80)}px">
        <small>{groupes[survol].libelle}</small>
        {#each groupes[survol].valeurs as v, k}<span><i class="pastille serie-{k}"></i>{series[k]} : <strong>{montantCourt(v)} {devise}</strong></span>{/each}
      </div>
    {/if}
    {#if series.length > 1}
      <p class="legende">{#each series as s, k}<span><i class="pastille serie-{k}"></i>{s}</span>{/each}</p>
    {/if}
  {:else}
    <p class="vide">Pas encore de données.</p>
  {/if}
</figure>

<style>
  .barres { position: relative; margin: 0; width: 100%; min-width: 0; }
  svg { display: block; overflow: visible; }
  .axe { stroke: var(--bordure); }
  .fond { fill: transparent; }
  .groupe:hover .fond, .groupe.actif .fond { fill: color-mix(in srgb, var(--encre) 7%, transparent); }
  .groupe.cliquable { cursor: pointer; }
  .groupe:focus-visible { outline: 2px solid var(--encre-texte); }
  .serie-0 { fill: var(--crayon); background: var(--crayon); opacity: 0.85; }
  .serie-1 { fill: var(--succes); background: var(--succes); opacity: 0.85; }
  .serie-2 { fill: var(--encre); background: var(--encre); }
  text { font-size: 11px; fill: var(--texte-doux); }
  .bulle {
    position: absolute; top: 0; transform: translateX(-50%); pointer-events: none; display: grid; gap: 0.1rem;
    padding: 0.25rem 0.55rem; border-radius: 6px; background: var(--surface); border: 1px solid var(--bordure);
    box-shadow: var(--ombre); font-size: 0.85rem; white-space: nowrap;
  }
  .bulle small { color: var(--texte-doux); }
  .pastille { display: inline-block; width: 0.6rem; height: 0.6rem; border-radius: 2px; margin-right: 0.3rem; }
  .legende { display: flex; gap: 1rem; margin: 0.3rem 0 0; font-size: 0.85rem; color: var(--texte-doux); }
  .vide { color: var(--texte-doux); margin: 0; }
</style>

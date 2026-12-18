<script>
  // Histogramme mensuel en SVG : une ou plusieurs séries par mois, côte à côte ou empilées
  // (`empile`), en centimes, valeurs absolues. Graduations discrètes, ligne de référence en
  // pointillé (moyenne…), bulle au survol. Clic sur un mois : `onchoisir(groupe, index)`.
  import { montantCourt, symbole } from "./lib/format.js";
  import { couleur as couleurSerie, graduations } from "./lib/graphiques.js";

  let {
    groupes = [], // [{ libelle, valeurs: [centimes, …] }]
    series = ["Montant"], // noms des séries, dans l'ordre des valeurs
    couleurs = null, // couleurs CSS des séries (par défaut : la palette)
    empile = false,
    reference = null, // { centimes, libelle } : ligne en pointillé
    hauteur = 190,
    devise = "€",
    actif = null,
    titre = "Histogramme",
    onchoisir = null,
  } = $props();

  let largeur = $state(600);
  let survol = $state(null);
  const bas = 20;
  const haut = 14;
  const gauche = 44;
  const teinte = (k) => couleurs?.[k] ?? couleurSerie(k);
  const cumul = (g) => g.valeurs.reduce((s, v) => s + Math.abs(v), 0);
  const max = $derived(
    Math.max(
      1,
      Math.abs(reference?.centimes ?? 0),
      ...groupes.map((g) => (empile ? cumul(g) : Math.max(0, ...g.valeurs.map((v) => Math.abs(v))))),
    ),
  );
  const ticks = $derived(graduations(max));
  const utile = $derived(largeur - gauche);
  const pas = $derived(groupes.length ? utile / groupes.length : utile);
  const colonnes = $derived(empile ? 1 : Math.max(1, series.length));
  const barre = $derived(Math.max(4, Math.min(28, (pas * 0.7) / colonnes)));
  const h = (v) => (Math.abs(v) * (hauteur - bas - haut)) / max;
  const y = (v) => hauteur - bas - h(v);
  const courte = (l) => (pas < 46 ? l.split(" ")[0].slice(0, 3) : l.split(" ")[0]);
  // Segments dessinés : position et hauteur de chaque valeur ; 2 px d'écart entre segments empilés.
  function segments(g) {
    let base = 0;
    return g.valeurs.map((v, k) => {
      const hv = h(v);
      if (empile) {
        const s = { x: (pas - barre) / 2, y: hauteur - bas - base - hv, hauteur: Math.max(0, hv - (base ? 2 : 0)), k };
        base += hv;
        return s;
      }
      return { x: (pas - barre * colonnes) / 2 + k * barre, y: hauteur - bas - hv, hauteur: hv, k };
    });
  }
  const dernier = (g) => g.valeurs.reduce((d, v, k) => (v ? k : d), -1);
  // Barre au bout arrondi (haut), base carrée ; segment du milieu : rectangle.
  function forme(s, arrondi) {
    const l = barre - 2;
    if (!arrondi) return `M${s.x},${s.y}h${l}v${s.hauteur}h-${l}Z`;
    const r = Math.min(4, l / 2, s.hauteur);
    return `M${s.x},${s.y + s.hauteur}V${s.y + r}q0,-${r} ${r},-${r}h${l - 2 * r}q${r},0 ${r},${r}V${s.y + s.hauteur}Z`;
  }
</script>

<figure class="barres" bind:clientWidth={largeur}>
  {#if groupes.length}
    <svg width={largeur} height={hauteur} viewBox="0 0 {largeur} {hauteur}" role="img" aria-label={titre}>
      {#each ticks as t}
        <line x1={gauche} x2={largeur} y1={y(t)} y2={y(t)} class="grille" />
        <text x={gauche - 6} y={y(t) + 4} text-anchor="end">{montantCourt(t, false)}</text>
      {/each}
      <line x1={gauche} x2={largeur} y1={hauteur - bas} y2={hauteur - bas} class="axe" />
      {#each groupes as g, i}
        {@const fin = dernier(g)}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <g
          class="groupe"
          class:actif={actif === i}
          class:cliquable={!!onchoisir}
          transform="translate({gauche + i * pas} 0)"
          role={onchoisir ? "button" : undefined}
          tabindex={onchoisir ? 0 : undefined}
          aria-label="{g.libelle} : {g.valeurs.map((v, k) => `${series[k]} ${montantCourt(Math.abs(v))} ${symbole(devise)}`).join(', ')}"
          onpointerenter={() => (survol = i)}
          onpointerleave={() => (survol = null)}
          onclick={() => onchoisir?.(g, i)}
          onkeydown={(e) => (e.key === "Enter" || e.key === " ") && onchoisir?.(g, i)}
        >
          <rect x="0" y="0" width={pas} height={hauteur - bas} class="fond" />
          <g class="colonne" style:--rang={i} style:transform-origin="0 {hauteur - bas}px">
            {#each segments(g) as s}
              {#if s.hauteur > 0}<path d={forme(s, !empile || s.k === fin)} style:fill={teinte(s.k)} />{/if}
            {/each}
          </g>
          <text x={pas / 2} y={hauteur - 5} text-anchor="middle">{courte(g.libelle)}</text>
        </g>
      {/each}
      {#if reference?.centimes}
        <line x1={gauche} x2={largeur} y1={y(reference.centimes)} y2={y(reference.centimes)} class="reference" />
        <text x={largeur} y={y(reference.centimes) - 5} text-anchor="end" class="libelle-reference">{reference.libelle} {montantCourt(Math.abs(reference.centimes), false)} {symbole(devise)}</text>
      {/if}
    </svg>
    {#if survol != null}
      {@const cx = gauche + survol * pas + pas / 2}
      <!-- À côté de la colonne survolée, du côté où il y a de la place : les barres restent visibles. -->
      <div class="bulle" class:a-gauche={cx > largeur / 2} style:left="{cx > largeur / 2 ? cx - pas / 2 - 4 : cx + pas / 2 + 4}px">
        <small>{groupes[survol].libelle}</small>
        {#each groupes[survol].valeurs as v, k}
          {#if v || !empile}<span><i class="pastille" style:background={teinte(k)}></i><span translate="no">{series[k]}</span> : <strong>{montantCourt(Math.abs(v))} {symbole(devise)}</strong></span>{/if}
        {/each}
        {#if empile}<span class="total">Total : <strong>{montantCourt(cumul(groupes[survol]))} {symbole(devise)}</strong></span>{/if}
      </div>
    {/if}
    {#if series.length > 1}
      <p class="legende">{#each series as s, k}<span><i class="pastille" style:background={teinte(k)}></i><span translate="no">{s}</span></span>{/each}</p>
    {/if}
  {:else}
    <p class="vide">Pas encore de données.</p>
  {/if}
</figure>

<style>
  .barres { position: relative; margin: 0; width: 100%; min-width: 0; }
  svg { display: block; overflow: visible; }
  .axe { stroke: var(--bordure); }
  .grille { stroke: var(--grille); }
  .reference { stroke: var(--texte-doux); stroke-width: 1.5; stroke-dasharray: 6 4; pointer-events: none; }
  .libelle-reference { fill: var(--texte-doux); font-size: 11px; paint-order: stroke; stroke: var(--surface); stroke-width: 4px; stroke-linejoin: round; }
  .fond { fill: transparent; }
  .colonne { animation: pousse calc(var(--vitesse) * 2.4) cubic-bezier(0.2, 0.8, 0.3, 1) both; animation-delay: calc(var(--rang) * var(--vitesse) * 0.12); }
  @keyframes pousse { from { transform: scaleY(0); } to { transform: none; } }
  .groupe:hover .fond, .groupe.actif .fond { fill: color-mix(in srgb, var(--encre) 7%, transparent); }
  .groupe.cliquable { cursor: pointer; }
  .groupe:focus-visible { outline: 2px solid var(--encre-texte); }
  text { font-size: 11px; fill: var(--texte-doux); font-variant-numeric: tabular-nums; }
  .bulle {
    position: absolute; top: 0; pointer-events: none; display: grid; gap: 0.1rem;
    padding: 0.25rem 0.55rem; border-radius: 6px; background: var(--surface); border: 1px solid var(--bordure);
    box-shadow: var(--ombre); font-size: 0.85rem; white-space: nowrap; z-index: 2;
  }
  .bulle small { color: var(--texte-doux); }
  .bulle.a-gauche { transform: translateX(-100%); }
  .bulle .total { border-top: 1px solid var(--bordure); padding-top: 0.1rem; }
  .pastille { display: inline-block; width: 0.6rem; height: 0.6rem; border-radius: 2px; margin-right: 0.3rem; }
  .legende { display: flex; flex-wrap: wrap; gap: 0.3rem 1rem; margin: 0.3rem 0 0; font-size: 0.85rem; color: var(--texte-doux); }
  .vide { color: var(--texte-doux); margin: 0; }
</style>

<script>
  // Courbe de solde (prévision, patrimoine…) dessinée en SVG : une aire au-dessus ou sous zéro,
  // la ligne du zéro, un repère sur le point le plus bas, une bulle au survol. Les valeurs sont
  // en centimes. Clic sur un point : `onchoisir(point, index)`.
  import { montantCourt, symbole, dateFr } from "./lib/format.js";
  import { graduations } from "./lib/graphiques.js";

  let {
    points = [], // [{ libelle?, date?, centimes }]
    hauteur = 160,
    devise = "€",
    repere = null, // index à marquer (point bas)
    seuil = null, // centimes : ligne d'alerte (découvert autorisé…)
    titre = "Courbe",
    onchoisir = null,
  } = $props();

  let largeur = $state(600);
  let survol = $state(null);
  const marge = { haut: 12, bas: 22, gauche: 48, droite: 10 };

  const valeurs = $derived(points.map((p) => p.centimes));
  const min = $derived(Math.min(0, ...valeurs, seuil ?? 0));
  const max = $derived(Math.max(0, ...valeurs, 1));
  const x = (i) => marge.gauche + (points.length > 1 ? (i * (largeur - marge.gauche - marge.droite)) / (points.length - 1) : 0);
  const y = (v) => marge.haut + ((max - v) * (hauteur - marge.haut - marge.bas)) / (max - min || 1);
  const trace = $derived(points.map((p, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(p.centimes).toFixed(1)}`).join(""));
  const aire = $derived(points.length ? `${trace}L${x(points.length - 1).toFixed(1)},${y(0).toFixed(1)}L${x(0).toFixed(1)},${y(0).toFixed(1)}Z` : "");
  const libelle = (p) => p.libelle ?? dateFr(p.date);
  // Quelques étiquettes en bas (début, milieu, fin).
  const etiquettes = $derived(points.length ? [0, Math.floor((points.length - 1) / 2), points.length - 1].filter((v, i, t) => t.indexOf(v) === i) : []);
  const negatif = $derived(min < 0);
  // Graduations au-dessus et au-dessous de zéro.
  const ticks = $derived([...graduations(max), ...graduations(-min).map((v) => -v)]);

  function bouger(e) {
    if (!points.length) return;
    const r = e.currentTarget.getBoundingClientRect();
    const px = ((e.clientX - r.left) / r.width) * largeur;
    const i = Math.round(((px - marge.gauche) / (largeur - marge.gauche - marge.droite)) * (points.length - 1));
    survol = Math.max(0, Math.min(points.length - 1, i));
  }
</script>

<figure class="courbe" bind:clientWidth={largeur}>
  {#if points.length}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
    <svg
      width={largeur}
      height={hauteur}
      viewBox="0 0 {largeur} {hauteur}"
      role="img"
      aria-label="{titre} : de {montantCourt(valeurs[0])} {symbole(devise)} à {montantCourt(valeurs.at(-1))} {symbole(devise)}, minimum {montantCourt(Math.min(...valeurs))} {symbole(devise)}"
      onpointermove={bouger}
      onpointerleave={() => (survol = null)}
      onclick={() => survol != null && onchoisir?.(points[survol], survol)}
      class:cliquable={!!onchoisir}
    >
      {#each ticks as t}
        <line x1={marge.gauche} x2={largeur - marge.droite} y1={y(t)} y2={y(t)} class="grille" />
        <text x={marge.gauche - 6} y={y(t) + 4} text-anchor="end">{montantCourt(t, false)}</text>
      {/each}
      {#if negatif}
        <rect x={marge.gauche} y={y(0)} width={largeur - marge.gauche - marge.droite} height={Math.max(0, hauteur - marge.bas - y(0))} class="zone-negative" />
      {/if}
      <path d={aire} class="aire" />
      <line x1={marge.gauche} x2={largeur - marge.droite} y1={y(0)} y2={y(0)} class="zero" />
      {#if seuil != null}
        <line x1={marge.gauche} x2={largeur - marge.droite} y1={y(seuil)} y2={y(seuil)} class="seuil" />
      {/if}
      <path d={trace} class="ligne" pathLength="1" />
      <circle cx={x(points.length - 1)} cy={y(valeurs.at(-1))} r="4" class="point" />
      {#if repere != null && points[repere]}
        <circle cx={x(repere)} cy={y(points[repere].centimes)} r="4.5" class="repere" />
      {/if}
      {#each etiquettes as i}
        <text x={x(i)} y={hauteur - 6} text-anchor={i === 0 ? "start" : i === points.length - 1 ? "end" : "middle"}>{libelle(points[i])}</text>
      {/each}
      {#if survol != null}
        <line x1={x(survol)} x2={x(survol)} y1={marge.haut} y2={hauteur - marge.bas} class="curseur" />
        <circle cx={x(survol)} cy={y(points[survol].centimes)} r="4" class="point" />
      {/if}
    </svg>
    {#if survol != null}
      <div class="bulle" style:left="{Math.min(Math.max(x(survol), 70), largeur - 70)}px">
        <small>{libelle(points[survol])}</small>
        <strong class:negatif={points[survol].centimes < 0}>{montantCourt(points[survol].centimes)} {symbole(devise)}</strong>
      </div>
    {/if}
  {:else}
    <p class="vide">Pas encore de données.</p>
  {/if}
</figure>

<style>
  .courbe { position: relative; margin: 0; width: 100%; min-width: 0; }
  svg { display: block; overflow: visible; touch-action: none; }
  svg.cliquable { cursor: pointer; }
  .aire { fill: color-mix(in srgb, var(--serie-1) 12%, transparent); animation: apparaitre calc(var(--vitesse) * 4) ease-out; }
  .grille { stroke: var(--grille); }
  .ligne { fill: none; stroke-linecap: round; stroke: var(--serie-1); stroke-width: 2; stroke-linejoin: round; animation: tracer calc(var(--vitesse) * 4) ease-out; }
  /* Le trait se dessine de gauche à droite ; les tirets ne servent que pendant l'animation. */
  @keyframes tracer { from { stroke-dasharray: 1; stroke-dashoffset: 1; } to { stroke-dasharray: 1; stroke-dashoffset: 0; } }
  .zero { stroke: var(--texte-doux); stroke-width: 1; stroke-dasharray: 2 3; opacity: 0.7; }
  .seuil { stroke: var(--crayon); stroke-width: 1; stroke-dasharray: 5 4; }
  .zone-negative { fill: color-mix(in srgb, var(--crayon) 8%, transparent); }
  .repere { fill: var(--crayon); stroke: var(--surface); stroke-width: 2; }
  .point { fill: var(--serie-1); stroke: var(--surface); stroke-width: 2; }
  .curseur { stroke: var(--texte-doux); stroke-width: 1; opacity: 0.5; }
  text { font-size: 11px; fill: var(--texte-doux); font-variant-numeric: tabular-nums; }
  .bulle {
    position: absolute; top: 0; transform: translateX(-50%); pointer-events: none; z-index: 2;
    display: grid; justify-items: center; padding: 0.2rem 0.5rem; border-radius: 6px;
    background: var(--surface); border: 1px solid var(--bordure); box-shadow: var(--ombre); font-size: 0.85rem; white-space: nowrap;
  }
  .bulle small { color: var(--texte-doux); }
  .negatif { color: var(--crayon); }
  .vide { color: var(--texte-doux); margin: 0; }
</style>

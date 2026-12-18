<script>
  // Répartition d'un total (dépenses du mois…) en anneau ou en barre : les parts viennent de
  // `regrouper` (lib/graphiques.js). Survol : la part au centre (anneau) ou dans la bulle ;
  // clic sur une part ou sa légende : `onchoisir(part)`.
  import { montantCourt, symbole } from "./lib/format.js";
  import { couleur } from "./lib/graphiques.js";

  let {
    parts = [], // [{ libelle, centimes, part, rang, detail? }]
    total = 0, // centimes (valeur absolue)
    devise = "€",
    forme = "anneau", // "anneau" | "barre"
    titre = "Répartition",
    onchoisir = null,
  } = $props();

  let survol = $state(null);
  const R = 60;
  const C = 2 * Math.PI * R;
  // Début de chaque part sur le cercle (en longueur d'arc), avec un petit écart entre elles.
  const arcs = $derived.by(() => {
    let debut = 0;
    return parts.map((p) => {
      const longueur = p.part * C;
      const a = { debut, longueur: Math.max(0.5, longueur - (parts.length > 1 ? 2 : 0)) };
      debut += longueur;
      return a;
    });
  });
  const pct = (p) => `${Math.round(p.part * 100)} %`;
  const actif = $derived(survol != null ? parts[survol] : null);
  const aria = $derived(`${titre} : ${parts.map((p) => `${p.libelle} ${montantCourt(Math.abs(p.centimes), false)} ${symbole(devise)} (${pct(p)})`).join(", ")}`);
</script>

<figure class="repartition forme-{forme}">
  {#if !parts.length}
    <p class="vide">Pas encore de dépenses.</p>
  {:else if forme === "anneau"}
    <svg viewBox="0 0 150 150" width="150" height="150" role="img" aria-label={aria}>
      <g transform="rotate(-90 75 75)" fill="none">
        {#each parts as p, i}
          <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
          <circle
            cx="75" cy="75" r={R}
            stroke-width={survol === i ? 22 : 18}
            style:stroke={couleur(p.rang)}
            stroke-dasharray="{arcs[i].longueur} {C}"
            stroke-dashoffset={-arcs[i].debut}
            class:attenue={survol != null && survol !== i}
            class:cliquable={!!onchoisir}
            onpointerenter={() => (survol = i)}
            onpointerleave={() => (survol = null)}
            onclick={() => onchoisir?.(p)}
          />
        {/each}
      </g>
      <text x="75" y="68" text-anchor="middle" class="petit">{actif ? pct(actif) : "Dépensé"}</text>
      <text x="75" y="88" text-anchor="middle" class="fort">{montantCourt(actif ? Math.abs(actif.centimes) : total, false)} {symbole(devise)}</text>
    </svg>
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="barre" role="img" aria-label={aria}>
      {#each parts as p, i}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <span
          style:flex-grow={p.part}
          style:background={couleur(p.rang)}
          class:attenue={survol != null && survol !== i}
          class:cliquable={!!onchoisir}
          onpointerenter={() => (survol = i)}
          onpointerleave={() => (survol = null)}
          onclick={() => onchoisir?.(p)}
        ></span>
      {/each}
    </div>
  {/if}
  {#if parts.length}
    <ul class="legende">
      {#each parts as p, i}
        <li class:actif={survol === i}>
          <button
            class="lien"
            onpointerenter={() => (survol = i)}
            onpointerleave={() => (survol = null)}
            onfocus={() => (survol = i)}
            onblur={() => (survol = null)}
            onclick={() => onchoisir?.(p)}
            title={p.detail ? p.detail.join(", ") : undefined}
          >
            <i class="pastille" style:background={couleur(p.rang)}></i>
            <span class="nom" translate="no">{p.libelle}</span>
            <span class="valeur">{montantCourt(Math.abs(p.centimes), false)} {symbole(devise)}</span>
            <span class="pct">{pct(p)}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</figure>

<style>
  .repartition { margin: 0; display: grid; gap: 0.75rem; align-items: center; min-width: 0; }
  .forme-anneau { grid-template-columns: auto minmax(0, 1fr); }
  .forme-anneau .vide { grid-column: 1 / -1; }
  svg { display: block; overflow: visible; animation: eclore calc(var(--vitesse) * 2.6) cubic-bezier(0.2, 0.8, 0.3, 1); }
  @keyframes eclore { from { opacity: 0; transform: rotate(-40deg) scale(0.86); } to { opacity: 1; transform: none; } }
  circle { transition: stroke-width var(--vitesse), opacity var(--vitesse); }
  .cliquable { cursor: pointer; }
  .attenue { opacity: 0.35; }
  .petit { font-size: 12px; fill: var(--texte-doux); }
  .fort { font-size: 17px; font-weight: 600; fill: var(--texte); font-variant-numeric: tabular-nums; }
  .barre { transform-origin: left; animation: pousser calc(var(--vitesse) * 2.6) ease-out; display: flex; gap: 2px; height: 1.4rem; }
  .barre span { min-width: 3px; height: 100%; transition: opacity var(--vitesse); }
  .barre span:first-child { border-radius: 4px 0 0 4px; }
  .barre span:last-child { border-radius: 0 4px 4px 0; }
  .barre span:only-child { border-radius: 4px; }
  .legende { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.15rem; min-width: 0; }
  .legende button {
    width: 100%; display: grid; grid-template-columns: auto minmax(0, 1fr) auto 3.2rem; gap: 0.5rem; align-items: center;
    padding: 0.2rem 0.3rem; border-radius: 6px; color: var(--texte); text-decoration: none; font-size: 0.92rem;
  }
  .legende li.actif button { background: color-mix(in srgb, var(--encre) 8%, transparent); }
  .pastille { width: 0.7rem; height: 0.7rem; border-radius: 2px; }
  .nom { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: left; }
  .valeur, .pct { font-variant-numeric: tabular-nums; text-align: right; }
  .pct { color: var(--texte-doux); }
  .vide { color: var(--texte-doux); margin: 0; }
</style>

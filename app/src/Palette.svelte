<script>
  import { versionWeb } from "./lib/web.js";
  // Recherche universelle (Ctrl+K) : aller à un écran ou à un compte, lancer une action
  // (« rapprocher Livret A », « nouvelle échéance »), ou retrouver une opération dans tous les
  // comptes. Flèches pour choisir, Entrée pour ouvrir, Échap pour fermer.
  import { onMount, tick } from "svelte";
  import { rechercherOperations } from "./lib/api.js";
  import { dateFr } from "./lib/format.js";
  import { classer, retenir } from "./lib/recherche.js";
  import { t as traduire } from "./lib/traduction.js";
  import Icone from "./Icone.svelte";

  let { entrees = [], onfermer = () => {}, onoperation = () => {} } = $props();

  let texte = $state("");
  let actif = $state(0);
  let operations = $state([]);
  let champ = $state();
  let dialogue = $state();
  let liste = $state();

  // Dernières entrées utilisées, retenues sur ce PC : seulement leur code (« ecran:rapports »).
  const CLE_RECENTES = "pointo.recherche.recentes";
  const recentes = (() => {
    try {
      const l = JSON.parse(localStorage.getItem(CLE_RECENTES) ?? "[]");
      return Array.isArray(l) ? l : [];
    } catch {
      return [];
    }
  })();
  const resultats = $derived.by(() => {
    const trouves = classer(entrees, texte, { recentes, traduire });
    const ops = operations.map((o) => ({
      groupe: "Opérations",
      icone: "registre",
      libelle: `${o.tiers || o.memo || "(sans tiers)"}`,
      detail: `${dateFr(o.date)} · ${o.compte}${o.categorie ? ` · ${o.categorie}` : ""}`,
      montant: o.montant,
      negatif: o.centimes < 0,
      faire: () => onoperation(o),
    }));
    return [...trouves, ...ops];
  });

  let minuterie;
  $effect(() => {
    const t = texte.trim();
    actif = 0; // le meilleur résultat est toujours en tête
    clearTimeout(minuterie);
    if (t.length < 2) {
      operations = [];
      return;
    }
    minuterie = setTimeout(async () => {
      try {
        const r = await rechercherOperations(t);
        if (texte.trim() === t) operations = r;
      } catch {
        operations = [];
      }
    }, 180);
  });
  $effect(() => {
    if (actif >= resultats.length) actif = Math.max(0, resultats.length - 1);
  });

  onMount(() => {
    dialogue?.showModal();
    champ?.focus();
  });

  async function deplacer(n) {
    if (!resultats.length) return;
    actif = (actif + n + resultats.length) % resultats.length;
    await tick();
    liste?.querySelector(`[data-i="${actif}"]`)?.scrollIntoView({ block: "nearest" });
  }

  function choisir(i) {
    const r = resultats[i];
    if (!r) return;
    try {
      localStorage.setItem(CLE_RECENTES, JSON.stringify(retenir(recentes, r.cle)));
    } catch {
      // Sans conséquence : la liste des dernières entrées ne change pas.
    }
    dialogue?.close();
    r.faire();
  }

  function touche(e) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      deplacer(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      deplacer(-1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      choisir(actif);
    }
  }
</script>

<dialog class="palette" bind:this={dialogue} onclose={onfermer} aria-label="Rechercher et aller à">
  <div class="saisie">
    <svg viewBox="0 0 24 24" width="1.2em" height="1.2em" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d="M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.5 15.5 20 20" /></svg>
    <input
      bind:this={champ}
      bind:value={texte}
      onkeydown={touche}
      placeholder="Que cherchez-vous ? Un écran, un réglage, un compte, une opération…"
      aria-label="Rechercher"
      role="combobox"
      aria-expanded="true"
      aria-controls="palette-resultats"
      aria-activedescendant={resultats.length ? `palette-${actif}` : undefined}
      autocomplete="off"
    />
    <kbd>Échap</kbd>
  </div>
  <ul id="palette-resultats" role="listbox" bind:this={liste}>
    {#each resultats as r, i}
      {#if i === 0 || resultats[i - 1].groupe !== r.groupe}
        <li class="groupe" role="presentation">{r.groupe}</li>
      {/if}
      <li
        id="palette-{i}"
        data-i={i}
        role="option"
        aria-selected={i === actif}
        class:actif={i === actif}
        onmousemove={() => (actif = i)}
        onclick={() => choisir(i)}
        onkeydown={() => {}}
      >
        <span class="icone"><Icone nom={r.icone ?? "suivant"} /></span>
        <span class="libelle">{r.libelle}{#if r.detail}<small>{r.detail}</small>{/if}</span>
        {#if r.montant}<span class="montant" class:negatif={r.negatif}>{r.montant}</span>{/if}
        {#if r.raccourci}<kbd>{r.raccourci}</kbd>{/if}
      </li>
    {:else}
      <li class="vide" role="presentation">{versionWeb ? "Rien trouvé. Essayez un autre mot : « budget », « échéance », « thème », le nom d'un tiers…" : "Rien trouvé. Essayez un autre mot : « budget », « sauvegarde », « thème », le nom d'un tiers…"}</li>
    {/each}
  </ul>
  <p class="aide"><kbd>↑</kbd> <kbd>↓</kbd> choisir · <kbd>Entrée</kbd> ouvrir · une opération se trouve par son tiers, son mémo, son n° de chèque ou sa catégorie</p>
</dialog>

<style>
  dialog.palette {
    width: min(40rem, calc(100vw - 2rem));
    max-height: min(32rem, calc(100vh - 6rem));
    margin: 5rem auto auto;
    padding: 0;
    border: 1px solid var(--bordure);
    border-radius: 14px;
    background: var(--surface);
    color: var(--texte);
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.35);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  dialog.palette:not([open]) { display: none; }
  dialog::backdrop { background: rgba(10, 14, 30, 0.35); }
  .saisie { display: flex; align-items: center; gap: 0.6rem; padding: 0.75rem 1rem; border-bottom: 1px solid var(--bordure); color: var(--texte-doux); }
  .saisie input { flex: 1; border: 0; background: transparent; font-size: 1.05rem; color: var(--texte); outline: none; box-shadow: none; padding: 0.2rem 0; }
  ul { list-style: none; margin: 0; padding: 0.35rem; overflow-y: auto; overscroll-behavior: contain; flex: 1; }
  li[role="option"] {
    display: flex; align-items: center; gap: 0.75rem; padding: 0.45rem 0.7rem; border-radius: 8px; cursor: pointer;
  }
  li.actif { background: color-mix(in srgb, var(--encre) 14%, transparent); }
  .icone { display: grid; place-items: center; flex: none; width: 1.8rem; height: 1.8rem; border-radius: 8px; color: var(--texte-doux); background: var(--brume); transition: background var(--vitesse), color var(--vitesse); }
  li.actif .icone { background: var(--encre); color: var(--sur-encre); }
  .libelle { flex: 1; min-width: 0; display: grid; }
  .libelle small { color: var(--texte-doux); font-size: 0.82rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .groupe { padding: 0.5rem 0.7rem 0.2rem; font-size: 0.7rem; font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--texte-doux); }
  .vide { padding: 1rem; color: var(--texte-doux); text-align: center; }
  .montant { font-variant-numeric: tabular-nums; }
  .negatif { color: var(--crayon); }
  kbd {
    font: inherit; font-size: 0.75rem; padding: 0 0.35rem; border: 1px solid var(--bordure); border-bottom-width: 2px;
    border-radius: 4px; color: var(--texte-doux); background: var(--papier);
  }
  .aide { margin: 0; padding: 0.5rem 1rem; border-top: 1px solid var(--bordure); font-size: 0.78rem; color: var(--texte-doux); }
</style>

<script>
  import { onMount } from "svelte";
  import { listeCategories, creerCategorie, renommerCategorie, fusionnerCategories, supprimerCategorie } from "./lib/api.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {} } = $props();

  let categories = $state([]);
  let erreur = $state("");
  let nouveau = $state({ nom: "", parent: null, nature: "depense" });
  let renomme = $state(null); // { id, nom }
  let fusion = $state(null); // { source, cible }

  const racines = $derived(categories.filter((c) => c.parent_id === null));
  const enfants = (id) => categories.filter((c) => c.parent_id === id);

  async function charger() {
    try {
      categories = await listeCategories();
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(charger);
  $effect(() => {
    rafraichir;
    charger();
  });

  async function agir(f) {
    erreur = "";
    try {
      await f();
      await charger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<h2>Catégories</h2>
<p><small>Deux niveaux : une catégorie et ses sous-catégories. Fusionner deux catégories bascule toutes les opérations et lignes de ventilation de la première vers la seconde.</small></p>
{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

{#if !lectureSeule}
  <div class="barre carte">
    <input placeholder="Nom de la catégorie" bind:value={nouveau.nom} />
    <select bind:value={nouveau.parent}>
      <option value={null}>Catégorie de premier niveau</option>
      {#each racines as r}<option value={r.id}>Sous-catégorie de « {r.nom} »</option>{/each}
    </select>
    {#if nouveau.parent === null}
      <select bind:value={nouveau.nature}><option value="depense">Dépense</option><option value="revenu">Revenu</option></select>
    {/if}
    <button class="primaire" onclick={() => agir(async () => { await creerCategorie(nouveau.parent, nouveau.nom, nouveau.nature); nouveau.nom = ""; })}>Ajouter</button>
  </div>
{/if}

<ul>
  {#each racines as r}
    {@render ligne(r)}
    <ul>{#each enfants(r.id) as e}{@render ligne(e)}{/each}</ul>
  {/each}
</ul>

{#snippet ligne(c)}
  <li>
    {#if renomme?.id === c.id}
      <input bind:value={renomme.nom} />
      <button class="primaire" onclick={() => agir(async () => { await renommerCategorie(c.id, renomme.nom); renomme = null; })}>OK</button>
      <button onclick={() => (renomme = null)}>Annuler</button>
    {:else}
      <strong>{c.nom}</strong> <small>({c.nature === "revenu" ? "revenu" : "dépense"}, {c.usages} utilisation(s))</small>
      {#if !lectureSeule}
        <button class="mini" onclick={() => (renomme = { id: c.id, nom: c.nom })}>Renommer</button>
        <button class="mini" onclick={() => (fusion = { source: c.id, cible: null })}>Fusionner dans…</button>
        {#if c.usages === 0 && !enfants(c.id).length}
          <button class="mini danger" onclick={() => agir(() => supprimerCategorie(c.id))}>Supprimer</button>
        {/if}
      {/if}
    {/if}
    {#if fusion?.source === c.id}
      <select bind:value={fusion.cible}>
        <option value={null}>Choisir la catégorie conservée</option>
        {#each categories.filter((x) => x.id !== c.id) as x}<option value={x.id}>{x.libelle}</option>{/each}
      </select>
      <button class="primaire" disabled={fusion.cible === null} onclick={() => agir(async () => { await fusionnerCategories(c.id, fusion.cible); fusion = null; })}>Fusionner</button>
      <button onclick={() => (fusion = null)}>Annuler</button>
    {/if}
  </li>
{/snippet}

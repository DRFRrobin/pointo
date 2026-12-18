<script>
  import { enFiches } from "./lib/fiches.js";
  import { sansDoublon } from "./lib/garde.js";
  import { onMount, tick } from "svelte";
  import { annoncerAnnulable } from "./lib/annonces.svelte.js";
  import Aide from "./Aide.svelte";
  import { versionWeb } from "./lib/web.js";
  import Icone from "./Icone.svelte";
  import { listeRegles, listeCategories, enregistrerRegle, supprimerRegle } from "./lib/api.js";
  import ChoixCategorie from "./ChoixCategorie.svelte";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {} } = $props();

  let regles = $state([]);
  let categories = $state([]);
  let erreur = $state("");
  const neuve = () => ({ id: 0, champ: "libelle", operateur: "contient", valeur: "", categorie_id: null, tiers: "", priorite: 100 });
  let edition = $state(neuve());
  let champValeur = $state();
  let filtre = $state("");
  const normal = (s) => String(s ?? "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  const visibles = $derived(regles.filter((r) => normal(`${r.valeur} ${nomCategorie(r.categorie_id)} ${r.tiers}`).includes(normal(filtre.trim()))));
  async function modifier(r) {
    edition = { ...r };
    await tick();
    champValeur?.focus();
    champValeur?.scrollIntoView({ block: "nearest" });
  }
  function enregistrer() {
    const message = edition.id ? "Règle modifiée." : "Règle ajoutée.";
    return agir(async () => { await enregistrerRegle(edition); edition = neuve(); }, message);
  }

  async function charger() {
    try {
      [regles, categories] = await Promise.all([listeRegles(), listeCategories()]);
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(charger);
  $effect(() => {
    rafraichir;
    charger();
  });

  const nomCategorie = (id) => categories.find((c) => c.id === id)?.libelle ?? "";
  const OPERATEURS = { contient: "contient", commence_par: "commence par", egal_a: "est égal à" };

  const agir = sansDoublon(agirSansGarde);

  async function agirSansGarde(f, message = "") {
    erreur = "";
    try {
      await f();
      if (message) annoncerAnnulable(message);
      await charger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<div class="entete-page">
  <h2>Règles</h2>
  <span class="aide-titre"><Aide titre="À propos des règles">« Si le tiers (ou le libellé bancaire) contient X, alors catégorie Y et tiers Z. » La règle de priorité la plus basse gagne. Elles s'appliquent à la saisie (si aucune catégorie n'est choisie) et à l'import.</Aide></span>
  {#if regles.length > 8}<input type="search" placeholder="Filtrer les règles" aria-label="Filtrer les règles" bind:value={filtre} />{/if}
</div>
{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

{#if !lectureSeule}
  <form class="champs-ligne carte" class:edition={edition.id} onsubmit={(e) => { e.preventDefault(); enregistrer(); }}>
    <label>Si
      <select bind:value={edition.champ}><option value="libelle">le tiers ou le libellé</option><option value="memo">le mémo</option></select>
    </label>
    <label>Condition
      <select bind:value={edition.operateur}>{#each Object.entries(OPERATEURS) as [k, v]}<option value={k}>{v}</option>{/each}</select>
    </label>
    <label>Texte <input placeholder="CARREFOUR" bind:value={edition.valeur} bind:this={champValeur} /></label>
    <label>alors, catégorie
      <ChoixCategorie {categories} bind:value={edition.categorie_id} vide="(pas de catégorie)" />
    </label>
    <label>et tiers <input placeholder="facultatif" bind:value={edition.tiers} /></label>
    <label title="La règle de priorité la plus basse gagne">Priorité <input type="number" bind:value={edition.priorite} style="width:5rem" /></label>
    <button class="primaire" disabled={!edition.valeur.trim()}>{edition.id ? "Enregistrer" : "Ajouter"}</button>
    {#if edition.id}<button type="button" onclick={() => (edition = neuve())}>Annuler</button>{/if}
  </form>
{/if}

<table {@attach enFiches}>
  <thead><tr><th>Priorité</th><th>Condition</th><th>Catégorie</th><th>Tiers</th><th></th></tr></thead>
  <tbody>
    {#each visibles as r (r.id)}
      <tr class:choisie={edition.id === r.id}>
        <td>{r.priorite}</td>
        <td>{r.champ === "memo" ? "Mémo" : "Libellé"} {OPERATEURS[r.operateur]} « {r.valeur} »</td>
        <td>{nomCategorie(r.categorie_id)}</td>
        <td>{r.tiers}</td>
        <td class="montant">
          {#if !lectureSeule}
            <button class="mini" onclick={() => modifier(r)}>Modifier</button>
            <button class="mini danger" onclick={() => agir(() => supprimerRegle(r.id), "Règle supprimée.")}>Supprimer</button>
          {/if}
        </td>
      </tr>
    {:else}
      <tr><td colspan="5"><div class="ecran-vide"><Icone nom="regles" taille="2rem" />
        <p>{regles.length ? "Aucune règle ne correspond." : versionWeb ? "Aucune règle pour l'instant. Exemple : si le libellé contient « CARREFOUR », alors catégorie Courses." : "Aucune règle pour l'instant. Exemple : si le libellé contient « CARREFOUR », alors catégorie Courses. Après un import, Pointo vous en propose d'après vos choix."}</p></div></td></tr>
    {/each}
  </tbody>
</table>

<style>
  .edition { border-color: var(--encre); }
  .choisie { background: color-mix(in srgb, var(--encre) 10%, transparent); }
</style>

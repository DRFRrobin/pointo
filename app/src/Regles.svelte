<script>
  import { sansDoublon } from "./lib/garde.js";
  import { onMount } from "svelte";
  import { listeRegles, listeCategories, enregistrerRegle, supprimerRegle } from "./lib/api.js";
  import ChoixCategorie from "./ChoixCategorie.svelte";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {} } = $props();

  let regles = $state([]);
  let categories = $state([]);
  let erreur = $state("");
  const neuve = () => ({ id: 0, champ: "libelle", operateur: "contient", valeur: "", categorie_id: null, tiers: "", priorite: 100 });
  let edition = $state(neuve());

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

  async function agirSansGarde(f) {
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

<h2>Règles d'affectation</h2>
<p><small>« Si le tiers (ou le libellé bancaire) contient X, alors catégorie Y et tiers Z. » La règle de priorité la plus basse gagne. Elles s'appliquent à la saisie (si aucune catégorie n'est choisie) et à l'import.</small></p>
{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

{#if !lectureSeule}
  <div class="barre carte">
    <select bind:value={edition.champ}><option value="libelle">Le tiers / libellé</option><option value="memo">Le mémo</option></select>
    <select bind:value={edition.operateur}>{#each Object.entries(OPERATEURS) as [k, v]}<option value={k}>{v}</option>{/each}</select>
    <input placeholder="texte" bind:value={edition.valeur} />
    <span>→</span>
    <ChoixCategorie {categories} bind:value={edition.categorie_id} vide="(pas de catégorie)" />
    <input placeholder="tiers (facultatif)" bind:value={edition.tiers} />
    <input type="number" title="Priorité" bind:value={edition.priorite} style="width:5rem" />
    <button class="primaire" onclick={() => agir(async () => { await enregistrerRegle(edition); edition = neuve(); })}>
      {edition.id ? "Enregistrer" : "Ajouter"}
    </button>
    {#if edition.id}<button onclick={() => (edition = neuve())}>Annuler</button>{/if}
  </div>
{/if}

<table>
  <thead><tr><th>Priorité</th><th>Condition</th><th>Catégorie</th><th>Tiers</th><th></th></tr></thead>
  <tbody>
    {#each regles as r}
      <tr>
        <td>{r.priorite}</td>
        <td>{r.champ === "memo" ? "Mémo" : "Libellé"} {OPERATEURS[r.operateur]} « {r.valeur} »</td>
        <td>{nomCategorie(r.categorie_id)}</td>
        <td>{r.tiers}</td>
        <td>
          {#if !lectureSeule}
            <button class="mini" onclick={() => (edition = { ...r })}>Modifier</button>
            <button class="mini danger" onclick={() => agir(() => supprimerRegle(r.id))}>Supprimer</button>
          {/if}
        </td>
      </tr>
    {/each}
  </tbody>
</table>

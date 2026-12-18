<script>
  import { sansDoublon } from "./lib/garde.js";
  import { onMount } from "svelte";
  import { detailVirement, enregistrerVirement, supprimerVirement, aujourdHui } from "./lib/api.js";

  let { id, comptes, compteId, onferme, onmodifie } = $props();

  let v = $state(null);
  let erreur = $state("");
  let confirme = $state(false);
  let dialogue;

  const autreDevise = $derived(
    v && comptes.find((c) => c.id === v.compte_source)?.devise !== comptes.find((c) => c.id === v.compte_destination)?.devise,
  );

  onMount(async () => {
    try {
      v = id
        ? await detailVirement(id)
        : {
            id: 0, date: aujourdHui(), compte_source: compteId,
            compte_destination: comptes.find((c) => c.id !== compteId)?.id ?? compteId,
            montant_debite: "", montant_credite: "", memo: "",
          };
    } catch (e) {
      erreur = String(e);
    }
    dialogue?.showModal();
  });

  const enregistrer = sansDoublon(enregistrerSansGarde);

  async function enregistrerSansGarde() {
    erreur = "";
    try {
      await enregistrerVirement(v, confirme);
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }
  const supprimer = sansDoublon(supprimerSansGarde);
  async function supprimerSansGarde() {
    try {
      await supprimerVirement(v.id, confirme);
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<dialog bind:this={dialogue} onclose={onferme}>
  {#if v}
    <h2>{v.id ? "Modifier le virement" : "Nouveau virement"}</h2>
    <p><small>Les deux opérations (sortie et entrée) sont créées, modifiées et supprimées ensemble. Un virement n'est pas une dépense.</small></p>
    <div class="grille">
      <label>Date <input type="date" min="1900-01-01" max="2100-12-31" bind:value={v.date} /></label>
      <label>Depuis
        <select bind:value={v.compte_source}>{#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}</select>
      </label>
      <label>Vers
        <select bind:value={v.compte_destination}>{#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}</select>
      </label>
      <label>Montant envoyé <input class="montant" bind:value={v.montant_debite} placeholder="300,00" /></label>
      {#if autreDevise}
        <label>Montant reçu (autre devise) <input class="montant" bind:value={v.montant_credite} /></label>
      {/if}
      <label>Mémo <input bind:value={v.memo} /></label>
    </div>
    {#if v.id}<label><input type="checkbox" bind:checked={confirme} /> Confirmer si une jambe est rapprochée</label>{/if}
    {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
    <div class="barre">
      <button class="primaire" onclick={enregistrer}>Enregistrer</button>
      {#if v.id}<button onclick={supprimer}>Supprimer</button>{/if}
      <button onclick={() => dialogue.close()}>Fermer</button>
    </div>
  {/if}
</dialog>

<style>
  .grille { display: grid; grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr)); gap: 0.6rem; margin-bottom: 0.5rem; }
  label { display: flex; flex-direction: column; font-size: 0.85rem; gap: 0.15rem; }
</style>

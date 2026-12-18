<script>
  import { sansDoublon } from "./lib/garde.js";
  import { onMount } from "svelte";
  import Icone from "./Icone.svelte";
  import { symbole } from "./lib/format.js";
  import { detailVirement, enregistrerVirement, supprimerVirement, aujourdHui } from "./lib/api.js";

  let { id, comptes, compteId, onferme, onmodifie } = $props();

  let v = $state(null);
  let erreur = $state("");
  let confirme = $state(false);
  let dialogue;

  const deviseDe = (compte) => symbole(comptes.find((c) => c.id === compte)?.devise ?? "");
  // La case n'apparaît que si Pointo refuse faute de confirmation (une des deux opérations est rapprochée).
  const aConfirmer = $derived(confirme || /rapprochée/.test(erreur));
  function inverser() {
    [v.compte_source, v.compte_destination] = [v.compte_destination, v.compte_source];
    [v.montant_debite, v.montant_credite] = [v.montant_credite || v.montant_debite, v.montant_debite];
  }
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
      onmodifie(v.id ? "Virement modifié." : "Virement enregistré.");
    } catch (e) {
      erreur = String(e);
    }
  }
  const supprimer = sansDoublon(supprimerSansGarde);
  async function supprimerSansGarde() {
    try {
      await supprimerVirement(v.id, confirme);
      onmodifie("Virement supprimé.");
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<dialog bind:this={dialogue} onclose={onferme}>
  {#if v}
    <div class="tete-dialogue">
      <h2>{v.id ? "Modifier le virement" : "Nouveau virement"}</h2>
      <button onclick={() => dialogue.close()} aria-label="Fermer" title="Fermer (Échap)"><Icone nom="fermer" /></button>
    </div>
    <p class="doux">Les deux opérations (sortie et entrée) sont créées, modifiées et supprimées ensemble. Un virement n'est pas une dépense.</p>
    <div class="trajet">
      <label>Depuis
        <select bind:value={v.compte_source}>{#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}</select>
      </label>
      <button class="inverser" onclick={inverser} aria-label="Inverser les deux comptes" title="Inverser les deux comptes"><Icone nom="virement" /></button>
      <label>Vers
        <select bind:value={v.compte_destination}>{#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}</select>
      </label>
    </div>
    {#if v.compte_source === v.compte_destination}<p class="erreur">Choisissez deux comptes différents.</p>{/if}
    <div class="grille">
      <label>Date <input type="date" min="1900-01-01" max="2100-12-31" bind:value={v.date} /></label>
      <label>{autreDevise ? "Montant envoyé" : "Montant"} ({deviseDe(v.compte_source)}) <input class="montant" inputmode="decimal" bind:value={v.montant_debite} placeholder="300,00" /></label>
      {#if autreDevise}
        <label>Montant reçu ({deviseDe(v.compte_destination)}) <input class="montant" inputmode="decimal" bind:value={v.montant_credite} /></label>
      {/if}
      <label>Mémo <input bind:value={v.memo} /></label>
    </div>
    {#if v.id && aConfirmer}
      <label class="confirme-rapproche" class:cochee={confirme}>
        <input type="checkbox" bind:checked={confirme} />
        <span><strong>Opération rapprochée.</strong> Je confirme vouloir la modifier (le rapprochement ne tombera plus juste).</span>
      </label>
    {/if}
    {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
    <div class="pied-dialogue">
      {#if v.id}<button class="danger" onclick={supprimer}>Supprimer</button>{/if}
      <button class="fin" onclick={() => dialogue.close()}>Fermer</button>
      <button class="primaire" onclick={enregistrer} disabled={v.compte_source === v.compte_destination}>Enregistrer</button>
    </div>
  {/if}
</dialog>

<style>
  .doux { color: var(--texte-doux); margin: 0 0 0.8rem; }
  .trajet { display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr); gap: 0.6rem; align-items: end; margin-bottom: 0.7rem; }
  .inverser { display: grid; place-items: center; padding: 0.4rem; border-radius: 50%; }
  .inverser:hover :global(svg) { rotate: 180deg; }
  .inverser :global(svg) { transition: rotate var(--vitesse); }
  .grille { display: grid; grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr)); gap: 0.6rem; margin-bottom: 0.5rem; }
  label { display: flex; flex-direction: column; font-size: 0.85rem; gap: 0.15rem; }
</style>

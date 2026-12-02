<script>
  // Modifications par l'assistant (onglet « Questions ») : à confirmer, automatiques ou
  // désactivées. Réglage mémorisé sur ce PC, comme le choix de l'IA.
  import { onMount } from "svelte";
  import { modeAssistant, enregistrerModeAssistant, messageErreur } from "./lib/api.js";
  import { MODES } from "./lib/assistant.js";

  let mode = $state("manuel");
  let erreur = $state("");

  onMount(async () => {
    try {
      mode = await modeAssistant();
    } catch (e) {
      erreur = messageErreur(e);
    }
  });

  async function choisir(m) {
    const avant = mode;
    mode = m;
    erreur = "";
    try {
      await enregistrerModeAssistant(m);
    } catch (e) {
      mode = avant;
      erreur = messageErreur(e);
    }
  }
</script>

<section class="carte" id="assistant-modifications">
  <h3>Modifications par l'assistant</h3>
  <p class="aide">
    Dans l'onglet « Questions », l'assistant peut changer des catégories, corriger ou ajouter des opérations, par
    exemple à partir d'un ticket que vous lui donnez.
  </p>
  <div class="modes" role="radiogroup" aria-label="Modifications par l'assistant">
    {#each MODES as [code, libelle, aide]}
      <label class="mode" class:choisi={mode === code}>
        <input type="radio" name="mode-assistant" value={code} checked={mode === code} onchange={() => choisir(code)} />
        <strong>{libelle}</strong>
        <small>{aide}</small>
      </label>
    {/each}
  </div>
  <p class="aide">
    Chaque modification est notée dans le journal d'audit, et une sauvegarde du fichier est faite avant la première
    modification de chaque discussion (dossier « Sauvegardes »).
  </p>
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
</section>

<style>
  .modes { display: grid; grid-template-columns: repeat(auto-fill, minmax(13rem, 1fr)); gap: 0.6rem; }
  .mode {
    display: grid; gap: 0.25rem; cursor: pointer; padding: 0.6rem 0.75rem;
    border: 2px solid var(--bordure); border-radius: var(--rayon);
    transition: border-color var(--vitesse);
  }
  .mode.choisi { border-color: var(--encre-texte); }
  .mode input { position: absolute; opacity: 0; pointer-events: none; }
  .mode:has(input:focus-visible) { outline: 2px solid var(--encre-texte); outline-offset: 2px; }
  .mode small { color: var(--texte-doux); }
  .aide { color: var(--texte-doux); }
</style>

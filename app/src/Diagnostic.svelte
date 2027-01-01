<script>
  // Paramètres › Diagnostic : copie le journal d'erreurs local pour le joindre à un signalement de
  // bug. Le texte est montré en entier : l'utilisateur voit ce qu'il s'apprête à partager.
  import { onMount } from "svelte";
  import { diagnostic, ouvrirPageAide } from "./lib/api.js";
  import Icone from "./Icone.svelte";

  let texte = $state("");
  let copie = $state(false);
  let erreur = $state("");

  async function actualiser() {
    erreur = "";
    try {
      texte = await diagnostic();
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(actualiser);

  async function copier() {
    await actualiser();
    if (erreur) return;
    try {
      await navigator.clipboard.writeText(texte);
      copie = true;
      setTimeout(() => (copie = false), 2000);
    } catch {
      erreur = "Copie impossible : sélectionnez le texte ci-dessous, puis Ctrl+C.";
    }
  }

  async function signaler() {
    erreur = "";
    try {
      await ouvrirPageAide("signaler_bug");
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<section class="carte" id="reglage-diagnostic">
  <div class="actions">
    <button class="primaire" onclick={copier}><Icone nom={copie ? "coche" : "copier"} /> {copie ? "Copié" : "Copier le diagnostic"}</button>
    <button onclick={signaler}>Signaler un bug sur GitHub</button>
  </div>
  <p class="aide">Collez le diagnostic dans votre signalement. Il contient les versions de Pointo et de Windows, la mémoire du PC et les erreurs techniques, jamais vos comptes, vos montants, vos tiers ni vos noms de fichiers.</p>
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  {#if texte}<pre translate="no" tabindex="0" role="region" aria-label="Contenu du diagnostic">{texte}</pre>{/if}
</section>

<style>
  .actions { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.7rem 0; }
  pre {
    margin: 0; padding: 0.7rem 0.8rem; max-height: 22rem; overflow: auto;
    border: 1px solid var(--bordure); border-radius: 8px; background: var(--brume, var(--papier));
    font-size: 0.82rem; line-height: 1.5; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text;
  }
  pre:focus-visible { outline: 2px solid var(--encre-texte); outline-offset: 1px; }
</style>

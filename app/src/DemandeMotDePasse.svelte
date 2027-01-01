<script>
  import { versionWeb } from "./lib/web.js";
  // Ouverture d'un fichier protégé : mot de passe et/ou fichier-clé.
  import SaisieSecret from "./SaisieSecret.svelte";
  import { ouvrirFichier } from "./lib/api.js";

  let { chemin, forcer = false, verrouille = false, onouvert = () => {}, onannuler = () => {} } = $props();

  let secret = $state({ mot_de_passe: "", fichier_cle: null });
  let avecCle = $state(false);
  let erreur = $state("");
  let enCours = $state(false);
  const nom = $derived(chemin.split(/[\\/]/).pop());

  async function ouvrir(ev) {
    ev.preventDefault();
    erreur = "";
    enCours = true;
    try {
      onouvert(await ouvrirFichier(chemin, forcer, { mot_de_passe: secret.mot_de_passe, fichier_cle: avecCle ? secret.fichier_cle : null }));
    } catch (e) {
      erreur = String(e);
    } finally {
      enCours = false;
    }
  }
</script>

<!-- Échap ferme comme « Annuler » ; role="dialog" sur un <div> (un <form> perdrait son rôle). -->
<div class="voile" role="presentation" onkeydown={(e) => { if (e.key === "Escape" && !enCours) { e.stopPropagation(); onannuler(); } }}>
  <div class="boite carte" role="dialog" aria-modal="true" aria-labelledby="titre-mdp">
  <form class="formulaire" onsubmit={ouvrir}>
    <h3 id="titre-mdp">🔒 « {nom} » est protégé</h3>
    {#if verrouille}<p class="doux">Pointo l'a verrouillé après un moment sans activité.</p>{/if}
    <p class="doux">Saisissez son mot de passe{avecCle ? " et choisissez son fichier-clé" : ""}.</p>
    <SaisieSecret bind:secret {avecCle} autofocus />
    {#if versionWeb}
      <p class="doux"><small>Un fichier protégé par un fichier-clé ne s'ouvre que dans l'application Windows.</small></p>
    {:else}
      <label class="case"><input type="checkbox" bind:checked={avecCle} /> Ce fichier s'ouvre avec un fichier-clé</label>
    {/if}
    {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
    <div class="actions">
      <button class="primaire" type="submit" disabled={enCours}>Ouvrir</button>
      <button type="button" onclick={onannuler}>Annuler</button>
    </div>
  </form>
  </div>
</div>

<style>
  .voile { position: fixed; inset: var(--haut-bandeau) 0 0 0; background: rgba(10, 14, 30, 0.45); display: grid; place-items: center; z-index: 50; padding: 1rem; }
  .boite { width: min(28rem, 100%); }
  .formulaire { display: grid; gap: 0.7rem; }
  h3 { margin: 0; }
  .doux { color: var(--texte-doux); margin: 0; }
  .case { display: flex; gap: 0.4rem; align-items: center; font-size: 0.9rem; }
  .actions { display: flex; gap: 0.5rem; }
</style>

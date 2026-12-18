<script>
  import { onMount } from "svelte";
  import {
    fichiersRecents,
    oublierFichierRecent,
    viderFichiersRecents,
    ouvrirFichier,
    ouvrirDemo,
    choisirFichierExistant,
    fichierProtegeEnAttente,
  } from "./lib/api.js";
  import NouveauFichier from "./NouveauFichier.svelte";
  import DemandeMotDePasse from "./DemandeMotDePasse.svelte";
  import { erreurProtege } from "./lib/chiffrement.js";
  import { versionWeb } from "./lib/web.js";

  let { onouvert } = $props();
  let recents = $state([]);
  let erreur = $state("");
  let assistant = $state(false);
  // Fichier protégé dont on attend le mot de passe.
  let protege = $state(null);

  onMount(async () => {
    // Pointo en ligne : le lien « Essayer la démonstration » du site ouvre directement la démo.
    if (versionWeb && new URLSearchParams(location.search).has("demo")) {
      history.replaceState(null, "", location.pathname);
      return demo();
    }
    recents = await fichiersRecents();
    protege = (await fichierProtegeEnAttente().catch(() => null)) ?? null;
  });

  async function essayer(action, chemin = null) {
    erreur = "";
    try {
      const etat = await action();
      if (etat) onouvert(etat);
    } catch (e) {
      if (chemin && erreurProtege(e)) {
        protege = chemin;
        return;
      }
      erreur = String(e);
      recents = await fichiersRecents();
    }
  }

  const nouveau = () => {
    erreur = "";
    assistant = true;
  };
  async function ouvrir() {
    const chemin = await choisirFichierExistant();
    if (chemin) await essayer(() => ouvrirFichier(chemin), chemin);
  }
  const ouvrirRecent = (chemin) => essayer(() => ouvrirFichier(chemin), chemin);
  const demo = () => essayer(ouvrirDemo);

  // La liste ne fait que mémoriser des chemins : la vider ne supprime aucun fichier.
  let confirmerVider = $state(false);
  async function oublier(chemin) {
    erreur = "";
    try {
      recents = await oublierFichierRecent(chemin);
    } catch (e) {
      erreur = String(e);
    }
  }
  async function vider() {
    erreur = "";
    try {
      recents = await viderFichiersRecents();
    } catch (e) {
      erreur = String(e);
    }
    confirmerVider = false;
  }
</script>

{#if protege}
  <DemandeMotDePasse chemin={protege} onouvert={(e) => { protege = null; onouvert(e); }} onannuler={() => (protege = null)} />
{/if}

{#if assistant}
  <NouveauFichier onouvert={onouvert} onannuler={() => (assistant = false)} />
{:else}
<section>
  <h2>Bienvenue dans Pointo</h2>
  <p>Tenez vos comptes, pointez, rapprochez. Tout reste sur votre PC, dans un seul fichier.</p>

  <div class="actions">
    <button class="primaire" onclick={nouveau}>Nouveau fichier de comptes</button>
    <button onclick={ouvrir}>Ouvrir un fichier…</button>
    <button onclick={demo}>Essayer avec des données de démonstration</button>
  </div>

  {#if erreur}<p class="negatif" role="alert">{erreur}</p>{/if}

  {#if recents.length}
    <div class="tete-recents">
      <h3>Fichiers récents</h3>
      {#if !confirmerVider}
        <button class="mini" onclick={() => (confirmerVider = true)}>Vider la liste…</button>
      {/if}
    </div>
    {#if confirmerVider}
      <div class="confirmation" role="alertdialog" aria-label="Vider la liste des fichiers récents">
        <span>Retirer {recents.length > 1 ? `les ${recents.length} fichiers` : "ce fichier"} de la liste ? Les fichiers eux-mêmes ne sont pas supprimés.</span>
        <button class="primaire" onclick={vider}>Vider la liste</button>
        <button onclick={() => (confirmerVider = false)}>Annuler</button>
      </div>
    {/if}
    <ul>
      {#each recents as chemin (chemin)}
        <li>
          <button class="recent" onclick={() => ouvrirRecent(chemin)} title="Ouvrir {chemin}"><span aria-hidden="true">📄</span> {chemin}</button>
          <button
            class="oublier"
            onclick={() => oublier(chemin)}
            title="Retirer de la liste (le fichier n'est pas supprimé)"
            aria-label="Retirer {chemin} de la liste"
          >✕</button>
        </li>
      {/each}
    </ul>
    <p class="aide">✕ retire un fichier de cette liste seulement : il reste sur votre disque.</p>
  {/if}
</section>
{/if}

<style>
  section {
    max-width: 640px;
    margin: 2rem auto;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    margin: 1.5rem 0;
  }
  .actions button {
    padding: 0.55rem 1rem;
  }
  ul {
    list-style: none;
    padding: 0;
  }
  ul {
    display: grid;
    gap: 0.4rem;
  }
  li {
    display: flex;
    gap: 0.4rem;
    align-items: stretch;
  }
  .tete-recents {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;
  }
  .confirmation {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    padding: 0.6rem 0.8rem;
    margin-bottom: 0.6rem;
    border: 1px solid var(--bordure);
    border-left: 4px solid var(--encre);
    border-radius: var(--rayon);
    background: var(--surface);
  }
  .confirmation span {
    flex: 1 1 18rem;
  }
  .oublier {
    flex: none;
    width: 2.2rem;
    padding: 0;
    color: var(--texte-doux);
  }
  .aide {
    color: var(--texte-doux);
    font-size: 0.85rem;
  }
  .recent {
    flex: 1;
    min-width: 0;
    width: 100%;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>

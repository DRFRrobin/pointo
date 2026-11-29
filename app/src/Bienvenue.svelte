<script>
  import { onMount } from "svelte";
  import {
    fichiersRecents,
    nouveauFichier,
    ouvrirFichier,
    ouvrirDemo,
    choisirNouveauFichier,
    choisirFichierExistant,
  } from "./lib/api.js";

  let { onouvert } = $props();
  let recents = $state([]);
  let erreur = $state("");

  onMount(async () => {
    recents = await fichiersRecents();
  });

  async function essayer(action) {
    erreur = "";
    try {
      const etat = await action();
      if (etat) onouvert(etat);
    } catch (e) {
      erreur = String(e);
      recents = await fichiersRecents();
    }
  }

  const nouveau = () =>
    essayer(async () => {
      const chemin = await choisirNouveauFichier();
      return chemin ? nouveauFichier(chemin) : null;
    });
  const ouvrir = () =>
    essayer(async () => {
      const chemin = await choisirFichierExistant();
      return chemin ? ouvrirFichier(chemin) : null;
    });
  const ouvrirRecent = (chemin) => essayer(() => ouvrirFichier(chemin));
  const demo = () => essayer(ouvrirDemo);
</script>

<section>
  <h2>Bienvenue dans Pointo</h2>
  <p>Tenez vos comptes, pointez, rapprochez. Tout reste sur votre PC, dans un seul fichier.</p>

  <div class="actions">
    <button class="principal" onclick={nouveau}>Nouveau fichier de comptes</button>
    <button onclick={ouvrir}>Ouvrir un fichier…</button>
    <button onclick={demo}>Essayer avec des données de démonstration</button>
  </div>

  {#if erreur}<p class="negatif" role="alert">{erreur}</p>{/if}

  {#if recents.length}
    <h3>Fichiers récents</h3>
    <ul>
      {#each recents as chemin}
        <li><button class="lien" onclick={() => ouvrirRecent(chemin)}>{chemin}</button></li>
      {/each}
    </ul>
  {/if}
</section>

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
  button {
    font: inherit;
    padding: 0.55rem 1rem;
    border-radius: 6px;
    border: 1px solid var(--encre);
    background: transparent;
    color: inherit;
    cursor: pointer;
  }
  .principal {
    background: var(--encre);
    color: var(--papier);
  }
  ul {
    list-style: none;
    padding: 0;
  }
  .lien {
    border: none;
    padding: 0.25rem 0;
    color: var(--encre);
    text-decoration: underline;
    text-align: left;
  }
</style>

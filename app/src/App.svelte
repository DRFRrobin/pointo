<script>
  import { onMount } from "svelte";
  import { version, etatFichier, fermerFichier, ouvrirFichier } from "./lib/api.js";
  import Bienvenue from "./Bienvenue.svelte";
  import Accueil from "./Accueil.svelte";
  import Comptes from "./Comptes.svelte";

  let numero = $state("");
  let fichier = $state(null);
  let onglet = $state("accueil");
  let erreur = $state("");

  onMount(async () => {
    numero = await version();
    fichier = await etatFichier();
  });

  async function fermer() {
    fichier = await fermerFichier();
    onglet = "accueil";
  }

  async function reprendreVerrou() {
    erreur = "";
    try {
      fichier = await ouvrirFichier(fichier.chemin, true);
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<header>
  <img src="/logo.svg" alt="" width="32" height="32" />
  <h1>Pointo</h1>
  {#if fichier?.ouvert}
    <span class="fichier">{fichier.nom}{fichier.demo ? " (démonstration)" : ""}</span>
    <nav>
      <button class:actif={onglet === "accueil"} onclick={() => (onglet = "accueil")}>Accueil</button>
      <button class:actif={onglet === "comptes"} onclick={() => (onglet = "comptes")}>Comptes</button>
    </nav>
    <button class="fermer" onclick={fermer}>Fermer le fichier</button>
  {/if}
  <span class="version">v{numero}</span>
</header>

{#if fichier?.ouvert && fichier.lecture_seule}
  <div class="bandeau" role="alert">
    <strong>Lecture seule.</strong> Ce fichier est déjà ouvert ailleurs ({fichier.occupant}). Aucune
    modification n'est possible.
    {#if fichier.chemin}
      <button onclick={reprendreVerrou}>Reprendre la main</button>
      <small>À n'utiliser que si Pointo s'est mal fermé : sinon deux PC écriraient en même temps.</small>
    {/if}
    {#if erreur}<span class="negatif">{erreur}</span>{/if}
  </div>
{/if}

<main>
  {#if !fichier}
    <p>Chargement…</p>
  {:else if !fichier.ouvert}
    <Bienvenue onouvert={(e) => (fichier = e)} />
  {:else if onglet === "accueil"}
    <Accueil />
  {:else}
    <Comptes lectureSeule={fichier.lecture_seule} />
  {/if}
</main>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.75rem 1.25rem;
    background: var(--encre);
    color: var(--papier);
  }
  h1 {
    font-family: "Archivo", sans-serif;
    font-weight: 800;
    font-size: 1.4rem;
    margin: 0;
  }
  .fichier {
    font-weight: 600;
    margin-left: 1rem;
  }
  nav {
    display: flex;
    gap: 0.25rem;
    margin-left: 1rem;
  }
  nav button,
  .fermer {
    background: transparent;
    color: inherit;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 0.3rem 0.75rem;
    cursor: pointer;
    font: inherit;
  }
  nav button.actif {
    background: rgba(255, 255, 255, 0.2);
  }
  .fermer {
    margin-left: auto;
    border-color: rgba(255, 255, 255, 0.5);
  }
  .version {
    opacity: 0.7;
    font-size: 0.85rem;
    margin-left: auto;
  }
  .fermer + .version {
    margin-left: 0;
  }
  .bandeau {
    background: #fff4d6;
    color: #4a3500;
    padding: 0.6rem 1.25rem;
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: center;
  }
  main {
    padding: 1.25rem;
  }
</style>

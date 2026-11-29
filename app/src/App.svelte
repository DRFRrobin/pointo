<script>
  import { onMount } from "svelte";
  import { version } from "./lib/api.js";
  import Accueil from "./Accueil.svelte";

  let numero = $state("");
  onMount(async () => {
    numero = await version();
  });
</script>

<header>
  <img src="/logo.svg" alt="" width="32" height="32" />
  <h1>Pointo</h1>
  <span class="version">v{numero}</span>
</header>

<main>
  <Accueil />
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
  .version {
    opacity: 0.7;
    font-size: 0.85rem;
  }
  main {
    padding: 1.25rem;
  }
</style>

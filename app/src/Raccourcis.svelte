<script>
  // Liste des raccourcis clavier (touche « ? », Guide, Ctrl+K), par écran.
  import { onMount } from "svelte";
  import { versionWeb } from "./lib/web.js";

  let { onfermer = () => {} } = $props();
  let dialogue = $state();
  onMount(() => dialogue?.showModal());

  // En ligne : le navigateur garde Ctrl+N pour lui, et l'import n'existe pas.
  const ABSENTS = versionWeb ? ["Nouvelle opération", "Importer un relevé"] : [];
  const GROUPES = [
    ["Partout", [
      [["Ctrl", "K"], "Rechercher et aller à"],
      [["Ctrl", "N"], "Nouvelle opération"],
      [["Ctrl", "Z"], "Annuler"],
      [["Ctrl", "Y"], "Rétablir"],
      [["Ctrl", "S"], "Enregistrer"],
      [["Alt", "←"], "Écran précédent"],
      [["Alt", "→"], "Écran suivant"],
      [["F1"], "Guide"],
      [["?"], "Raccourcis clavier"],
    ]],
    ["Écrans", [
      [["Ctrl", "1"], "Accueil"], [["Ctrl", "2"], "Registre"], [["Ctrl", "3"], "Importer un relevé"], [["Ctrl", "4"], "Rapprochements"],
      [["Ctrl", "5"], "Échéancier"], [["Ctrl", "6"], "Rapports"], [["Ctrl", "7"], "Budgets"],
    ]],
    ["Saisie d'une opération", [
      [["Alt", "D"], "Dépense"], [["Alt", "R"], "Recette"], [["Alt", "V"], "Virement"], [["Alt", "E"], "Ventilée"],
      [["+"], "Date : jour suivant"], [["−"], "Date : jour précédent"], [["T"], "Date : aujourd'hui"],
      [["Entrée"], "Enregistrer"], [["Échap"], "Revenir à une nouvelle saisie"],
    ]],
    ["Liste du registre", [
      [["Ctrl", "F"], "Rechercher dans le compte"], [["Ctrl", "G"], "Aller à une date"],
      [["Espace"], "Pointer ou dépointer"], [["Entrée"], "Corriger la ligne"], [["Suppr"], "Supprimer"],
      [["Maj", "↓"], "Sélectionner plusieurs lignes"], [["Ctrl", "A"], "Tout sélectionner"], [["T"], "Aller à aujourd'hui"],
    ]],
  ].map(([titre, lignes]) => [titre, lignes.filter(([, effet]) => !ABSENTS.includes(effet))]);
</script>

<dialog class="raccourcis" bind:this={dialogue} onclose={onfermer} aria-labelledby="titre-raccourcis" onclick={(e) => e.target === dialogue && dialogue.close()}>
  <div class="contenu">
    <header>
      <h2 id="titre-raccourcis">Raccourcis clavier</h2>
      <button class="mini" onclick={() => dialogue.close()}>Fermer</button>
    </header>
    <div class="groupes">
      {#each GROUPES as [titre, lignes]}
        <section>
          <h3>{titre}</h3>
          <dl>
            {#each lignes as [touches, effet]}
              <div><dt>{#each touches as t, i}{#if i}<span class="plus">+</span>{/if}<kbd>{t}</kbd>{/each}</dt><dd>{effet}</dd></div>
            {/each}
          </dl>
        </section>
      {/each}
    </div>
  </div>
</dialog>

<style>
  dialog { max-width: 52rem; padding: 0; }
  .contenu { padding: 1rem 1.2rem 1.2rem; }
  header { display: flex; align-items: center; justify-content: space-between; gap: 1rem; }
  h2 { margin: 0; }
  .groupes { columns: 2 20rem; column-gap: 2rem; }
  section { break-inside: avoid; margin-top: 0.9rem; }
  h3 { margin: 0 0 0.3rem; font-size: 0.95rem; color: var(--encre-texte); }
  dl { margin: 0; }
  dl div { display: grid; grid-template-columns: 7.5rem minmax(0, 1fr); gap: 0.6rem; align-items: center; padding: 0.22rem 0; border-top: 1px solid var(--brume); }
  dt { white-space: nowrap; }
  dd { margin: 0; user-select: none; }
  .plus { margin: 0 0.2rem; color: var(--texte-doux); }
  kbd {
    display: inline-block; min-width: 1.1rem; text-align: center; font: inherit; font-size: 0.82rem; padding: 0.05rem 0.4rem;
    border: 1px solid var(--bordure); border-bottom-width: 2px; border-radius: 5px; background: var(--papier);
  }
</style>

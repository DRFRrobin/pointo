<script>
  import { onMount } from "svelte";
  import { accueil } from "./lib/api.js";

  let donnees = $state(null);
  let erreur = $state("");

  onMount(async () => {
    try {
      donnees = await accueil();
    } catch (e) {
      erreur = String(e);
    }
  });
</script>

<h2>Accueil</h2>

{#if erreur}
  <p class="negatif">Erreur : {erreur}</p>
{:else if !donnees}
  <p>Chargement…</p>
{:else}
  <table>
    <thead>
      <tr>
        <th>Compte</th>
        <th class="montant">Solde actuel</th>
        <th class="montant">Pointé</th>
        <th class="montant">À venir</th>
      </tr>
    </thead>
    {#each donnees.groupes as groupe}
      <tbody>
        <tr class="groupe"><th colspan="4">{groupe.titre}</th></tr>
        {#each groupe.comptes as compte}
          <tr>
            <td>{compte.nom} <small>{compte.type_compte}</small></td>
            <td class="montant" class:negatif={compte.actuel_centimes < 0}>{compte.solde_actuel}</td>
            <td class="montant">{compte.solde_pointe}</td>
            <td class="montant">{compte.solde_a_venir}</td>
          </tr>
        {/each}
      </tbody>
    {/each}
    <tfoot>
      {#each donnees.totaux as total}
        <tr>
          <th>Patrimoine ({total.devise})</th>
          <th class="montant">{total.actuel}</th>
          <th class="montant">{total.pointe}</th>
          <th class="montant">{total.a_venir}</th>
        </tr>
      {/each}
    </tfoot>
  </table>
  <p class="note">
    Fichier de démonstration en mémoire. Les totaux sont par devise tant que les taux de change
    ne sont pas saisis (tâche 1a.7).
  </p>
{/if}

<style>
  table {
    border-collapse: collapse;
    width: 100%;
  }
  th,
  td {
    padding: 0.5rem 0.75rem;
    text-align: left;
  }
  th.montant {
    text-align: right;
  }
  thead th {
    border-bottom: 2px solid var(--encre);
  }
  .groupe th {
    background: var(--brume);
    font-size: 0.85rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  tfoot th {
    border-top: 2px solid var(--encre);
  }
  small {
    opacity: 0.6;
    margin-left: 0.5rem;
  }
  .note {
    opacity: 0.7;
    font-size: 0.85rem;
    margin-top: 2rem;
  }
</style>

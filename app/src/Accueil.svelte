<script>
  import { dateFr } from "./lib/format.js";
  import { onMount } from "svelte";
  import { accueil } from "./lib/api.js";

  // onouvrir(id) : ouvre le registre de ce compte ; onaller(onglet) : change d'écran.
  let { rafraichir = 0, onouvrir = () => {}, onaller = () => {} } = $props();
  let donnees = $state(null);
  let erreur = $state("");

  async function charger() {
    try {
      donnees = await accueil();
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(charger);
  $effect(() => {
    rafraichir;
    charger();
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
        <th class="montant" title="Solde à venir + échéances des 30 prochains jours">Prévu à 30 j</th>
      </tr>
    </thead>
    {#each donnees.groupes as groupe}
      <tbody>
        <tr class="groupe"><th colspan="5">{groupe.titre}</th></tr>
        {#each groupe.comptes as compte}
          <tr class="compte" onclick={() => onouvrir(compte.id)} title="Ouvrir le registre de {compte.nom}">
            <td><button class="lien nom" onclick={(e) => { e.stopPropagation(); onouvrir(compte.id); }}>{compte.nom}</button> <small>{compte.type_compte}</small></td>
            <td class="montant" class:negatif={compte.actuel_centimes < 0}>{compte.solde_actuel}</td>
            <td class="montant">{compte.solde_pointe}</td>
            <td class="montant">{compte.solde_a_venir}</td>
            <td class="montant">{compte.solde_prevu}</td>
          </tr>
        {/each}
      </tbody>
    {/each}
    <tfoot>
      {#if donnees.patrimoine}
        <tr>
          <th>Patrimoine ({donnees.patrimoine.devise})</th>
          <th class="montant">{donnees.patrimoine.actuel}</th>
          <th class="montant">{donnees.patrimoine.pointe}</th>
          <th class="montant">{donnees.patrimoine.a_venir}</th>
          <th></th>
        </tr>
      {/if}
      {#if !donnees.patrimoine || donnees.totaux.length > 1}
        {#each donnees.totaux as total}
          <tr>
            <th>Total {total.devise}</th>
            <th class="montant">{total.actuel}</th>
            <th class="montant">{total.pointe}</th>
            <th class="montant">{total.a_venir}</th>
            <th></th>
          </tr>
        {/each}
      {/if}
    </tfoot>
  </table>
  <div class="tete">
    <h3>Échéances des 30 prochains jours</h3>
    <button class="lien" onclick={() => onaller("echeances")}>Voir toutes les échéances</button>
  </div>
  {#if donnees.a_venir.length}
    <table>
      <tbody>
        {#each donnees.a_venir as o}
          <tr class="compte" onclick={() => onaller("echeances")} title="Ouvrir les échéances">
            <td>{dateFr(o.date)}</td>
            <td>{o.libelle || "(sans libellé)"} <small>{o.compte}{o.compte_destination ? ` → ${o.compte_destination}` : ""}</small></td>
            <td class="montant" class:negatif={o.centimes < 0}>{o.montant}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else}
    <p><small>Aucune échéance dans les 30 prochains jours.</small></p>
  {/if}
  {#if donnees.devises_sans_taux.length}
    <p class="note">
      Patrimoine converti indisponible : saisissez un taux de change pour {donnees.devises_sans_taux.join(", ")}
      (onglet <button class="lien" onclick={() => onaller("taux")}>Devises</button>).
    </p>
  {/if}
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
  th.montant,
  td.montant {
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
  tr.compte { cursor: pointer; }
  button.nom { padding: 0; font: inherit; color: inherit; text-align: left; }
  tr.compte:hover button.nom { color: var(--encre-texte); text-decoration: underline; text-underline-offset: 2px; }
  .tete { display: flex; align-items: baseline; justify-content: space-between; gap: 1rem; }
  .note {
    opacity: 0.7;
    font-size: 0.85rem;
    margin-top: 2rem;
  }
</style>

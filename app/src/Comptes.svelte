<script>
  import { onMount } from "svelte";
  import { listeComptes, typesDeCompte, enregistrerCompte, fermerCompte, supprimerCompte } from "./lib/api.js";
  import CompteFormulaire from "./CompteFormulaire.svelte";
  import { iso } from "./lib/saisie.js";
  import { prendre, demande } from "./lib/compteActif.svelte.js";

  let { lectureSeule = false, onmodifie = () => {} } = $props();
  let comptes = $state([]);
  let types = $state([]);
  let edition = $state(null); // compte en cours d'édition, ou null
  let erreur = $state("");
  let pret = $state(false);
  // « Nouveau compte » depuis la barre latérale ou Ctrl+K (même si l'écran est déjà affiché).
  $effect(() => {
    if (pret && demande.nom === "nouveau-compte" && prendre("nouveau-compte") != null && !lectureSeule) nouveau();
  });

  async function charger() {
    comptes = await listeComptes();
  }

  onMount(async () => {
    types = await typesDeCompte();
    await charger();
    pret = true;
  });

  function nouveau() {
    const aujourdhui = iso(new Date());
    edition = {
      id: 0, nom: "", type_compte: "compte_courant", banque: "", numero: "", devise: "EUR",
      solde_ouverture: "0,00", date_ouverture: aujourdhui, taux_interet: "", plafond: "",
      compte_lie: null, jour_prelevement: null, groupe: "courants", couleur: "", notes: "", ferme: false,
    };
  }

  async function action(f) {
    erreur = "";
    try {
      await f();
      await charger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }

  const enregistrer = (compte) =>
    action(async () => {
      await enregistrerCompte(compte);
      edition = null;
    });
  const basculerFerme = (c) => action(() => fermerCompte(c.id, !c.ferme));
  const supprimer = (c) => action(() => supprimerCompte(c.id));
</script>

<h2>Comptes</h2>

{#if erreur}<p class="negatif" role="alert">{erreur}</p>{/if}

{#if edition}
  <CompteFormulaire
    compte={edition}
    {types}
    courants={comptes.filter((c) => c.type_compte === "compte_courant" && c.id !== edition.id)}
    onenregistrer={enregistrer}
    onannuler={() => (edition = null)}
  />
{:else}
  <p>
    <button class="primaire" onclick={nouveau} disabled={lectureSeule}>Nouveau compte</button>
  </p>
  <table>
    <thead>
      <tr><th>Nom</th><th>Type</th><th>Banque</th><th>Numéro</th><th></th></tr>
    </thead>
    <tbody>
      {#each comptes as c}
        <tr class:ferme={c.ferme}>
          <td>{c.nom}{c.ferme ? " (fermé)" : ""}</td>
          <td>{c.libelle_type}</td>
          <td>{c.banque}</td>
          <td>{c.numero_masque}</td>
          <td class="boutons">
            <button class="mini" onclick={() => (edition = { ...c })} disabled={lectureSeule}>Modifier</button>
            <button class="mini" onclick={() => basculerFerme(c)} disabled={lectureSeule}>{c.ferme ? "Rouvrir" : "Fermer"}</button>
            <button class="mini danger" onclick={() => supprimer(c)} disabled={lectureSeule}>Supprimer</button>
          </td>
        </tr>
      {:else}
        <tr><td colspan="5">Aucun compte. Créez le premier avec « Nouveau compte ».</td></tr>
      {/each}
    </tbody>
  </table>
  <p class="note">
    Un compte qui contient des opérations ne peut pas être supprimé : fermez-le, son historique est conservé.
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
  thead th {
    border-bottom: 2px solid var(--encre);
  }
  tbody tr:nth-child(even) {
    background: var(--brume);
  }
  .ferme {
    opacity: 0.6;
  }
  .boutons {
    text-align: right;
    white-space: nowrap;
  }
  .note {
    opacity: 0.7;
    font-size: 0.85rem;
  }
</style>

<script>
  import { onMount } from "svelte";
  import { listeTaux, definirTaux, supprimerTaux, aujourdHui, etatTauxBce, activerTauxBce, actualiserTauxBce } from "./lib/api.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {} } = $props();

  let donnees = $state({ reference: "EUR", taux: [] });
  let erreur = $state("");
  let saisie = $state({ devise: "", date: aujourdHui(), taux: "" });

  let bce = $state(null);
  let infoBce = $state("");
  let enCours = $state(false);

  async function actualiser() {
    infoBce = "";
    enCours = true;
    try {
      infoBce = (await actualiserTauxBce(true)) ?? "Aucune devise étrangère dans ce fichier : rien à récupérer.";
      await charger();
      onmodifie();
    } catch (e) {
      infoBce = `Récupération impossible : ${e}`;
    }
    enCours = false;
  }

  async function charger() {
    try {
      bce = await etatTauxBce();
      donnees = await listeTaux();
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(charger);
  $effect(() => {
    rafraichir;
    charger();
  });

  async function agir(f) {
    erreur = "";
    try {
      await f();
      await charger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<h2>Taux de change</h2>
<p><small>Saisis à la main : 1 unité de la devise vaut … {donnees.reference}. Un taux reste valable jusqu'au suivant. Le patrimoine de l'Accueil et les opérations en devise étrangère s'en servent.</small></p>
{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
{#if bce}
  <section class="carte">
    <label>
      <input type="checkbox" checked={bce.actif} disabled={lectureSeule}
        onchange={(e) => agir(() => activerTauxBce(e.currentTarget.checked))} />
      Récupérer chaque jour les taux de référence de la Banque centrale européenne
    </label>
    <p><small>
      À l'ouverture du fichier, au plus une fois par jour, pour les devises utilisées
      ({bce.devises.length ? bce.devises.join(", ") : "aucune pour l'instant"}). Un taux saisi à la main
      pour la même date est conservé. Dernière récupération : {bce.dernier ?? "jamais"}.
    </small></p>
    {#if !lectureSeule}
      <button onclick={actualiser} disabled={enCours}>{enCours ? "Récupération…" : "Actualiser maintenant"}</button>
    {/if}
    {#if infoBce}<span> {infoBce}</span>{/if}
  </section>
{/if}
{#if !lectureSeule}
  <div class="barre carte">
    <input placeholder="Devise (USD)" size="8" bind:value={saisie.devise} />
    <input type="date" min="1900-01-01" max="2100-12-31" bind:value={saisie.date} />
    <input placeholder="Taux (0,92)" size="10" bind:value={saisie.taux} />
    <button class="primaire" onclick={() => agir(() => definirTaux(saisie.devise, saisie.date, saisie.taux))}>Enregistrer</button>
  </div>
{/if}
<table>
  <thead><tr><th>Devise</th><th>À partir du</th><th class="montant">Taux ({donnees.reference})</th><th></th></tr></thead>
  <tbody>
    {#each donnees.taux as t}
      <tr>
        <td>{t.devise}</td><td>{t.date}</td><td class="montant">{t.taux}</td>
        <td>{#if !lectureSeule}<button class="mini danger" onclick={() => agir(() => supprimerTaux(t.devise, t.date))}>Supprimer</button>{/if}</td>
      </tr>
    {/each}
  </tbody>
</table>

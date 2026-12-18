<script>
  import { onMount } from "svelte";
  import { dateFr } from "./lib/format.js";
  import { annoncerAnnulable } from "./lib/annonces.svelte.js";
  import Aide from "./Aide.svelte";
  import { versionWeb } from "./lib/web.js";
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
      // En ligne, pas de récupération des taux : seuls ceux saisis à la main.
      if (!versionWeb) bce = await etatTauxBce();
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

  async function agir(f, message = "") {
    erreur = "";
    try {
      await f();
      if (message) annoncerAnnulable(message);
      await charger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<div class="entete-page">
  <h2>Devises</h2>
  <span class="aide-titre"><Aide titre="À propos des taux de change">Saisis à la main : 1 unité de la devise vaut … {donnees.reference}. Un taux reste valable jusqu'au suivant. Le patrimoine de l'Accueil et les opérations en devise étrangère s'en servent.</Aide></span>
</div>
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
  <form class="champs-ligne carte" onsubmit={(e) => { e.preventDefault(); agir(async () => { await definirTaux(saisie.devise, saisie.date, saisie.taux); saisie.taux = ""; }, "Taux enregistré."); }}>
    <label>Devise <input placeholder="USD" size="5" maxlength="3" bind:value={saisie.devise} /></label>
    <label>À partir du <input type="date" min="1900-01-01" max="2100-12-31" bind:value={saisie.date} /></label>
    <label>1 {saisie.devise.toUpperCase() || "unité"} vaut, en {donnees.reference} <input placeholder="0,92" size="10" bind:value={saisie.taux} /></label>
    <button class="primaire" disabled={!saisie.devise.trim() || !saisie.taux.trim()}>Enregistrer</button>
  </form>
{/if}
<table>
  <thead><tr><th>Devise</th><th>À partir du</th><th class="montant">Taux ({donnees.reference})</th><th></th></tr></thead>
  <tbody>
    {#each donnees.taux as t}
      <tr>
        <td>{t.devise}</td><td>{dateFr(t.date)}</td><td class="montant">{t.taux}</td>
        <td class="montant">{#if !lectureSeule}<button class="mini danger" onclick={() => agir(() => supprimerTaux(t.devise, t.date), "Taux supprimé.")}>Supprimer</button>{/if}</td>
      </tr>
    {:else}
      <tr><td colspan="4"><div class="ecran-vide"><p>Aucun taux. Vous n'en avez besoin que si un compte ou une opération est dans une autre devise que {donnees.reference}.</p></div></td></tr>
    {/each}
  </tbody>
</table>

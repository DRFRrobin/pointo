<script>
  // Objectifs d'épargne : un montant à atteindre sur un compte, à une date. Sur l'écran Budgets on
  // les gère ; sur l'Accueil (`apercu`), on suit seulement leur progression.
  import { dateFr } from "./lib/format.js";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import { annoncerAnnulable } from "./lib/annonces.svelte.js";
  import { demande, demander, prendre } from "./lib/compteActif.svelte.js";
  import { sansDoublon } from "./lib/garde.js";
  import { symbole } from "./lib/format.js";
  import { objectifs, enregistrerObjectif, supprimerObjectif, listeComptes, aujourdHui } from "./lib/api.js";
  import Aide from "./Aide.svelte";

  let { apercu = false, lectureSeule = false, rafraichir = 0, onmodifie = () => {}, onaller = () => {} } = $props();

  let liste = $state(null);
  let comptes = $state([]);
  let saisie = $state(null); // { id, nom, compte_id, montant, date_cible } ; null : formulaire fermé
  let erreur = $state("");

  async function charger() {
    try {
      const [l, c] = await Promise.all([objectifs(), apercu ? [] : listeComptes()]);
      liste = l;
      comptes = c.filter((x) => !x.ferme && ["epargne", "courants", "placements"].includes(x.groupe) && x.type_compte !== "carte_debit_differe");
      erreur = "";
    } catch (e) {
      erreur = String(e);
    }
  }
  $effect(() => {
    rafraichir;
    charger();
  });
  $effect(() => {
    if (!apercu && liste && demande.nom === "nouvel-objectif" && prendre("nouvel-objectif") != null && !lectureSeule) nouveau();
  });

  // Un objectif par compte : ceux qui en ont déjà un ne sont plus proposés. L'épargne d'abord.
  const choix = $derived(
    comptes
      .filter((c) => !liste?.some((o) => o.compte_id === c.id && o.id !== saisie?.id))
      .sort((a, b) => (b.groupe === "epargne") - (a.groupe === "epargne")),
  );
  const devise = $derived(comptes.find((c) => c.id === saisie?.compte_id)?.devise ?? "EUR");

  function nouveau() {
    erreur = "";
    saisie = { id: 0, nom: "", compte_id: null, montant: "", date_cible: "" };
    saisie.compte_id = choix[0]?.id ?? null;
  }
  function modifier(o) {
    erreur = "";
    saisie = { id: o.id, nom: o.nom, compte_id: o.compte_id, montant: o.montant_saisie, date_cible: o.date_cible };
  }

  const enregistrer = sansDoublon(async () => {
    erreur = "";
    try {
      await enregistrerObjectif($state.snapshot(saisie));
      saisie = null;
      annoncerAnnulable("Objectif enregistré.");
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  });
  const supprimer = sansDoublon(async (o) => {
    erreur = "";
    try {
      await supprimerObjectif(o.id);
      if (saisie?.id === o.id) saisie = null;
      annoncerAnnulable("Objectif supprimé.");
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  });
</script>

{#snippet lignes()}
  <ul>
    {#each liste as o (o.id)}
      <li>
        <span class="nom"><span translate="no">{o.nom}</span><small translate="no">{o.compte}</small></span>
        <span class="jauge" class:atteint={o.etat === "atteint"} role="img" aria-label="{o.pourcent} % de l'objectif atteint"><span style="width: {o.pourcent}%"></span></span>
        <span class="chiffres">{o.solde} sur {o.montant} ({o.pourcent} %)</span>
        <span class="suite" class:large={apercu || lectureSeule}>
          {#if o.etat === "atteint"}<strong class="reussi">Objectif atteint</strong>
          {:else if o.etat === "date_passee"}<span class="passee">Date dépassée ({dateFr(o.date_cible)}) : il manque {o.reste}</span>
          {:else}<span>Encore {o.reste} d'ici le {dateFr(o.date_cible)}, soit {o.par_mois} par mois</span>{/if}
        </span>
        {#if !apercu && !lectureSeule}
          <span class="actions">
            <button class="mini" onclick={() => modifier(o)} aria-label="Modifier l'objectif {o.nom}">Modifier</button>
            <button class="mini danger" onclick={() => supprimer(o)} aria-label="Supprimer l'objectif {o.nom}">Supprimer</button>
          </span>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

{#if apercu}
  <div class="tete"><h3 id="module-objectifs">Objectifs d'épargne</h3><button class="lien" onclick={() => onaller("budgets")}>Tous les objectifs</button></div>
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>
  {:else if liste?.length}{@render lignes()}
  {:else if liste}
    <p class="doux">Aucun objectif pour l'instant.</p>
    {#if !lectureSeule}<p class="doux"><button class="lien" onclick={() => { demander("nouvel-objectif"); onaller("budgets"); }}>Fixer un objectif</button></p>{/if}
  {/if}
{:else}
  <section class="carte" aria-labelledby="titre-objectifs">
    <div class="tete">
      <h3 id="titre-objectifs">Objectifs d'épargne</h3>
      <span class="aide-titre"><Aide titre="À propos des objectifs d'épargne">Un montant à atteindre sur un compte, à une date. La progression suit le solde actuel du compte : un seul objectif par compte.</Aide></span>
      {#if !lectureSeule && !saisie && liste}<button onclick={nouveau}>Nouvel objectif</button>{/if}
    </div>
    {#if liste?.length}{@render lignes()}
    {:else if liste && !saisie}<p class="doux">Aucun objectif pour l'instant.</p>{/if}
    {#if saisie}
      <form class="champs-ligne" transition:slide={{ duration: duree(180) }} onsubmit={(e) => { e.preventDefault(); enregistrer(); }}>
        <!-- svelte-ignore a11y_autofocus -->
        <label>Nom de l'objectif <input bind:value={saisie.nom} maxlength="60" placeholder="Vacances" required autofocus /></label>
        <label>Compte d'épargne
          <select bind:value={saisie.compte_id} required>
            {#each choix as c (c.id)}<option value={c.id} translate="no">{c.nom}</option>{/each}
          </select>
        </label>
        <label>Montant à atteindre ({symbole(devise)}) <input bind:value={saisie.montant} inputmode="decimal" size="10" required /></label>
        <label>Date à atteindre <input type="date" min={saisie.id ? "1900-01-01" : aujourdHui()} max="2100-12-31" bind:value={saisie.date_cible} required /></label>
        <button class="primaire" disabled={!choix.length}>Enregistrer</button>
        <button type="button" onclick={() => { saisie = null; erreur = ""; }}>Annuler</button>
      </form>
      {#if !choix.length}<p class="doux">Tous vos comptes ont déjà un objectif.</p>{/if}
    {/if}
    {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  </section>
{/if}

<style>
  .tete { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; }
  .tete h3 { margin: 0; }
  .tete > button { margin-left: auto; }
  ul { list-style: none; margin: 0.5rem 0 0; padding: 0; display: grid; gap: 0.7rem; }
  li { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0.2rem 0.75rem; align-items: center; }
  .nom { min-width: 0; overflow-wrap: anywhere; font-weight: 600; }
  .nom small { margin-left: 0.5rem; font-weight: 400; color: var(--texte-doux); }
  .chiffres { grid-column: 2; grid-row: 1; font-variant-numeric: tabular-nums; text-align: right; }
  .jauge { grid-column: 1 / -1; height: 0.6rem; border-radius: 999px; background: var(--brume); overflow: hidden; }
  .jauge span { display: block; height: 100%; border-radius: inherit; background: var(--encre); transform-origin: left; animation: pousser calc(var(--vitesse) * 3) ease-out both; }
  .jauge.atteint span { background: var(--succes); }
  .suite { font-size: 0.9rem; color: var(--texte-doux); font-variant-numeric: tabular-nums; }
  .suite.large { grid-column: 1 / -1; }
  .reussi { color: var(--succes); }
  .passee { color: var(--crayon); }
  .actions { display: flex; gap: 0.25rem; justify-content: flex-end; }
  .doux { margin: 0.4rem 0 0; color: var(--texte-doux); }
  form { margin-top: 0.8rem; }
  @media (max-width: 700px) {
    li { grid-template-columns: minmax(0, 1fr); }
    .chiffres { grid-column: 1; grid-row: auto; text-align: left; }
    .actions { justify-content: flex-start; }
  }
</style>

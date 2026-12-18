<script>
  import { versionWeb } from "./lib/web.js";
  import { dateFr, symbole } from "./lib/format.js";
  import { onMount } from "svelte";
  import {
    listeComptes, recapitulatif, operationsRecap, exporterRecapPdf,
    choisirEnregistrementPdf, aujourdHui,
  } from "./lib/api.js";

  let { rafraichir = 0 } = $props();

  const aujourd = aujourdHui();
  let comptes = $state([]);
  let compteId = $state(null); // null = tous les comptes de la devise
  let devise = $state("EUR");
  let mode = $state("mois");
  let annee = $state(Number(aujourd.slice(0, 4)));
  let mois = $state(Number(aujourd.slice(5, 7)));
  let debut = $state(`${aujourd.slice(0, 8)}01`);
  let fin = $state(aujourd);
  let recap = $state(null);
  let detail = $state(null); // { libelle, operations }
  let erreur = $state("");
  let info = $state("");

  const NOMS_MOIS = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
  const devises = $derived([...new Set(comptes.map((c) => c.devise))]);

  const param = () => ({ compte_id: compteId, devise, mode, annee: Number(annee), mois: Number(mois), debut, fin });

  async function charger() {
    erreur = "";
    detail = null;
    try {
      recap = await recapitulatif(param());
    } catch (e) {
      erreur = String(e);
      recap = null;
    }
  }

  onMount(async () => {
    comptes = (await listeComptes().catch(() => [])).filter((c) => !c.ferme);
    if (comptes.length && !comptes.some((c) => c.devise === devise)) devise = comptes[0].devise;
    charger();
  });
  $effect(() => {
    rafraichir;
    charger();
  });

  async function voir(ligne) {
    try {
      detail = { libelle: ligne.libelle, operations: await operationsRecap(param(), ligne.categorie_id) };
    } catch (e) {
      erreur = String(e);
    }
  }

  async function pdf() {
    erreur = "";
    info = "";
    try {
      const chemin = await choisirEnregistrementPdf(`Recapitulatif ${mode === "mois" ? `${annee}-${String(mois).padStart(2, "0")}` : `${debut}_${fin}`}.pdf`);
      if (!chemin) return;
      await exporterRecapPdf(param(), chemin);
      info = `PDF enregistré : ${chemin}`;
    } catch (e) {
      erreur = String(e);
    }
  }

  // Graphique : barres des dépenses (totaux négatifs), les plus grosses d'abord.
  const depenses = $derived((recap?.lignes ?? []).filter((l) => l.centimes < 0));
  const maxDepense = $derived(Math.max(1, ...depenses.map((l) => Math.abs(l.centimes))));
  const revenus = $derived((recap?.lignes ?? []).filter((l) => l.centimes >= 0));
</script>

<div class="champs-ligne carte">
  <label>Compte
    <select bind:value={compteId} onchange={charger}>
      <option value={null}>Tous les comptes</option>
      {#each comptes.filter((c) => c.devise === devise) as c}<option value={c.id}>{c.nom}</option>{/each}
    </select>
  </label>
  {#if devises.length > 1}
    <label>Devise
      <select bind:value={devise} onchange={() => { compteId = null; charger(); }}>
        {#each devises as d}<option value={d}>{d}</option>{/each}
      </select>
    </label>
  {/if}
  <label>Période
    <select bind:value={mode} onchange={charger}>
      <option value="mois">Un mois</option>
      <option value="periode">Période libre</option>
    </select>
  </label>
  {#if mode === "mois"}
    <select bind:value={mois} onchange={charger} aria-label="Mois">
      {#each NOMS_MOIS as nom, i}<option value={i + 1}>{nom}</option>{/each}
    </select>
    <input type="number" bind:value={annee} onchange={charger} min="1990" max="2100" aria-label="Année" />
  {:else}
    <input type="date" min="1900-01-01" max="2100-12-31" bind:value={debut} onchange={charger} aria-label="Du" />
    <input type="date" min="1900-01-01" max="2100-12-31" bind:value={fin} onchange={charger} aria-label="Au" />
  {/if}
  {#if !versionWeb}<button onclick={pdf} disabled={!recap}>Exporter en PDF</button>{/if}
</div>
{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
{#if info}<p>{info}</p>{/if}

{#if recap}
  <h2>{recap.titre}</h2>
  <p>
    Dépenses : <strong class="negatif">{recap.total_depenses} {symbole(recap.devise)}</strong> ·
    Revenus : <strong>{recap.total_revenus} {symbole(recap.devise)}</strong>
    <small>(virements entre comptes exclus)</small>
  </p>

  {#if depenses.length}
    <figure class="graphique" aria-label="Dépenses par catégorie">
      {#each depenses as l (l.categorie_id ?? "aucune")}
        <button class="ligne-barre" onclick={() => voir(l)} title="Voir les opérations">
          <span class="nom">{l.libelle}</span>
          <svg viewBox="0 0 100 8" preserveAspectRatio="none" aria-hidden="true">
            <rect x="0" y="0" width={(100 * Math.abs(l.centimes)) / maxDepense} height="8" />
          </svg>
          <span class="valeur">{l.total}</span>
        </button>
      {/each}
    </figure>
  {/if}

  {#if recap.lignes.length === 0}
    <p><em>Aucune opération sur cette période.</em></p>
  {:else}
    <table>
      <thead>
        <tr>
          <th>Catégorie</th><th class="montant">Total</th>
          {#if recap.comparaisons}<th class="montant">Mois précédent</th><th class="montant">Moyenne 12 mois</th>{/if}
        </tr>
      </thead>
      <tbody>
        {#each [...depenses, ...revenus] as l (l.categorie_id ?? "aucune")}
          <tr>
            <td><button class="lien" onclick={() => voir(l)}>{l.libelle}</button></td>
            <td class="montant" class:negatif={l.centimes < 0}>{l.total}</td>
            {#if recap.comparaisons}
              <td class="montant">{l.mois_precedent}</td><td class="montant">{l.moyenne_12_mois}</td>
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}

  {#if detail}
    <h3>Opérations : {detail.libelle}</h3>
    <table>
      <thead><tr><th>Date</th><th>Compte</th><th>Tiers</th><th>Mémo</th><th class="montant">Montant</th></tr></thead>
      <tbody>
        {#each detail.operations as o (o.id)}
          <tr><td>{dateFr(o.date)}</td><td>{o.compte}</td><td>{o.tiers}</td><td>{o.memo}</td>
            <td class="montant" class:negatif={o.centimes < 0}>{o.montant}</td></tr>
        {/each}
      </tbody>
    </table>
    <button class="mini" onclick={() => (detail = null)}>Fermer le détail</button>
  {/if}
{/if}

<style>
  .graphique { margin: 0.5rem 0 1rem; display: grid; gap: 2px; }
  .ligne-barre { display: grid; grid-template-columns: 14rem 1fr 7rem; gap: 0.5rem; align-items: center; background: none; border: 0; padding: 2px 0; text-align: left; cursor: pointer; font: inherit; color: inherit; }
  .ligne-barre svg { width: 100%; height: 0.8rem; }
  .ligne-barre rect { fill: var(--serie-1); transform-origin: 0 0; animation: pousser calc(var(--vitesse) * 3) ease-out both; }
  .ligne-barre:hover { background: color-mix(in srgb, var(--encre) 7%, transparent); }
  .valeur { text-align: right; font-variant-numeric: tabular-nums; }
  @media (max-width: 700px) { .ligne-barre { grid-template-columns: 8rem 1fr 5rem; } }
</style>

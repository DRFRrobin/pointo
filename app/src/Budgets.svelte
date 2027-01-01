<script>
  import { dateFr, symbole } from "./lib/format.js";
  import { onMount, tick } from "svelte";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import Aide from "./Aide.svelte";
  import Icone from "./Icone.svelte";
  import Objectifs from "./Objectifs.svelte";
  import { listeComptes, budgets, operationsBudget, definirBudget, bilanBudget, aujourdHui } from "./lib/api.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {} } = $props();

  const aujourd = aujourdHui();
  let comptes = $state([]);
  let devise = $state("EUR");
  let annee = $state(Number(aujourd.slice(0, 4)));
  let mois = $state(Number(aujourd.slice(5, 7)));
  let vue = $state(null);
  let toutes = $state(false);
  let saisies = $state({}); // categorie_id → texte saisi
  let periodes = $state({}); // categorie_id → "mensuel" | "annuel"
  let detail = $state(null); // { libelle, operations }
  let bilan = $state(null);
  let erreur = $state("");

  const NOMS_MOIS = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
  const devises = $derived([...new Set(comptes.map((c) => c.devise))]);
  const param = () => ({ devise, annee: Number(annee), mois: Number(mois) });
  const avecBudget = $derived((vue?.lignes ?? []).filter((l) => l.budget));
  // Sans aucun budget, on montre toutes les catégories pour pouvoir en saisir.
  const lignes = $derived(toutes || avecBudget.length === 0 ? vue?.lignes ?? [] : avecBudget);

  async function charger() {
    erreur = "";
    try {
      vue = await budgets(param());
      saisies = Object.fromEntries(vue.lignes.map((l) => [l.categorie_id, l.budget_saisie]));
      periodes = Object.fromEntries(vue.lignes.map((l) => [l.categorie_id, l.periode ?? periodes[l.categorie_id] ?? "mensuel"]));
      if (bilan) bilan = await bilanBudget(param(), bilan.categorie_id).then((b) => ({ ...b, categorie_id: bilan.categorie_id })).catch(() => null);
    } catch (e) {
      erreur = String(e);
      vue = null;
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

  function decaler(n) {
    const index = Number(annee) * 12 + Number(mois) - 1 + n;
    annee = Math.floor(index / 12);
    mois = (index % 12) + 1;
    detail = null;
    charger();
  }

  /** Enregistre le budget d'une ligne si le montant, la période ou le report a changé. */
  async function enregistrer(ligne, texte = saisies[ligne.categorie_id], report = ligne.report_actif) {
    const periode = periodes[ligne.categorie_id] ?? "mensuel";
    const inchange = (texte ?? "").trim() === ligne.budget_saisie
      && (!ligne.budget || (periode === ligne.periode && report === ligne.report_actif));
    if (inchange) return;
    if (!ligne.budget && !(texte ?? "").trim()) return; // simple changement de période, rien à enregistrer
    erreur = "";
    try {
      await definirBudget(ligne.categorie_id, devise, texte ?? "", periode, report && periode === "mensuel");
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  }

  function touche(e, ligne) {
    if (e.key === "Enter") {
      e.preventDefault();
      enregistrer(ligne);
    } else if (e.key === "Escape") {
      saisies[ligne.categorie_id] = ligne.budget_saisie;
    }
  }

  /** Le détail s'ouvre sous le tableau : on l'amène à l'écran. */
  async function montrer(id) {
    await tick();
    setTimeout(() => document.getElementById(id)?.scrollIntoView({ block: "nearest", behavior: duree(1) ? "smooth" : "auto" }), duree(200));
  }
  const ceMois = $derived(Number(annee) === Number(aujourd.slice(0, 4)) && Number(mois) === Number(aujourd.slice(5, 7)));
  function revenirAuMois() {
    annee = Number(aujourd.slice(0, 4));
    mois = Number(aujourd.slice(5, 7));
    detail = null;
    charger();
  }
  // Jauge d'ensemble : part des budgets mensuels déjà dépensée.
  const somme = (champ) => (vue?.lignes ?? []).filter((l) => l.periode === "mensuel" && l.budget && !(l.parent_id !== null && (vue.lignes.find((p) => p.categorie_id === l.parent_id)?.budget))).reduce((s, l) => s + (l[champ] ?? 0), 0);
  const partDepensee = $derived.by(() => {
    const realise = Math.abs(somme("realise_centimes"));
    const budget = realise + somme("reste_centimes");
    return budget > 0 ? Math.floor((realise / budget) * 100) : null;
  });

  async function voirBilan(ligne) {
    try {
      bilan = { ...(await bilanBudget(param(), ligne.categorie_id)), categorie_id: ligne.categorie_id };
      montrer("bilan-budget");
    } catch (e) {
      erreur = String(e);
    }
  }

  async function voir(ligne) {
    try {
      detail = { libelle: ligne.libelle, operations: await operationsBudget(param(), ligne.categorie_id) };
      montrer("detail-budget");
    } catch (e) {
      erreur = String(e);
    }
  }

  const ETATS = { dans_le_budget: "Dans le budget", bientot_atteint: "Bientôt atteint", depasse: "Dépassé" };
  const largeur = (l) => Math.min(100, Math.max(0, l.pourcent ?? 0));
</script>

<div class="entete-page">
  <h2>Budgets</h2>
  <span class="aide-titre"><Aide titre="À propos des budgets">Un montant à ne pas dépasser par catégorie, par mois ou par an. Un budget sur une catégorie compte aussi ses sous-catégories. « reporter » ajoute au mois suivant ce qui reste, ou en retire le dépassement.</Aide></span>
  <div class="mois">
  <button class="mini" onclick={() => decaler(-1)} aria-label="Mois précédent"><Icone nom="precedent" taille="1em" /></button>
  <select bind:value={mois} onchange={() => { detail = null; charger(); }} aria-label="Mois">
    {#each NOMS_MOIS as nom, i}<option value={i + 1}>{nom}</option>{/each}
  </select>
  <input type="number" bind:value={annee} onchange={charger} min="1990" max="2100" aria-label="Année" />
  <button class="mini" onclick={() => decaler(1)} aria-label="Mois suivant"><Icone nom="suivant" taille="1em" /></button>
  {#if !ceMois}<button class="mini" onclick={revenirAuMois}>Ce mois-ci</button>{/if}
  </div>
  {#if devises.length > 1}
    <label>Devise
      <select bind:value={devise} onchange={charger}>
        {#each devises as d}<option value={d}>{d}</option>{/each}
      </select>
    </label>
  {/if}
  {#if avecBudget.length}
    <label class="case"><input type="checkbox" bind:checked={toutes} /> Toutes les catégories</label>
  {/if}
</div>
{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
<Objectifs {lectureSeule} {rafraichir} {onmodifie} />

{#if vue}
  {#if avecBudget.length}
    <section class="carte resume" aria-label="Budgets mensuels">
      <div class="chiffres">
        <div><small>Reste à dépenser</small><strong class="fort" class:negatif={vue.total_reste_centimes < 0}>{vue.total_reste} {symbole(vue.devise)}</strong></div>
        <div><small>Dépensé</small><strong>{vue.total_realise} {symbole(vue.devise)}</strong></div>
        <div><small>Budgété</small><strong>{vue.total_budget} {symbole(vue.devise)}</strong></div>
        <div><small>Hors budget</small><strong>{vue.hors_budget} {symbole(vue.devise)}</strong></div>
      </div>
      {#if partDepensee != null}
        <div class="jauge grande {vue.total_reste_centimes < 0 ? 'depasse' : partDepensee >= 80 ? 'bientot_atteint' : ''}" role="img" aria-label="{partDepensee} % des budgets mensuels dépensés">
          <span style="width: {Math.min(100, partDepensee)}%"></span>
          {#if vue.mois_ecoule > 0 && vue.mois_ecoule < 100}<i style="left: {vue.mois_ecoule}%" aria-hidden="true"></i>{/if}
        </div>
        <small class="doux">{partDepensee} % dépensés{#if vue.mois_ecoule > 0 && vue.mois_ecoule < 100}{" "}· mois écoulé à {vue.mois_ecoule} % (trait){/if}</small>
      {/if}
    </section>
    {#if vue.nombre_depasses}
      <p class="alerte" role="status">
        {vue.nombre_depasses === 1 ? "1 budget est dépassé" : `${vue.nombre_depasses} budgets sont dépassés`} ce mois-ci.
      </p>
    {/if}
  {:else}
    <p class="carte">
      Aucun budget pour l'instant. Saisissez un montant en face d'une catégorie, par mois ou par an (vacances,
      impôts…), ou reprenez la proposition calculée sur vos dépenses des 12 derniers mois. Un budget sur une
      catégorie compte aussi ses sous-catégories.
    </p>
  {/if}

  <div class="defile-x">
  <table class="tableau-budgets">
    <thead>
      <tr>
        <th>Catégorie</th><th class="montant">Budget</th><th class="montant">Dépensé</th>
        <th class="progression">Progression</th><th class="montant">Reste</th>
      </tr>
    </thead>
    <tbody>
      {#each lignes as l (l.categorie_id)}
        <tr class:sous={l.parent_id !== null}>
          <td>{l.parent_id !== null && !toutes && avecBudget.length ? l.libelle : l.nom}</td>
          <td class="montant">
            <input
              class="saisie"
              inputmode="decimal"
              bind:value={saisies[l.categorie_id]}
              onkeydown={(e) => touche(e, l)}
              onblur={() => enregistrer(l)}
              disabled={lectureSeule}
              placeholder="—"
              aria-label="Budget : {l.libelle}"
            />
            <select
              class="periode"
              bind:value={periodes[l.categorie_id]}
              onchange={() => enregistrer(l)}
              disabled={lectureSeule}
              aria-label="Période du budget : {l.libelle}"
            >
              <option value="mensuel">par mois</option>
              <option value="annuel">par an</option>
            </select>
            {#if l.budget && l.periode === "mensuel"}
              <label class="report" title="Le reste d'un mois s'ajoute au suivant, un dépassement s'en retire (depuis janvier).">
                <input type="checkbox" checked={l.report_actif} disabled={lectureSeule}
                  onchange={(e) => enregistrer(l, saisies[l.categorie_id], e.currentTarget.checked)} />
                reporter
              </label>
            {/if}
            {#if l.report}
              <small class="reporte" class:negatif={l.report_centimes < 0}>
                {l.report_centimes > 0 ? "+" : ""}{l.report} reporté · disponible {l.budget}
              </small>
            {/if}
            {#if !l.budget && l.proposition && !lectureSeule}
              <button class="mini" onclick={() => enregistrer(l, l.proposition)} title="Moyenne des 12 derniers mois, arrondie à l'euro">
                Proposer {l.proposition}
              </button>
            {/if}
          </td>
          <td class="montant">
            {#if l.realise_centimes !== 0}
              <button class="lien" onclick={() => voir(l)} title="Voir les opérations">{l.realise}</button>
            {:else}{l.realise}{/if}
            {#if l.periode === "annuel"}<small class="annee">depuis janvier</small>{/if}
          </td>
          <td class="progression">
            {#if l.etat}
              <div class="jauge {l.etat}" title="{l.pourcent} % · {ETATS[l.etat]}">
                <span style="width: {largeur(l)}%"></span>
                {#if l.periode === "mensuel" && vue.mois_ecoule > 0 && vue.mois_ecoule < 100}
                  <i style="left: {vue.mois_ecoule}%" aria-hidden="true"></i>
                {/if}
              </div>
              <small class="etat {l.etat}">{l.pourcent} % · {ETATS[l.etat]}</small>
            {/if}
          </td>
          <td class="montant" class:negatif={(l.reste_centimes ?? 0) < 0}>
            {l.reste ?? ""}
            {#if l.budget}<button class="mini bilan" onclick={() => voirBilan(l)} title="Bilan de l'année, mois par mois">Bilan</button>{/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  </div>

  {#if bilan}
    <section id="bilan-budget" transition:slide={{ duration: duree(200) }}>
    <h3>Bilan {bilan.annee} : {bilan.libelle} <small>({bilan.periode === "annuel" ? "budget annuel, cumul depuis janvier" : "budget mensuel"})</small></h3>
    <table>
      <thead>
        <tr>
          <th>Mois</th>
          {#if bilan.periode === "mensuel"}<th class="montant">Reporté</th>{/if}
          <th class="montant">Disponible</th><th class="montant">Dépensé</th><th class="montant">Reste</th><th>État</th>
        </tr>
      </thead>
      <tbody>
        {#each bilan.mois as m (m.mois)}
          <tr>
            <td>{m.mois}</td>
            {#if bilan.periode === "mensuel"}<td class="montant" class:negatif={m.report_centimes < 0}>{m.report}</td>{/if}
            <td class="montant">{m.budget}</td><td class="montant">{m.realise}</td>
            <td class="montant" class:negatif={m.reste_centimes < 0}>{m.reste}</td>
            <td><small class="etat {m.etat}">{m.pourcent} % · {ETATS[m.etat]}</small></td>
          </tr>
        {/each}
      </tbody>
    </table>
    <button class="mini" onclick={() => (bilan = null)}>Fermer le bilan</button>
    </section>
  {/if}

  {#if detail}
    <section id="detail-budget" transition:slide={{ duration: duree(200) }}>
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
    </section>
  {/if}
{/if}

<style>
  .mois { display: flex; flex-wrap: wrap; gap: var(--ecart); align-items: center; }
  .mois input[type="number"] { width: 5.5rem; }
  .mois button { display: grid; place-items: center; min-height: 1.9rem; }
  .chiffres { display: flex; flex-wrap: wrap; gap: 0.5rem 2rem; align-items: end; margin-bottom: 0.5rem; }
  .chiffres div { display: grid; }
  .chiffres small, .doux { color: var(--texte-doux); }
  .chiffres .fort { font-size: 1.4rem; line-height: 1.2; }
  .jauge.grande { height: 0.75rem; margin-bottom: 0.25rem; }
  .case { display: inline-flex; gap: 0.3rem; align-items: center; }
  .resume { font-variant-numeric: tabular-nums; }
  .alerte { color: var(--crayon); font-weight: 600; }
  tr.sous td:first-child { padding-left: 1.6rem; color: var(--texte-doux); }
  .periode { margin-left: 0.25rem; }
  .report { display: inline-flex; gap: 0.2rem; align-items: center; margin-left: 0.4rem; font-size: 0.88em; }
  .reporte, .annee { display: block; color: var(--texte-doux); }
  .bilan { margin-left: 0.4rem; }
  .saisie { width: 6.5rem; text-align: right; font-variant-numeric: tabular-nums; }
  .progression { min-width: 10rem; width: 30%; }
  .jauge { position: relative; height: 0.6rem; border-radius: 999px; background: var(--brume); overflow: hidden; }
  .jauge span { display: block; height: 100%; border-radius: 999px; background: var(--succes); transition: width calc(var(--vitesse) * 2) ease-out; transform-origin: left; animation: pousser calc(var(--vitesse) * 3) ease-out both; }
  .jauge.bientot_atteint span { background: #e08a00; }
  .jauge.depasse span { background: var(--crayon); }
  .jauge i { position: absolute; top: -2px; bottom: -2px; width: 2px; background: var(--texte-doux); }
  .etat { color: var(--texte-doux); }
  .etat.bientot_atteint { color: color-mix(in srgb, #e08a00 65%, var(--texte)); }
  .etat.depasse { color: var(--crayon); }
  @media (max-width: 700px) { .progression { min-width: 6rem; } }
</style>

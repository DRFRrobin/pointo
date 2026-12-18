<script>
  import { sansDoublon } from "./lib/garde.js";
  // Placements titre par titre (étape 3, tâche 3.10) : positions d'un compte de placement
  // (quantité, prix de revient moyen, cours, valorisation, plus-value), achats, ventes,
  // dividendes et cours saisis à la main. Chaque mouvement passe par une opération du compte.
  import { onMount } from "svelte";
  import { dateFr } from "./lib/format.js";
  import { iso } from "./lib/saisie.js";
  import { listeComptes, placementsCompte, ajouterMouvement, supprimerMouvement, definirCours } from "./lib/api.js";

  let { params = null, lectureSeule = false, rafraichir = 0, onmodifie = () => {}, onaller = () => {} } = $props();

  const aujourdhui = () => iso(new Date());
  const vierge = () => ({ titre_id: null, nom: "", isin: "", nature: "achat", date: aujourdhui(), quantite: "", montant: "" });

  let comptes = $state([]);
  let compteId = $state(null);
  let vue = $state(null);
  let saisie = $state(vierge());
  let cours = $state({});
  let erreur = $state("");
  let info = $state("");
  let voirSoldees = $state(false);

  const placements = $derived(comptes.filter((c) => c.groupe === "placements" && !c.ferme));
  const visibles = $derived(vue ? vue.positions.filter((p) => voirSoldees || !p.soldee) : []);

  async function charger() {
    if (!compteId) return;
    erreur = "";
    try {
      vue = await placementsCompte(compteId);
    } catch (e) {
      erreur = String(e);
    }
  }

  const ajouter = sansDoublon(ajouterSansGarde);

  async function ajouterSansGarde(ev) {
    ev.preventDefault();
    erreur = "";
    try {
      await ajouterMouvement(compteId, { ...saisie, titre_id: saisie.titre_id === "nouveau" ? null : saisie.titre_id });
      info = "Mouvement enregistré.";
      saisie = { ...vierge(), titre_id: saisie.titre_id, nature: saisie.nature };
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  }

  const retirer = sansDoublon(retirerSansGarde);

  async function retirerSansGarde(m) {
    erreur = "";
    try {
      await supprimerMouvement(m.id);
      info = "Mouvement supprimé (Ctrl+Z pour revenir).";
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function enregistrerCours(p) {
    const prix = (cours[p.titre_id] ?? "").trim();
    if (!prix) return;
    erreur = "";
    try {
      await definirCours(p.titre_id, aujourdhui(), prix);
      cours = { ...cours, [p.titre_id]: "" };
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  }

  onMount(async () => {
    comptes = await listeComptes();
  });

  $effect(() => {
    const voulu = params?.compte_id ?? null;
    if (!compteId && placements.length) compteId = placements.some((c) => c.id === voulu) ? voulu : placements[0].id;
  });

  $effect(() => {
    compteId;
    rafraichir;
    charger();
  });

  $effect(() => {
    if (vue && saisie.titre_id === null) saisie.titre_id = vue.titres.length ? vue.titres[0].id : "nouveau";
  });
</script>

<h2>Placements</h2>

{#if comptes.length && !placements.length}
  <div class="vide-ecran">
    <p>Les titres se tiennent sur un compte de placement (compte-titres, PEA, assurance-vie…). Créez d'abord ce compte.</p>
    {#if !lectureSeule}<button class="primaire" onclick={() => onaller("comptes")}>Créer un compte de placement</button>{/if}
  </div>
{:else if vue}
  <div class="entete carte">
    <label>Compte
      <select bind:value={compteId}>
        {#each placements as c}<option value={c.id}>{c.nom}</option>{/each}
      </select>
    </label>
    <p class="totaux">
      <span>Titres : <strong>{vue.valeur_titres}</strong></span>
      <span>Espèces : <strong>{vue.especes}</strong></span>
      <span>Total : <strong>{vue.total}</strong></span>
      <span>Plus-value latente : <strong class:gain={vue.plus_value_centimes > 0} class:perte={vue.plus_value_centimes < 0}>{vue.plus_value}</strong></span>
    </p>
  </div>

  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  {#if info}<p class="info" role="status">{info}</p>{/if}

  {#if vue.positions.length}
    <div class="defile">
      <table>
        <thead>
          <tr><th>Titre</th><th class="montant">Quantité</th><th class="montant">PRU</th><th class="montant">Cours</th><th class="montant">Valorisation</th><th class="montant">+/- latente</th>{#if !lectureSeule}<th>Nouveau cours</th>{/if}</tr>
        </thead>
        <tbody>
          {#each visibles as p (p.titre_id)}
            <tr class:soldee={p.soldee}>
              <td>{p.nom}{#if p.isin}<br /><small class="doux">{p.isin}</small>{/if}</td>
              <td class="montant">{p.quantite}</td>
              <td class="montant">{p.soldee ? "" : p.pru}</td>
              <td class="montant">{p.cours ?? "—"}{#if p.date_cours}<br /><small class="doux">{dateFr(p.date_cours)}</small>{/if}</td>
              <td class="montant">{p.soldee ? "" : p.valorisation}</td>
              <td class="montant" class:gain={p.plus_value_centimes > 0} class:perte={p.plus_value_centimes < 0}>
                {p.plus_value ?? "—"}{#if p.plus_value_pct}<br /><small>{p.plus_value_pct}</small>{/if}
              </td>
              {#if !lectureSeule}
                <td><input class="cours" inputmode="decimal" placeholder="Cours du jour" aria-label="Cours du jour de {p.nom}" bind:value={cours[p.titre_id]} onkeydown={(e) => e.key === "Enter" && enregistrerCours(p)} onblur={() => enregistrerCours(p)} /></td>
              {/if}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if vue.positions.some((p) => p.soldee)}
      <label class="case"><input type="checkbox" bind:checked={voirSoldees} /> Montrer les titres entièrement vendus</label>
    {/if}
    <p class="doux"><small>PRU : prix de revient moyen pondéré, frais d'achat compris. Un titre sans cours est compté à son prix de revient. Plus-values réalisées et dividendes : {vue.positions.map((p) => `${p.nom} ${p.realisee} / ${p.dividendes}`).join(" · ")}.</small></p>
  {:else}
    <p class="doux">Aucun titre sur ce compte pour l'instant : saisissez un premier achat ci-dessous.</p>
  {/if}

  {#if !lectureSeule}
    <form class="saisie carte" onsubmit={ajouter}>
      <label>Opération
        <select bind:value={saisie.nature}>
          <option value="achat">Achat</option>
          <option value="vente">Vente</option>
          <option value="dividende">Dividende</option>
        </select>
      </label>
      <label>Titre
        <select bind:value={saisie.titre_id}>
          {#each vue.titres as t}<option value={t.id}>{t.nom}</option>{/each}
          <option value="nouveau">Nouveau titre…</option>
        </select>
      </label>
      {#if saisie.titre_id === "nouveau"}
        <label>Nom <input bind:value={saisie.nom} required /></label>
        <label>ISIN <input bind:value={saisie.isin} maxlength="12" placeholder="Facultatif" /></label>
      {/if}
      <label>Date <input type="date" min="1900-01-01" max="2100-12-31" bind:value={saisie.date} required /></label>
      {#if saisie.nature !== "dividende"}
        <label>Quantité <input bind:value={saisie.quantite} inputmode="decimal" required /></label>
      {/if}
      <label>{saisie.nature === "achat" ? "Montant payé, frais compris" : "Montant reçu, net de frais"} <input bind:value={saisie.montant} inputmode="decimal" required /></label>
      <button class="primaire" type="submit">Enregistrer</button>
    </form>
  {/if}

  {#if vue.mouvements.length}
    <h3>Mouvements</h3>
    <div class="defile">
      <table>
        <thead><tr><th>Date</th><th>Opération</th><th>Titre</th><th class="montant">Quantité</th><th class="montant">Montant</th>{#if !lectureSeule}<th></th>{/if}</tr></thead>
        <tbody>
          {#each vue.mouvements as m (m.id)}
            <tr>
              <td>{dateFr(m.date)}</td>
              <td>{m.libelle}</td>
              <td>{m.titre}</td>
              <td class="montant">{m.quantite}</td>
              <td class="montant">{m.montant}</td>
              {#if !lectureSeule}<td><button class="mini" onclick={() => retirer(m)} title="Supprimer ce mouvement et son opération">Supprimer</button></td>{/if}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
  <p><button class="lien" onclick={() => onaller("registre")}>← Registre du compte</button></p>
{/if}

<style>
  .entete { display: flex; flex-wrap: wrap; gap: 0.75rem 1.5rem; align-items: end; }
  .entete label, .saisie label { display: grid; gap: 0.2rem; font-size: 0.88rem; color: var(--texte-doux); }
  .totaux { display: flex; flex-wrap: wrap; gap: 0.5rem 1.5rem; margin: 0; }
  .saisie { display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: end; margin-top: 0.75rem; }
  .saisie input:not([type="date" min="1900-01-01" max="2100-12-31"]) { width: 9rem; }
  input.cours { width: 7rem; }
  .doux { color: var(--texte-doux); }
  .montant { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .gain { color: var(--succes); }
  .perte { color: var(--crayon); }
  tr.soldee { color: var(--texte-doux); }
  table { width: 100%; }
  .defile { overflow-x: auto; margin-top: 0.75rem; }
  label.case { display: flex; gap: 0.4rem; align-items: center; margin-top: 0.4rem; }
  @media (max-width: 640px) {
    th:nth-child(3), td:nth-child(3) { display: none; }
  }
</style>

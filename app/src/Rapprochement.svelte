<script>
  import { dateFr } from "./lib/format.js";
  import { compteActif, choisirCompte } from "./lib/compteActif.svelte.js";
  import { onMount } from "svelte";
  import {
    listeComptes, vueRapprochement, demarrerRapprochement, modifierRapprochement,
    abandonnerRapprochement, terminerRapprochement, annulerDernierRapprochement,
    basculerPointage, journalAudit, aujourdHui,
  } from "./lib/api.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {}, onaller = () => {} } = $props();

  let comptes = $state([]);
  let compteId = $state(null);
  let vue = $state(null);
  let erreur = $state("");
  let info = $state("");
  let formulaire = $state({ date: aujourdHui(), solde: "" });
  let edition = $state(false); // modification de la date / du solde du relevé en cours
  let pause = $state(false);
  let confirmeAjustement = $state(false);
  let confirmeAnnulation = $state(false);
  let audit = $state([]);
  let afficherAudit = $state(false);

  async function charger() {
    if (compteId == null) return;
    try {
      vue = await vueRapprochement(compteId);
      audit = await journalAudit();
    } catch (e) {
      erreur = String(e);
    }
  }

  onMount(async () => {
    comptes = (await listeComptes().catch(() => [])).filter((c) => !c.ferme);
    compteId = choisirCompte(comptes);
    charger();
  });
  $effect(() => {
    rafraichir;
    charger();
  });

  async function action(f, message = "") {
    erreur = "";
    info = "";
    try {
      await f();
      if (message) info = message;
      await charger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }

  const commencer = () =>
    action(async () => {
      await demarrerRapprochement(compteId, formulaire.date, formulaire.solde);
      pause = false;
    });

  const enregistrerReleve = () =>
    action(async () => {
      await modifierRapprochement(compteId, vue.en_cours.id, formulaire.date, formulaire.solde);
      edition = false;
    });

  function modifierReleve() {
    formulaire = { date: vue.en_cours.date_releve, solde: vue.en_cours.solde_fin };
    edition = true;
  }

  const pointer = (o) => action(() => basculerPointage(o.id));

  const abandonner = () =>
    action(async () => {
      await abandonnerRapprochement(vue.en_cours.id);
      confirmeAjustement = false;
    }, "Rapprochement abandonné (les opérations pointées le restent).");

  const terminer = (ajuster) =>
    action(async () => {
      const n = await terminerRapprochement(vue.en_cours.id, ajuster);
      confirmeAjustement = false;
      info = `Rapprochement terminé : ${n} opération(s) rapprochée(s).`;
      formulaire = { date: aujourdHui(), solde: "" };
    });

  const annulerDernier = () =>
    action(async () => {
      await annulerDernierRapprochement(compteId);
      confirmeAnnulation = false;
    }, "Dernier rapprochement annulé : ses opérations sont de nouveau pointées.");

  const debits = $derived((vue?.en_cours?.operations ?? []).filter((o) => o.centimes < 0));
  const credits = $derived((vue?.en_cours?.operations ?? []).filter((o) => o.centimes >= 0));
  const suspectes = $derived((vue?.en_cours?.operations ?? []).filter((o) => o.suspecte));
  const doublons = $derived((vue?.en_cours?.operations ?? []).filter((o) => o.doublon));
</script>

{#if comptes.length === 0}
  <p>Le rapprochement compare un compte à son relevé bancaire. Commencez par créer votre premier compte.</p>
  {#if !lectureSeule}<button class="primaire" onclick={() => onaller("comptes")}>Créer un compte</button>{/if}
{:else}
  <div class="barre">
    <label>Compte
      <select bind:value={compteId} onchange={() => { compteActif.id = compteId; vue = null; pause = false; erreur = ""; info = ""; charger(); }}>
        {#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}
      </select>
    </label>
  </div>
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  {#if info}<p>{info}</p>{/if}

  {#if vue}
    {#if !vue.en_cours}
      <h2>Nouveau rapprochement</h2>
      <p>Solde de début : <strong>{vue.solde_debut} {vue.devise}</strong></p>
      {#if !lectureSeule}
        <div class="barre">
          <label>Date du relevé <input type="date" bind:value={formulaire.date} /></label>
          <label>{vue.libelle_releve} : solde final
            <input bind:value={formulaire.solde} placeholder="0,00" size="12" />
          </label>
          <button class="primaire" onclick={commencer}>Commencer</button>
        </div>
      {/if}
    {:else if pause}
      <h2>Rapprochement en pause</h2>
      <p>Le pointage est conservé, même si vous fermez le fichier.</p>
      <button class="primaire" onclick={() => (pause = false)}>Reprendre</button>
    {:else}
      {@const r = vue.en_cours}
      <h2>Rapprochement au {dateFr(r.date_releve)}</h2>
      <div class="bandeau" class:nul={r.ecart_centimes === 0}>
        <span>Solde de début<br /><strong>{r.solde_debut}</strong></span>
        <span>{vue.libelle_releve}<br /><strong>{r.solde_fin}</strong></span>
        <span>Total pointé<br /><strong>{r.total_pointe}</strong></span>
        <span>Écart<br /><strong class:negatif={r.ecart_centimes !== 0}>{r.ecart}</strong></span>
      </div>
      {#if !lectureSeule}
        {#if edition}
          <div class="barre">
            <label>Date du relevé <input type="date" bind:value={formulaire.date} /></label>
            <label>Solde final <input bind:value={formulaire.solde} size="12" /></label>
            <button onclick={enregistrerReleve}>Enregistrer</button>
            <button class="mini" onclick={() => (edition = false)}>Annuler</button>
          </div>
        {:else}
          <div class="barre">
            <button onclick={modifierReleve}>Modifier le relevé</button>
            <button onclick={() => (pause = true)}>Pause</button>
            <button onclick={abandonner}>Abandonner</button>
            <button class="primaire" disabled={r.ecart_centimes !== 0} onclick={() => terminer(false)}>Terminer</button>
          </div>
        {/if}
      {/if}

      {#if r.ecart_centimes !== 0}
        <section class="aide">
          <h3>Aide à la recherche de l'écart ({r.ecart} {vue.devise})</h3>
          <ul>
            {#if suspectes.length}
              <li>{suspectes.length} opération(s) ont un montant égal à l'écart ou à sa moitié (signe inversé) : repérées ⚠ ci-dessous.</li>
            {/if}
            {#if doublons.length}
              <li>{doublons.length} opération(s) ressemblent à un doublon (même montant et même tiers à quelques jours) : repérées ⧉.</li>
            {/if}
            {#if !suspectes.length && !doublons.length}
              <li>Aucune opération évidente. Vérifiez les opérations absentes du registre ou pointées par erreur.</li>
            {/if}
          </ul>
          {#if !lectureSeule}
            <label>
              <input type="checkbox" bind:checked={confirmeAjustement} />
              Créer une opération « Écart de rapprochement » de {r.ecart} {vue.devise}
            </label>
            <button disabled={!confirmeAjustement} onclick={() => terminer(true)}>Ajuster et terminer</button>
          {/if}
        </section>
      {/if}

      <div class="colonnes">
        {#each [["Débits", debits], ["Crédits", credits]] as [titre, liste]}
          <div>
            <h3>{titre}</h3>
            <table>
              <thead><tr><th>É</th><th>Date</th><th>Tiers</th><th class="montant">Montant</th></tr></thead>
              <tbody>
                {#each liste as o (o.id)}
                  <tr class:suspecte={o.suspecte} class:doublon={o.doublon}>
                    <td>
                      <button class="etat" disabled={lectureSeule} onclick={() => pointer(o)}
                        aria-label={o.pointee ? "Pointée" : "Non pointée"}>{o.pointee ? "C" : "○"}</button>
                    </td>
                    <td>{dateFr(o.date)}</td>
                    <td>{o.tiers || o.memo}{#if o.suspecte} <span title="Montant lié à l'écart">⚠</span>{/if}{#if o.doublon} <span title="Doublon probable">⧉</span>{/if}</td>
                    <td class="montant" class:negatif={o.centimes < 0}>{o.montant}</td>
                  </tr>
                {:else}
                  <tr><td colspan="4"><em>Aucune opération.</em></td></tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/each}
      </div>
    {/if}

    <h2>Historique</h2>
    {#if vue.historique.length === 0}
      <p><em>Aucun rapprochement terminé.</em></p>
    {:else}
      <table>
        <thead>
          <tr><th>Relevé du</th><th>Clôturé le</th><th class="montant">Solde de début</th><th class="montant">Solde final</th><th class="montant">Écart ajusté</th></tr>
        </thead>
        <tbody>
          {#each vue.historique as h (h.id)}
            <tr>
              <td>{dateFr(h.date_releve)}</td><td>{dateFr(h.date_cloture)}</td>
              <td class="montant">{h.solde_debut}</td><td class="montant">{h.solde_fin}</td>
              <td class="montant">{h.ajustement ?? "—"}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if !lectureSeule && !vue.en_cours}
        <label><input type="checkbox" bind:checked={confirmeAnnulation} /> Je confirme l'annulation du dernier rapprochement</label>
        <button disabled={!confirmeAnnulation} onclick={annulerDernier}>Annuler le dernier rapprochement</button>
      {/if}
    {/if}

    <h2>
      <button class="mini" onclick={() => (afficherAudit = !afficherAudit)}>
        Journal des modifications d'opérations rapprochées ({audit.length}) {afficherAudit ? "▲" : "▼"}
      </button>
    </h2>
    {#if afficherAudit}
      {#if audit.length === 0}
        <p><em>Aucune modification confirmée.</em></p>
      {:else}
        <table>
          <thead><tr><th>Date</th><th>Action</th><th>Objet</th></tr></thead>
          <tbody>
            {#each audit as e}
              <tr><td>{e.date}</td><td>{e.action}</td><td>{e.objet}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {/if}
  {/if}
{/if}

<style>
  .bandeau { display: flex; gap: 2rem; padding: 0.6rem 1rem; border: 1px solid var(--bordure, #ccc); border-radius: 6px; margin-bottom: 0.6rem; }
  .bandeau.nul { border-color: #2e7d32; }
  .colonnes { display: grid; grid-template-columns: 1fr 1fr; gap: 1rem; }
  .aide { border-left: 3px solid #f9a825; padding-left: 0.8rem; margin: 0.6rem 0; }
  tr.suspecte { background: rgba(249, 168, 37, 0.15); }
  tr.doublon { outline: 1px dashed #c62828; }
  td button.etat { min-width: 1.6rem; text-align: center; }
  @media (max-width: 900px) { .colonnes { grid-template-columns: 1fr; } }
</style>

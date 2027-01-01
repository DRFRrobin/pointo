<script>
  import { dateFr, symbole } from "./lib/format.js";
  import { compteActif, choisirCompte, demander } from "./lib/compteActif.svelte.js";
  import { ouvrirMenu, copierTexte } from "./lib/menuContextuel.svelte.js";
  import { onMount } from "svelte";
  import { annoncer } from "./lib/annonces.svelte.js";
  import Aide from "./Aide.svelte";
  import Icone from "./Icone.svelte";
  import MontantAnime from "./MontantAnime.svelte";
  import {
    listeComptes, vueRapprochement, demarrerRapprochement, modifierRapprochement,
    abandonnerRapprochement, terminerRapprochement, annulerDernierRapprochement,
    basculerPointage, pointerOperations, journalAudit, aujourdHui,
  } from "./lib/api.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {}, onaller = () => {} } = $props();

  let comptes = $state([]);
  let compteId = $state(null);
  let vue = $state(null);
  let erreur = $state("");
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
    try {
      await f();
      if (message) annoncer(message);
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

  let pointeeA = $state(null); // case qu'on vient de cliquer (animation)
  const pointer = (o) => {
    pointeeA = o.id;
    return action(() => basculerPointage(o.id));
  };
  /** Case d'en-tête : pointe toute la colonne, ou la dépointe si tout y est déjà pointé. */
  const pointerListe = (liste) => {
    const toutes = liste.length > 0 && liste.every((o) => o.pointee);
    return action(() => pointerOperations(liste.map((o) => o.id), !toutes));
  };

  /** Ouvre l'opération dans le registre du compte. */
  function voirDansRegistre(o) {
    compteActif.id = compteId;
    demander("operation", o.id);
    onaller("registre");
  }

  function menuOperation(e, o) {
    ouvrirMenu(e, [
      !lectureSeule && { libelle: o.pointee ? "Dépointer" : "Pointer", icone: "coche", action: () => pointer(o) },
      "-",
      { libelle: "Voir dans le registre", icone: "registre", action: () => voirDansRegistre(o) },
      { libelle: "Copier le montant", icone: "copier", action: () => copierTexte(o.montant) },
    ], o.tiers || o.memo || dateFr(o.date));
  }

  const abandonner = () =>
    action(async () => {
      await abandonnerRapprochement(vue.en_cours.id);
      confirmeAjustement = false;
    }, "Rapprochement abandonné (les opérations pointées le restent).");

  const terminer = (ajuster) =>
    action(async () => {
      const n = await terminerRapprochement(vue.en_cours.id, ajuster);
      confirmeAjustement = false;
      annoncer(n > 1 ? `Rapprochement terminé : ${n} opérations rapprochées.` : `Rapprochement terminé : ${n} opération rapprochée.`);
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

<div class="entete-page">
  <h2>Rapprochements</h2>
  <span class="aide-titre"><Aide titre="À propos du rapprochement">Rapprocher, c'est vérifier que vos opérations correspondent au relevé de la banque : cochez celles qui y figurent jusqu'à un écart nul, puis « Terminer » les verrouille.</Aide></span>
  {#if comptes.length}
    <label class="choix">Compte
      <select bind:value={compteId} onchange={() => { compteActif.id = compteId; vue = null; pause = false; erreur = ""; charger(); }}>
        {#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}
      </select>
    </label>
  {/if}
</div>
{#if comptes.length === 0}
  <p>Le rapprochement compare un compte à son relevé bancaire. Commencez par créer votre premier compte.</p>
  {#if !lectureSeule}<button class="primaire" onclick={() => onaller("comptes")}>Créer un compte</button>{/if}
{:else}
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

  {#if vue}
    {#if !vue.en_cours}
      <section class="carte depart">
      <h3>Nouveau rapprochement</h3>
      <p>Prenez votre relevé bancaire et recopiez sa date et son solde final. Solde de début : <strong>{vue.solde_debut} {symbole(vue.devise)}</strong></p>
      {#if !lectureSeule}
        <form class="champs-ligne" onsubmit={(e) => { e.preventDefault(); commencer(); }}>
          <label>Date du relevé <input type="date" min="1900-01-01" max="2100-12-31" bind:value={formulaire.date} /></label>
          <label>{vue.libelle_releve} : solde final
            <input bind:value={formulaire.solde} placeholder="0,00" size="12" />
          </label>
          <button class="primaire">Commencer</button>
        </form>
      {/if}
      </section>
    {:else if pause}
      <h3>Rapprochement en pause</h3>
      <p>Le pointage est conservé, même si vous fermez le fichier.</p>
      <button class="primaire" onclick={() => (pause = false)}>Reprendre</button>
    {:else}
      {@const r = vue.en_cours}
      <h3>Rapprochement au {dateFr(r.date_releve)}</h3>
      <div class="bandeau" class:nul={r.ecart_centimes === 0}>
        <span>Solde de début<br /><strong>{r.solde_debut}</strong></span>
        <span>{vue.libelle_releve}<br /><strong>{r.solde_fin}</strong></span>
        <span>Total pointé<br /><strong>{r.total_pointe}</strong></span>
        <span>Écart<br /><strong class:negatif={r.ecart_centimes !== 0}><MontantAnime centimes={r.ecart_centimes} texte={r.ecart} /></strong></span>
      </div>
      {#if !lectureSeule}
        {#if edition}
          <div class="barre">
            <label>Date du relevé <input type="date" min="1900-01-01" max="2100-12-31" bind:value={formulaire.date} /></label>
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
          <h3>Aide à la recherche de l'écart ({r.ecart} {symbole(vue.devise)})</h3>
          <ul>
            {#if suspectes.length}
              <li>{suspectes.length > 1 ? `${suspectes.length} opérations ont un montant égal à l'écart ou à sa moitié (signe inversé) : repérées « écart ? » ci-dessous.` : `${suspectes.length} opération a un montant égal à l'écart ou à sa moitié (signe inversé) : repérée « écart ? » ci-dessous.`}</li>
            {/if}
            {#if doublons.length}
              <li>{doublons.length > 1 ? `${doublons.length} opérations ressemblent à un doublon (même montant et même tiers à quelques jours) : repérées « doublon ? ».` : `${doublons.length} opération ressemble à un doublon (même montant et même tiers à quelques jours) : repérée « doublon ? ».`}</li>
            {/if}
            {#if !suspectes.length && !doublons.length}
              <li>Aucune opération évidente. Vérifiez les opérations absentes du registre ou pointées par erreur.</li>
            {/if}
          </ul>
          {#if !lectureSeule}
            <label>
              <input type="checkbox" bind:checked={confirmeAjustement} />
              Créer une opération « Écart de rapprochement » de {r.ecart} {symbole(vue.devise)}
            </label>
            <button disabled={!confirmeAjustement} onclick={() => terminer(true)}>Ajuster et terminer</button>
          {/if}
        </section>
      {/if}

      <div class="colonnes">
        {#each [["Débits (sorties)", debits], ["Crédits (entrées)", credits]] as [titre, liste]}
          {@const pointees = liste.filter((o) => o.pointee).length}
          {@const toutes = liste.length > 0 && pointees === liste.length}
          <section class="colonne" aria-label={titre}>
            <h3>{titre} <small>{pointees} pointée{pointees > 1 ? "s" : ""} sur {liste.length}</small></h3>
            <table class="liste-rappro">
              <thead>
                <tr>
                  <th class="col-pointage">
                    {#if !lectureSeule}
                      <button
                        class="case"
                        class:cochee={toutes}
                        class:partielle={!toutes && pointees > 0}
                        disabled={!liste.length}
                        onclick={() => pointerListe(liste)}
                        title={toutes ? `Dépointer tous les ${titre.toLowerCase()}` : `Pointer tous les ${titre.toLowerCase()}`}
                        aria-label={toutes ? `Dépointer tous les ${titre.toLowerCase()}` : `Pointer tous les ${titre.toLowerCase()}`}
                      >{toutes ? "✓" : pointees > 0 ? "–" : ""}</button>
                    {:else}
                      <span class="visuellement-cache">Pointé</span>
                    {/if}
                  </th>
                  <th>Date</th>
                  <th>Tiers <small class="doux">et mémo</small></th>
                  <th class="montant">Montant</th>
                </tr>
              </thead>
              <tbody>
                {#each liste as o (o.id)}
                  <tr class:suspecte={o.suspecte} class:doublon={o.doublon} class:pointee={o.pointee} oncontextmenu={(e) => menuOperation(e, o)}>
                    <td class="col-pointage">
                      <button
                        class="case"
                        class:cochee={o.pointee}
                        class:vient={pointeeA === o.id}
                        disabled={lectureSeule}
                        onclick={() => pointer(o)}
                        title={o.pointee ? "Pointée : cliquer pour dépointer" : "Non pointée : cliquer pour pointer"}
                        aria-label={o.pointee ? "Pointée" : "Non pointée"}
                        aria-pressed={o.pointee}
                      >{o.pointee ? "✓" : ""}</button>
                    </td>
                    <td class="date">{dateFr(o.date)}</td>
                    <td class="tiers">
                      <span>{o.tiers || o.memo}{#if o.suspecte}{" "}<span class="indice ecart" title="Montant égal à l'écart, ou à sa moitié avec le signe inversé">écart ?</span>{/if}{#if o.doublon}{" "}<span class="indice double" title="Même montant et même tiers à quelques jours d'écart">doublon ?</span>{/if}</span>
                      {#if o.tiers && o.memo}<small class="memo">{o.memo}</small>{/if}
                    </td>
                    <td class="montant" class:negatif={o.centimes < 0}>{o.montant}</td>
                  </tr>
                {:else}
                  <tr class="vide"><td colspan="4">Aucune opération.</td></tr>
                {/each}
              </tbody>
            </table>
          </section>
        {/each}
      </div>
    {/if}

    <h3>Historique</h3>
    {#if vue.historique.length === 0}
      <p class="doux">Aucun rapprochement terminé sur ce compte.</p>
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

    <p class="journal">
      <button class="lien" aria-expanded={afficherAudit} onclick={() => (afficherAudit = !afficherAudit)}>
        <span class="fleche" class:ouvert={afficherAudit} aria-hidden="true"><Icone nom="suivant" taille="0.9em" /></span>
        Journal des modifications d'opérations rapprochées ({audit.length})
      </button>
    </p>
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
  .choix { display: inline-flex; align-items: center; gap: 0.4rem; color: var(--texte-doux); font-size: 0.9rem; }
  .depart { max-width: 46rem; }
  .depart h3 { margin-top: 0; }
  .journal { margin-top: 1.2rem; }
  .fleche { display: inline-grid; transition: rotate var(--vitesse); }
  .fleche.ouvert { rotate: 90deg; }
  .bandeau {
    transition: background var(--vitesse), border-color var(--vitesse);
    display: flex; flex-wrap: wrap; gap: 0.4rem 2rem; padding: 0.55rem 1rem; margin-bottom: 0.6rem;
    border-radius: var(--rayon); box-shadow: var(--ombre); color: var(--texte-doux); font-size: 0.9rem;
    background: color-mix(in srgb, #ffb703 18%, var(--surface)); border: 1px solid color-mix(in srgb, #ffb703 55%, var(--bordure));
  }
  .bandeau strong { color: var(--texte); font-variant-numeric: tabular-nums; }
  .bandeau strong.negatif { color: var(--crayon); }
  .bandeau.nul { background: color-mix(in srgb, var(--succes) 14%, var(--surface)); border-color: var(--succes); }
  .colonnes { display: grid; grid-template-columns: 1fr 1fr; gap: 1rem; align-items: start; }
  .colonne h3 { display: flex; align-items: baseline; gap: 0.6rem; }
  .colonne h3 small, .doux { color: var(--texte-doux); font-weight: 400; font-size: 0.82rem; }
  .aide { border-left: 3px solid var(--avertissement); padding-left: 0.8rem; margin: 0.6rem 0; }
  th.col-pointage, td.col-pointage { width: 1%; white-space: nowrap; text-align: center; }
  td.date { white-space: nowrap; }
  td.tiers span { display: block; }
  td.tiers .memo { display: block; color: var(--texte-doux); font-size: 0.82rem; }
  .liste-rappro tbody tr { cursor: default; }
  /* Opérations à regarder en premier : liseré et fond légers, couleurs du thème. */
  tr.suspecte td { background: color-mix(in srgb, var(--avertissement) 10%, transparent); }
  tr.suspecte td:first-child { box-shadow: inset 3px 0 0 var(--avertissement); }
  tr.doublon td { background: color-mix(in srgb, var(--crayon) 8%, transparent); }
  tr.doublon td:first-child { box-shadow: inset 3px 0 0 var(--crayon); }
  .indice {
    display: inline-block; padding: 0 0.45rem; border-radius: 999px; font-size: 0.75rem; font-weight: 600; line-height: 1.5;
    vertical-align: 0.05em; white-space: nowrap;
  }
  .indice.ecart { color: var(--avertissement); background: color-mix(in srgb, var(--avertissement) 14%, transparent); }
  .indice.double { color: var(--crayon); background: color-mix(in srgb, var(--crayon) 12%, transparent); }
  td.tiers .indice { display: inline-block; }
  tr.vide td { padding: 1rem 0.8rem; color: var(--texte-doux); text-align: center; }
  .visuellement-cache { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  @media (max-width: 900px) { .colonnes { grid-template-columns: 1fr; } }
</style>

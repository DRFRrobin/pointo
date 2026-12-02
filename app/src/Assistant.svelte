<script>
  // Assistant (onglet « Questions ») : une discussion en français avec le modèle choisi dans les
  // Paramètres. Il fait calculer Pointo avec ses outils locaux et, selon le réglage, modifie le
  // fichier (catégories, opérations, ticket joint) : tout de suite, après votre confirmation, ou
  // jamais. Les discussions sont enregistrées dans le fichier de comptes ouvert.
  import { onMount, tick } from "svelte";
  import {
    poserQuestion, listerDiscussions, ouvrirDiscussion, renommerDiscussion, supprimerDiscussion,
    deciderAction, annulerActionAssistant, modeAssistant, enregistrerModeAssistant, choisirFichier,
  } from "./lib/api.js";
  import { dateFr } from "./lib/format.js";
  import { MODES, STATUTS, quand, filtrerDiscussions } from "./lib/assistant.js";

  let { onaller = () => {}, onmodifie = () => {}, onoperation = () => {} } = $props();

  const EXEMPLES = [
    "Combien ai-je dépensé en restaurants cette année ?",
    "Quelles sont mes plus grosses dépenses du mois dernier ?",
    "Classe mes achats chez Picard en Alimentation",
    "Quel est le solde de mes comptes ?",
  ];

  const NOMS_OUTILS = {
    lister_comptes: "comptes",
    lister_categories: "catégories",
    chercher_operations: "recherche d'opérations",
    total_operations: "total d'opérations",
    recapitulatif: "récapitulatif par catégorie",
    proposer_operation: "proposition à valider",
    changer_categorie: "changement de catégorie",
    modifier_operation: "modification d'opération",
    ajouter_operation: "ajout d'opération",
    creer_categorie: "création de catégorie",
    renommer_categorie: "renommage de catégorie",
  };

  let discussions = $state([]);
  let recherche = $state("");
  let courante = $state(null); // { id, titre, messages }
  let enAttente = $state(null); // question en cours d'envoi { question, ticket }
  let question = $state("");
  let ticket = $state(null); // chemin de la photo à joindre
  let enCours = $state(false);
  let erreur = $state("");
  let mode = $state("manuel");
  let renommage = $state(null); // { id, titre }
  let suppression = $state(null); // id
  let actionEnCours = $state(null); // numéro
  let fil;

  const visibles = $derived(filtrerDiscussions(discussions, recherche));
  const nomTicket = (chemin) => chemin?.split(/[\\/]/).pop() ?? "";

  onMount(async () => {
    try {
      mode = await modeAssistant();
    } catch {
      // Réglage illisible : « à confirmer » par défaut.
    }
    await rafraichirListe();
  });

  async function rafraichirListe() {
    try {
      discussions = await listerDiscussions();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function defiler() {
    await tick();
    fil?.scrollTo?.({ top: fil.scrollHeight, behavior: "smooth" });
  }

  function nouvelle() {
    courante = null;
    erreur = "";
    question = "";
    ticket = null;
  }

  async function ouvrir(id) {
    if (enCours) return;
    erreur = "";
    try {
      courante = await ouvrirDiscussion(id);
      await defiler();
    } catch (e) {
      erreur = String(e);
    }
  }

  function apresReponse(v) {
    courante = v;
    if (v.modifie || v.brouillon_ajoute) onmodifie();
  }

  async function envoyer(texte = question) {
    const q = texte.trim();
    if ((!q && !ticket) || enCours) return;
    erreur = "";
    enCours = true;
    const joint = ticket;
    enAttente = { question: q || "Voici un ticket de caisse : ajoute-le à mes comptes.", ticket: joint };
    question = "";
    ticket = null;
    await defiler();
    try {
      apresReponse(await poserQuestion(courante?.id ?? null, q, joint));
      await rafraichirListe();
    } catch (e) {
      erreur = String(e);
      question = q;
      ticket = joint;
    } finally {
      enAttente = null;
      enCours = false;
      await defiler();
    }
  }

  async function joindreTicket() {
    const chemin = await choisirFichier("Photo du ticket", ["jpg", "jpeg", "png"]);
    if (chemin) ticket = chemin;
  }

  async function decider(numero, appliquer) {
    actionEnCours = numero;
    erreur = "";
    try {
      apresReponse(await deciderAction(courante.id, numero, appliquer));
    } catch (e) {
      erreur = String(e);
    } finally {
      actionEnCours = null;
    }
  }

  async function annulerAction(numero) {
    actionEnCours = numero;
    erreur = "";
    try {
      apresReponse(await annulerActionAssistant(courante.id, numero));
    } catch (e) {
      erreur = String(e);
    } finally {
      actionEnCours = null;
    }
  }

  async function validerRenommage() {
    const r = renommage;
    renommage = null;
    if (!r?.titre.trim()) return;
    try {
      await renommerDiscussion(r.id, r.titre);
      if (courante?.id === r.id) courante.titre = r.titre.trim();
      await rafraichirListe();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function supprimer(id) {
    suppression = null;
    try {
      await supprimerDiscussion(id);
      if (courante?.id === id) nouvelle();
      await rafraichirListe();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function changerMode(m) {
    const avant = mode;
    mode = m;
    try {
      await enregistrerModeAssistant(m);
    } catch (e) {
      mode = avant;
      erreur = String(e);
    }
  }

  function focus(n) {
    n.focus();
    n.select?.();
  }
</script>

<div class="assistant">
  <aside class="liste" aria-label="Discussions">
    <button class="primaire nouvelle" onclick={nouvelle} disabled={enCours}>+ Nouvelle discussion</button>
    {#if discussions.length > 6}
      <input type="search" bind:value={recherche} placeholder="Chercher une discussion" aria-label="Chercher une discussion" />
    {/if}
    {#if !discussions.length}
      <p class="doux vide">Vos discussions s'enregistrent dans le fichier de comptes ouvert.</p>
    {/if}
    <ul>
      {#each visibles as d (d.id)}
        <li class:active={courante?.id === d.id}>
          {#if renommage?.id === d.id}
            <form onsubmit={(e) => { e.preventDefault(); validerRenommage(); }}>
              <input bind:value={renommage.titre} use:focus aria-label="Nouveau titre"
                onkeydown={(e) => e.key === "Escape" && (renommage = null)} onblur={validerRenommage} />
            </form>
          {:else if suppression === d.id}
            <div class="confirmer" role="alert">
              <span>Supprimer cette discussion ?</span>
              <button class="mini danger" onclick={() => supprimer(d.id)}>Supprimer</button>
              <button class="mini" onclick={() => (suppression = null)}>Garder</button>
            </div>
          {:else}
            <button class="titre" onclick={() => ouvrir(d.id)} title={d.titre}>
              <span>{d.titre}</span><small>{quand(d.modifie_le)}</small>
            </button>
            <span class="outils-ligne">
              <button class="icone" title="Renommer" aria-label="Renommer « {d.titre} »" onclick={() => (renommage = { id: d.id, titre: d.titre })}>✏️</button>
              <button class="icone" title="Supprimer" aria-label="Supprimer « {d.titre} »" onclick={() => (suppression = d.id)}>🗑</button>
            </span>
          {/if}
        </li>
      {/each}
    </ul>
  </aside>

  <section class="discussion">
    <header>
      <h2>{courante?.titre ?? "Questions sur vos comptes"}</h2>
      <label class="mode" title="Ce que l'assistant peut modifier (aussi dans les Paramètres)">
        Modifications
        <select value={mode} onchange={(e) => changerMode(e.currentTarget.value)}>
          {#each MODES as [code, libelle]}<option value={code}>{libelle}</option>{/each}
        </select>
      </label>
    </header>
    <p class="doux aide-mode">{MODES.find(([m]) => m === mode)?.[2]}</p>

    <div class="fil" bind:this={fil}>
      {#if !courante?.messages.length && !enAttente}
        <p class="doux">Posez une question en français, demandez une modification, ou joignez la photo d'un ticket de caisse pour l'ajouter à vos comptes.</p>
        <div class="exemples">
          {#each EXEMPLES as e}<button onclick={() => envoyer(e)} disabled={enCours}>{e}</button>{/each}
        </div>
      {/if}
      {#each courante?.messages ?? [] as m, i (i)}
        <div class="bulle question">
          {m.question}
          {#if m.ticket}<span class="piece">🧾 {m.ticket.nom}</span>{/if}
        </div>
        <div class="bulle reponse">
          <p class="texte">{m.reponse}</p>
          {#each m.actions as a (a.numero)}
            <div class="action {a.statut}">
              <div class="entete-action">
                <span class="statut">{STATUTS[a.statut] ?? a.statut}</span>
                <small class="doux">Modification n°{a.numero}</small>
              </div>
              <p class="resume">{a.preparee.resume}</p>
              {#if a.detail && a.statut !== "proposee"}<p class="detail"><small>{a.detail}</small></p>{/if}
              <div class="boutons">
                {#if a.statut === "proposee"}
                  <button class="primaire" onclick={() => decider(a.numero, true)} disabled={actionEnCours !== null}>Appliquer</button>
                  <button onclick={() => decider(a.numero, false)} disabled={actionEnCours !== null}>Refuser</button>
                {:else if a.statut === "appliquee" && a.appliquee}
                  <button onclick={() => annulerAction(a.numero)} disabled={actionEnCours !== null}>Annuler cette modification</button>
                {/if}
                {#if a.operation && a.statut === "appliquee"}
                  <button class="lien" onclick={() => onoperation(a.operation)}>Voir dans le registre</button>
                {/if}
              </div>
            </div>
          {/each}
          {#if m.outils.length}
            <p class="doux"><small>Fait par Pointo : {[...new Set(m.outils)].map((o) => NOMS_OUTILS[o] ?? o).join(", ")}.</small></p>
          {/if}
          {#if m.brouillon_ajoute}
            <p class="doux"><small>Une opération attend votre validation : bouton 📥 « À valider » en haut de la fenêtre.</small></p>
          {/if}
          {#if m.operations.length}
            <details>
              <summary>{m.operations.length} opération{m.operations.length > 1 ? "s" : ""} consultée{m.operations.length > 1 ? "s" : ""}</summary>
              <ul class="ops">
                {#each m.operations as o (o.id)}
                  <li><button class="lien" onclick={() => onoperation(o)} title="Ouvrir dans le registre de {o.compte}">
                    <span>{dateFr(o.date)}</span><span class="tiers">{o.tiers || o.memo || "—"}</span><span class="montant">{o.montant}</span>
                  </button></li>
                {/each}
              </ul>
            </details>
          {/if}
        </div>
      {/each}
      {#if enAttente}
        <div class="bulle question">
          {enAttente.question}
          {#if enAttente.ticket}<span class="piece">🧾 {nomTicket(enAttente.ticket)}</span>{/if}
        </div>
        <div class="bulle reponse attente" role="status">{enAttente.ticket ? "Pointo lit le ticket…" : "Pointo réfléchit…"}</div>
      {/if}
    </div>

    {#if erreur}
      <p class="erreur" role="alert">{erreur}
        {#if /désactivée|clé|LM Studio|Ollama|Paramètres/.test(erreur)}<button class="lien" onclick={() => onaller("parametres")}>Ouvrir les Paramètres</button>{/if}
      </p>
    {/if}

    {#if ticket}
      <p class="ticket-joint">🧾 {nomTicket(ticket)} <button class="icone" aria-label="Retirer le ticket" title="Retirer le ticket" onclick={() => (ticket = null)}>✕</button></p>
    {/if}
    <form class="saisie" onsubmit={(ev) => { ev.preventDefault(); envoyer(); }}>
      <button type="button" class="icone joindre" onclick={joindreTicket} disabled={enCours} title="Joindre la photo d'un ticket" aria-label="Joindre la photo d'un ticket">📎</button>
      <input bind:value={question} placeholder={ticket ? "Précisez si besoin (compte, catégorie…)" : courante ? "Votre message…" : "Votre question…"} aria-label="Votre message" disabled={enCours} />
      <button class="primaire" type="submit" disabled={enCours || (!question.trim() && !ticket)}>Envoyer</button>
    </form>
  </section>
</div>

<style>
  .doux { color: var(--texte-doux); }
  .assistant { display: grid; grid-template-columns: 15rem minmax(0, 1fr); gap: 1rem; align-items: start; }
  @media (max-width: 800px) { .assistant { grid-template-columns: 1fr; } .liste ul { max-height: 10rem; } }

  .liste { display: flex; flex-direction: column; gap: 0.5rem; position: sticky; top: 0; }
  .liste ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; max-height: 70vh; overflow-y: auto; }
  .liste li { display: flex; align-items: center; border-radius: var(--rayon); }
  .liste li:hover, .liste li.active { background: var(--brume); }
  .liste li form, .liste li input { flex: 1; min-width: 0; }
  .liste .titre { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; gap: 0.1rem; background: none; border: 0; box-shadow: none; transform: none; padding: 0.4rem 0.5rem; text-align: left; cursor: pointer; color: inherit; }
  .liste .titre span { width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .liste .titre small { color: var(--texte-doux); }
  .liste .outils-ligne { display: flex; opacity: 0; transition: opacity var(--vitesse); }
  .liste li:hover .outils-ligne, .liste li:focus-within .outils-ligne, .liste li.active .outils-ligne { opacity: 1; }
  .icone { background: none; border: 0; box-shadow: none; padding: 0.2rem 0.3rem; cursor: pointer; border-radius: 6px; }
  .icone:hover { background: var(--surface); }
  .confirmer { display: flex; flex-wrap: wrap; align-items: center; gap: 0.3rem; padding: 0.35rem 0.5rem; font-size: 0.9em; }
  .vide { font-size: 0.9em; }

  header { display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; flex-wrap: wrap; }
  header h2 { margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .mode { display: flex; align-items: center; gap: 0.4rem; color: var(--texte-doux); font-size: 0.9em; }
  .aide-mode { margin: 0.25rem 0 0.5rem; font-size: 0.9em; }

  .fil { display: flex; flex-direction: column; gap: 0.6rem; max-height: 60vh; overflow-y: auto; padding: 0.25rem 0; }
  .bulle { max-width: 46rem; padding: 0.6rem 0.85rem; border-radius: var(--rayon); }
  .question { align-self: flex-end; background: var(--encre); color: var(--sur-encre); white-space: pre-wrap; }
  .question .piece { display: block; margin-top: 0.3rem; font-size: 0.85em; opacity: 0.9; }
  .reponse { align-self: flex-start; background: var(--surface); border: 1px solid var(--bordure); }
  .reponse .texte { white-space: pre-wrap; margin: 0 0 0.3rem; }
  .attente { color: var(--texte-doux); font-style: italic; }
  .exemples { display: flex; flex-wrap: wrap; gap: 0.5rem; }

  .action { border: 1px solid var(--bordure); border-left: 4px solid var(--encre-texte); border-radius: var(--rayon); padding: 0.5rem 0.7rem; margin: 0.5rem 0; background: var(--papier); }
  .action.appliquee { border-left-color: var(--succes); }
  .action.refusee, .action.annulee { border-left-color: var(--bordure); opacity: 0.8; }
  .action.echec { border-left-color: var(--crayon); }
  .entete-action { display: flex; justify-content: space-between; gap: 0.5rem; }
  .statut { font-weight: 600; font-size: 0.85em; }
  .action.appliquee .statut { color: var(--succes); }
  .action.echec .statut { color: var(--crayon); }
  .resume { white-space: pre-wrap; margin: 0.3rem 0; }
  .detail { margin: 0 0 0.3rem; color: var(--texte-doux); }
  .boutons { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; }

  .ticket-joint { margin: 0.5rem 0 0; display: flex; align-items: center; gap: 0.3rem; }
  .saisie { display: flex; gap: 0.5rem; margin-top: 0.75rem; align-items: center; }
  .saisie input { flex: 1 1 16rem; min-width: 0; }
  .joindre { font-size: 1.2em; }
  .ops { list-style: none; padding: 0; margin: 0.4rem 0 0; }
  .ops button { display: grid; grid-template-columns: 6.5rem 1fr auto; gap: 0.6rem; width: 100%; text-align: left; }
  .ops .montant { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .ops .tiers { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>

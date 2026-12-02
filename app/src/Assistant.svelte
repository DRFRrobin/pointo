<script>
  // Assistant de questions (étape 3, tâche 3.8) : une question en français sur les comptes ;
  // le modèle choisi dans les Paramètres (local, en ligne gratuit ou Claude) fait calculer
  // Pointo avec ses outils locaux, puis répond en citant les opérations trouvées. Rien n'est
  // modifié : une opération proposée arrive dans la boîte « À valider ».
  import { tick } from "svelte";
  import { poserQuestion } from "./lib/api.js";
  import { dateFr } from "./lib/format.js";

  let { onaller = () => {}, onmodifie = () => {}, onoperation = () => {} } = $props();

  const EXEMPLES = [
    "Combien ai-je dépensé en restaurants cette année ?",
    "Quelles sont mes plus grosses dépenses du mois dernier ?",
    "Combien ai-je payé à la boulangerie depuis septembre ?",
    "Quel est le solde de mes comptes ?",
  ];

  let historique = $state([]);
  let echanges = $state([]);
  let question = $state("");
  let enCours = $state(false);
  let erreur = $state("");
  let fil;

  const NOMS_OUTILS = {
    lister_comptes: "comptes",
    lister_categories: "catégories",
    chercher_operations: "recherche d'opérations",
    total_operations: "total d'opérations",
    recapitulatif: "récapitulatif par catégorie",
    proposer_operation: "proposition à valider",
  };

  async function envoyer(texte = question) {
    const q = texte.trim();
    if (!q || enCours) return;
    erreur = "";
    enCours = true;
    echanges = [...echanges, { question: q, reponse: null }];
    question = "";
    await tick();
    fil?.scrollTo?.({ top: fil.scrollHeight, behavior: "smooth" });
    try {
      const r = await poserQuestion(historique, q);
      historique = r.historique;
      echanges[echanges.length - 1].reponse = r;
      if (r.brouillon_ajoute) onmodifie();
    } catch (e) {
      erreur = String(e);
      echanges = echanges.slice(0, -1);
      question = q;
    } finally {
      enCours = false;
      await tick();
      fil?.scrollTo?.({ top: fil.scrollHeight, behavior: "smooth" });
    }
  }

  function recommencer() {
    historique = [];
    echanges = [];
    erreur = "";
  }
</script>

<h2>Questions sur vos comptes</h2>
<p class="doux">Posez une question en français. Le modèle choisi dans les Paramètres fait calculer Pointo sur votre fichier et répond en citant les opérations. Il ne modifie rien.</p>

<div class="fil" bind:this={fil}>
  {#if !echanges.length}
    <div class="exemples">
      {#each EXEMPLES as e}<button onclick={() => envoyer(e)} disabled={enCours}>{e}</button>{/each}
    </div>
  {/if}
  {#each echanges as e, i (i)}
    <div class="bulle question">{e.question}</div>
    {#if e.reponse}
      <div class="bulle reponse">
        <p class="texte">{e.reponse.reponse}</p>
        {#if e.reponse.outils.length}
          <p class="doux"><small>Calculs faits par Pointo : {[...new Set(e.reponse.outils)].map((o) => NOMS_OUTILS[o] ?? o).join(", ")}.</small></p>
        {/if}
        {#if e.reponse.brouillon_ajoute}
          <p class="doux"><small>Une opération attend votre validation : bouton 📥 « À valider » en haut de la fenêtre.</small></p>
        {/if}
        {#if e.reponse.operations.length}
          <details>
            <summary>{e.reponse.operations.length} opération{e.reponse.operations.length > 1 ? "s" : ""} consultée{e.reponse.operations.length > 1 ? "s" : ""}</summary>
            <ul class="ops">
              {#each e.reponse.operations as o (o.id)}
                <li><button class="lien" onclick={() => onoperation(o)} title="Ouvrir dans le registre de {o.compte}">
                  <span>{dateFr(o.date)}</span><span class="tiers">{o.tiers || o.memo || "—"}</span><span class="montant">{o.montant}</span>
                </button></li>
              {/each}
            </ul>
          </details>
        {/if}
      </div>
    {:else}
      <div class="bulle reponse attente" role="status">Pointo calcule…</div>
    {/if}
  {/each}
</div>

{#if erreur}
  <p class="erreur" role="alert">{erreur}
    {#if /désactivée|clé|LM Studio|Ollama|Paramètres/.test(erreur)}<button class="lien" onclick={() => onaller("parametres")}>Ouvrir les Paramètres</button>{/if}
  </p>
{/if}

<form class="saisie" onsubmit={(ev) => { ev.preventDefault(); envoyer(); }}>
  <input bind:value={question} placeholder="Votre question…" aria-label="Votre question" disabled={enCours} />
  <button class="primaire" type="submit" disabled={enCours || !question.trim()}>Demander</button>
  {#if echanges.length}<button type="button" onclick={recommencer} disabled={enCours}>Nouvelle conversation</button>{/if}
</form>

<style>
  .doux { color: var(--texte-doux); }
  .fil { display: flex; flex-direction: column; gap: 0.6rem; max-height: 60vh; overflow-y: auto; padding: 0.25rem 0; }
  .bulle { max-width: 46rem; padding: 0.6rem 0.85rem; border-radius: var(--rayon); }
  .question { align-self: flex-end; background: var(--encre); color: var(--sur-encre); }
  .reponse { align-self: flex-start; background: var(--surface); border: 1px solid var(--bordure); }
  .reponse .texte { white-space: pre-wrap; margin: 0 0 0.3rem; }
  .attente { color: var(--texte-doux); font-style: italic; }
  .exemples { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  .saisie { display: flex; gap: 0.5rem; margin-top: 0.75rem; flex-wrap: wrap; }
  .saisie input { flex: 1 1 16rem; min-width: 0; }
  .ops { list-style: none; padding: 0; margin: 0.4rem 0 0; }
  .ops button { display: grid; grid-template-columns: 6.5rem 1fr auto; gap: 0.6rem; width: 100%; text-align: left; }
  .ops .montant { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .ops .tiers { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>

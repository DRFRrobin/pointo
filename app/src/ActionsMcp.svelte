<script>
  // Modifications demandées par un assistant branché par MCP (Claude Desktop…) :
  // - mode « à confirmer » : une fenêtre montre la modification, l'utilisateur l'applique ou la refuse ;
  // - modification faite : un bandeau l'annonce, avec « Annuler ».
  import { onMount } from "svelte";
  import { confirmationsMcp, repondreConfirmationMcp, annulerActionMcp, ecouterMcp } from "./lib/api.js";

  let { onmodifie = () => {} } = $props();

  let attentes = $state([]);
  let faites = $state([]);
  let erreur = $state("");
  let enCours = $state(false);

  const courante = $derived(attentes[0] ?? null);

  onMount(() => {
    confirmationsMcp().then((c) => (attentes = c)).catch(() => {});
    return ecouterMcp({
      "mcp-confirmation": (c) => {
        if (!attentes.some((a) => a.numero === c.numero)) attentes = [...attentes, c];
      },
      "mcp-confirmation-fin": (numero) => {
        attentes = attentes.filter((a) => a.numero !== numero);
      },
      "mcp-action": (a) => {
        faites = [...faites.slice(-2), { ...a, etat: "faite" }];
        onmodifie();
      },
    });
  });

  async function repondre(accepte) {
    if (!courante) return;
    const numero = courante.numero;
    erreur = "";
    enCours = true;
    try {
      await repondreConfirmationMcp(numero, accepte);
    } catch (e) {
      erreur = String(e);
    } finally {
      attentes = attentes.filter((a) => a.numero !== numero);
      enCours = false;
    }
  }

  async function annuler(a) {
    try {
      const message = await annulerActionMcp(a.numero);
      faites = faites.map((f) => (f.numero === a.numero ? { ...f, etat: "annulee", detail: message } : f));
      onmodifie();
    } catch (e) {
      faites = faites.map((f) => (f.numero === a.numero ? { ...f, etat: "erreur", detail: String(e) } : f));
    }
  }

  const fermer = (a) => (faites = faites.filter((f) => f.numero !== a.numero));
</script>

{#each faites as a (a.numero)}
  <div class="bandeau-mcp" role="status">
    <span>🤖 <strong>Claude Desktop</strong> {a.etat === "annulee" ? "— annulé :" : "a modifié vos comptes :"}</span>
    <pre>{a.message}</pre>
    {#if a.etat === "faite"}
      <button onclick={() => annuler(a)}>Annuler</button>
    {:else if a.etat === "erreur"}
      <span class="negatif">{a.detail}</span>
    {/if}
    <button class="mini" onclick={() => fermer(a)}>Fermer</button>
  </div>
{/each}

{#if courante}
  <div class="voile" role="presentation" onkeydown={(e) => { if (e.key === "Escape" && !enCours) { e.stopPropagation(); repondre(false); } }}>
    <div class="boite carte" role="dialog" aria-modal="true" aria-labelledby="titre-mcp">
      <h3 id="titre-mcp">🤖 Claude Desktop demande une modification</h3>
      <pre class="resume">{courante.resume}</pre>
      <p class="doux">
        Pointo a vérifié la demande. Si vous l'appliquez, une sauvegarde du fichier est faite d'abord, la
        modification est notée dans le journal et vous pourrez l'annuler.
      </p>
      {#if attentes.length > 1}<p class="doux">{attentes.length - 1 > 1 ? `Encore ${attentes.length - 1} demandes après celle-ci.` : `Encore ${attentes.length - 1} demande après celle-ci.`}</p>{/if}
      {#if erreur}<p class="negatif" role="alert">{erreur}</p>{/if}
      <div class="actions">
        <!-- svelte-ignore a11y_autofocus -->
        <button class="primaire" onclick={() => repondre(true)} disabled={enCours} autofocus>Appliquer</button>
        <button onclick={() => repondre(false)} disabled={enCours}>Refuser</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .voile { position: fixed; inset: var(--haut-bandeau) 0 0 0; background: rgba(10, 14, 30, 0.45); display: grid; place-items: center; z-index: 60; padding: 1rem; }
  .boite { width: min(32rem, 100%); display: grid; gap: 0.7rem; }
  h3 { margin: 0; }
  .doux { color: var(--texte-doux); margin: 0; font-size: 0.9rem; }
  .resume { white-space: pre-wrap; font: inherit; background: var(--brume); padding: 0.6rem 0.8rem; border-radius: 8px; margin: 0; }
  .actions { display: flex; gap: 0.5rem; }
  .bandeau-mcp {
    background: color-mix(in srgb, var(--encre) 14%, var(--surface));
    color: var(--texte);
    border-bottom: 1px solid color-mix(in srgb, var(--encre) 35%, transparent);
    padding: 0.5rem clamp(0.75rem, 2vw, 1.5rem);
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    align-items: center;
  }
  .bandeau-mcp pre { white-space: pre-wrap; font: inherit; margin: 0; flex: 1 1 16rem; }
</style>

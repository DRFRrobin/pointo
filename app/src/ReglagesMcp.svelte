<script>
  // Serveur MCP (2.5, F-64, F-65) : désactivé par défaut. Un assistant (Claude Desktop,
  // LM Studio…) peut alors lire vos comptes et proposer des opérations, à valider dans Pointo.
  import { onMount } from "svelte";
  import { reglagesMcp, enregistrerReglagesMcp } from "./lib/api.js";

  let vue = $state(null);
  let actif = $state(false);
  let port = $state(7311);
  let erreur = $state("");
  let copie = $state("");

  onMount(async () => {
    try {
      vue = await reglagesMcp();
      actif = vue.reglages.actif;
      port = vue.reglages.port;
    } catch (e) {
      erreur = String(e);
    }
  });

  async function enregistrer() {
    erreur = "";
    try {
      vue = await enregistrerReglagesMcp({ actif, port: Number(port) || 7311 });
    } catch (e) {
      erreur = String(e);
    }
  }

  const args = $derived(Number(port) === 7311 ? ["--mcp"] : ["--mcp", "--port", String(port)]);
  const configClaude = $derived(
    JSON.stringify({ mcpServers: { pointo: { command: vue?.executable ?? "Pointo.exe", args } } }, null, 2),
  );
  const configLm = $derived(JSON.stringify({ mcpServers: { pointo: { url: `http://127.0.0.1:${port}/mcp` } } }, null, 2));

  async function copier(texte, quoi) {
    try {
      await navigator.clipboard.writeText(texte);
      copie = quoi;
      setTimeout(() => (copie = ""), 2500);
    } catch {
      copie = "";
    }
  }
</script>

<section class="carte">
  <h3>Assistants (serveur MCP)</h3>
  <p class="aide">
    Facultatif, désactivé par défaut. Un assistant comme Claude Desktop ou LM Studio peut alors consulter vos comptes
    (soldes, opérations, récapitulatif) et vous <strong>proposer</strong> des opérations : elles arrivent dans la boîte
    « À valider » 📥, rien n'est inscrit sans votre accord. Seules les applications de ce PC peuvent s'y connecter,
    et seulement quand Pointo est ouvert.
  </p>
  <div class="ligne">
    <label><input type="checkbox" bind:checked={actif} onchange={enregistrer} /> Activer le serveur MCP</label>
    <label>Port <input type="number" min="1024" max="65535" bind:value={port} onchange={enregistrer} style="width:6rem" /></label>
    {#if vue}
      <span class={vue.en_marche ? "succes" : "doux"}>{vue.en_marche ? `● En marche sur 127.0.0.1:${vue.reglages.port}` : "○ Arrêté"}</span>
    {/if}
  </div>
  {#if vue?.erreur}<p class="negatif">Démarrage impossible : {vue.erreur}. Essayez un autre port.</p>{/if}
  {#if erreur}<p class="negatif">{erreur}</p>{/if}

  {#if actif}
    <details>
      <summary>Brancher Claude Desktop</summary>
      <p class="aide">Dans Claude Desktop : Paramètres › Développeur › Modifier la configuration, puis ajoutez :</p>
      <pre>{configClaude}</pre>
      <button class="mini" onclick={() => copier(configClaude, "claude")}>{copie === "claude" ? "Copié ✓" : "Copier"}</button>
    </details>
    <details>
      <summary>Brancher LM Studio</summary>
      <p class="aide">Dans LM Studio : onglet Programme › Installer › Modifier mcp.json, puis ajoutez :</p>
      <pre>{configLm}</pre>
      <button class="mini" onclick={() => copier(configLm, "lm")}>{copie === "lm" ? "Copié ✓" : "Copier"}</button>
    </details>
  {/if}
</section>

<style>
  h3 { margin-top: 0; }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.3rem 0 0.6rem; }
  .ligne { display: flex; flex-wrap: wrap; gap: 0.8rem; align-items: center; margin-bottom: 0.4rem; }
  .succes { color: var(--succes); }
  .doux { color: var(--texte-doux); }
  details { margin: 0.4rem 0; }
  pre { background: var(--brume); padding: 0.5rem 0.7rem; border-radius: 8px; overflow-x: auto; font-size: 0.82rem; margin: 0.3rem 0; }
</style>

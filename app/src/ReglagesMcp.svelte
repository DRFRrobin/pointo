<script>
  // Assistants branchés par MCP (2.5, F-64, F-65) : désactivé par défaut. Claude Desktop (ou LM Studio…)
  // peut alors lire vos comptes et, selon le réglage, les modifier (après confirmation ou tout de suite).
  import { onMount } from "svelte";
  import { reglagesMcp, enregistrerReglagesMcp, connecterClaudeDesktop, deconnecterClaudeDesktop } from "./lib/api.js";

  const MODES = [
    { valeur: "lecture_seule", titre: "Lecture seule", aide: "L'assistant consulte vos comptes. Une opération qu'il propose arrive dans « À valider » 📥." },
    { valeur: "confirmation", titre: "À confirmer", aide: "Chaque modification s'affiche dans Pointo : vous l'appliquez ou la refusez." },
    { valeur: "automatique", titre: "Automatique", aide: "Les modifications vérifiées sont faites tout de suite, avec un bouton « Annuler »." },
  ];

  let vue = $state(null);
  let actif = $state(false);
  let port = $state(7311);
  let mode = $state("confirmation");
  let erreur = $state("");
  let info = $state("");
  let copie = $state("");
  let enCours = $state(false);

  function charger(v) {
    vue = v;
    actif = v.reglages.actif;
    port = v.reglages.port;
    mode = v.reglages.mode;
  }

  onMount(async () => {
    try {
      charger(await reglagesMcp());
    } catch (e) {
      erreur = String(e);
    }
  });

  async function enregistrer() {
    erreur = "";
    try {
      charger(await enregistrerReglagesMcp({ actif, port: Number(port) || 7311, mode }));
    } catch (e) {
      erreur = String(e);
    }
  }

  async function connecter() {
    erreur = info = "";
    enCours = true;
    try {
      charger(await connecterClaudeDesktop());
      info = "C'est fait. Quittez complètement Claude Desktop (clic droit sur son icône près de l'horloge › Quitter), puis rouvrez-le : Pointo apparaît dans ses outils.";
    } catch (e) {
      erreur = String(e);
    } finally {
      enCours = false;
    }
  }

  async function deconnecter() {
    erreur = info = "";
    try {
      charger(await deconnecterClaudeDesktop());
      info = "Pointo est retiré de Claude Desktop (effectif à son prochain démarrage).";
    } catch (e) {
      erreur = String(e);
    }
  }

  const configClaude = $derived(
    JSON.stringify({ mcpServers: { pointo: { command: vue?.executable ?? "Pointo.exe", args: vue?.arguments ?? ["--mcp"] } } }, null, 2),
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
  <h3>Claude Desktop et autres assistants (MCP)</h3>
  <p class="aide">
    Facultatif, désactivé par défaut. Branchez Claude Desktop sur Pointo pour lui poser des questions sur vos comptes
    (« combien en courses en novembre ? »), lui faire classer des opérations ou lui donner la photo d'un ticket à inscrire.
    C'est Claude Desktop qui se sert de Pointo : il utilise votre abonnement Claude, sans clé d'API.
  </p>
  <p class="avertissement">
    ⚠️ Ce que Claude Desktop lit dans Pointo (soldes, opérations, catégories) part chez Anthropic, comme le reste de vos
    conversations avec Claude. Pointo, lui, n'envoie rien : il répond seulement aux demandes de Claude Desktop, sur ce PC.
  </p>

  <div class="claude">
    {#if vue?.claude_desktop.connecte}
      <span class="succes">✓ Claude Desktop est connecté à Pointo</span>
      <button class="mini" onclick={deconnecter}>Déconnecter</button>
    {:else}
      <button class="primaire" onclick={connecter} disabled={enCours}>Connecter Claude Desktop</button>
      {#if vue && !vue.claude_desktop.installe}
        <span class="doux">Claude Desktop ne semble pas installé : la configuration sera prête quand il le sera.</span>
      {/if}
    {/if}
  </div>
  {#if info}<p class="succes">{info}</p>{/if}
  <p class="aide">
    Pointo doit être ouvert sur votre fichier de comptes : c'est lui qui le déverrouille, le mot de passe n'est donc
    jamais confié à Claude Desktop ni enregistré. Si Pointo est fermé, il s'ouvre à la première question de Claude.
  </p>

  <fieldset class="modes">
    <legend>Ce que l'assistant peut faire</legend>
    {#each MODES as m}
      <label class="mode">
        <input type="radio" name="mode-mcp" value={m.valeur} bind:group={mode} onchange={enregistrer} />
        <span><strong>{m.titre}</strong> — <span class="doux">{m.aide}</span></span>
      </label>
    {/each}
    <p class="aide">
      Modifications possibles : changer la catégorie d'opérations, ajouter une opération (par exemple depuis un ticket),
      créer ou renommer une catégorie. Rien n'est jamais supprimé. Avant la première modification, une sauvegarde du
      fichier est faite ; chaque modification est notée dans le journal et s'annule (bandeau « Annuler » ou Ctrl+Z).
    </p>
  </fieldset>

  <div class="ligne">
    <label><input type="checkbox" bind:checked={actif} onchange={enregistrer} /> Serveur MCP activé</label>
    <label>Port <input type="number" min="1024" max="65535" bind:value={port} onchange={enregistrer} style="width:6rem" /></label>
    {#if vue}
      <span class={vue.en_marche ? "succes" : "doux"}>{vue.en_marche ? `● En marche sur 127.0.0.1:${vue.reglages.port}` : "○ Arrêté"}</span>
    {/if}
  </div>
  <p class="aide">Seules les applications de ce PC peuvent s'y connecter.</p>
  {#if vue?.erreur}<p class="negatif">Démarrage impossible : {vue.erreur}. Essayez un autre port.</p>{/if}
  {#if erreur}<p class="negatif">{erreur}</p>{/if}

  <details>
    <summary>Configuration à la main (Claude Desktop)</summary>
    <p class="aide">Dans Claude Desktop : Paramètres › Développeur › Modifier la configuration, puis ajoutez :</p>
    <pre>{configClaude}</pre>
    <button class="mini" onclick={() => copier(configClaude, "claude")}>{copie === "claude" ? "Copié ✓" : "Copier"}</button>
  </details>
  {#if actif}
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
  .avertissement { font-size: 0.9rem; margin: 0.3rem 0 0.8rem; padding: 0.5rem 0.7rem; border-radius: 8px; background: color-mix(in srgb, #ffb703 18%, var(--surface)); }
  .claude { display: flex; flex-wrap: wrap; gap: 0.8rem; align-items: center; margin: 0.4rem 0; }
  .ligne { display: flex; flex-wrap: wrap; gap: 0.8rem; align-items: center; margin-bottom: 0.2rem; }
  .modes { border: 1px solid var(--bordure); border-radius: 8px; padding: 0.5rem 0.8rem; margin: 0.6rem 0; }
  .mode { display: flex; gap: 0.5rem; align-items: baseline; margin: 0.3rem 0; }
  .succes { color: var(--succes); }
  .doux { color: var(--texte-doux); }
  details { margin: 0.4rem 0; }
  pre { background: var(--brume); padding: 0.5rem 0.7rem; border-radius: 8px; overflow-x: auto; font-size: 0.82rem; margin: 0.3rem 0; }
</style>

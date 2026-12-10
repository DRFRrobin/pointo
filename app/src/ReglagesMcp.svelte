<script>
  // Assistants branchés par MCP (2.5, F-64, F-65) : désactivé par défaut. Claude Desktop (ou LM Studio…)
  // peut alors lire vos comptes et, selon le réglage, les modifier (après confirmation ou tout de suite).
  import { onMount } from "svelte";
  import Aide from "./Aide.svelte";
  import { reglagesMcp, enregistrerReglagesMcp, connecterClaudeDesktop, deconnecterClaudeDesktop, regenererJetonMcp } from "./lib/api.js";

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
  let jetonVisible = $state(false);
  let confirmerRegeneration = $state(false);

  const jeton = $derived(vue?.jeton ?? "");
  const jetonMasque = $derived(jeton ? `${jeton.slice(0, 4)}${"•".repeat(20)}${jeton.slice(-4)}` : "");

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

  async function regenerer() {
    erreur = info = "";
    try {
      charger(await regenererJetonMcp());
      confirmerRegeneration = false;
      info = vue.claude_desktop.jeton_a_jour
        ? "Nouveau jeton créé : l'ancien est refusé dès maintenant. Claude Desktop a reçu le nouveau : quittez-le complètement puis rouvrez-le. Recopiez aussi la configuration dans LM Studio si vous l'utilisez."
        : "Nouveau jeton créé : l'ancien est refusé dès maintenant. Recopiez la configuration dans LM Studio si vous l'utilisez.";
    } catch (e) {
      erreur = String(e);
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
    JSON.stringify(
      { mcpServers: { pointo: { command: vue?.executable ?? "Pointo.exe", args: vue?.arguments ?? ["--mcp"], env: { POINTO_JETON_MCP: jeton } } } },
      null,
      2,
    ),
  );
  const configLm = $derived(
    JSON.stringify({ mcpServers: { pointo: { url: `http://127.0.0.1:${port}/mcp`, headers: { Authorization: `Bearer ${jeton}` } } } }, null, 2),
  );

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
  <div class="titre">
    <h3>Claude Desktop</h3>
    <Aide titre="À propos de Claude Desktop">
      <p>Facultatif, désactivé par défaut. Posez à Claude Desktop des questions sur vos comptes (« combien en courses en novembre ? »),
      faites-lui classer des opérations ou donnez-lui la photo d'un ticket à inscrire. C'est Claude Desktop qui se sert de Pointo :
      il utilise votre abonnement Claude, sans clé d'API.</p>
      <p>Pointo doit être ouvert sur votre fichier de comptes : c'est lui qui le déverrouille, le mot de passe n'est donc jamais confié
      à Claude Desktop ni enregistré. Si Pointo est fermé, il s'ouvre à la première question de Claude. Claude Desktop n'accède qu'au
      fichier qui était ouvert quand vous l'avez connecté.</p>
    </Aide>
  </div>
  <p class="avertissement">
    ⚠️ Ce que Claude Desktop lit dans Pointo (soldes, opérations, catégories) part chez Anthropic, comme vos autres conversations
    avec Claude. Pointo, lui, n'envoie rien.
  </p>

  <div class="claude">
    {#if vue?.claude_desktop.connecte && (vue.claude_desktop.jeton_a_jour || !vue.fichier)}
      <span class="succes">{#if vue.fichier}✓ Claude Desktop est connecté à <strong translate="no">{vue.fichier}</strong>{:else}✓ Claude Desktop est connecté à Pointo{/if}</span>
      <button class="mini" onclick={deconnecter}>Déconnecter</button>
    {:else if vue?.claude_desktop.connecte}
      <span class="attention">Claude Desktop est relié à un autre fichier de comptes (ou à une version sans jeton) : il ne peut pas lire « {vue.fichier} ».</span>
      <button class="primaire" onclick={connecter} disabled={enCours}>Relier à ce fichier</button>
      <button class="mini" onclick={deconnecter}>Déconnecter</button>
    {:else}
      <button class="primaire" onclick={connecter} disabled={enCours}>Connecter Claude Desktop</button>
      {#if vue && !vue.claude_desktop.installe}
        <span class="doux">Claude Desktop ne semble pas installé : la configuration sera prête quand il le sera.</span>
      {/if}
    {/if}
  </div>
  {#if info}<p class="succes">{info}</p>{/if}

  <fieldset class="modes">
    <legend>Ce que l'assistant peut faire
      <Aide titre="Modifications possibles">
        Changer la catégorie d'opérations, ajouter une opération (par exemple depuis un ticket), créer ou renommer une catégorie. Rien
        n'est jamais supprimé. Avant la première modification, une sauvegarde du fichier est faite ; chaque modification est notée dans
        le journal et s'annule (bandeau « Annuler » ou Ctrl+Z).
      </Aide>
    </legend>
    {#each MODES as m}
      <label class="mode">
        <input type="radio" name="mode-mcp" value={m.valeur} bind:group={mode} onchange={enregistrer} />
        <span><strong>{m.titre}</strong> — <span class="doux">{m.aide}</span></span>
      </label>
    {/each}
  </fieldset>

  <div class="ligne">
    <label><input type="checkbox" bind:checked={actif} onchange={enregistrer} /> Serveur MCP activé</label>
    <label>Port <input type="number" min="1024" max="65535" bind:value={port} onchange={enregistrer} style="width:6rem" /></label>
    {#if vue}
      <span class={vue.en_marche ? "succes" : "doux"}>{vue.en_marche ? `● En marche sur 127.0.0.1:${vue.reglages.port}` : "○ Arrêté"}</span>
    {/if}
  </div>

  <div class="jeton">
    <span class="titre-jeton">Jeton d'accès{vue?.fichier ? ` de « ${vue.fichier} »` : ""}</span>
    <code class="valeur" aria-label="Jeton d'accès">{jetonVisible ? jeton : jetonMasque}</code>
    <button class="mini" onclick={() => (jetonVisible = !jetonVisible)} disabled={!jeton}>{jetonVisible ? "Masquer" : "Afficher"}</button>
    <button class="mini" onclick={() => copier(jeton, "jeton")} disabled={!jeton}>{copie === "jeton" ? "Copié ✓" : "Copier"}</button>
    {#if confirmerRegeneration}
      <button class="mini danger" onclick={regenerer}>Confirmer</button>
      <button class="mini" onclick={() => (confirmerRegeneration = false)}>Annuler</button>
    {:else}
      <button class="mini" onclick={() => (confirmerRegeneration = true)} disabled={!jeton}>Régénérer</button>
    {/if}
  </div>
  {#if vue?.refus}
    <p class="refus">
      🛡️ {vue.refus === 1 ? "1 connexion refusée" : `${vue.refus} connexions refusées`} depuis l'ouverture de Pointo (la dernière le {vue.dernier_refus}) :
      un programme a essayé de lire vos comptes sans le jeton. Si ce n'est pas LM Studio avant que vous l'ayez mis à jour, régénérez le jeton.
    </p>
  {/if}
  <p class="aide">
    {#if !vue?.fichier}
      Ouvrez un fichier de comptes : chaque fichier a son propre jeton, rangé dans le fichier (chiffré avec lui s'il est protégé).
    {:else if !jeton}
      Pas encore de jeton pour ce fichier ({vue.jeton_absent}).
    {:else if confirmerRegeneration}
      L'ancien jeton cessera de marcher tout de suite. Claude Desktop recevra le nouveau (à redémarrer) ; LM Studio devra le recevoir à la main.
    {:else}
      Seules les applications de ce PC qui connaissent ce jeton peuvent lire ce fichier. Gardez-le pour vous.
      <Aide titre="À propos du jeton d'accès">
        Propre à ce fichier et rangé dedans (chiffré avec lui s'il est protégé) : un programme qui ne l'a pas est refusé.
        « Connecter Claude Desktop » le lui donne ; pour LM Studio, il figure dans la configuration à copier. Régénérez-le si vous
        pensez qu'il a été vu.
      </Aide>
    {/if}
  </p>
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
  .titre { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; }
  .titre h3 { margin: 0; }
  legend { display: flex; align-items: center; gap: 0.4rem; flex-wrap: wrap; }
  h3 { margin-top: 0; }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.3rem 0 0.6rem; }
  .avertissement { font-size: 0.9rem; margin: 0.3rem 0 0.8rem; padding: 0.5rem 0.7rem; border-radius: 8px; background: color-mix(in srgb, #ffb703 18%, var(--surface)); }
  .claude { display: flex; flex-wrap: wrap; gap: 0.8rem; align-items: center; margin: 0.4rem 0; }
  .ligne { display: flex; flex-wrap: wrap; gap: 0.8rem; align-items: center; margin-bottom: 0.2rem; }
  .modes { border: 1px solid var(--bordure); border-radius: 8px; padding: 0.5rem 0.8rem; margin: 0.6rem 0; }
  .mode { display: flex; gap: 0.5rem; align-items: baseline; margin: 0.3rem 0; }
  .jeton { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; margin: 0.4rem 0 0; }
  .titre-jeton { font-weight: 600; }
  .valeur { background: var(--brume); padding: 0.2rem 0.5rem; border-radius: 6px; font-size: 0.82rem; word-break: break-all; max-width: 100%; }
  .refus { font-size: 0.9rem; margin: 0.4rem 0; padding: 0.4rem 0.7rem; border-radius: 8px; background: color-mix(in srgb, var(--crayon, #c0392b) 12%, var(--surface)); }
  .attention { color: var(--crayon); }
  .succes { color: var(--succes); }
  .doux { color: var(--texte-doux); }
  details { margin: 0.4rem 0; }
  pre { background: var(--brume); padding: 0.5rem 0.7rem; border-radius: 8px; overflow-x: auto; font-size: 0.82rem; margin: 0.3rem 0; }
</style>

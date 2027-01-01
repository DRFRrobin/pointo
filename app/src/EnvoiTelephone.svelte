<script>
  // Fenêtre « Envoyer depuis le téléphone » : QR code et code à taper, photos et PDF reçus en direct,
  // bouton Arrêter. Le téléphone peut être en 4G : la page du téléphone et cette fenêtre ouvrent
  // une liaison directe (WebRTC), les photos y passent chiffrées avec le code. La réception
  // continue fenêtre fermée (lib/telephone.svelte.js). `ontraiter(chemins)` lance la validation
  // des photos reçues dans le registre. Ouverte depuis la discussion avec l'IA, `preneur(chemin)`
  // reçoit chaque photo à la place de la file du registre (elle se joint au message).
  import { onMount } from "svelte";
  import { telephone, demarrer, arreter, actualiser, surChangement, enMarche, reprendre, destiner } from "./lib/telephone.svelte.js";

  let { onferme, ontraiter = () => {}, preneur = null } = $props();
  const pourAssistant = !!preneur;

  let dialogue;
  let erreur = $state("");
  let occupe = $state(false);
  let restant = $state(0);
  let copie = $state(false);

  const vue = $derived(telephone.vue);
  const minutes = $derived(Math.ceil(restant / 60));
  const attente = $derived(vue?.en_attente.length ?? 0);

  async function lancer(action) {
    occupe = true;
    erreur = "";
    try {
      await action();
      restant = telephone.vue?.restant_s ?? 0;
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  }

  async function copier() {
    try {
      await navigator.clipboard.writeText(vue.url);
      copie = true;
      setTimeout(() => (copie = false), 2000);
    } catch {}
  }

  onMount(() => {
    destiner(preneur);
    dialogue.showModal();
    const desabonner = surChangement(() => (restant = telephone.vue?.restant_s ?? restant));
    const minuterie = setInterval(() => {
      if (restant > 0) restant -= 1;
    }, 1000);
    actualiser()
      .then((v) => {
        restant = v.restant_s;
        // Session encore ouverte (Pointo relancé) : elle reprend avec le même code.
        if (!v.en_marche) lancer(demarrer);
        else if (!enMarche()) reprendre();
      })
      .catch((e) => (erreur = String(e)));
    return () => {
      desabonner();
      clearInterval(minuterie);
    };
  });

  function traiter() {
    const chemins = vue.en_attente;
    dialogue.close();
    ontraiter(chemins);
  }
</script>

<dialog bind:this={dialogue} onclose={onferme} class="telephone">
  <h2>{pourAssistant ? "Envoyer une photo ou un PDF depuis le téléphone" : "Envoyer des tickets depuis le téléphone"}</h2>
  {#if pourAssistant}
    <p class="intro">Prenez la photo ou choisissez le PDF sur le téléphone : il arrive joint à votre message, prêt à être envoyé à l'assistant.</p>
  {/if}

  {#if vue?.en_marche}
    <div class="colonnes">
      <div class="qr" aria-label="QR code à scanner avec le téléphone">{@html vue.qr}</div>
      <div class="consignes">
        <ol>
          <li>Scannez le QR code avec l'appareil photo du téléphone.</li>
          <li>Ou ouvrez <strong>drfrrobin.github.io/pointo/envoi</strong> et tapez le code :</li>
        </ol>
        <p class="code" aria-label="Code à taper sur le téléphone">{vue.code}</p>
        <p class="etat" role="status">
          {#if telephone.statut === "relie"}
            <span class="pastille ok" aria-hidden="true"></span> Téléphone relié{telephone.telephones > 1 ? ` (${telephone.telephones})` : ""}
          {:else if telephone.statut === "attente"}
            <span class="pastille attend" aria-hidden="true"></span> En attente du téléphone
          {:else if telephone.statut === "erreur"}
            <span class="pastille" aria-hidden="true"></span> Mise en relation impossible
          {:else}
            <span class="pastille" aria-hidden="true"></span> Préparation…
          {/if}
          · encore {minutes} min
        </p>
        {#if telephone.progression !== null}
          <progress max="1" value={telephone.progression} aria-label="Fichier en cours de réception"></progress>
        {/if}
        <p class="compteur">
          <strong>{vue.recues}</strong> {vue.recues > 1 ? "tickets reçus" : "ticket reçu"}{#if vue.refusees}{vue.refusees > 1 ? `, ${vue.refusees} refusés (illisibles ou d'un autre appareil)` : `, ${vue.refusees} refusé (illisible ou d'un autre appareil)`}{/if}
        </p>
        {#if telephone.erreur}<p class="alerte">{telephone.erreur}</p>{/if}
      </div>
    </div>
    <p class="note">🔒 Le téléphone peut être en 4G ou sur un autre Wi-Fi. Les photos et PDF arrivent directement sur ce PC, chiffrés avec ce code ; rien n'est stocké en chemin. Ne montrez le code qu'à vos appareils. La réception continue si vous fermez cette fenêtre, et reprend d'elle-même si Pointo redémarre : un envoi coupé en route repart là où il s'était arrêté.</p>
  {:else if vue}
    <p>La réception est arrêtée. Cliquez sur « Nouveau code » pour envoyer d'autres photos ou PDF.</p>
  {:else}
    <p>Préparation du code…</p>
  {/if}

  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

  <div class="barre">
    {#if attente && !pourAssistant}
      <button class="primaire" onclick={traiter}>Traiter {attente} ticket{attente > 1 ? "s" : ""} reçu{attente > 1 ? "s" : ""}</button>
    {/if}
    {#if vue?.en_marche}
      <button onclick={copier} title="Copier l'adresse à ouvrir sur le téléphone">{copie ? "Adresse copiée" : "Copier l'adresse"}</button>
      <button onclick={() => lancer(demarrer)} disabled={occupe} title="Nouveau code : l'ancien ne sert plus">Nouveau code</button>
      <button onclick={() => lancer(arreter)} disabled={occupe}>Arrêter</button>
    {:else if vue}
      <button onclick={() => lancer(demarrer)} disabled={occupe}>Nouveau code</button>
    {/if}
    <button onclick={() => dialogue.close()}>Fermer</button>
  </div>
</dialog>

<style>
  dialog.telephone { width: min(44rem, 94vw); }
  .colonnes { display: grid; grid-template-columns: 15rem 1fr; gap: 1.25rem; align-items: center; }
  @media (max-width: 640px) { .colonnes { grid-template-columns: 1fr; } }
  .qr { background: #fff; border-radius: 10px; padding: 0.4rem; border: 1px solid var(--bordure); }
  .qr :global(svg) { display: block; width: 100%; height: auto; }
  .consignes ol { margin: 0 0 0.4rem; padding-left: 1.2rem; }
  .code { font: 600 1.6rem/1.2 ui-monospace, Consolas, monospace; letter-spacing: 0.08em; margin: 0.2rem 0 0.6rem; user-select: all; }
  .etat, .compteur { margin: 0.3rem 0; }
  .pastille { display: inline-block; width: 0.6rem; height: 0.6rem; border-radius: 50%; background: var(--bordure); margin-right: 0.2rem; }
  .pastille.ok { background: #1fa363; }
  .pastille.attend { background: #e0a100; }
  .intro { margin: -0.2rem 0 0.9rem; color: var(--texte-doux); }
  .note { color: var(--texte-doux); font-size: 0.92em; }
  .alerte { color: var(--avertissement); }
  progress { width: 100%; height: 0.5rem; }
  .barre { display: flex; flex-wrap: wrap; gap: 0.5rem; justify-content: flex-end; margin-top: 0.8rem; margin-bottom: 0; }
</style>

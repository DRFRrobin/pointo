<script>
  // Fenêtre « Envoyer depuis le téléphone » : QR code et code à taper, photos reçues en direct,
  // bouton Arrêter. Le téléphone peut être en 4G : les photos passent, chiffrées, par une boîte
  // aux lettres ; seul ce PC peut les lire. `ontraiter(chemins)` lance la validation des photos
  // reçues dans le registre.
  import { onMount } from "svelte";
  import {
    demarrerEnvoiTelephone, etatEnvoiTelephone, arreterEnvoiTelephone, ecouterEnvoiTelephone, enregistrerServeurTelephone,
  } from "./lib/api.js";

  let { onferme, ontraiter } = $props();

  let dialogue;
  let vue = $state(null);
  let erreur = $state("");
  let occupe = $state(false);
  let restant = $state(0);
  let serveur = $state("");
  let options = $state(false);
  let copie = $state(false);

  const minutes = $derived(Math.ceil(restant / 60));
  const attente = $derived(vue?.en_attente.length ?? 0);

  async function actualiser() {
    try {
      vue = await etatEnvoiTelephone();
      restant = vue.restant_s;
    } catch (e) {
      erreur = String(e);
    }
  }

  async function demarrer() {
    occupe = true;
    erreur = "";
    try {
      vue = await demarrerEnvoiTelephone();
      restant = vue.restant_s;
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  }

  async function arreter() {
    occupe = true;
    try {
      vue = await arreterEnvoiTelephone();
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  }

  async function enregistrerServeur() {
    erreur = "";
    try {
      vue = await enregistrerServeurTelephone(serveur);
      options = false;
      if (vue.en_marche) await demarrer();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function copier() {
    try {
      await navigator.clipboard.writeText(vue.url);
      copie = true;
      setTimeout(() => (copie = false), 2000);
    } catch {}
  }

  onMount(() => {
    dialogue.showModal();
    const arret = ecouterEnvoiTelephone(actualiser);
    const minuterie = setInterval(() => {
      if (restant > 0) restant -= 1;
    }, 1000);
    etatEnvoiTelephone()
      .then((v) => {
        vue = v;
        restant = v.restant_s;
        serveur = v.serveur_personnel ? v.serveur : "";
        if (!v.en_marche) demarrer();
      })
      .catch((e) => (erreur = String(e)));
    return () => {
      arret();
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
  <h2>Envoyer des tickets depuis le téléphone</h2>

  {#if vue?.en_marche}
    <div class="colonnes">
      <div class="qr" aria-label="QR code à scanner avec le téléphone">{@html vue.qr}</div>
      <div class="consignes">
        <ol>
          <li>Scannez le QR code avec l'appareil photo du téléphone.</li>
          <li>Ou ouvrez <strong>drfrrobin.github.io/pointo/envoi</strong> et tapez le code :</li>
        </ol>
        <p class="code" aria-label="Code à taper sur le téléphone">{vue.code}</p>
        <p class="etat">
          {#if vue.connecte}<span class="pastille ok" aria-hidden="true"></span> Prêt à recevoir{:else}<span class="pastille" aria-hidden="true"></span> Connexion à la boîte aux lettres…{/if}
          · encore {minutes} min
        </p>
        <p class="compteur" role="status">
          <strong>{vue.recues}</strong> photo{vue.recues > 1 ? "s" : ""} reçue{vue.recues > 1 ? "s" : ""}{#if vue.refusees}, {vue.refusees} refusée{vue.refusees > 1 ? "s" : ""} (illisible ou d'un autre appareil){/if}
        </p>
        {#if vue.erreur}<p class="alerte">{vue.erreur} Nouvel essai dans quelques secondes.</p>{/if}
      </div>
    </div>
    <p class="note">🔒 Le téléphone peut être en 4G ou sur un autre Wi-Fi. Les photos sont chiffrées sur le téléphone avec ce code : seul ce PC peut les lire. Ne montrez le code qu'à vos appareils.</p>
  {:else if vue}
    <p>{vue.restant_s === 0 && vue.recues === 0 ? "" : "La réception est arrêtée. "}Cliquez sur « Nouveau code » pour envoyer d'autres photos.</p>
  {:else}
    <p>Préparation du code…</p>
  {/if}

  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

  <details bind:open={options}>
    <summary>Boîte aux lettres</summary>
    <p class="note">Par défaut, les photos chiffrées passent par ntfy.sh, service gratuit qui les efface au bout de quelques heures. Vous pouvez indiquer votre propre serveur ntfy.</p>
    <div class="ligne">
      <input bind:value={serveur} placeholder="https://ntfy.sh" aria-label="Adresse du serveur ntfy" />
      <button onclick={enregistrerServeur}>Enregistrer</button>
    </div>
  </details>

  <div class="barre">
    {#if attente}
      <button class="primaire" onclick={traiter}>Traiter {attente} ticket{attente > 1 ? "s" : ""} reçu{attente > 1 ? "s" : ""}</button>
    {/if}
    {#if vue?.en_marche}
      <button onclick={copier} title="Copier l'adresse à ouvrir sur le téléphone">{copie ? "Adresse copiée" : "Copier l'adresse"}</button>
      <button onclick={demarrer} disabled={occupe} title="Nouveau code : l'ancien ne sert plus">Nouveau code</button>
      <button onclick={arreter} disabled={occupe}>Arrêter</button>
    {:else if vue}
      <button onclick={demarrer} disabled={occupe}>Nouveau code</button>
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
  .note { color: var(--texte-doux, inherit); opacity: 0.85; font-size: 0.92em; }
  .alerte { color: #b26a00; }
  .ligne { display: flex; gap: 0.5rem; }
  .ligne input { flex: 1; }
  details { margin: 0.6rem 0; }
  .barre { display: flex; flex-wrap: wrap; gap: 0.5rem; justify-content: flex-end; margin-top: 0.8rem; }
</style>

<script>
  // Réglages de l'IA (F-57 à F-59) : désactivée par défaut ; LM Studio (tout reste sur le PC)
  // ou Claude (la photo part chez Anthropic, clé rangée dans le gestionnaire de Windows).
  import { onMount } from "svelte";
  import { reglagesIa, enregistrerReglagesIa, enregistrerCleIa, testerIa } from "./lib/api.js";

  const ADRESSE_LM = "http://localhost:1234";
  const MODELE_CLAUDE = "claude-opus-5-5";

  let fournisseur = $state("desactivee");
  let adresse = $state(ADRESSE_LM);
  let modeleLm = $state("");
  let modeleClaude = $state(MODELE_CLAUDE);
  let cleEnregistree = $state(false);
  let coffre = $state(true);
  let cle = $state("");
  let message = $state(null); // { ok, texte }
  let enCours = $state(false);
  let pret = false;

  const actuels = () =>
    fournisseur === "lm_studio"
      ? { fournisseur, adresse: adresse.trim() || ADRESSE_LM, modele: modeleLm.trim() }
      : fournisseur === "claude"
        ? { fournisseur, modele: modeleClaude.trim() || MODELE_CLAUDE }
        : { fournisseur };

  onMount(async () => {
    try {
      const v = await reglagesIa();
      fournisseur = v.reglages.fournisseur;
      if (v.reglages.adresse) adresse = v.reglages.adresse;
      if (v.reglages.fournisseur === "lm_studio") modeleLm = v.reglages.modele ?? "";
      if (v.reglages.fournisseur === "claude") modeleClaude = v.reglages.modele;
      cleEnregistree = v.cle_enregistree;
      coffre = v.coffre_disponible;
    } catch (e) {
      message = { ok: false, texte: String(e) };
    }
    pret = true;
  });

  // Mémorisé à chaque changement.
  $effect(() => {
    const r = actuels();
    if (!pret) return;
    enregistrerReglagesIa(r).catch((e) => (message = { ok: false, texte: String(e) }));
  });

  async function memoriserCle(valeur) {
    message = null;
    try {
      await enregistrerCleIa(valeur);
      cleEnregistree = valeur.trim() !== "";
      cle = "";
      message = { ok: true, texte: cleEnregistree ? "Clé enregistrée dans le gestionnaire d'identifiants de Windows." : "Clé effacée." };
    } catch (e) {
      message = { ok: false, texte: String(e) };
    }
  }

  async function tester() {
    enCours = true;
    message = null;
    try {
      message = { ok: true, texte: await testerIa(actuels()) };
    } catch (e) {
      message = { ok: false, texte: String(e) };
    }
    enCours = false;
  }
</script>

<section class="carte">
  <h3>Intelligence artificielle</h3>
  <p class="aide">
    Facultative : elle lira vos tickets de caisse photographiés et ne fera que proposer, vous validez
    toujours. Désactivée par défaut.
  </p>
  <div class="choix">
    <label class:choisi={fournisseur === "desactivee"}>
      <input type="radio" bind:group={fournisseur} value="desactivee" />
      <strong>Désactivée</strong>
      <span>Aucune lecture automatique.</span>
    </label>
    <label class:choisi={fournisseur === "lm_studio"}>
      <input type="radio" bind:group={fournisseur} value="lm_studio" />
      <strong>LM Studio (sur ce PC)</strong>
      <span>Gratuit ; rien ne quitte votre ordinateur. Il faut un modèle qui lit les images.</span>
    </label>
    <label class:choisi={fournisseur === "claude"}>
      <input type="radio" bind:group={fournisseur} value="claude" />
      <strong>Claude (Anthropic)</strong>
      <span>La photo du ticket est envoyée à Anthropic pour être lue. Payant à l'usage, avec votre clé d'API.</span>
    </label>
  </div>

  {#if fournisseur === "lm_studio"}
    <div class="champs">
      <label>Adresse du serveur <input bind:value={adresse} placeholder={ADRESSE_LM} /></label>
      <label>Modèle <input bind:value={modeleLm} placeholder="identifiant affiché par LM Studio" /></label>
    </div>
    <p class="aide">Dans LM Studio : chargez le modèle puis démarrez le serveur local (onglet Développeur).</p>
  {:else if fournisseur === "claude"}
    <div class="champs">
      <label>Modèle <input bind:value={modeleClaude} placeholder={MODELE_CLAUDE} /></label>
      {#if coffre}
        <label>
          Clé d'API
          <input type="password" bind:value={cle} autocomplete="off"
            placeholder={cleEnregistree ? "•••••••• (enregistrée)" : "sk-ant-…"} />
        </label>
      {/if}
    </div>
    {#if coffre}
      <div class="ligne">
        <button onclick={() => memoriserCle(cle)} disabled={!cle.trim()}>Enregistrer la clé</button>
        {#if cleEnregistree}<button class="mini danger" onclick={() => memoriserCle("")}>Effacer la clé</button>{/if}
      </div>
      <p class="aide">La clé est rangée dans le gestionnaire d'identifiants de Windows, jamais dans le fichier de comptes.</p>
    {:else}
      <p class="aide">La clé ne peut être enregistrée que sous Windows.</p>
    {/if}
  {/if}

  {#if fournisseur !== "desactivee"}
    <div class="ligne">
      <button class="primaire" onclick={tester} disabled={enCours}>{enCours ? "Test en cours…" : "Tester la connexion"}</button>
    </div>
  {/if}
  {#if message}
    <p class={message.ok ? "succes" : "negatif"} role="status">{message.texte}</p>
  {/if}
</section>

<style>
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.3rem 0 0.8rem; }
  h3 { margin-top: 0; }
  .choix { display: grid; grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr)); gap: 0.6rem; margin-bottom: 0.8rem; }
  .choix label {
    display: grid; gap: 0.2rem; cursor: pointer; padding: 0.6rem 0.75rem;
    border: 2px solid var(--bordure); border-radius: 10px;
    transition: border-color var(--vitesse), transform var(--vitesse);
  }
  .choix label:hover { transform: translateY(-2px); }
  .choix label.choisi { border-color: var(--encre); }
  .choix input { position: absolute; opacity: 0; pointer-events: none; }
  .choix label:has(input:focus-visible) { outline: 2px solid var(--encre); outline-offset: 2px; }
  .choix span { color: var(--texte-doux); font-size: 0.88rem; }
  .champs { display: flex; flex-wrap: wrap; gap: 0.75rem; margin-bottom: 0.5rem; }
  .champs label { display: grid; gap: 0.2rem; flex: 1 1 14rem; }
  .ligne { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; margin: 0.4rem 0; }
  .succes { color: var(--succes); }
</style>

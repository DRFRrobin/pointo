<script>
  // Réglages de l'IA (F-57 à F-59) : désactivée par défaut ; LM Studio (tout reste sur le PC)
  // ou Claude (la photo part chez Anthropic, clé rangée dans le gestionnaire de Windows).
  import { onMount } from "svelte";
  import { reglagesIa, enregistrerReglagesIa, enregistrerCleIa, testerIa, lireTicket, choisirFichier } from "./lib/api.js";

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
  // Modèles trouvés par « Tester la connexion » sur LM Studio ; saisie libre si la liste est vide.
  let modelesLm = $state([]);
  let saisieManuelle = $state(false);
  const AUTRE = "__autre__";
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

  let lecture = $state(null);
  let lectureEnCours = $state(false);

  // Essai de lecture d'un ticket (2.2) : rien n'est enregistré, le résultat est seulement affiché.
  async function essayerTicket() {
    const chemin = await choisirFichier("Photo d'un ticket de caisse", ["jpg", "jpeg", "png"]);
    if (!chemin) return;
    lectureEnCours = true;
    message = null;
    lecture = null;
    try {
      lecture = await lireTicket(chemin);
    } catch (e) {
      message = { ok: false, texte: String(e) };
    }
    lectureEnCours = false;
  }

  const libelleModele = (m) =>
    m.id + (m.vision === true ? " · lit les images" : m.vision === false ? " · texte seul" : "") + (m.charge ? " · chargé" : "");

  function choisirModele(e) {
    if (e.currentTarget.value === AUTRE) saisieManuelle = true;
    else modeleLm = e.currentTarget.value;
  }

  const confiance = (champ) => lecture?.confiance.find(([c]) => c === champ)?.[1];

  async function tester() {
    enCours = true;
    message = null;
    try {
      const r = await testerIa(actuels());
      message = { ok: true, texte: r.message };
      if (fournisseur === "lm_studio") {
        modelesLm = r.modeles;
        if (r.modele_propose) {
          modeleLm = r.modele_propose;
          saisieManuelle = false;
        }
      }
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
      {#if modelesLm.length && !saisieManuelle}
        <label>
          Modèle
          <select value={modelesLm.some((m) => m.id === modeleLm) ? modeleLm : ""} onchange={choisirModele}>
            {#if !modelesLm.some((m) => m.id === modeleLm)}<option value="" disabled>Choisissez un modèle…</option>{/if}
            {#each modelesLm as m (m.id)}<option value={m.id}>{libelleModele(m)}</option>{/each}
            <option value={AUTRE}>Autre (saisie manuelle)…</option>
          </select>
        </label>
      {:else}
        <label>Modèle <input bind:value={modeleLm} placeholder="identifiant affiché par LM Studio" /></label>
      {/if}
    </div>
    {#if saisieManuelle && modelesLm.length}
      <button class="mini" onclick={() => (saisieManuelle = false)}>← Revenir à la liste des modèles</button>
    {/if}
    <p class="aide">
      Dans LM Studio : démarrez le serveur local (onglet Développeur), puis cliquez sur « Tester la connexion »
      pour choisir le modèle dans la liste. Pour les tickets, prenez un modèle qui lit les images.
    </p>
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
      <button onclick={essayerTicket} disabled={lectureEnCours}>{lectureEnCours ? "Lecture du ticket…" : "Essayer sur une photo de ticket"}</button>
    </div>
  {/if}
  {#if lecture}
    <div class="lecture">
      <dl>
        <dt>Commerçant</dt><dd>{lecture.commercant ?? "—"}{#if confiance("commercant") !== undefined}<small> · {confiance("commercant")} %</small>{/if}</dd>
        <dt>Date</dt><dd>{lecture.date ?? "—"}{#if confiance("date") !== undefined}<small> · {confiance("date")} %</small>{/if}</dd>
        <dt>Total</dt><dd><strong>{lecture.total}</strong>{#if confiance("total") !== undefined}<small> · {confiance("total")} %</small>{/if}</dd>
        {#if lecture.moyen_paiement}<dt>Paiement</dt><dd>{lecture.moyen_paiement}</dd>{/if}
      </dl>
      {#if lecture.articles.length}
        <table>
          <thead><tr><th>Article</th><th>Qté</th><th>Catégorie proposée</th><th class="montant">Prix</th></tr></thead>
          <tbody>
            {#each lecture.articles as a}
              <tr><td>{a.libelle}</td><td>{a.quantite ?? ""}</td><td>{a.categorie ?? ""}</td><td class="montant">{a.prix}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
      {#each lecture.alertes as a}<p class="alerte">⚠ {a}</p>{/each}
      <p class="aide">Lu en {(lecture.duree_ms / 1000).toFixed(1)} s, image envoyée de {lecture.image[0]} × {lecture.image[1]} pixels. Essai seulement : rien n'est enregistré.</p>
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
  .choix label.choisi { border-color: var(--encre-texte); }
  .choix input { position: absolute; opacity: 0; pointer-events: none; }
  .choix label:has(input:focus-visible) { outline: 2px solid var(--encre-texte); outline-offset: 2px; }
  .choix span { color: var(--texte-doux); font-size: 0.88rem; }
  .champs { display: flex; flex-wrap: wrap; gap: 0.75rem; margin-bottom: 0.5rem; }
  .champs label { display: grid; gap: 0.2rem; flex: 1 1 14rem; }
  .ligne { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; margin: 0.4rem 0; }
  .succes { color: var(--succes); }
  .lecture { border: 1px solid var(--bordure); border-radius: 10px; padding: 0.6rem 0.8rem; margin: 0.6rem 0; }
  .lecture dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.2rem 0.8rem; margin: 0 0 0.5rem; }
  .lecture dt { color: var(--texte-doux); }
  .lecture dd { margin: 0; }
  .lecture small { color: var(--texte-doux); }
  .lecture table { width: 100%; }
  .alerte { color: #d97706; margin: 0.3rem 0; }
</style>

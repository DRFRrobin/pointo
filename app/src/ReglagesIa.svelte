<script>
  // Réglages de l'IA (F-57 à F-59) : désactivée par défaut. Au choix, un modèle sur ce PC
  // (LM Studio, Ollama : gratuit, rien ne sort), une offre gratuite en ligne (Gemini, Groq,
  // OpenRouter), un autre service compatible OpenAI, ou Claude (payant à l'usage), directement
  // ou par l'agent ACP lancé sur ce PC. Les clés d'API, une par service, sont enregistrées dans
  // le fichier de comptes ouvert ; l'agent ACP utilise celle de Claude.
  import { onMount } from "svelte";
  import { reglagesIa, enregistrerReglagesIa, enregistrerCleIa, testerIa, lireTicket, choisirFichier } from "./lib/api.js";

  const MODELE_CLAUDE = "claude-opus-5-5";

  // Une ligne par fournisseur : ce qui est gratuit, et ce qui part sur Internet.
  const GROUPES = [
    {
      titre: "Sur ce PC : gratuit, rien ne part sur Internet",
      choix: [
        { id: "lm_studio", nom: "LM Studio", ligne: "Gratuit. Tout reste sur votre PC. Demande un PC assez puissant et un modèle qui lit les images." },
        { id: "ollama", nom: "Ollama", ligne: "Gratuit. Tout reste sur votre PC. Installez Ollama, puis un modèle (par exemple « ollama pull qwen2.5vl »)." },
      ],
    },
    {
      titre: "En ligne, offre gratuite (avec une clé, nombre de demandes limité)",
      choix: [
        { id: "gemini", nom: "Google Gemini", ligne: "Gratuit avec une clé Google AI Studio. Envoyé à Google, qui peut utiliser les données de l'offre gratuite pour améliorer ses produits." },
        { id: "groq", nom: "Groq", ligne: "Gratuit avec une clé, quelques milliers de demandes par jour. Envoyé à Groq (États-Unis)." },
        { id: "openrouter", nom: "OpenRouter", ligne: "Modèles « :free » gratuits avec une clé. Envoyé à OpenRouter et à l'hébergeur du modèle, qui peut conserver les demandes." },
      ],
    },
    {
      titre: "En ligne, payant",
      choix: [
        { id: "claude", nom: "Claude (Anthropic)", ligne: "Payant à l'usage avec une clé d'API, non compris dans un abonnement Claude. Envoyé à Anthropic, qui n'entraîne pas ses modèles sur ces données." },
        { id: "agent_acp", nom: "Agent ACP (Claude)", ligne: "Claude par l'adaptateur Agent Client Protocol lancé sur ce PC (Node.js requis). Même clé d'API que Claude, payant à l'usage. Sans accès à vos fichiers ni au terminal." },
      ],
    },
    {
      titre: "Autres",
      choix: [
        { id: "desactivee", nom: "Désactivée", ligne: "Aucune lecture automatique, rien n'est envoyé." },
        { id: "autre", nom: "Autre service compatible OpenAI", ligne: "Adresse, modèle et clé facultative (Jan, llama.cpp, Mistral…). Sur ce PC ou en ligne selon l'adresse." },
      ],
    },
  ];

  // Valeurs par défaut des services compatibles OpenAI (identiques à pointo-ia, Service).
  const DEFAUTS = {
    lm_studio: { adresse: "http://localhost:1234", modele: "" },
    ollama: { adresse: "http://localhost:11434/v1", modele: "" },
    gemini: { adresse: "https://generativelanguage.googleapis.com/v1beta/openai", modele: "gemini-flash-latest" },
    groq: { adresse: "https://api.groq.com/openai/v1", modele: "meta-llama/llama-4-scout-17b-16e-instruct" },
    openrouter: { adresse: "https://openrouter.ai/api/v1", modele: "openrouter/free" },
    autre: { adresse: "", modele: "" },
    claude: { adresse: "", modele: MODELE_CLAUDE },
    agent_acp: { adresse: "", modele: "" },
  };
  // Où obtenir la clé ; `requise` : sans elle, rien ne part.
  const CLES = {
    gemini: { requise: true, ou: "Clé gratuite sur aistudio.google.com, bouton « Get API key ».", exemple: "AIza…" },
    groq: { requise: true, ou: "Clé gratuite sur console.groq.com, rubrique « API Keys ».", exemple: "gsk_…" },
    openrouter: { requise: true, ou: "Clé gratuite sur openrouter.ai, rubrique « Keys ». Le modèle « openrouter/free » choisit tout seul un modèle gratuit.", exemple: "sk-or-…" },
    claude: { requise: true, ou: "Clé sur console.anthropic.com : l'API se paie à part, avec des crédits achetés à l'avance.", exemple: "sk-ant-…" },
    autre: { requise: false, ou: "Facultative : laissez vide si le service n'en demande pas.", exemple: "facultative" },
    agent_acp: { requise: true, ou: "C'est la clé Claude (console.anthropic.com) : la même sert aux deux fournisseurs.", exemple: "sk-ant-…" },
  };
  // L'agent ACP lit la clé enregistrée pour Claude.
  const cleDe = (id) => (id === "agent_acp" ? "claude" : id);
  const LOCAUX = ["lm_studio", "ollama"];
  const GRATUITS_EN_LIGNE = ["gemini", "groq", "openrouter"];
  const nomDe = (id) => GROUPES.flatMap((g) => g.choix).find((c) => c.id === id)?.nom ?? id;

  let choix = $state("desactivee");
  let adresses = $state(Object.fromEntries(Object.entries(DEFAUTS).map(([k, v]) => [k, v.adresse])));
  let modeles = $state(Object.fromEntries(Object.entries(DEFAUTS).map(([k, v]) => [k, v.modele])));
  let clesEnregistrees = $state([]);
  let fichierOuvert = $state(true);
  let fichierProtege = $state(false);
  let cle = $state("");
  let message = $state(null); // { ok, texte }
  let enCours = $state(false);
  // Modèles trouvés par « Tester la connexion », par fournisseur ; saisie libre si la liste est vide.
  let trouves = $state({});
  let saisieManuelle = $state(false);
  const AUTRE = "__autre__";
  let pret = false;

  let modelesListe = $derived(trouves[choix] ?? []);
  let cleEnregistree = $derived(clesEnregistrees.includes(cleDe(choix)));
  let adresseLocale = $derived(/^\s*(https?:\/\/)?(localhost|127\.|\[::1\])/i.test(adresses.autre ?? ""));
  let enLigne = $derived(choix !== "desactivee" && !LOCAUX.includes(choix) && !(choix === "autre" && adresseLocale));

  const actuels = () => {
    const adresse = (adresses[choix] ?? "").trim() || DEFAUTS[choix]?.adresse || "";
    const modele = (modeles[choix] ?? "").trim();
    if (choix === "desactivee") return { fournisseur: choix };
    if (choix === "lm_studio") return { fournisseur: choix, adresse, modele };
    if (choix === "claude") return { fournisseur: choix, modele: modele || MODELE_CLAUDE };
    if (choix === "agent_acp") return { fournisseur: choix, modele };
    return { fournisseur: "compatible", service: choix, adresse, modele };
  };

  onMount(async () => {
    try {
      const v = await reglagesIa();
      const r = v.reglages;
      choix = r.fournisseur === "compatible" ? r.service : r.fournisseur;
      if (r.adresse) adresses[choix] = r.adresse;
      if (r.modele !== undefined && choix !== "desactivee") modeles[choix] = r.modele;
      clesEnregistrees = v.cles_enregistrees ?? [];
      fichierOuvert = v.fichier_ouvert;
      fichierProtege = v.fichier_protege;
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

  // Changer de fournisseur efface le message et la saisie de clé en cours.
  $effect(() => {
    choix;
    message = null;
    cle = "";
    saisieManuelle = false;
  });

  async function memoriserCle(valeur) {
    message = null;
    try {
      await enregistrerCleIa(actuels(), valeur);
      const id = cleDe(choix);
      const garde = clesEnregistrees.filter((c) => c !== id);
      clesEnregistrees = valeur.trim() !== "" ? [...garde, id] : garde;
      cle = "";
      message = { ok: true, texte: valeur.trim() !== "" ? "Clé enregistrée dans le fichier de comptes." : "Clé effacée." };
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
    else modeles[choix] = e.currentTarget.value;
  }

  const confiance = (champ) => lecture?.confiance.find(([c]) => c === champ)?.[1];

  async function tester() {
    enCours = true;
    message = null;
    try {
      const pour = choix;
      const r = await testerIa(actuels());
      message = { ok: true, texte: r.message };
      if (pour !== "claude") {
        trouves[pour] = r.modeles;
        if (r.modele_propose) {
          modeles[pour] = r.modele_propose;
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
    Facultative : elle lit vos tickets de caisse photographiés, propose des catégories à l'import et répond
    à vos questions. Elle ne fait que proposer, vous validez toujours. Désactivée par défaut.
  </p>
  {#each GROUPES as g (g.titre)}
    <p class="groupe">{g.titre}</p>
    <div class="choix">
      {#each g.choix as c (c.id)}
        <label class:choisi={choix === c.id}>
          <input type="radio" bind:group={choix} value={c.id} />
          <strong>{c.nom}</strong>
          <span>{c.ligne}</span>
        </label>
      {/each}
    </div>
  {/each}

  {#if enLigne}
    <p class="avertissement" role="note">
      ⚠ Avec {nomDe(choix)}, ce qui part sur Internet : la photo du ticket, les libellés et montants des lignes
      importées à classer, et vos questions avec les chiffres que Pointo calcule pour y répondre. Votre fichier de
      comptes, lui, n'est jamais envoyé.
      {#if GRATUITS_EN_LIGNE.includes(choix)}
        Avec une offre gratuite, ces données peuvent être conservées et relues pour améliorer les modèles :
        préférez LM Studio ou Ollama si c'est gênant.
      {/if}
    </p>
  {/if}

  {#if choix !== "desactivee"}
    <div class="champs">
      {#if choix === "lm_studio" || choix === "ollama" || choix === "autre"}
        <label>Adresse du serveur
          <input bind:value={adresses[choix]} placeholder={DEFAUTS[choix].adresse || "http://localhost:8080/v1"} />
        </label>
      {/if}
      {#if modelesListe.length && !saisieManuelle}
        <label>
          Modèle
          <select value={modelesListe.some((m) => m.id === modeles[choix]) ? modeles[choix] : ""} onchange={choisirModele}>
            {#if !modelesListe.some((m) => m.id === modeles[choix])}<option value="" disabled>Choisissez un modèle…</option>{/if}
            {#each modelesListe as m (m.id)}<option value={m.id}>{libelleModele(m)}</option>{/each}
            <option value={AUTRE}>Autre (saisie manuelle)…</option>
          </select>
        </label>
      {:else}
        <label>Modèle
          <input bind:value={modeles[choix]}
            placeholder={DEFAUTS[choix].modele || (LOCAUX.includes(choix) ? "cliquez sur « Tester la connexion »" : choix === "agent_acp" ? "vide : modèle par défaut de l'agent" : "identifiant du modèle")} />
        </label>
      {/if}
      {#if CLES[choix] && fichierOuvert}
        <label>
          Clé d'API
          <input type="password" bind:value={cle} autocomplete="off"
            placeholder={cleEnregistree ? "•••••••• (enregistrée)" : CLES[choix].exemple} />
        </label>
      {/if}
    </div>
    {#if saisieManuelle && modelesListe.length}
      <button class="mini" onclick={() => (saisieManuelle = false)}>← Revenir à la liste des modèles</button>
    {/if}
    {#if CLES[choix]}
      {#if fichierOuvert}
        <div class="ligne">
          <button onclick={() => memoriserCle(cle)} disabled={!cle.trim()}>Enregistrer la clé</button>
          {#if cleEnregistree}<button class="mini danger" onclick={() => memoriserCle("")}>Effacer la clé</button>{/if}
        </div>
        <p class="aide">
          {CLES[choix].ou} La clé est enregistrée dans ce fichier de comptes : elle le suit d'un PC à l'autre, mais
          n'apparaît jamais dans l'export complet ni dans ce que lit Claude Desktop.
        </p>
        {#if !fichierProtege}
          <p class="avertissement">
            ⚠ Ce fichier n'est pas protégé : la clé y est lisible et voyage avec lui (copie, envoi, clé USB,
            sauvegardes). Pour la chiffrer, protégez le fichier dans Gérer › Chiffrement.
          </p>
        {/if}
      {:else}
        <p class="aide">Ouvrez votre fichier de comptes pour y enregistrer la clé d'API.</p>
      {/if}
    {/if}
    {#if choix === "lm_studio"}
      <p class="aide">
        Dans LM Studio : démarrez le serveur local (onglet Développeur), puis cliquez sur « Tester la connexion »
        pour choisir le modèle dans la liste. Pour les tickets, prenez un modèle qui lit les images.
      </p>
    {:else if choix === "ollama"}
      <p class="aide">
        Ollama tourne en arrière-plan une fois installé. Cliquez sur « Tester la connexion » pour choisir le modèle
        dans la liste. Pour les tickets, prenez un modèle qui lit les images (qwen2.5vl, gemma3, llava…).
      </p>
    {:else if choix === "agent_acp"}
      <p class="aide">
        Pointo lance l'adaptateur Claude de l'Agent Client Protocol sur ce PC (commande npx, fournie avec Node.js) et lui
        transmet vos demandes. L'agent ne peut ni lire ni modifier vos fichiers, ni lancer de commande : Pointo refuse
        toute demande d'outil. « Tester la connexion » le démarre et vérifie qu'il répond ; le premier lancement, qui
        télécharge l'adaptateur, peut prendre une minute.
      </p>
    {:else if !CLES[choix]?.requise && choix !== "claude"}
      <p class="aide">« Tester la connexion » récupère la liste des modèles du service.</p>
    {/if}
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
  .groupe { margin: 0.6rem 0 0.35rem; font-size: 0.85rem; font-weight: 600; color: var(--texte-doux); }
  .avertissement { color: var(--avertissement); background: color-mix(in srgb, #d97706 10%, transparent); border-radius: 8px; padding: 0.5rem 0.7rem; font-size: 0.9rem; }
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
  .alerte { color: var(--avertissement); margin: 0.3rem 0; }
</style>

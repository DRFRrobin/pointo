<script>
  // Réglages de l'IA (F-57 à F-59) : désactivée par défaut.
  // Ordre d'utilisation : la première IA de la liste est l'IA par défaut (ia.json, inchangé) ;
  // les suivantes servent de secours si la bascule automatique est activée (ia-secours.json). Au choix, un modèle sur ce PC
  // (LM Studio, Ollama : gratuit, rien ne sort), une offre gratuite en ligne (Gemini, Groq,
  // OpenRouter), un autre service compatible OpenAI, ou Claude (payant à l'usage), directement
  // ou par l'agent ACP lancé sur ce PC. Les clés d'API, une par service, sont enregistrées dans
  // le fichier de comptes ouvert ; l'agent ACP utilise celle de Claude.
  import { onMount } from "svelte";
  import Aide from "./Aide.svelte";
  import {
    reglagesIa, enregistrerReglagesIa, enregistrerSecoursIa, enregistrerCleIa, testerIa, lireTicket, choisirFichier,
    etatNode, installerNode, ouvrirPageAide,
  } from "./lib/api.js";

  // `onetat` reçoit l'état à afficher dans la navigation des Paramètres : { texte, type }.
  let { onetat = () => {} } = $props();

  // Utilisé tant qu'aucun modèle n'est choisi (identique à pointo-ia, MODELE_CLAUDE) :
  // « Tester la connexion » propose le dernier Opus de la liste d'Anthropic.
  const MODELE_CLAUDE = "claude-opus-5-6";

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
        { id: "agent_acp", nom: "Agent ACP (Claude)", ligne: "Claude par l'adaptateur Agent Client Protocol lancé sur ce PC (Node.js requis). Sans clé : votre abonnement Claude, par la connexion Claude Code du PC (usage personnel). Avec la clé d'API Claude : payant à l'usage. Sans accès à vos fichiers ni au terminal." },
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
    claude: { adresse: "", modele: "" },
    agent_acp: { adresse: "", modele: "" },
  };
  // Où obtenir la clé ; `requise` : sans elle, rien ne part.
  const CLES = {
    gemini: { requise: true, ou: "Clé gratuite sur aistudio.google.com, bouton « Get API key ».", exemple: "AIza…" },
    groq: { requise: true, ou: "Clé gratuite sur console.groq.com, rubrique « API Keys ».", exemple: "gsk_…" },
    openrouter: { requise: true, ou: "Clé gratuite sur openrouter.ai, rubrique « Keys ». Le modèle « openrouter/free » choisit tout seul un modèle gratuit.", exemple: "sk-or-…" },
    claude: { requise: true, ou: "Clé sur platform.claude.com (anciennement console.anthropic.com), page « API keys », bouton « Create key » : elle commence par « sk-ant- » et ne s'affiche qu'une fois. L'API se paie à part de l'abonnement Claude, avec des crédits achetés à l'avance (« Billing »).", exemple: "sk-ant-…", page: "cles_claude" },
    autre: { requise: false, ou: "Facultative : laissez vide si le service n'en demande pas.", exemple: "facultative" },
    agent_acp: { requise: false, ou: "Facultative : sans clé, l'agent utilise votre abonnement Claude par la connexion Claude Code de ce PC. Si vous en mettez une, c'est la clé d'API Claude : la même sert aux deux fournisseurs, et elle passe avant l'abonnement. Créez-la sur platform.claude.com (anciennement console.anthropic.com), page « API keys », bouton « Create key » : elle commence par « sk-ant- » et ne s'affiche qu'une fois. L'API se paie à part de l'abonnement Claude, avec des crédits achetés à l'avance (« Billing »).", exemple: "sk-ant-…", page: "cles_claude" },
  };
  // L'agent ACP lit la clé enregistrée pour Claude.
  const cleDe = (id) => (id === "agent_acp" ? "claude" : id);
  const LOCAUX = ["lm_studio", "ollama"];
  const GRATUITS_EN_LIGNE = ["gemini", "groq", "openrouter"];
  const nomDe = (id) => GROUPES.flatMap((g) => g.choix).find((c) => c.id === id)?.nom ?? id;

  let ordre = $state([]); // identifiants des IA, la première est l'IA par défaut
  let bascule = $state(false);
  let choix = $state(null); // IA dont on affiche les réglages
  let ajout = $state(false); // liste des IA à ajouter dépliée
  let testes = $state({}); // identifiant → { ok, texte } du dernier test
  let toutEnCours = $state(false);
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

  const PROPOSABLES = GROUPES.map((g) => ({ ...g, choix: g.choix.filter((c) => c.id !== "desactivee") })).filter((g) => g.choix.length);
  const adresseLocale = (a) => /^\s*(https?:\/\/)?(localhost|127\.|\[::1\])/i.test(a ?? "");
  const estEnLigne = (id) => id !== "desactivee" && !LOCAUX.includes(id) && !(id === "autre" && adresseLocale(adresses.autre));
  const idDe = (r) => (r.fournisseur === "compatible" ? r.service : r.fournisseur);

  let modelesListe = $derived(trouves[choix] ?? []);
  let cleEnregistree = $derived(clesEnregistrees.includes(cleDe(choix)));
  let enLigne = $derived(choix !== null && estEnLigne(choix));
  let secoursEnLigne = $derived(ordre.length > 1 && !estEnLigne(ordre[0]) && bascule ? ordre.slice(1).filter(estEnLigne) : []);

  /** Réglages (forme de pointo-ia, ReglagesIa) de l'IA `id`. */
  function reglagesDe(id) {
    const adresse = (adresses[id] ?? "").trim() || DEFAUTS[id]?.adresse || "";
    const modele = (modeles[id] ?? "").trim();
    if (!id || id === "desactivee") return { fournisseur: "desactivee" };
    if (id === "lm_studio") return { fournisseur: id, adresse, modele };
    if (id === "claude") return { fournisseur: id, modele: modele || MODELE_CLAUDE };
    if (id === "agent_acp") return { fournisseur: id, modele };
    return { fournisseur: "compatible", service: id, adresse, modele };
  }
  const actuels = () => reglagesDe(choix);

  function charger(r) {
    const id = idDe(r);
    if (r.adresse) adresses[id] = r.adresse;
    if (r.modele !== undefined && id !== "desactivee") modeles[id] = r.modele;
    return id;
  }

  onMount(async () => {
    try {
      const v = await reglagesIa();
      const ids = [charger(v.reglages), ...(v.secours?.secours ?? []).map(charger)];
      ordre = ids.filter((id, i) => id !== "desactivee" && ids.indexOf(id) === i);
      bascule = v.secours?.bascule ?? false;
      choix = ordre[0] ?? null;
      clesEnregistrees = v.cles_enregistrees ?? [];
      fichierOuvert = v.fichier_ouvert;
      fichierProtege = v.fichier_protege;
    } catch (e) {
      message = { ok: false, texte: String(e) };
    }
    pret = true;
  });

  // Mémorisé à chaque changement : l'IA par défaut dans ia.json, les secours à part.
  $effect(() => {
    const principale = reglagesDe(ordre[0]);
    const secours = { bascule, secours: ordre.slice(1).map(reglagesDe) };
    if (!pret) return;
    enregistrerReglagesIa(principale).catch((e) => (message = { ok: false, texte: String(e) }));
    enregistrerSecoursIa(secours).catch((e) => (message = { ok: false, texte: String(e) }));
  });

  // État montré dans la navigation des Paramètres.
  $effect(() => {
    const premier = ordre[0];
    if (!premier) return onetat({ texte: "Désactivée", type: "" });
    const t = testes[premier];
    onetat({ texte: nomCourt(premier) + (ordre.length > 1 && bascule ? ` +${ordre.length - 1}` : ""), type: t ? (t.ok ? "ok" : "alerte") : "" });
  });

  // Changer d'IA affichée efface le message et la saisie de clé en cours.
  $effect(() => {
    choix;
    message = null;
    messageNode = null;
    confirmerWinget = false;
    cle = "";
    saisieManuelle = false;
  });

  const nomCourt = (id) => ({ claude: "Claude", agent_acp: "Agent ACP", autre: "Autre service", gemini: "Gemini" })[id] ?? nomDe(id);

  function ajouter(id) {
    if (!ordre.includes(id)) {
      ordre = [...ordre, id];
      // Une deuxième IA n'a de sens qu'avec la bascule : on l'active (l'interrupteur reste là).
      if (ordre.length === 2) bascule = true;
    }
    choix = id;
    ajout = false;
  }

  function deplacer(i, sens) {
    const j = i + sens;
    if (j < 0 || j >= ordre.length) return;
    const copie = [...ordre];
    [copie[i], copie[j]] = [copie[j], copie[i]];
    ordre = copie;
  }

  function retirer(id) {
    ordre = ordre.filter((x) => x !== id);
    if (choix === id) choix = ordre[0] ?? null;
  }

  function resume(id) {
    const morceaux = [estEnLigne(id) ? "En ligne" : "Sur ce PC"];
    const modele = (modeles[id] ?? "").trim() || (id === "claude" ? MODELE_CLAUDE : "");
    morceaux.push(modele || "modèle à choisir");
    if (CLES[id]?.requise) morceaux.push(clesEnregistrees.includes(cleDe(id)) ? "clé enregistrée" : "clé manquante");
    else if (id === "agent_acp") morceaux.push(clesEnregistrees.includes(cleDe(id)) ? "clé enregistrée" : "abonnement Claude");
    return morceaux.join(" · ");
  }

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
  // Il passe par l'ordre d'utilisation, comme une vraie lecture (bascule comprise).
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

  // Node.js, nécessaire à l'agent ACP : null = pas encore vérifié, sinon { version, winget }.
  let node = $state(null);
  let nodeEnCours = $state(false);
  let confirmerWinget = $state(false);
  let installationEnCours = $state(false);
  let messageNode = $state(null); // { ok, texte }
  let nodeAbsent = $derived(choix === "agent_acp" && node !== null && !node.version);

  async function verifierNode() {
    nodeEnCours = true;
    try {
      node = await etatNode();
    } catch (e) {
      node = null;
      messageNode = { ok: false, texte: String(e) };
    }
    nodeEnCours = false;
    return node?.version ?? null;
  }

  // Vérifié une fois en arrivant sur les réglages de l'agent ACP (« Réessayer » vérifie à nouveau).
  let nodeDemande = false;
  $effect(() => {
    if (choix === "agent_acp" && !nodeDemande) {
      nodeDemande = true;
      verifierNode();
    }
  });

  async function ouvrirPage(page) {
    try {
      await ouvrirPageAide(page);
    } catch (e) {
      messageNode = { ok: false, texte: String(e) };
    }
  }

  /** « Réessayer » : cherche Node.js à nouveau ; s'il est là, relance le test de l'agent. */
  async function reessayerNode() {
    messageNode = null;
    const version = await verifierNode();
    if (version) {
      messageNode = { ok: true, texte: `Node.js ${version} est trouvé. Test de l'agent ACP…` };
      await tester();
      messageNode = null;
    } else {
      messageNode = { ok: false, texte: "Node.js est toujours introuvable. Terminez son installation, puis réessayez." };
    }
  }

  async function installerParWinget() {
    confirmerWinget = false;
    installationEnCours = true;
    messageNode = null;
    try {
      const version = await installerNode();
      node = { ...(node ?? {}), version };
      messageNode = { ok: true, texte: `Node.js ${version} est installé. Cliquez sur « Tester la connexion ».` };
    } catch (e) {
      messageNode = { ok: false, texte: String(e) };
    }
    installationEnCours = false;
  }

  const confiance = (champ) => lecture?.confiance.find(([c]) => c === champ)?.[1];

  /** Teste une IA ; renvoie le message affiché. `proposer` : prendre le modèle conseillé par le test. */
  async function testerUne(id, proposer = true) {
    try {
      const reglages = reglagesDe(id);
      // Aucun modèle Claude choisi : le test propose le plus récent.
      if (id === "claude" && !(modeles[id] ?? "").trim()) reglages.modele = "";
      const r = await testerIa(reglages);
      testes[id] = { ok: true, texte: r.message };
      trouves[id] = r.modeles;
      if (r.modele_propose && (proposer || !(modeles[id] ?? "").trim())) {
        modeles[id] = r.modele_propose;
        if (id === choix) saisieManuelle = false;
      }
      return { ok: true, texte: r.message };
    } catch (e) {
      testes[id] = { ok: false, texte: String(e) };
      // Node.js manquant : l'encadré d'installation s'affiche dans les réglages de l'agent ACP.
      if (id === "agent_acp" && /Node\.js est introuvable/.test(String(e))) verifierNode();
      return { ok: false, texte: String(e) };
    }
  }

  async function tester() {
    enCours = true;
    message = null;
    message = await testerUne(choix);
    enCours = false;
  }

  async function testerTout() {
    toutEnCours = true;
    // Le modèle déjà choisi pour chaque IA est gardé.
    for (const id of ordre) await testerUne(id, false);
    toutEnCours = false;
  }
</script>

<section class="carte">
  <div class="tete">
    <h3>Ordre d'utilisation</h3>
    <Aide titre="Comment marche l'ordre d'utilisation">
      <p>La première IA de la liste sert par défaut, pour lire les tickets, classer les imports et répondre à vos questions. Les suivantes servent de secours.</p>
      <p>Avec la bascule activée, Pointo passe à l'IA suivante si celle en cours est injoignable, ne répond pas dans le délai, refuse la clé, a atteint son quota, n'a pas le modèle ou renvoie une réponse illisible. Il ne bascule pas si vous annulez. Pour l'assistant, la bascule ne se fait qu'avant sa première réponse, pour ne jamais refaire deux fois une modification.</p>
      <p>Les réglages sont mémorisés sur ce PC ; les clés d'API restent dans le fichier de comptes.</p>
    </Aide>
    <button class="mini ajouter" onclick={() => (ajout = !ajout)} aria-expanded={ajout}>
      {ajout ? "Fermer la liste" : ordre.length ? "+ Ajouter une IA de secours" : "+ Choisir une IA"}
    </button>
  </div>

  {#if !ordre.length}
    <p class="vide">Aucune IA : la lecture automatique des tickets, le classement des imports et l'assistant sont désactivés. Rien n'est envoyé.</p>
  {:else}
    <ol class="ordre">
      {#each ordre as id, i (id)}
        <li class:choisi={choix === id}>
          <button class="corps" onclick={() => (choix = id)} aria-current={choix === id} title="Afficher les réglages de {nomDe(id)}">
            <span class="rang" aria-hidden="true">{i + 1}</span>
            <span class="texte">
              <span class="nom">
                <strong>{nomDe(id)}</strong>
                {#if i === 0}<span class="badge">Par défaut</span>{:else}<span class="badge doux">Secours</span>{/if}
                {#if estEnLigne(id)}<span class="badge en-ligne">En ligne</span>{/if}
              </span>
              <small class:manque={CLES[id]?.requise && !clesEnregistrees.includes(cleDe(id))}>{resume(id)}</small>
            </span>
          </button>
          {#if testes[id]}
            <span class="etat-ia" class:succes={testes[id].ok} class:negatif={!testes[id].ok} title={testes[id].texte}>
              {testes[id].ok ? "✓ Répond" : "⚠ Ne répond pas"}
            </span>
          {/if}
          <span class="actions">
            <button class="mini" onclick={() => deplacer(i, -1)} disabled={i === 0} aria-label="Monter {nomDe(id)}" title="Monter">↑</button>
            <button class="mini" onclick={() => deplacer(i, 1)} disabled={i === ordre.length - 1} aria-label="Descendre {nomDe(id)}" title="Descendre">↓</button>
            <button class="mini" onclick={() => retirer(id)} aria-label="Retirer {nomDe(id)}">Retirer</button>
          </span>
        </li>
      {/each}
    </ol>
  {/if}

  {#if ajout}
    <div class="ajout">
      {#each PROPOSABLES as g (g.titre)}
        <p class="groupe">{g.titre}</p>
        <div class="choix">
          {#each g.choix as c (c.id)}
            <div class="proposition" class:deja={ordre.includes(c.id)}>
              <button class="corps" onclick={() => ajouter(c.id)} disabled={ordre.includes(c.id)}>
                <strong>{c.nom}</strong>{#if ordre.includes(c.id)}<small> · déjà dans la liste</small>{/if}
              </button>
              <Aide titre="À propos de {c.nom}">{c.ligne}</Aide>
            </div>
          {/each}
        </div>
      {/each}
    </div>
  {/if}

  {#if ordre.length}
    <label class="interrupteur">
      <input type="checkbox" role="switch" bind:checked={bascule} disabled={ordre.length < 2} />
      <span class="piste" aria-hidden="true"><span class="bouton"></span></span>
      <span>
        Si une IA ne répond pas, <strong>basculer tout de suite sur la suivante</strong>
        {#if ordre.length < 2}<small>Ajoutez une IA de secours pour l'utiliser.</small>{/if}
      </span>
    </label>
    {#if secoursEnLigne.length}
      <p class="avertissement" role="note">
        ⚠ {secoursEnLigne.map(nomDe).join(", ")} {secoursEnLigne.length > 1 ? "sont" : "est"} en ligne : si {nomDe(ordre[0])} ne répond pas,
        la photo du ticket ou la question partira sur Internet. Pointo l'indique à chaque fois.
      </p>
    {/if}
    {#if ordre.length > 1}
      <div class="ligne">
        <button onclick={testerTout} disabled={toutEnCours}>{toutEnCours ? "Test en cours…" : "Tester toutes les IA"}</button>
      </div>
    {/if}
  {/if}
</section>

{#if choix}
  <section class="carte" id="ia-reglages">
    <div class="tete">
      <h3>Réglages de {nomDe(choix)}</h3>
      {#if choix === "lm_studio"}
        <Aide titre="Démarrer LM Studio">
          Dans LM Studio : démarrez le serveur local (onglet Développeur), puis cliquez sur « Tester la connexion » pour choisir le modèle dans
          la liste. Pour les tickets, prenez un modèle qui lit les images.
        </Aide>
      {:else if choix === "ollama"}
        <Aide titre="Démarrer Ollama">
          Ollama tourne en arrière-plan une fois installé. Cliquez sur « Tester la connexion » pour choisir le modèle dans la liste. Pour les
          tickets, prenez un modèle qui lit les images (qwen2.5vl, gemma3, llava…).
        </Aide>
      {:else if choix === "agent_acp"}
        <Aide titre="À propos de l'agent ACP">
          Pointo lance l'adaptateur Claude de l'Agent Client Protocol sur ce PC (commande npx, fournie avec Node.js) et lui transmet vos
          demandes. L'agent ne peut ni lire ni modifier vos fichiers, ni lancer de commande : Pointo refuse toute demande d'outil.
          « Tester la connexion » le démarre et vérifie qu'il répond ; le premier lancement, qui télécharge l'adaptateur, peut prendre une
          minute. Sans clé d'API, l'agent utilise la connexion Claude Code de ce PC, donc votre abonnement Claude (Pro, Max).
        </Aide>
      {:else}
        <Aide titre="À propos de {nomDe(choix)}">{GROUPES.flatMap((g) => g.choix).find((c) => c.id === choix)?.ligne}</Aide>
      {/if}
    </div>
    {#if enLigne}
      <p class="avertissement" role="note">
        ⚠ Avec {nomDe(choix)}, la photo du ticket, les lignes à classer et vos questions partent sur Internet. Votre fichier de comptes, lui, n'est
        jamais envoyé.
        {#if GRATUITS_EN_LIGNE.includes(choix)}Avec une offre gratuite, ces données peuvent être relues pour améliorer les modèles.{/if}
      </p>
    {/if}
    {#if choix === "agent_acp"}
      {#if nodeAbsent}
        <div class="node-absent" role="alert">
          <p><strong>Node.js n'est pas installé sur ce PC.</strong> L'agent ACP en a besoin : il se lance avec la commande npx, fournie avec
            Node.js (gratuit). Installez la version LTS, puis cliquez sur « Réessayer ».</p>
          {#if confirmerWinget}
            <p class="confirmation">
              winget, le gestionnaire d'applications de Windows, va télécharger et installer Node.js LTS (paquet officiel OpenJS.NodeJS.LTS).
              Windows vous demandera l'autorisation d'administrateur. Cela peut prendre quelques minutes.
            </p>
          {/if}
          <div class="ligne">
            {#if confirmerWinget}
              <button class="primaire" onclick={installerParWinget}>Installer Node.js</button>
              <button onclick={() => (confirmerWinget = false)}>Annuler</button>
            {:else}
              <button class="primaire" onclick={() => ouvrirPage("node")} title="Ouvre nodejs.org dans le navigateur">Télécharger Node.js (site officiel)</button>
              {#if node.winget}
                <button onclick={() => (confirmerWinget = true)} disabled={installationEnCours}>
                  {installationEnCours ? "Installation en cours…" : "Installer avec winget…"}
                </button>
              {/if}
              <button onclick={reessayerNode} disabled={nodeEnCours || installationEnCours || enCours}>
                {nodeEnCours || enCours ? "Vérification…" : "Réessayer"}
              </button>
            {/if}
          </div>
        </div>
      {:else if node?.version}
        <p class="aide node-ok">✓ Node.js {node.version} est installé sur ce PC.</p>
      {/if}
      {#if messageNode}
        <p class={messageNode.ok ? "succes" : "negatif"} role="status">{messageNode.texte}</p>
      {/if}
    {/if}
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
            placeholder={DEFAUTS[choix].modele || (choix === "claude" ? MODELE_CLAUDE : "") || (LOCAUX.includes(choix) ? "cliquez sur « Tester la connexion »" : choix === "agent_acp" ? "vide : modèle par défaut de l'agent" : "identifiant du modèle")} />
        </label>
      {/if}
      {#if CLES[choix] && fichierOuvert}
        <label>
          Clé d'API{CLES[choix].requise ? "" : " (facultative)"}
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
          {#if CLES[choix].page}
            <button class="mini" onclick={() => ouvrirPage(CLES[choix].page)} title="Ouvre platform.claude.com dans le navigateur">Créer une clé…</button>
          {/if}
          <Aide titre="Où trouver la clé">
            {CLES[choix].ou} La clé est enregistrée dans ce fichier de comptes : elle le suit d'un PC à l'autre, mais n'apparaît jamais dans
            l'export complet ni dans ce que lit Claude Desktop.
          </Aide>
        </div>
        {#if choix === "agent_acp" && !cleEnregistree}
          <div class="aide abonnement">
            <p>
              <strong>Sans clé : votre abonnement Claude.</strong> Installez Claude Code, ouvrez un terminal, tapez <code>claude</code> et
              connectez-vous une fois avec votre compte Claude : l'agent utilisera cette connexion. Pointo ne voit ni ne garde vos
              identifiants.
            </p>
            <p>
              Réservé à votre usage personnel : les conditions d'Anthropic ne permettent pas de faire passer par un abonnement les
              demandes d'autres personnes. Si vous partagez Pointo, chacun doit utiliser sa propre clé d'API.
            </p>
            <button class="mini" onclick={() => ouvrirPage("claude_code")} title="Ouvre code.claude.com dans le navigateur">Installer Claude Code…</button>
          </div>
        {:else if CLES[choix].page && !cleEnregistree}
          <p class="aide">
            Clé d'API Claude : sur platform.claude.com, page « API keys », bouton « Create key ». Elle se paie à l'usage, à part de
            l'abonnement Claude (Pro, Max).
          </p>
        {/if}
        {#if !fichierProtege}
          <p class="avertissement">
            ⚠ Ce fichier n'est pas protégé : la clé y est lisible et voyage avec lui. Pour la chiffrer, protégez le fichier dans Gérer › Chiffrement.
          </p>
        {/if}
      {:else}
        <p class="aide">Ouvrez votre fichier de comptes pour y enregistrer la clé d'API.</p>
      {/if}
    {/if}
    <div class="ligne">
      <button class="primaire" onclick={tester} disabled={enCours}>{enCours ? "Test en cours…" : "Tester la connexion"}</button>
      <button onclick={essayerTicket} disabled={lectureEnCours}>{lectureEnCours ? "Lecture du ticket…" : "Essayer sur une photo de ticket"}</button>
    </div>
    {#if lecture}
      <div class="lecture">
        {#if lecture.bascule}<p class="bascule" role="status">ⓘ {lecture.bascule}</p>{/if}
        <dl>
          <dt>Commerçant</dt><dd>{lecture.commercant ?? "—"}{#if confiance("commercant") !== undefined}<small> · {confiance("commercant")} %</small>{/if}</dd>
          <dt>Date</dt><dd>{lecture.date ?? "—"}{#if confiance("date") !== undefined}<small> · {confiance("date")} %</small>{/if}</dd>
          <dt>Total</dt><dd><strong>{lecture.total}</strong>{#if confiance("total") !== undefined}<small> · {confiance("total")} %</small>{/if}</dd>
          {#if lecture.moyen_paiement}<dt>Paiement</dt><dd>{lecture.moyen_paiement}</dd>{/if}
        </dl>
        {#if lecture.articles.length}
          <div class="defile">
            <table>
              <thead><tr><th>Article</th><th>Qté</th><th>Catégorie proposée</th><th class="montant">Prix</th></tr></thead>
              <tbody>
                {#each lecture.articles as a}
                  <tr><td>{a.libelle}</td><td>{a.quantite ?? ""}</td><td>{a.categorie ?? ""}</td><td class="montant">{a.prix}</td></tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
        {#each lecture.alertes as a}<p class="alerte">⚠ {a}</p>{/each}
        <p class="aide">Lu en {(lecture.duree_ms / 1000).toFixed(1)} s, image envoyée de {lecture.image[0]} × {lecture.image[1]} pixels. Essai seulement : rien n'est enregistré.</p>
      </div>
    {/if}
    <!-- L'encadré Node.js dit déjà ce qui manque : pas de second message pour la même cause. -->
    {#if message && !(nodeAbsent && /Node\.js est introuvable/.test(message.texte))}
      <p class={message.ok ? "succes" : "negatif"} role="status">{message.texte}</p>
    {/if}
  </section>
{:else if message}
  <p class="negatif" role="status">{message.texte}</p>
{/if}

<style>
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.3rem 0 0.8rem; }
  .abonnement p { margin: 0 0 0.4rem; }
  .tete { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; }
  .tete h3 { margin: 0; }
  .tete .ajouter { margin-left: auto; }
  .vide { color: var(--texte-doux); margin: 0.6rem 0 0.2rem; }
  .groupe { margin: 0.7rem 0 0.3rem; font-size: 0.78rem; font-weight: 600; letter-spacing: 0.03em; text-transform: uppercase; color: var(--texte-doux); }
  .avertissement { color: var(--avertissement); background: color-mix(in srgb, #d97706 10%, transparent); border-radius: 8px; padding: 0.45rem 0.7rem; font-size: 0.88rem; margin: 0.5rem 0; }
  .ordre { list-style: none; padding: 0; margin: 0.7rem 0 0.5rem; display: grid; gap: 0.35rem; }
  .ordre li {
    display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; min-width: 0;
    padding: 0.35rem 0.5rem; border: 1px solid var(--bordure); border-radius: 10px; background: var(--surface);
  }
  .ordre li.choisi { border-color: var(--encre-texte); background: color-mix(in srgb, var(--encre) 7%, var(--surface)); }
  .corps {
    display: flex; align-items: center; gap: 0.6rem; flex: 1 1 14rem; min-width: 0; text-align: left;
    background: none; border: 0; box-shadow: none; padding: 0.15rem; color: inherit; font-weight: 400;
  }
  .corps:hover:not(:disabled) { transform: none; box-shadow: none; }
  .rang {
    flex: none; width: 1.5rem; height: 1.5rem; border-radius: 50%; display: grid; place-items: center;
    background: var(--encre); color: var(--sur-encre, #fff); font-weight: 700; font-size: 0.8rem;
  }
  .texte { display: grid; gap: 0.1rem; min-width: 0; }
  .texte small { color: var(--texte-doux); overflow-wrap: anywhere; }
  .texte small.manque { color: var(--avertissement); }
  .nom { display: flex; align-items: center; gap: 0.35rem; flex-wrap: wrap; }
  .badge { font-size: 0.7rem; padding: 0.05rem 0.45rem; border-radius: 999px; background: var(--encre); color: var(--sur-encre, #fff); font-weight: 600; }
  .badge.doux { background: transparent; color: var(--texte-doux); border: 1px solid var(--bordure); }
  .badge.en-ligne { background: transparent; color: var(--avertissement); border: 1px solid color-mix(in srgb, var(--avertissement) 50%, transparent); }
  .etat-ia { font-size: 0.85rem; white-space: nowrap; }
  .actions { display: flex; gap: 0.25rem; margin-left: auto; }
  .ajout { border-top: 1px solid var(--bordure); margin-top: 0.4rem; }
  .choix { display: grid; grid-template-columns: repeat(auto-fill, minmax(15rem, 1fr)); gap: 0.4rem; align-items: start; }
  .proposition { display: flex; align-items: center; flex-wrap: wrap; gap: 0.3rem; padding: 0.3rem 0.5rem; border: 1px solid var(--bordure); border-radius: 8px; }
  .proposition .corps { flex: 1 1 auto; }
  .proposition.deja { opacity: 0.65; }
  .interrupteur { display: flex; align-items: center; gap: 0.6rem; margin: 0.6rem 0 0.3rem; cursor: pointer; }
  .interrupteur small { display: block; color: var(--texte-doux); }
  .interrupteur input { position: absolute; opacity: 0; pointer-events: none; }
  .piste { flex: none; width: 2.4rem; height: 1.35rem; border-radius: 999px; background: var(--bordure); position: relative; transition: background var(--vitesse); }
  .bouton { position: absolute; top: 0.15rem; left: 0.15rem; width: 1.05rem; height: 1.05rem; border-radius: 50%; background: #fff; transition: left var(--vitesse); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3); }
  .interrupteur input:checked + .piste { background: var(--encre); }
  .interrupteur input:checked + .piste .bouton { left: 1.2rem; }
  .interrupteur input:disabled + .piste { opacity: 0.5; }
  .interrupteur:has(input:focus-visible) .piste { outline: 2px solid var(--encre-texte); outline-offset: 2px; }
  .champs { display: flex; flex-wrap: wrap; gap: 0.75rem; margin: 0.6rem 0 0.5rem; }
  .champs label { display: grid; gap: 0.2rem; flex: 1 1 14rem; min-width: 0; }
  .champs input, .champs select { width: 100%; max-width: 100%; min-width: 0; box-sizing: border-box; }
  .ligne { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; margin: 0.4rem 0; }
  .succes { color: var(--succes); }
  .bascule { margin: 0 0 0.5rem; font-size: 0.88rem; border-left: 3px solid var(--encre); padding-left: 0.5rem; }
  .lecture { border: 1px solid var(--bordure); border-radius: 10px; padding: 0.6rem 0.8rem; margin: 0.6rem 0; }
  .lecture dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.2rem 0.8rem; margin: 0 0 0.5rem; }
  .lecture dt { color: var(--texte-doux); }
  .lecture dd { margin: 0; }
  .lecture small { color: var(--texte-doux); }
  .defile { overflow-x: auto; }
  .lecture table { width: 100%; }
  .alerte { color: var(--avertissement); margin: 0.3rem 0; }
  .node-absent {
    border: 1px solid color-mix(in srgb, var(--avertissement) 45%, transparent);
    background: color-mix(in srgb, #d97706 8%, transparent);
    border-radius: 10px; padding: 0.55rem 0.8rem; margin: 0.6rem 0;
  }
  .node-absent p { margin: 0 0 0.4rem; overflow-wrap: anywhere; }
  .node-absent .confirmation { font-size: 0.9rem; color: var(--texte-doux); }
  .node-absent .ligne { margin-bottom: 0; }
  .node-ok { margin: 0.4rem 0 0; }
</style>

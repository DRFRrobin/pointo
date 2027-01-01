<script>
  // Assistant (onglet « Questions ») : une discussion en français avec le modèle choisi dans les
  // Paramètres, présentée comme une messagerie (liste des discussions à gauche, fil au centre,
  // zone de saisie en bas). Il fait calculer Pointo avec ses outils locaux et, selon le réglage,
  // modifie le fichier (catégories, opérations, ticket joint) : tout de suite, après votre
  // confirmation, ou jamais. Les discussions sont enregistrées dans le fichier de comptes ouvert.
  //
  // L'état vit dans lib/discussion.svelte.js : changer d'onglet n'interrompt pas la réponse.
  import { onMount, onDestroy, tick } from "svelte";
  import { zoneDefilement } from "./lib/defilement.js";
  import { fly, fade } from "svelte/transition";
  import Icone from "./Icone.svelte";
  import EnvoiTelephone from "./EnvoiTelephone.svelte";
  import PieceDiscussion from "./PieceDiscussion.svelte";
  import Visionneuse from "./Visionneuse.svelte";
  import VisionneusePdf from "./VisionneusePdf.svelte";
  import { telephone } from "./lib/telephone.svelte.js";
  import { choisirFichier, imageTicket, contenuPdf, ouvrirPdfDiscussion } from "./lib/api.js";
  import { partagerEnPdf } from "./lib/partageDiscussion.js";
  import { dateFr } from "./lib/format.js";
  import { sens as sensCarte, genre as genreCarte, symbole as symboleCarte, montantAffiche as montantCarte, champs as champsCarte, sousTitre as sousTitreCarte, boutonAppliquer } from "./lib/carteAction.js";
  import { MODES, STATUTS, EXTENSIONS_PIECES, filtrerDiscussions, grouperParDate, messageAttente, nomPiece, pieceAcceptee, iconePiece, sansBalisageOutils, texteUsage, detailUsage, usageTotal } from "./lib/assistant.js";
  import { markdown, texteBrut } from "./lib/markdown.js";
  import {
    chat, charger, changerFichier, nouvelle, ouvrir, envoyer, regenerer, reessayer, arreter, decider,
    annulerAction, renommer, supprimer, changerMode, envoiIci, retirerTicket, joindreDuTelephone,
    etatModification, commencerModification, abandonnerModification, validerModification,
  } from "./lib/discussion.svelte.js";

  let { fichier = "", onaller = () => {}, onoperation = () => {} } = $props();

  const SUGGESTIONS = [
    ["rapports", "Combien ai-je dépensé en restaurants cette année ?"],
    ["recherche", "Quelles sont mes plus grosses dépenses du mois dernier ?"],
    ["categories", "Classe mes achats chez Picard en Alimentation"],
    ["comptes", "Quel est le solde de mes comptes ?"],
  ];

  const NOMS_OUTILS = {
    lister_comptes: "comptes",
    lister_categories: "catégories",
    chercher_tiers: "recherche de tiers",
    chercher_operations: "recherche d'opérations",
    total_operations: "total d'opérations",
    lire_piece_jointe: "lecture d'un justificatif",
    recapitulatif: "récapitulatif par catégorie",
    proposer_operation: "proposition à valider",
    changer_categorie: "changement de catégorie",
    modifier_operation: "modification d'opération",
    ajouter_operation: "ajout d'opération",
    faire_virement: "virement entre comptes",
    creer_echeance: "création d'échéance",
    consulter_guide: "lecture du guide",
    proposer_reponses: "réponses proposées",
    creer_categorie: "création de catégorie",
    renommer_categorie: "renommage de catégorie",
  };
  const ICONES_MODE = { manuel: "main", automatique: "eclair", desactive: "muet" };
  const ICONES_STATUT = { proposee: "main", appliquee: "coche", refusee: "fermer", annulee: "annuler", echec: "fermer" };

  let recherche = $state("");
  let renommage = $state(null); // { id, titre }
  let suppression = $state(null); // id
  let menuMode = $state(false);
  let copie = $state(null); // index du message copié
  let maintenant = $state(Date.now());
  let enBas = $state(true);
  let fil = $state();
  let saisie = $state();

  const groupes = $derived(grouperParDate(filtrerDiscussions(chat.discussions, recherche)));
  const ici = $derived(envoiIci());
  const messages = $derived.by(() => {
    const m = chat.courante?.messages ?? [];
    // Pendant « Régénérer », l'ancienne réponse laisse la place à l'attente ; pendant
    // « Modifier », le message modifié et tout ce qui le suivait.
    if (ici && chat.envoi.modification != null) return m.slice(0, chat.envoi.modification);
    return ici && chat.envoi.regeneration ? m.slice(0, -1) : m;
  });
  const total = $derived(usageTotal(messages));
  const vide = $derived(!messages.length && !ici);
  const modeCourant = $derived(MODES.find(([m]) => m === chat.mode) ?? MODES[0]);
  const secondes = $derived(chat.envoi ? Math.max(0, Math.floor((maintenant - chat.envoi.debut) / 1000)) : 0);
  const nomTicket = nomPiece;

  // Pièce envoyée (ou sur le point de l'être) ouverte en grand : { chemin, nom, pdf }.
  let pieceVue = $state(null);
  // « Ouvrir les Paramètres » après une erreur d'IA : directement sur la page Intelligence artificielle.
  function ouvrirParametresIa() {
    try {
      sessionStorage.setItem("pointo.parametres.page", "ia");
    } catch {
      // La page par défaut s'ouvre.
    }
    onaller("parametres");
  }
  const erreurIci = $derived(chat.erreur && (chat.erreur.discussionId === undefined || chat.erreur.discussionId === (chat.courante?.id ?? null)));

  let horloge;
  onMount(() => {
    changerFichier(fichier);
    chat.visible = true;
    chat.nonLue = false;
    charger();
    horloge = setInterval(() => (maintenant = Date.now()), 1000);
    defiler(false);
    saisie?.focus();
  });
  onDestroy(() => {
    chat.visible = false;
    clearInterval(horloge);
  });

  // Nouveau contenu : on suit le bas du fil, sauf si l'utilisateur relit plus haut.
  $effect(() => {
    void messages.length;
    void ici;
    void chat.courante?.id;
    if (enBas) defiler();
  });

  async function defiler(doux = true) {
    await tick();
    fil?.scrollTo?.({ top: fil.scrollHeight, behavior: doux ? "smooth" : "auto" });
  }

  function surDefilement() {
    if (!fil) return;
    enBas = fil.scrollHeight - fil.scrollTop - fil.clientHeight < 80;
  }

  async function ouvrirDiscussion(id) {
    enBas = true;
    await ouvrir(id);
    defiler(false);
    saisie?.focus();
  }

  function nouvelleDiscussion() {
    nouvelle();
    enBas = true;
    saisie?.focus();
  }

  function envoyerSaisie() {
    if (chat.envoi) return;
    enBas = true;
    envoyer();
  }

  function touche(e) {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      envoyerSaisie();
    }
  }

  async function joindreTicket() {
    const chemin = await choisirFichier("Photo du ticket ou document PDF", EXTENSIONS_PIECES);
    if (chemin) chat.ticket = chemin;
    saisie?.focus();
  }

  const estPdfJoint = $derived(iconePiece(chat.ticket) === "document");

  // Glisser-déposer un PDF ou une photo depuis l'Explorateur : Windows le remet à Pointo par
  // l'événement de Tauri (avec le chemin du fichier), pas par celui du navigateur.
  let survol = $state(false);
  let refus = $state("");
  let minuterieRefus;
  function depose(chemins) {
    const chemin = (chemins ?? []).find(pieceAcceptee);
    if (!chemin) {
      refus = "Seuls un PDF ou une photo (JPG, PNG) peuvent être joints.";
      clearTimeout(minuterieRefus);
      minuterieRefus = setTimeout(() => (refus = ""), 4000);
      return;
    }
    refus = "";
    chat.ticket = chemin;
    saisie?.focus();
  }
  onMount(() => {
    const webview = window.__TAURI__?.webview?.getCurrentWebview?.();
    if (!webview) return;
    let fin = null;
    let detruit = false;
    webview
      .onDragDropEvent(({ payload }) => {
        if (payload.type === "enter" || payload.type === "over") survol = payload.type === "over" || (payload.paths ?? []).length > 0;
        else if (payload.type === "drop") {
          survol = false;
          depose(payload.paths);
        } else survol = false;
      })
      .then((f) => (detruit ? f() : (fin = f)))
      .catch(() => {});
    return () => {
      detruit = true;
      fin?.();
      clearTimeout(minuterieRefus);
    };
  });

  // Photo depuis le téléphone : même QR code et même liaison que pour les tickets du registre,
  // mais la photo reçue se joint au message. La fenêtre se ferme dès la première photo ; les
  // suivantes continuent d'arriver (jointes aux messages d'après) tant que la réception tourne.
  let fenetreTelephone = $state(false);
  const telephoneActif = $derived(telephone.versDiscussion && telephone.vue?.en_marche);
  async function photoDuTelephone(chemin) {
    await joindreDuTelephone(chemin);
    fenetreTelephone = false;
    await tick();
    saisie?.focus();
  }

  async function copier(i, texte) {
    try {
      await navigator.clipboard.writeText(texteBrut(texte));
      copie = i;
      setTimeout(() => copie === i && (copie = null), 1500);
    } catch {
      // Presse-papiers indisponible.
    }
  }

  /** La zone de saisie grandit avec le texte (jusqu'à une dizaine de lignes). */
  function agrandir(node) {
    const ajuster = () => {
      node.style.height = "auto";
      node.style.height = `${Math.min(node.scrollHeight, 220)}px`;
    };
    $effect(() => {
      void chat.brouillon;
      ajuster();
    });
  }

  /** L'écran occupe la hauteur de la fenêtre : seul le fil défile, la saisie reste en bas. */
  function pleineHauteur(node) {
    const ajuster = () => {
      const haut = node.getBoundingClientRect().top + zoneDefilement().scrollTop;
      node.style.height = `${Math.max(420, window.innerHeight - haut - 12)}px`;
    };
    ajuster();
    const ro = new ResizeObserver(ajuster);
    ro.observe(document.body);
    window.addEventListener("resize", ajuster);
    return { destroy: () => { ro.disconnect(); window.removeEventListener("resize", ajuster); } };
  }

  function focus(n) {
    n.focus();
    n.select?.();
  }

  function validerRenommage() {
    const r = renommage;
    renommage = null;
    if (r) renommer(r.id, r.titre);
  }

  // « Partager en PDF » : la discussion affichée, avec ses pièces jointes, dans un PDF aux
  // couleurs de Pointo, enregistré où l'on veut (boîte « Enregistrer sous » de Windows).
  let partage = $state(null); // { enCours } puis { chemin, nom }
  const peutPartager = $derived(!!chat.courante?.messages?.length && !(ici && !chat.courante?.id));
  async function partager() {
    if (partage?.enCours || !chat.courante) return;
    partage = { enCours: true };
    try {
      const chemin = await partagerEnPdf($state.snapshot(chat.courante));
      partage = chemin ? { chemin, nom: chemin.split(/[\\/]/).pop() } : null;
    } catch (e) {
      partage = null;
      chat.erreur = { texte: `Le PDF n'a pas pu être créé : ${String(e?.message ?? e)}` };
    }
  }
  async function ouvrirPdf() {
    try {
      await ouvrirPdfDiscussion(partage.chemin);
    } catch (e) {
      chat.erreur = { texte: String(e?.message ?? e) };
    }
  }
  $effect(() => {
    void chat.courante?.id;
    // Autre discussion : le bandeau « PDF enregistré » de la précédente disparaît.
    return () => { if (!partage?.enCours) partage = null; };
  });

  /** Message envoyé en cours de modification dans la discussion affichée. */
  const enEdition = (i) => !!chat.edition && chat.edition.discussionId === (chat.courante?.id ?? null) && chat.edition.index === i;
  async function modifierMessage(i) {
    commencerModification(i);
    await tick();
    const zone = fil?.querySelector(".edition textarea");
    zone?.focus();
    zone?.setSelectionRange(zone.value.length, zone.value.length);
  }
  function toucheEdition(e) {
    if (e.key === "Escape") {
      e.preventDefault();
      abandonnerModification();
    } else if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      enBas = true;
      validerModification();
    }
  }
  /** La zone de modification grandit avec le texte. */
  function agrandirEdition(node) {
    const ajuster = () => {
      node.style.height = "auto";
      node.style.height = `${Math.min(node.scrollHeight, 260)}px`;
    };
    $effect(() => {
      void chat.edition?.texte;
      ajuster();
    });
  }

  const peutRegenerer = (m, i) =>
    i === messages.length - 1 && !chat.envoi && m.historique_avant != null && !m.actions.some((a) => a.statut === "appliquee");
</script>

<svelte:window onclick={() => (menuMode = false)} />

<div class="assistant" use:pleineHauteur>
  <aside class="liste" aria-label="Discussions">
    <button class="nouvelle" onclick={nouvelleDiscussion} title="Nouvelle discussion">
      <Icone nom="nouvelle-discussion" />
      <span>Nouvelle discussion</span>
    </button>
    {#if chat.discussions.length > 4}
      <label class="recherche">
        <Icone nom="recherche" taille="1em" />
        <input type="search" bind:value={recherche} placeholder="Rechercher" aria-label="Chercher une discussion" />
      </label>
    {/if}

    <nav class="groupes">
      {#if !chat.discussions.length}
        <p class="vide-liste">Vos discussions s'enregistrent dans le fichier de comptes ouvert.</p>
      {:else if !groupes.length}
        <p class="vide-liste">Aucune discussion ne correspond.</p>
      {/if}
      {#each groupes as g (g.titre)}
        <h3>{g.titre}</h3>
        <ul>
          {#each g.discussions as d (d.id)}
            <li class:active={chat.courante?.id === d.id}>
              {#if renommage?.id === d.id}
                <form onsubmit={(e) => { e.preventDefault(); validerRenommage(); }}>
                  <input bind:value={renommage.titre} use:focus aria-label="Nouveau titre"
                    onkeydown={(e) => e.key === "Escape" && (renommage = null)} onblur={validerRenommage} />
                </form>
              {:else if suppression === d.id}
                <div class="confirmer" role="alert" transition:fade={{ duration: 120 }}>
                  <span>Supprimer « {d.titre} » ?</span>
                  <span class="boutons-confirmer">
                    <button class="mini danger" onclick={() => { suppression = null; supprimer(d.id); }}><Icone nom="corbeille" taille="1em" /> Supprimer</button>
                    <button class="mini" onclick={() => (suppression = null)}>Garder</button>
                  </span>
                </div>
              {:else}
                <button class="titre" onclick={() => ouvrirDiscussion(d.id)} title={d.titre}>
                  <span class="texte-titre" translate="no">{d.titre}</span>
                  {#if chat.envoi?.discussionId === d.id}
                    <span class="travail" title="Pointo prépare une réponse" aria-label="Réponse en cours"></span>
                  {:else if chat.nonLues.includes(d.id)}
                    <span class="point" title="Nouvelle réponse" aria-label="Nouvelle réponse"></span>
                  {/if}
                </button>
                <span class="outils-ligne">
                  <button class="bouton-icone" title="Renommer" aria-label="Renommer « {d.titre} »" onclick={() => (renommage = { id: d.id, titre: d.titre })}><Icone nom="crayon" taille="1em" /></button>
                  <button class="bouton-icone danger" title="Supprimer" aria-label="Supprimer « {d.titre} »" disabled={chat.envoi?.discussionId === d.id} onclick={() => (suppression = d.id)}><Icone nom="corbeille" taille="1em" /></button>
                </span>
              {/if}
            </li>
          {/each}
        </ul>
      {/each}
    </nav>
  </aside>

  <section class="discussion">
    <header>
      <h2 title={chat.courante?.titre}>{#key chat.courante?.titre}<span class="titre-fil" translate={chat.courante ? "no" : undefined} in:fade={{ duration: 260 }}>{chat.courante?.titre ?? "Nouvelle discussion"}</span>{/key}</h2>
      <div class="actions-entete">
      {#if peutPartager}
        <button class="pilule partager" onclick={partager} disabled={partage?.enCours}
          title="Partager la discussion en PDF, avec ses pièces jointes" aria-label="Partager la discussion en PDF">
          <Icone nom="exports" taille="1em" />
          <span class="libelle-partager">{partage?.enCours ? "Création du PDF…" : "Partager en PDF"}</span>
        </button>
      {/if}
      <div class="mode">
        <button class="pilule" aria-haspopup="menu" aria-expanded={menuMode}
          title="Ce que l'assistant peut modifier (aussi dans les Paramètres)"
          onclick={(e) => { e.stopPropagation(); menuMode = !menuMode; }}>
          <Icone nom={ICONES_MODE[modeCourant[0]]} taille="1em" />
          <span><span class="doux">Modifications :</span> {modeCourant[1]}</span>
          <Icone nom="chevron-bas" taille="0.9em" />
        </button>
        {#if menuMode}
          <div class="menu" role="menu" transition:fly={{ y: -6, duration: 140 }}>
            {#each MODES as [code, libelle, aide]}
              <button role="menuitemradio" aria-checked={chat.mode === code} class:choisi={chat.mode === code}
                onclick={() => { changerMode(code); menuMode = false; }}>
                <span class="icone-mode"><Icone nom={ICONES_MODE[code]} /></span>
                <span class="mode-texte"><strong>{libelle}</strong><small>{aide}</small></span>
                {#if chat.mode === code}<Icone nom="coche" />{/if}
              </button>
            {/each}
          </div>
        {/if}
      </div>
      </div>
    </header>
    {#if partage?.chemin}
      <div class="partage-fait" role="status" transition:fly={{ y: -6, duration: 160 }}>
        <Icone nom="coche" taille="1em" />
        <span class="texte-partage">PDF enregistré : <span class="nom-pdf" translate="no" title={partage.chemin}>{partage.nom}</span></span>
        <button class="mini" onclick={ouvrirPdf}>Ouvrir</button>
        <button class="bouton-icone" title="Fermer" aria-label="Fermer" onclick={() => (partage = null)}><Icone nom="fermer" taille="0.9em" /></button>
      </div>
    {/if}

    <div class="fil" bind:this={fil} onscroll={surDefilement}>
      <div class="colonne">
        {#if vide}
          <div class="accueil-chat" in:fade={{ duration: 200 }}>
            <img src="/logo.svg" alt="" class="logo-accueil" />
            <h3>Comment puis-je vous aider ?</h3>
            <p class="doux">Posez une question sur vos comptes, demandez une modification, ou joignez un PDF (facture, relevé…) ou la photo d'un ticket.</p>
            <div class="suggestions">
              {#each SUGGESTIONS as [icone, s]}
                <button onclick={() => { enBas = true; envoyer(s, null); }} disabled={!!chat.envoi}>
                  <Icone nom={icone} />
                  <span>{s}</span>
                </button>
              {/each}
            </div>
          </div>
        {/if}

        {#each messages as m, i (i)}
          <div class="tour">
            <div class="question" class:editant={enEdition(i)} in:fly={{ y: 8, duration: 180 }}>
              {#if m.ticket}<PieceDiscussion chemin={m.ticket.chemin || m.ticket.nom} nom={nomPiece(m.ticket.nom)} onvoir={(p) => (pieceVue = p)} />{/if}
              {#if m.ticket?.erreur}<p class="piece-non-lue" role="note"><Icone nom="fermer" taille="0.9em" /> <span>Pointo n'a pas pu lire cette image :</span> <span translate="no">{m.ticket.erreur}</span></p>{/if}
              {#if enEdition(i)}
                <form class="edition" onsubmit={(e) => { e.preventDefault(); enBas = true; validerModification(); }}>
                  <textarea bind:value={chat.edition.texte} use:agrandirEdition rows="1" onkeydown={toucheEdition} aria-label="Modifier le message"></textarea>
                  <p class="aide-edition">{i < messages.length - 1 ? "La réponse et la suite de la discussion seront remplacées." : "La réponse sera remplacée."}</p>
                  <div class="boutons-edition">
                    <button type="button" class="mini" onclick={abandonnerModification}>Annuler</button>
                    <button type="submit" class="mini primaire" disabled={!chat.edition.texte.trim() && !m.ticket}><Icone nom="envoyer" taille="1em" /> Envoyer</button>
                  </div>
                </form>
              {:else}
                <div class="bulle">{m.question}</div>
                {@const modif = etatModification(messages, i)}
                {#if modif !== "impossible" && !chat.envoi}
                  <div class="barre-question">
                    <button class="bouton-icone" disabled={modif === "bloque"}
                      title={modif === "bloque" ? "Annulez d'abord les modifications faites par l'IA dans la suite de la discussion pour changer ce message" : "Modifier le message"}
                      aria-label="Modifier le message" onclick={() => modifierMessage(i)}>
                      <Icone nom="crayon" taille="1em" />
                    </button>
                  </div>
                {/if}
              {/if}
            </div>
            <div class="reponse" in:fade={{ duration: 220 }}>
              <span class="avatar" aria-hidden="true"><img src="/logo.svg" alt="" /></span>
              <div class="contenu">
                <div class="md" translate="no">{@html markdown(sansBalisageOutils(m.reponse))}</div>

                {#each m.actions as a (a.numero)}
                  {@const carte = a.preparee.carte}
                  {#if carte}
                    <!-- Ajout, virement ou échéance : chaque information dans sa case, le montant en
                         grand (rouge pour une dépense, vert pour une entrée d'argent). -->
                    <div class="carte-ia {a.statut} sens-{sensCarte(carte)}">
                      <div class="haut-carte">
                        <span class="statut"><Icone nom={ICONES_STATUT[a.statut] ?? "outil"} taille="1em" /> {STATUTS[a.statut] ?? a.statut} · {genreCarte(carte)}</span>
                        <small class="doux">n°{a.numero}</small>
                      </div>
                      <div class="vedette">
                        <span class="pastille" aria-hidden="true">{symboleCarte(carte)}</span>
                        <div class="qui">
                          <strong translate="no">{carte.titre || carte.compte}</strong>
                          <span>{sousTitreCarte(carte)}</span>
                        </div>
                        <span class="somme" translate="no">{montantCarte(carte)}</span>
                      </div>
                      {#if carte.destination}
                        <div class="trajet">
                          <span class="cpt"><small>Depuis</small><span translate="no">{carte.compte}</span></span>
                          <span class="fleche" aria-hidden="true">→</span>
                          <span class="cpt"><small>Vers</small><span translate="no">{carte.destination}</span></span>
                        </div>
                      {/if}
                      {#if champsCarte(carte).length}
                        <dl class="champs">
                          {#each champsCarte(carte) as [libelle, valeur, donnee]}
                            <div><dt>{libelle}</dt><dd translate={donnee ? "no" : undefined}>{valeur}</dd></div>
                          {/each}
                        </dl>
                      {/if}
                      {#if carte.parts?.length}
                        <div class="parts">
                          {#each carte.parts as p}<div><span translate="no">{p.categorie}</span><b translate="no">{p.montant.replace(/^-/, "−")}</b></div>{/each}
                        </div>
                      {/if}
                      {#if carte.prochaines?.length}
                        <div class="prochaines">
                          <span class="etiquette-prochaines">Prochaines dates</span>
                          {#each carte.prochaines as d}<span class="puce">{dateFr(d)}</span>{/each}
                        </div>
                      {/if}
                      {#if a.detail && a.statut !== "proposee"}<p class="detail">{a.detail}</p>{/if}
                      {#if a.statut === "proposee" || (a.statut === "appliquee" && (a.appliquee || a.operation)) || carte.piece}
                        <div class="pied-carte">
                          {#if a.statut === "proposee"}
                            <button class="primaire" onclick={() => decider(a.numero, true)} disabled={chat.actionEnCours !== null}><Icone nom="coche" taille="1em" /> {boutonAppliquer(carte)}</button>
                            <button onclick={() => decider(a.numero, false)} disabled={chat.actionEnCours !== null}><Icone nom="fermer" taille="1em" /> Refuser</button>
                          {:else if a.statut === "appliquee"}
                            {#if a.appliquee}
                              <button onclick={() => annulerAction(a.numero)} disabled={chat.actionEnCours !== null}><Icone nom="annuler" taille="1em" /> Annuler</button>
                            {/if}
                            {#if a.operation}
                              <button class="lien" onclick={() => onoperation(a.operation)}><Icone nom="oeil" taille="1em" /> Voir dans le registre</button>
                            {:else if carte.genre === "echeance"}
                              <button class="lien" onclick={() => onaller("echeances")}><Icone nom="echeancier" taille="1em" /> Voir l'échéancier</button>
                            {/if}
                          {/if}
                          {#if carte.piece}<span class="piece-jointe"><Icone nom="trombone" taille="1em" /> {carte.piece === "pdf" ? "PDF joint" : "Ticket joint"}</span>{/if}
                        </div>
                      {/if}
                    </div>
                  {:else}
                  <div class="action {a.statut}">
                    <div class="entete-action">
                      <span class="statut"><Icone nom={ICONES_STATUT[a.statut] ?? "outil"} taille="1em" /> {STATUTS[a.statut] ?? a.statut}</span>
                      <small class="doux">Modification n°{a.numero}</small>
                    </div>
                    <p class="resume">{a.preparee.resume}</p>
                    {#if a.detail && a.statut !== "proposee"}<p class="detail">{a.detail}</p>{/if}
                    {#if a.statut === "proposee" || (a.statut === "appliquee" && (a.appliquee || a.operation))}
                      <div class="boutons">
                        {#if a.statut === "proposee"}
                          <button class="primaire" onclick={() => decider(a.numero, true)} disabled={chat.actionEnCours !== null}><Icone nom="coche" taille="1em" /> Appliquer</button>
                          <button onclick={() => decider(a.numero, false)} disabled={chat.actionEnCours !== null}><Icone nom="fermer" taille="1em" /> Refuser</button>
                        {:else}
                          {#if a.appliquee}
                            <button onclick={() => annulerAction(a.numero)} disabled={chat.actionEnCours !== null}><Icone nom="annuler" taille="1em" /> Annuler cette modification</button>
                          {/if}
                          {#if a.operation}
                            <button class="lien" onclick={() => onoperation(a.operation)}><Icone nom="oeil" taille="1em" /> Voir dans le registre</button>
                          {/if}
                        {/if}
                      </div>
                    {/if}
                  </div>
                  {/if}
                {/each}

                {#if m.choix?.length && i === messages.length - 1 && !ici}
                  <!-- Réponses toutes prêtes à la question de l'IA : un clic l'envoie. On peut
                       toujours écrire autre chose dans la zone de saisie. -->
                  <div class="choix" role="group" aria-label="Réponses proposées">
                    {#each m.choix as c}
                      <button onclick={() => { enBas = true; envoyer(c, null); }} disabled={!!chat.envoi}><span translate="no">{c}</span></button>
                    {/each}
                  </div>
                  <p class="choix-libre">Ou répondez librement ci-dessous.</p>
                {/if}

                {#if m.brouillon_ajoute}
                  <p class="note"><Icone nom="import" taille="1em" /> Une opération attend votre validation : bouton « À valider » en haut de la fenêtre.</p>
                {/if}

                {#if m.operations.length}
                  <details class="ops">
                    <summary>{m.operations.length} opération{m.operations.length > 1 ? "s" : ""} consultée{m.operations.length > 1 ? "s" : ""}</summary>
                    <ul>
                      {#each m.operations as o (o.id)}
                        <li><button class="ligne-op" onclick={() => onoperation(o)} title="Ouvrir dans le registre de {o.compte}">
                          <span>{dateFr(o.date)}</span><span class="tiers">{o.tiers || o.memo || "—"}</span><span class="montant" class:negatif={o.montant.startsWith("-")}>{o.montant}</span>
                        </button></li>
                      {/each}
                    </ul>
                  </details>
                {/if}

                <div class="barre-message">
                  <button class="bouton-icone" title={copie === i ? "Copié" : "Copier la réponse"} aria-label="Copier la réponse" onclick={() => copier(i, sansBalisageOutils(m.reponse))}>
                    <Icone nom={copie === i ? "coche" : "copier"} taille="1.05em" />
                  </button>
                  {#if peutRegenerer(m, i)}
                    <button class="bouton-icone" title="Régénérer la réponse" aria-label="Régénérer la réponse" onclick={() => { enBas = true; regenerer(); }}>
                      <Icone nom="regenerer" taille="1.05em" />
                    </button>
                  {/if}
                  {#if m.outils.length}
                    <span class="outils" title="Calculs faits par Pointo sur votre fichier">
                      <Icone nom="outil" taille="0.95em" /> {[...new Set(m.outils)].map((o) => NOMS_OUTILS[o] ?? o).join(" · ")}
                    </span>
                  {/if}
                  {#if m.usage}
                    <span class="outils" title={detailUsage(m.usage)}>{texteUsage(m.usage)}</span>
                  {/if}
                </div>
              </div>
            </div>
          </div>
        {/each}
        {#if total && !ici}
          <p class="usage-total" title={detailUsage(total)}>Cette discussion : {texteUsage(total)}</p>
        {/if}

        {#if ici}
          <div class="tour">
            {#if !chat.envoi.regeneration}
              <div class="question" in:fly={{ y: 8, duration: 180 }}>
                {#if chat.envoi.ticket}<PieceDiscussion chemin={chat.envoi.ticket} nom={nomTicket(chat.envoi.ticket)} onvoir={(p) => (pieceVue = p)} />
                {:else if chat.envoi.piece}<PieceDiscussion chemin={chat.envoi.piece.chemin} nom={nomPiece(chat.envoi.piece.nom)} onvoir={(p) => (pieceVue = p)} />{/if}
                <div class="bulle">{chat.envoi.question}</div>
              </div>
            {/if}
            <div class="reponse attente" role="status" in:fade={{ duration: 150 }}>
              <span class="avatar pulse" aria-hidden="true"><img src="/logo.svg" alt="" /></span>
              <div class="contenu">
                <span class="points" aria-hidden="true"><i></i><i></i><i></i></span>
                <span class="doux">{messageAttente(secondes, chat.envoi.ticket)}…{#if secondes >= 5} <small>({secondes} s)</small>{/if}</span>
              </div>
            </div>
          </div>
        {/if}

        {#if chat.courante?.bascule && !chat.envoi}
          <p class="bascule-ia" role="status">ⓘ {chat.courante.bascule}</p>
        {/if}

        {#if erreurIci}
          <div class="erreur-chat" role="alert">
            <p>{chat.erreur.texte}</p>
            <div class="boutons">
              {#if chat.erreur.question}<button class="mini" onclick={() => { enBas = true; reessayer(); }}><Icone nom="regenerer" taille="1em" /> Réessayer</button>{/if}
              {#if /désactivée|clé|LM Studio|Ollama|Paramètres/.test(chat.erreur.texte)}<button class="mini" onclick={() => ouvrirParametresIa()}>Ouvrir les Paramètres</button>{/if}
              <button class="mini" onclick={() => (chat.erreur = null)}>Fermer</button>
            </div>
          </div>
        {/if}
      </div>
    </div>

    {#if survol}
      <div class="depot" transition:fade={{ duration: 120 }} aria-hidden="true">
        <div class="depot-cadre">
          <Icone nom="document" taille="2em" />
          <strong>Déposez le PDF ou la photo ici</strong>
          <span class="doux">Pointo lit le document et l'IA peut l'analyser.</span>
        </div>
      </div>
    {/if}

    <div class="pied">
      <!-- Accroché au-dessus de la zone de saisie, quelle que soit sa hauteur : jamais par-dessus. -->
      {#if !enBas && !vide}
        <button class="vers-le-bas" title="Aller en bas" aria-label="Aller en bas" transition:fade={{ duration: 120 }} onclick={() => { enBas = true; defiler(); }}>
          <Icone nom="fleche-bas" />
        </button>
      {/if}
      {#if refus}<p class="refus-depot" role="status" transition:fade={{ duration: 120 }}>{refus}</p>{/if}
      <form class="saisie" class:active={!!chat.brouillon.trim() || !!chat.ticket} onsubmit={(ev) => { ev.preventDefault(); envoyerSaisie(); }}>
        {#if chat.ticket}
          <div class="joint" transition:fly={{ y: 6, duration: 140 }}>
            <PieceDiscussion compacte chemin={chat.ticket} nom={nomTicket(chat.ticket)} onvoir={(p) => (pieceVue = p)} />
            {#if chat.suivants.length}<span class="doux suivants" title="Photos et PDF du téléphone joints aux messages suivants">+{chat.suivants.length} ensuite</span>{/if}
            <button type="button" class="bouton-icone" aria-label={estPdfJoint ? "Retirer le PDF" : "Retirer le ticket"} title={estPdfJoint ? "Retirer le PDF" : "Retirer le ticket"} onclick={retirerTicket}><Icone nom="fermer" taille="0.9em" /></button>
          </div>
        {/if}
        <textarea
          bind:this={saisie}
          bind:value={chat.brouillon}
          use:agrandir
          rows="1"
          onkeydown={touche}
          placeholder={estPdfJoint ? "Que voulez-vous savoir sur ce document ?" : chat.ticket ? "Précisez si besoin (compte, catégorie…)" : chat.courante ? "Écrivez votre message…" : "Posez votre question à Pointo…"}
          aria-label="Votre message"
        ></textarea>
        <div class="outils-saisie">
          <button type="button" class="bouton-icone" onclick={joindreTicket} title="Joindre la photo d'un ticket ou un PDF (facture, relevé…)" aria-label="Joindre la photo d'un ticket ou un PDF">
            <Icone nom="trombone" taille="1.15em" />
          </button>
          <button type="button" class="bouton-icone telephone" class:actif={telephoneActif} onclick={() => (fenetreTelephone = true)}
            title={telephoneActif ? "Réception depuis le téléphone en cours : les photos et PDF se joignent au message" : "Envoyer une photo ou un PDF depuis le téléphone (QR code)"}
            aria-label="Envoyer une photo ou un PDF depuis le téléphone">
            <Icone nom="telephone" taille="1.15em" />
          </button>
          <span class="espace"></span>
          {#if ici}
            <button type="button" class="rond stop" onclick={arreter} title="Arrêter la réponse" aria-label="Arrêter la réponse">
              <Icone nom="stop" plein taille="0.95em" />
            </button>
          {:else}
            <button type="submit" class="rond" disabled={!!chat.envoi || (!chat.brouillon.trim() && !chat.ticket)}
              title={chat.envoi ? "Pointo répond dans une autre discussion" : "Envoyer (Entrée)"} aria-label="Envoyer">
              <Icone nom="envoyer" taille="1.05em" />
            </button>
          {/if}
        </div>
      </form>
      <p class="aide">Entrée pour envoyer, Maj+Entrée pour aller à la ligne. Glissez ici un PDF ou une photo pour le joindre. Vous pouvez changer d'onglet pendant que Pointo répond.</p>
    </div>
  </section>
</div>

{#if pieceVue?.pdf}
  <VisionneusePdf charger={() => contenuPdf(pieceVue.chemin)} titre={pieceVue.nom} onfermer={() => (pieceVue = null)} />
{:else if pieceVue}
  <Visionneuse charger={() => imageTicket(pieceVue.chemin)} titre={pieceVue.nom} onfermer={() => (pieceVue = null)} />
{/if}

{#if fenetreTelephone}
  <EnvoiTelephone preneur={photoDuTelephone} onferme={() => { fenetreTelephone = false; saisie?.focus(); }} />
{/if}

<style>
  .doux { color: var(--texte-doux); }
  .assistant {
    --fond-liste: color-mix(in srgb, var(--brume) 55%, var(--papier));
    --bulle: color-mix(in srgb, var(--encre) 10%, var(--surface));
    display: grid; grid-template-columns: 16.5rem minmax(0, 1fr);
    height: calc(100vh - 8rem); min-height: 420px;
    background: var(--surface); border: 1px solid var(--bordure); border-radius: 14px;
    box-shadow: var(--ombre); overflow: hidden;
  }

  /* --- Liste des discussions ------------------------------------------------------------- */
  .liste { display: flex; flex-direction: column; gap: 0.5rem; padding: 0.75rem 0.6rem; background: var(--fond-liste); border-right: 1px solid var(--bordure); min-height: 0; }
  .nouvelle {
    display: flex; align-items: center; gap: 0.55rem; width: 100%; padding: 0.55rem 0.75rem;
    border-radius: 10px; font-weight: 600; justify-content: flex-start;
  }
  .recherche { display: flex; align-items: center; gap: 0.4rem; padding: 0 0.55rem; border: 1px solid var(--bordure); border-radius: 9px; background: var(--surface); color: var(--texte-doux); }
  .recherche:focus-within { border-color: var(--encre); box-shadow: 0 0 0 3px color-mix(in srgb, var(--encre) 22%, transparent); }
  .recherche input { border: 0; box-shadow: none; background: transparent; flex: 1; min-width: 0; padding: 0.4rem 0; }
  .groupes { flex: 1; overflow-y: auto; overscroll-behavior: contain; scrollbar-width: thin; margin: 0 -0.3rem; padding: 0 0.3rem; }
  .groupes h3 { font-size: 0.72rem; font-weight: 600; letter-spacing: 0.04em; text-transform: uppercase; color: var(--texte-doux); margin: 0.9rem 0.5rem 0.25rem; }
  .groupes h3:first-child { margin-top: 0.3rem; }
  .groupes ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 1px; }
  .groupes li { position: relative; display: flex; align-items: center; border-radius: 9px; transition: background var(--vitesse); }
  .groupes li:hover { background: color-mix(in srgb, var(--encre) 7%, transparent); }
  .groupes li.active { background: color-mix(in srgb, var(--encre) 13%, transparent); }
  .groupes li.active .texte-titre { font-weight: 600; }
  .groupes li form { flex: 1; padding: 0.15rem; }
  .groupes li form input { width: 100%; box-sizing: border-box; }
  .titre {
    flex: 1; min-width: 0; display: flex; align-items: center; gap: 0.4rem; padding: 0.45rem 0.6rem;
    background: none; border: 0; box-shadow: none; transform: none; color: inherit; text-align: left; cursor: pointer; border-radius: 9px;
  }
  .titre:hover { transform: none; box-shadow: none; color: inherit; }
  .texte-titre { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .outils-ligne {
    position: absolute; right: 0; top: 0; bottom: 0; display: flex; align-items: center; gap: 1px; padding: 0 0.25rem 0 1.5rem;
    border-radius: 0 9px 9px 0; background: linear-gradient(90deg, transparent, var(--fond-ligne, var(--fond-liste)) 1.4rem);
    opacity: 0; pointer-events: none; transition: opacity var(--vitesse);
  }
  .groupes li:hover .outils-ligne, .groupes li:focus-within .outils-ligne { opacity: 1; pointer-events: auto; }
  .groupes li:hover { --fond-ligne: color-mix(in srgb, var(--encre) 7%, var(--fond-liste)); }
  .groupes li.active { --fond-ligne: color-mix(in srgb, var(--encre) 13%, var(--fond-liste)); }
  .confirmer { flex: 1; display: flex; flex-direction: column; gap: 0.35rem; padding: 0.45rem 0.55rem; font-size: 0.88em; background: color-mix(in srgb, var(--crayon) 8%, var(--surface)); border: 1px solid color-mix(in srgb, var(--crayon) 35%, var(--bordure)); border-radius: 9px; }
  .boutons-confirmer { display: flex; gap: 0.35rem; }
  .boutons-confirmer :global(svg) { vertical-align: -0.12em; }
  .vide-liste { color: var(--texte-doux); font-size: 0.88em; padding: 0.5rem; margin: 0; }
  .point { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--encre-texte); flex: none; }
  .travail { width: 0.75rem; height: 0.75rem; border-radius: 50%; border: 2px solid color-mix(in srgb, var(--encre-texte) 25%, transparent); border-top-color: var(--encre-texte); animation: tourner 0.9s linear infinite; flex: none; }

  /* Bouton rond « icône seule » (copier, renommer, joindre…). */
  .bouton-icone {
    display: inline-grid; place-items: center; width: 1.9rem; height: 1.9rem; padding: 0;
    background: none; border: 0; box-shadow: none; border-radius: 8px; color: var(--texte-doux); cursor: pointer;
  }
  .bouton-icone:not(:disabled):hover { background: color-mix(in srgb, var(--texte) 9%, transparent); color: var(--texte); transform: none; box-shadow: none; }
  .bouton-icone.danger:not(:disabled):hover { color: var(--crayon); background: color-mix(in srgb, var(--crayon) 10%, transparent); }

  /* --- Discussion ------------------------------------------------------------------------ */
  .discussion { position: relative; display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  header { display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; padding: 0.6rem 1rem; border-bottom: 1px solid var(--bordure); }
  header h2 { margin: 0; font-size: 1.05rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .mode { position: relative; flex: none; }
  .actions-entete { display: flex; align-items: center; gap: 0.5rem; flex: none; }
  .partager:disabled { cursor: progress; }
  .partage-fait {
    display: flex; align-items: center; gap: 0.5rem; padding: 0.4rem 1rem; font-size: 0.88em;
    border-bottom: 1px solid var(--bordure); background: color-mix(in srgb, var(--encre) 7%, var(--surface)); color: var(--texte);
  }
  .partage-fait > :global(svg) { color: var(--encre-texte); flex: none; }
  .texte-partage { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nom-pdf { font-weight: 600; }
  .piece-non-lue {
    display: flex; align-items: baseline; gap: 0.3rem; flex-wrap: wrap; justify-content: flex-end; margin: 0; max-width: 100%;
    font-size: 0.82em; color: var(--crayon, #c43c3c); text-align: right;
  }
  .pilule { display: inline-flex; align-items: center; gap: 0.4rem; border-radius: 999px; padding: 0.3rem 0.75rem; font-size: 0.88em; }
  .menu {
    position: absolute; right: 0; top: calc(100% + 0.4rem); z-index: 20; width: 22rem; max-width: 80vw;
    display: flex; flex-direction: column; gap: 2px; padding: 0.35rem;
    background: var(--surface); border: 1px solid var(--bordure); border-radius: 12px; box-shadow: 0 12px 32px rgba(0, 0, 0, 0.18);
  }
  .menu button { display: flex; align-items: flex-start; gap: 0.6rem; padding: 0.55rem 0.6rem; text-align: left; background: none; border: 0; box-shadow: none; border-radius: 8px; color: var(--texte); }
  .menu button:hover { background: var(--brume); transform: none; box-shadow: none; color: var(--texte); }
  .menu button.choisi { background: color-mix(in srgb, var(--encre) 9%, transparent); }
  .menu button > :global(svg:last-child) { color: var(--encre-texte); margin-top: 0.15rem; }
  .icone-mode { display: inline-grid; place-items: center; width: 1.9rem; height: 1.9rem; border-radius: 8px; background: var(--brume); flex: none; }
  .mode-texte { flex: 1; display: flex; flex-direction: column; gap: 0.1rem; }
  .mode-texte small { color: var(--texte-doux); line-height: 1.35; }

  .fil { flex: 1; overflow-y: auto; overscroll-behavior: contain; scroll-behavior: smooth; scrollbar-width: thin; min-height: 0; }
  .colonne { max-width: 48rem; margin: 0 auto; padding: 1.25rem 1.25rem 0.5rem; display: flex; flex-direction: column; gap: 1.1rem; }
  .tour { display: flex; flex-direction: column; gap: 0.9rem; }

  .question { align-self: flex-end; max-width: min(85%, 36rem); display: flex; flex-direction: column; align-items: flex-end; gap: 0.3rem; }
  .barre-question { display: flex; justify-content: flex-end; opacity: 0; transition: opacity 0.15s; }
  .question:hover .barre-question, .question:focus-within .barre-question { opacity: 1; }
  @media (hover: none) { .barre-question { opacity: 1; } }
  .barre-question .bouton-icone { width: 1.75rem; height: 1.75rem; }
  .question.editant { width: min(100%, 36rem); max-width: none; }
  .edition { align-self: stretch; display: flex; flex-direction: column; gap: 0.45rem; background: var(--bulle); border: 1px solid color-mix(in srgb, var(--encre) 35%, var(--bordure)); border-radius: 16px; padding: 0.6rem 0.7rem 0.55rem; box-shadow: 0 0 0 3px color-mix(in srgb, var(--encre) 12%, transparent); }
  .edition textarea, .edition textarea:focus, .edition textarea:focus-visible { box-shadow: none; border: none; outline: none; }
  .edition textarea { width: 100%; box-sizing: border-box; resize: none; border: none; outline: none; background: transparent; color: var(--texte); font: inherit; line-height: 1.5; padding: 0.15rem 0.25rem; min-height: 2.2rem; }
  .aide-edition { margin: 0; padding: 0 0.25rem; font-size: 0.8em; color: var(--texte-doux); user-select: none; }
  .boutons-edition { display: flex; justify-content: flex-end; gap: 0.4rem; }
  .question .bulle { background: var(--bulle); color: var(--texte); padding: 0.6rem 0.95rem; border-radius: 18px 18px 4px 18px; white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.5; }

  .reponse { display: flex; gap: 0.75rem; align-items: flex-start; }
  .avatar { flex: none; width: 1.9rem; height: 1.9rem; border-radius: 50%; display: grid; place-items: center; background: var(--surface); border: 1px solid var(--bordure); box-shadow: var(--ombre); }
  .avatar img { width: 1.15rem; height: 1.15rem; }
  .avatar.pulse { animation: pulsation 1.6s ease-in-out infinite; }
  .contenu { flex: 1; min-width: 0; padding-top: 0.2rem; }
  .attente .contenu { display: flex; align-items: center; gap: 0.6rem; padding-top: 0.35rem; }
  .points { display: inline-flex; gap: 0.25rem; }
  .points i { width: 0.42rem; height: 0.42rem; border-radius: 50%; background: var(--texte-doux); animation: rebond 1.2s ease-in-out infinite; }
  .points i:nth-child(2) { animation-delay: 0.15s; }
  .points i:nth-child(3) { animation-delay: 0.3s; }

  /* Rendu Markdown */
  .md { line-height: 1.6; overflow-wrap: anywhere; }
  .md :global(p) { margin: 0 0 0.7rem; }
  .md :global(p:last-child), .md :global(ul:last-child), .md :global(ol:last-child) { margin-bottom: 0; }
  .md :global(ul), .md :global(ol) { margin: 0 0 0.7rem; padding-left: 1.4rem; }
  .md :global(li) { margin: 0.2rem 0; }
  .md :global(li::marker) { color: var(--texte-doux); }
  .md :global(h3), .md :global(h4), .md :global(h5), .md :global(h6) { font-family: "Archivo Variable", "Archivo", sans-serif; margin: 1rem 0 0.45rem; font-size: 1.02rem; }
  .md :global(strong) { font-weight: 650; }
  .md :global(code) { font-size: 0.9em; padding: 0.1em 0.35em; }
  .md :global(pre) { background: var(--brume); border: 1px solid var(--bordure); border-radius: 10px; padding: 0.7rem 0.9rem; overflow-x: auto; margin: 0 0 0.7rem; }
  .md :global(pre code) { background: none; padding: 0; }
  .md :global(blockquote) { margin: 0 0 0.7rem; padding: 0.1rem 0 0.1rem 0.9rem; border-left: 3px solid var(--bordure); color: var(--texte-doux); }
  .md :global(hr) { border: 0; border-top: 1px solid var(--bordure); margin: 1rem 0; }
  .md :global(.md-tableau) { overflow-x: auto; margin: 0 0 0.7rem; }
  .md :global(table) { width: auto; min-width: 60%; box-shadow: none; border: 1px solid var(--bordure); font-variant-numeric: tabular-nums; }
  .md :global(th), .md :global(td) { padding: 0.35rem 0.75rem; }

  /* Cartes des modifications proposées ou faites par l'IA */
  .action { border: 1px solid var(--bordure); border-radius: 12px; padding: 0.65rem 0.85rem; margin: 0.75rem 0 0; background: var(--papier); box-shadow: inset 4px 0 0 var(--encre-texte); }
  .action.proposee { background: color-mix(in srgb, var(--encre) 5%, var(--surface)); border-color: color-mix(in srgb, var(--encre) 30%, var(--bordure)); }
  .action.appliquee { box-shadow: inset 4px 0 0 var(--succes); }
  .action.refusee, .action.annulee { box-shadow: inset 4px 0 0 var(--bordure); opacity: 0.85; }
  .action.echec { box-shadow: inset 4px 0 0 var(--crayon); }
  .entete-action { display: flex; justify-content: space-between; align-items: center; gap: 0.5rem; }
  .statut { display: inline-flex; align-items: center; gap: 0.35rem; font-weight: 650; font-size: 0.85em; color: var(--encre-texte); }
  .action.appliquee .statut { color: var(--succes); }
  .action.echec .statut { color: var(--crayon); }
  .action.refusee .statut, .action.annulee .statut { color: var(--texte-doux); }
  .resume { white-space: pre-wrap; margin: 0.35rem 0; line-height: 1.5; }
  .detail { margin: 0 0 0.35rem; color: var(--texte-doux); font-size: 0.9em; }
  .boutons { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; margin-top: 0.5rem; }
  .boutons button { display: inline-flex; align-items: center; gap: 0.35rem; }


  /* Carte d'un ajout, d'un virement ou d'une échéance proposés par l'IA */
  .carte-ia { --sens: var(--crayon); margin: 0.75rem 0 0; border: 1px solid var(--bordure); border-radius: 14px; background: var(--surface); overflow: hidden; box-shadow: var(--ombre); max-width: 40rem; }
  .carte-ia.sens-positif { --sens: var(--succes); }
  .carte-ia.sens-neutre { --sens: var(--encre-texte); }
  .carte-ia.refusee, .carte-ia.annulee { opacity: 0.7; }
  .haut-carte { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; padding: 0.4rem 0.85rem; background: color-mix(in srgb, var(--encre) 7%, var(--surface)); border-bottom: 1px solid var(--bordure); }
  .carte-ia.appliquee .haut-carte { background: color-mix(in srgb, var(--succes) 9%, var(--surface)); }
  .carte-ia.appliquee .statut { color: var(--succes); }
  .carte-ia.echec .statut { color: var(--crayon); }
  .carte-ia.refusee .statut, .carte-ia.annulee .statut { color: var(--texte-doux); }
  .vedette { display: flex; align-items: center; gap: 0.75rem; padding: 0.75rem 0.9rem 0.5rem; }
  .pastille { width: 2.4rem; height: 2.4rem; flex: none; display: grid; place-items: center; border-radius: 12px; font-size: 1.2rem; font-weight: 800; color: var(--sens); background: color-mix(in srgb, var(--sens) 13%, transparent); }
  .qui { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .qui strong { font-size: 1.05rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .qui span { font-size: 0.82rem; color: var(--texte-doux); }
  .somme { font-family: "Archivo Variable", "Archivo", sans-serif; font-weight: 800; font-size: 1.35rem; color: var(--sens); font-variant-numeric: tabular-nums; white-space: nowrap; }
  .trajet { display: flex; align-items: center; gap: 0.6rem; flex-wrap: wrap; padding: 0 0.9rem 0.65rem; }
  .cpt { display: flex; flex-direction: column; padding: 0.3rem 0.7rem; border: 1px solid var(--bordure); border-radius: 10px; background: var(--papier); font-weight: 600; }
  .cpt small { font-weight: 400; font-size: 0.75rem; color: var(--texte-doux); }
  .fleche { color: var(--encre-texte); font-size: 1.2rem; }
  .champs { display: grid; grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr)); gap: 0 0.9rem; margin: 0; padding: 0 0.9rem 0.6rem; }
  .champs div { padding: 0.3rem 0; border-top: 1px dashed color-mix(in srgb, var(--bordure) 80%, transparent); min-width: 0; }
  .champs dt { font-size: 0.7rem; letter-spacing: 0.05em; text-transform: uppercase; color: var(--texte-doux); }
  .champs dd { margin: 0; font-weight: 550; overflow-wrap: anywhere; }
  .parts { margin: 0 0.9rem 0.6rem; border: 1px solid var(--bordure); border-radius: 10px; font-size: 0.9rem; }
  .parts div { display: flex; justify-content: space-between; gap: 0.6rem; padding: 0.3rem 0.6rem; border-top: 1px solid var(--bordure); }
  .parts div:first-child { border-top: 0; }
  .parts b { color: var(--sens); font-weight: 600; white-space: nowrap; }
  .prochaines { display: flex; flex-wrap: wrap; align-items: center; gap: 0.35rem; padding: 0 0.9rem 0.65rem; }
  .etiquette-prochaines { font-size: 0.7rem; letter-spacing: 0.05em; text-transform: uppercase; color: var(--texte-doux); margin-right: 0.2rem; }
  .puce { font-size: 0.8rem; padding: 0.1rem 0.5rem; border-radius: 999px; background: var(--brume); color: var(--texte-doux); font-variant-numeric: tabular-nums; }
  .carte-ia .detail { padding: 0 0.9rem; }
  .pied-carte { display: flex; flex-wrap: wrap; gap: 0.45rem; align-items: center; padding: 0.5rem 0.9rem; border-top: 1px solid var(--bordure); background: color-mix(in srgb, var(--brume) 50%, var(--surface)); }
  .pied-carte button { display: inline-flex; align-items: center; gap: 0.35rem; }
  .piece-jointe { margin-left: auto; display: inline-flex; align-items: center; gap: 0.3rem; font-size: 0.8rem; padding: 0.1rem 0.55rem; border-radius: 999px; background: var(--brume); color: var(--texte-doux); }

  /* Réponses toutes prêtes */
  .choix { display: flex; flex-wrap: wrap; gap: 0.45rem; margin: 0.7rem 0 0.2rem; }
  .choix button { border-radius: 999px; padding: 0.35rem 0.9rem; border: 1px solid color-mix(in srgb, var(--encre) 35%, var(--bordure)); color: var(--encre-texte); background: color-mix(in srgb, var(--encre) 5%, var(--surface)); box-shadow: none; }
  .choix button:hover:not(:disabled) { background: var(--encre); color: var(--sur-encre); transform: none; }
  .choix-libre { margin: 0.2rem 0 0; font-size: 0.8rem; color: var(--texte-doux); }

  .note { display: flex; align-items: center; gap: 0.4rem; margin: 0.7rem 0 0; font-size: 0.9em; color: var(--texte-doux); }
  .ops { margin-top: 0.7rem; border: 1px solid var(--bordure); border-radius: 10px; padding: 0.15rem 0.6rem; }
  .ops summary { cursor: pointer; padding: 0.35rem 0; font-size: 0.9em; color: var(--texte-doux); }
  .ops ul { list-style: none; padding: 0; margin: 0 0 0.4rem; }
  .ligne-op { display: grid; grid-template-columns: 6.5rem 1fr auto; gap: 0.6rem; width: 100%; text-align: left; background: none; border: 0; box-shadow: none; border-radius: 6px; padding: 0.3rem 0.4rem; color: inherit; }
  .ligne-op:hover { background: var(--brume); transform: none; box-shadow: none; color: inherit; }
  .ligne-op .tiers { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .barre-message { display: flex; align-items: center; gap: 0.15rem; margin-top: 0.45rem; margin-left: -0.4rem; opacity: 0.7; transition: opacity var(--vitesse); }
  .reponse:hover .barre-message, .barre-message:focus-within { opacity: 1; }
  .usage-total { margin: 0; text-align: right; font-size: 0.8em; color: var(--texte-doux); }
  .outils { display: inline-flex; align-items: center; gap: 0.3rem; margin-left: 0.4rem; font-size: 0.8em; color: var(--texte-doux); }

  .bascule-ia { margin: 0.2rem 0; font-size: 0.85rem; color: var(--texte-doux); border-left: 3px solid var(--encre); padding-left: 0.5rem; }
  .erreur-chat { border: 1px solid color-mix(in srgb, var(--crayon) 40%, var(--bordure)); background: color-mix(in srgb, var(--crayon) 7%, var(--surface)); border-radius: 12px; padding: 0.6rem 0.85rem; }
  .erreur-chat p { margin: 0; color: var(--crayon); }
  .erreur-chat .boutons { margin-top: 0.4rem; }

  /* État vide */
  .accueil-chat { text-align: center; padding: clamp(1rem, 8vh, 4rem) 0 1rem; display: flex; flex-direction: column; align-items: center; }
  .logo-accueil { width: 3.2rem; height: 3.2rem; padding: 0.6rem; border-radius: 18px; background: var(--surface); border: 1px solid var(--bordure); box-shadow: var(--ombre); }
  .accueil-chat h3 { font-family: "Archivo Variable", "Archivo", sans-serif; font-size: 1.6rem; margin: 1rem 0 0.35rem; }
  .accueil-chat > p { margin: 0 0 1.5rem; max-width: 32rem; }
  .suggestions { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.6rem; width: 100%; }
  .suggestions button { display: flex; align-items: flex-start; gap: 0.6rem; text-align: left; padding: 0.75rem 0.9rem; border-radius: 12px; line-height: 1.4; background: var(--surface); }
  .suggestions button :global(svg) { color: var(--encre-texte); margin-top: 0.1rem; }

  .vers-le-bas {
    position: absolute; left: 50%; bottom: calc(100% + 0.5rem); transform: translateX(-50%); z-index: 5;
    width: 2.2rem; height: 2.2rem; padding: 0; border-radius: 50%; display: grid; place-items: center;
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.15);
  }
  .vers-le-bas:not(:disabled):hover { transform: translateX(-50%) translateY(-1px); }

  /* Zone de saisie */
  .pied { position: relative; padding: 0.25rem 1.25rem 0.6rem; }
  .depot { position: absolute; inset: 0.5rem; z-index: 5; display: grid; place-items: center; border: 2px dashed var(--encre-texte); border-radius: 14px; background: color-mix(in srgb, var(--papier) 88%, transparent); backdrop-filter: blur(2px); pointer-events: none; }
  .depot-cadre { display: flex; flex-direction: column; align-items: center; gap: 0.35rem; text-align: center; color: var(--encre-texte); padding: 1rem; }
  .depot-cadre .doux { color: var(--texte-doux); font-size: 0.9em; }
  .refus-depot { margin: 0 0 0.35rem; font-size: 0.85em; color: var(--avertissement); }
  .saisie {
    max-width: 48rem; margin: 0 auto; display: flex; flex-direction: column; gap: 0.2rem;
    border: 1px solid var(--bordure); border-radius: 20px; background: var(--surface); padding: 0.55rem 0.6rem 0.45rem 0.9rem;
    box-shadow: 0 2px 10px rgba(16, 24, 40, 0.08); transition: border-color var(--vitesse), box-shadow var(--vitesse);
  }
  .saisie:focus-within { border-color: color-mix(in srgb, var(--encre) 55%, var(--bordure)); box-shadow: 0 0 0 3px color-mix(in srgb, var(--encre) 15%, transparent), 0 2px 10px rgba(16, 24, 40, 0.08); }
  .saisie textarea {
    border: 0; box-shadow: none; background: transparent; resize: none; padding: 0.25rem 0; line-height: 1.5; box-sizing: border-box;
    max-height: 220px; overflow-y: auto; scrollbar-width: thin;
  }
  .saisie textarea:focus { box-shadow: none; }
  .joint { align-self: flex-start; display: inline-flex; align-items: center; gap: 0.4rem; padding: 0.3rem 0.3rem 0.3rem 0.6rem; border: 1px solid var(--bordure); border-radius: 10px; background: var(--brume); font-size: 0.9em; }
  .joint .bouton-icone { width: 1.5rem; height: 1.5rem; }
  .outils-saisie { display: flex; align-items: center; margin-left: -0.45rem; }
  .espace { flex: 1; }
  .suivants { font-size: 0.9em; }
  .telephone { position: relative; }
  .telephone.actif::after { content: ""; position: absolute; top: 0.3rem; right: 0.3rem; width: 0.45rem; height: 0.45rem; border-radius: 50%; background: #1fa363; box-shadow: 0 0 0 2px var(--surface); }
  .rond {
    width: 2.1rem; height: 2.1rem; padding: 0; border-radius: 50%; display: grid; place-items: center;
    background: var(--texte); color: var(--surface); border: 0; box-shadow: none;
  }
  .rond:not(:disabled):hover { background: var(--encre); color: var(--sur-encre); transform: none; box-shadow: none; }
  .rond:disabled { background: color-mix(in srgb, var(--texte) 20%, transparent); color: var(--surface); opacity: 1; }
  .rond.stop { background: var(--texte); }
  .aide { text-align: center; font-size: 0.75em; color: var(--texte-doux); margin: 0.4rem 0 0; }

  @keyframes tourner { to { transform: rotate(360deg); } }
  @keyframes rebond { 0%, 80%, 100% { transform: translateY(0); opacity: 0.45; } 40% { transform: translateY(-4px); opacity: 1; } }
  @keyframes pulsation { 0%, 100% { box-shadow: 0 0 0 0 color-mix(in srgb, var(--encre) 30%, transparent); } 50% { box-shadow: 0 0 0 6px transparent; } }
  @media (prefers-reduced-motion: reduce) { .points i, .avatar.pulse, .travail { animation-duration: 3s; } }
  :global(:root[data-animations="non"]) .points i, :global(:root[data-animations="non"]) .avatar.pulse { animation: none; }

  /* Fenêtre étroite : la liste passe au-dessus, repliée. */
  @media (max-width: 860px) {
    .assistant { grid-template-columns: 1fr; grid-template-rows: auto minmax(0, 1fr); }
    .liste { border-right: 0; border-bottom: 1px solid var(--bordure); max-height: 8.5rem; }
    .suggestions { grid-template-columns: 1fr; }
    .colonne { padding: 1rem 0.75rem 0.5rem; }
    .pied { padding: 0.25rem 0.75rem 0.5rem; }
  }
  /* Encore plus étroit : le bouton de partage garde seulement son icône. */
  @media (max-width: 640px) {
    .libelle-partager { display: none; }
  }
</style>

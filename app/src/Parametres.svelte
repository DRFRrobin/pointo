<script>
  // Paramètres, en pages : une colonne de catégories à gauche (onglets en haut si la place manque),
  // une recherche dans tous les réglages, l'état des réglages importants à côté de chaque
  // catégorie et un bouton « Rétablir » par page pour les réglages d'affichage. Les clés de
  // configuration ne changent pas (lib/reglages.svelte.js, ia.json, mcp.json…).
  import { onMount, tick, untrack } from "svelte";
  import { reglages, appliquer, reinitialiser, parDefaut, TAILLES, THEMES, PALETTE, DENSITES, COLONNES } from "./lib/reglages.svelte.js";
  import { reglagesIa, reglagesMcp, etatModuleOcr, etatRessources, reglerRessources, canalMiseAJour, reglerCanalMiseAJour } from "./lib/api.js";
  import { CHOIX_RESSOURCES, NOMS_PROFILS, resumeMachine, profilEnVigueur, appliquerAffichageLeger } from "./lib/ressources.js";
  import { lireJournal, nouveautes } from "./lib/journal.js";
  import { chercherReglages, pagesVisibles, reglagesVisibles } from "./lib/parametres.js";
  import { SEULEMENT_WINDOWS, LIEN_WINDOWS } from "./lib/enLigne.js";
  import { versionWeb } from "./lib/web.js";
  import ReglagesRappels from "./ReglagesRappels.svelte";
  import Installation from "./Installation.svelte";
  import brutJournal from "../../CHANGELOG.md?raw";
  import Icone from "./Icone.svelte";
  import Aide from "./Aide.svelte";
  import ReglagesIa from "./ReglagesIa.svelte";
  import ReglagesAssistant from "./ReglagesAssistant.svelte";
  import ReglagesOcr from "./ReglagesOcr.svelte";
  import ReglagesMcp from "./ReglagesMcp.svelte";
  import ReglagesFichiers from "./ReglagesFichiers.svelte";
  import Journal from "./Journal.svelte";
  import Diagnostic from "./Diagnostic.svelte";
  import { MODES_NOEL } from "./lib/noel.js";
  import { LANGUES, langueValide } from "./lib/langues/index.js";
  import { changerLangue, langueCourante, t } from "./lib/traduction.js";

  let {
    onfermer = () => {}, retour = "Retour", demande = null, fichierOuvert = true, fichierProtege = false,
    version = "", onchercher = () => {}, onaller = () => {},
  } = $props();

  const PAGES_PARAMETRES = pagesVisibles(versionWeb);

  // Chaque changement est appliqué et mémorisé immédiatement.
  $effect(() => {
    reglages.taille;
    reglages.theme;
    reglages.accent;
    reglages.animations;
    reglages.densite;
    reglages.colonnes;
    reglages.memo_seconde_ligne;
    reglages.prevision_registre;
    reglages.barre;
    reglages.noel;
    reglages.rappels;
    reglages.rappels_jours;
    reglages.rappels_heure;
    reglages.rappels_details;
    appliquer();
  });

  // Langue : l'interface est retraduite aussitôt, sans redémarrer.
  $effect(() => {
    const code = langueValide(reglages.langue);
    if (code !== langueCourante()) changerLangue(code).catch(() => {});
  });

  const personnalisee = $derived(!PALETTE.some(([c]) => c === reglages.accent));

  // Page ouverte, retenue pour la session (un lien « Ouvrir les Paramètres » peut aussi la choisir).
  const CLE_PAGE = "pointo.parametres.page";
  function pageInitiale() {
    try {
      const p = sessionStorage.getItem(CLE_PAGE);
      if (PAGES_PARAMETRES.some((x) => x.id === p)) return p;
    } catch {
      // Stockage indisponible : première page.
    }
    return "apparence";
  }
  let page = $state(pageInitiale());
  // Page demandée par un lien (la version dans la barre du haut ouvre « Mises à jour »).
  $effect(() => {
    const id = demande?.page;
    if (id && PAGES_PARAMETRES.some((p) => p.id === id)) untrack(() => ouvrir(id, demande.ancre ?? ""));
  });
  const courante = $derived(PAGES_PARAMETRES.find((p) => p.id === page));
  $effect(() => {
    try {
      sessionStorage.setItem(CLE_PAGE, page);
    } catch {
      // Sans conséquence.
    }
  });

  // Recherche dans les réglages.
  let recherche = $state("");
  const resultats = $derived(chercherReglages(recherche, reglagesVisibles(versionWeb), reglages.langue && reglages.langue !== "fr" ? t : null));
  let enEvidence = $state("");

  async function ouvrir(id, ancre = "") {
    page = id;
    recherche = "";
    confirmerRetablir = false;
    await tick();
    const cible = ancre ? document.getElementById(ancre) : null;
    (cible ?? document.getElementById("parametres-page"))?.scrollIntoView({ block: "start", behavior: "smooth" });
    if (ancre) {
      enEvidence = ancre;
      setTimeout(() => enEvidence === ancre && (enEvidence = ""), 2200);
    }
    actualiserEtats();
  }

  // Le réglage trouvé par la recherche est entouré quelques secondes.
  $effect(() => {
    document.querySelectorAll(".parametres .evidence").forEach((e) => e.classList.remove("evidence"));
    if (enEvidence) document.getElementById(enEvidence)?.classList.add("evidence");
  });

  // États affichés à côté des catégories.
  let etats = $state({});
  const journal = lireJournal(brutJournal);
  const vuJournal = (() => {
    try {
      return localStorage.getItem("pointo.journal.vu");
    } catch {
      return null;
    }
  })();
  const nouvelles = $derived(nouveautes(journal, vuJournal, version || journal[0]?.version || "").size);

  const NOMS_IA = { lm_studio: "LM Studio", ollama: "Ollama", gemini: "Gemini", groq: "Groq", openrouter: "OpenRouter", claude: "Claude", agent_acp: "Agent ACP", autre: "Autre service" };
  function etatIa(v) {
    const r = v.reglages;
    const id = r.fournisseur === "compatible" ? r.service : r.fournisseur;
    const secours = v.secours?.bascule ? (v.secours.secours ?? []).filter((s) => s.fournisseur !== "desactivee").length : 0;
    if (id === "desactivee" && !secours) return { texte: "Désactivée", type: "" };
    const premier = id === "desactivee" ? v.secours.secours[0] : r;
    const nom = NOMS_IA[premier.fournisseur === "compatible" ? premier.service : premier.fournisseur] ?? "Activée";
    return { texte: nom + (secours && id !== "desactivee" ? ` +${secours}` : ""), type: "" };
  }
  function etatMcp(v) {
    if (v.erreur) return { texte: "Erreur", type: "alerte" };
    if (v.claude_desktop?.connecte && v.en_marche) return { texte: "Connecté", type: "ok" };
    if (v.en_marche) return { texte: "En marche", type: "ok" };
    return { texte: "Arrêté", type: "" };
  }
  function etatOcr(v) {
    if (v.module?.etat !== "installe") return { texte: "Non installé", type: "" };
    if (v.maj) return { texte: "Mise à jour", type: "alerte" };
    return v.actif ? { texte: "Activé", type: "ok" } : { texte: "Désactivé", type: "" };
  }

  // Mémoire et processeur : profil choisi et état du PC.
  let ressources = $state(null);
  let erreurRessources = $state("");
  function voirRessources(v) {
    ressources = v;
    appliquerAffichageLeger(v);
    etats.ressources = { texte: (v.penurie ? "Mémoire rare · " : "") + (NOMS_PROFILS[v.profil] ?? v.profil), type: v.penurie ? "alerte" : "" };
  }
  async function choisirRessources(choix) {
    erreurRessources = "";
    try {
      voirRessources(await reglerRessources(choix));
    } catch (e) {
      erreurRessources = String(e);
    }
  }

  // Canal des mises à jour.
  const CANAUX = [
    ["stable", "Stable", "Des versions moins fréquentes, déjà essayées sur le canal Bêta. Recommandé."],
    ["beta", "Bêta", "Chaque nouveauté dès sa publication, avec plus de risques de défauts. Si vous revenez à Stable, vous gardez votre version jusqu'à la prochaine version stable plus récente."],
  ];
  let canal = $state("stable");
  let erreurCanal = $state("");
  function voirCanal(v) {
    canal = v;
    etats.maj = { texte: v === "beta" ? "Bêta" : "", type: "" };
  }
  async function choisirCanal(choix) {
    erreurCanal = "";
    try {
      voirCanal(await reglerCanalMiseAJour(choix));
      onchercher(); // la version proposée dépend du canal
    } catch (e) {
      erreurCanal = String(e);
    }
  }

  function actualiserEtats() {
    if (versionWeb) return; // ces états sont ceux de fonctions absentes en ligne
    canalMiseAJour().then(voirCanal).catch(() => {});
    etatRessources().then(voirRessources).catch(() => {});
    reglagesIa().then((v) => (etats.ia = etatIa(v))).catch(() => {});
    reglagesMcp().then((v) => (etats.assistants = etatMcp(v))).catch(() => {});
    etatModuleOcr().then((v) => (etats.tickets = etatOcr(v))).catch(() => {});
  }
  onMount(actualiserEtats);

  const etatDe = (id) => (id === "journal" ? (nouvelles ? { texte: nouvelles === 1 ? "1 nouvelle" : `${nouvelles} nouvelles`, type: "nouveau" } : null) : etats[id]);

  // « Rétablir » : seulement les réglages d'affichage de la page, après confirmation.
  let confirmerRetablir = $state(false);
  const dejaParDefaut = $derived(courante?.retablir ? parDefaut(courante.retablir) : true);
  function retablir() {
    reinitialiser(courante.retablir);
    confirmerRetablir = false;
  }
</script>

<div class="cadre-parametres">
<div class="parametres">
  <nav class="navigation" aria-label="Catégories des paramètres">
    <button class="retour" onclick={onfermer} title="{retour} (Échap)"><Icone nom="precedent" /><span>{retour}</span></button>
    <div class="recherche">
      <Icone nom="recherche" />
      <input type="search" placeholder="Chercher un réglage" aria-label="Chercher un réglage" bind:value={recherche} />
    </div>
    <div class="categories">
      {#each PAGES_PARAMETRES as p (p.id)}
        {#if p.separateur}<hr />{/if}
        {@const etat = etatDe(p.id)}
        <button class="categorie" class:active={page === p.id && !recherche.trim()} aria-current={page === p.id ? "page" : undefined} onclick={() => ouvrir(p.id)}>
          <span class="icone"><Icone nom={p.icone} taille="1.35rem" /></span>
          <span class="libelle">{p.court ?? p.titre}</span>
          {#if etat}<span class="etat {etat.type}">{etat.texte}</span>{/if}
        </button>
      {/each}
    </div>
  </nav>

  <div class="contenu" id="parametres-page">
    {#if recherche.trim()}
      <div class="tete-page">
        <h2>Résultats pour « {recherche.trim()} »</h2>
        <button class="mini droite" onclick={() => (recherche = "")}>Effacer la recherche</button>
      </div>
      {#if resultats.length}
        <p class="intro">{resultats.length === 1 ? "1 réglage trouvé" : `${resultats.length} réglages trouvés`}. Cliquez pour ouvrir sa page.</p>
        <ul class="resultats">
          {#each resultats as r (r.page + r.libelle)}
            <li>
              <button onclick={() => ouvrir(r.page, r.ancre)}>
                <span><strong>{r.libelle}</strong>{#if r.detail}<small>{r.detail}</small>{/if}</span>
                <span class="fil">{PAGES_PARAMETRES.find((p) => p.id === r.page)?.titre} ›</span>
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="intro">Aucun réglage ne correspond. Essayez un autre mot (par exemple « thème », « clé », « port »).</p>
      {/if}
    {:else}
      <div class="tete-page">
        <h2>{courante.titre}</h2>
        <span class="droite">
          {#if courante.stockage}<span class="stockage">{versionWeb ? "Enregistré dans ce navigateur" : courante.stockage}</span>{/if}
          {#if courante.retablir}
            {#if confirmerRetablir}
              <span class="stockage">Remettre les réglages de cette page par défaut ?</span>
              <button class="mini danger" onclick={retablir}>Oui, rétablir</button>
              <button class="mini" onclick={() => (confirmerRetablir = false)}>Annuler</button>
            {:else}
              <button class="mini" onclick={() => (confirmerRetablir = true)} disabled={dejaParDefaut}
                title={dejaParDefaut ? "Les réglages de cette page sont déjà ceux par défaut" : "Remettre les réglages de cette page par défaut"}>Rétablir par défaut</button>
            {/if}
          {/if}
        </span>
      </div>
      {#if courante.intro}<p class="intro">{courante.intro}</p>{/if}

      {#if page === "apparence"}
        <section class="carte">
          <div class="reglage" id="reglage-langue">
            <span class="nom">Langue <Aide titre="À propos de la langue">Langue des menus, des écrans et des messages. Vos comptes, catégories et notes ne sont pas traduits. Au premier lancement, Pointo reprend la langue de Windows.</Aide></span>
            <div class="ligne">
              <select bind:value={reglages.langue} aria-label="Langue" translate="no">
                {#each LANGUES as l (l.code)}<option value={l.code} lang={l.code}>{l.nom}</option>{/each}
              </select>
            </div>
          </div>
          <div class="reglage" id="reglage-theme">
            <span class="nom">Thème</span>
            <div class="themes" role="radiogroup" aria-label="Thème">
              {#each THEMES as [code, libelle]}
                <label class="theme" class:choisi={reglages.theme === code}>
                  <input type="radio" name="theme" value={code} bind:group={reglages.theme} />
                  <span class="vignette {code}" aria-hidden="true"><i></i><i></i><i></i></span>
                  {libelle}
                </label>
              {/each}
            </div>
          </div>
          <div class="reglage" id="reglage-accent">
            <span class="nom">Couleur d'accent <Aide titre="À propos de la couleur d'accent">La barre du haut, les boutons principaux et les liens prennent cette couleur.</Aide></span>
            <div class="palette" role="radiogroup" aria-label="Couleur d'accent">
              {#each PALETTE as [couleur, nom]}
                <button class="pastille" class:choisie={reglages.accent === couleur} style="--c: {couleur}" role="radio"
                  aria-checked={reglages.accent === couleur} title={nom} aria-label={nom} onclick={() => (reglages.accent = couleur)}></button>
              {/each}
              <label class="pastille autre" class:choisie={personnalisee} title="Autre couleur" style="--c: {reglages.accent}">
                <input type="color" bind:value={reglages.accent} aria-label="Autre couleur" />
                <span aria-hidden="true">+</span>
              </label>
            </div>
          </div>
          <div class="reglage" id="reglage-taille">
            <span class="nom">Taille du texte</span>
            <div class="ligne">
              <select bind:value={reglages.taille} aria-label="Taille du texte">
                {#each TAILLES as t}<option value={t}>{t} %{t === 100 ? " (normale)" : ""}</option>{/each}
              </select>
              <span class="apercu-texte">Aperçu : Courses du samedi <strong class="montant negatif">-42,50 €</strong></span>
            </div>
          </div>
          <div class="reglage" id="reglage-densite">
            <span class="nom">Densité <Aide titre="À propos de la densité">La taille du texte ne change pas : seuls les espaces autour se resserrent.</Aide></span>
            <div class="themes" role="radiogroup" aria-label="Densité">
              {#each DENSITES as [code, libelle, aide]}
                <label class="theme densite" class:choisi={reglages.densite === code}>
                  <input type="radio" name="densite" value={code} bind:group={reglages.densite} />
                  <span class="vignette-densite {code}" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
                  <strong>{libelle}</strong>
                  <small>{aide}</small>
                </label>
              {/each}
            </div>
          </div>
          <div class="reglage" id="reglage-animations">
            <span class="nom">Animations <Aide titre="À propos des animations">Désactivées automatiquement si Windows demande de réduire les animations.</Aide></span>
            <label class="interrupteur">
              <input type="checkbox" role="switch" bind:checked={reglages.animations} />
              <span class="piste" aria-hidden="true"><span class="bouton"></span></span>
              Animer les changements d'écran et les menus
            </label>
          </div>
          <div class="reglage" id="reglage-noel">
            <span class="nom">Thème de Noël <Aide titre="À propos du thème de Noël">Quelques touches discrètes : un bonnet sur le logo, une fine guirlande sous la barre du haut et des flocons sur l'écran de démarrage. Le registre, les formulaires et la couleur des montants ne changent pas.</Aide></span>
            <div class="choix-ligne" role="radiogroup" aria-label="Thème de Noël">
              {#each MODES_NOEL as [code, libelle, aide]}
                <label class:choisi={(reglages.noel ?? "auto") === code} title={aide}>
                  <input type="radio" name="noel" value={code} bind:group={reglages.noel} />
                  {libelle}
                </label>
              {/each}
            </div>
          </div>
          <div class="reglage" id="reglage-barre">
            <span class="nom">Barre latérale <Aide titre="À propos de la barre latérale">Les comptes et leurs soldes restent à un clic : survolez ou cliquez la barre pour la déplier.</Aide></span>
            <label class="interrupteur">
              <input type="checkbox" role="switch" checked={reglages.barre === "icones"} onchange={(e) => (reglages.barre = e.currentTarget.checked ? "icones" : "complete")} />
              <span class="piste" aria-hidden="true"><span class="bouton"></span></span>
              Réduire à des icônes
            </label>
          </div>
        </section>
      {:else if page === "registre"}
        <section class="carte">
          <div class="reglage" id="reglage-colonnes">
            <span class="nom">Colonnes des montants</span>
            <div class="themes" role="radiogroup" aria-label="Colonnes des montants">
              {#each COLONNES as [code, libelle, aide]}
                <label class="theme densite" class:choisi={reglages.colonnes === code}>
                  <input type="radio" name="colonnes" value={code} bind:group={reglages.colonnes} />
                  <strong>{libelle}</strong>
                  <small>{aide}</small>
                </label>
              {/each}
            </div>
          </div>
          <div class="reglage" id="reglage-memo">
            <span class="nom">Mémo</span>
            <label class="interrupteur">
              <input type="checkbox" role="switch" bind:checked={reglages.memo_seconde_ligne} />
              <span class="piste" aria-hidden="true"><span class="bouton"></span></span>
              Sur une seconde ligne, sous le tiers
            </label>
          </div>
          <div class="reglage" id="reglage-prevision">
            <span class="nom">Prévision du solde</span>
            <label class="interrupteur">
              <input type="checkbox" role="switch" bind:checked={reglages.prevision_registre} />
              <span class="piste" aria-hidden="true"><span class="bouton"></span></span>
              Courbe de prévision au-dessus du registre
            </label>
            <small class="precision">Sur un petit écran, elle est repliée : le bouton « Prévision » du registre l'affiche.</small>
          </div>
        </section>
      {:else if page === "rappels"}
        <ReglagesRappels protege={fichierProtege} />
      {:else if page === "ia"}
        <ReglagesIa onetat={(e) => (etats.ia = e)} />
        <ReglagesAssistant />
      {:else if page === "assistants"}
        <ReglagesMcp />
      {:else if page === "tickets"}
        <ReglagesOcr />
      {:else if page === "maj"}
        <section class="carte">
          <div class="reglage" id="reglage-maj">
            <span class="nom">Version installée</span>
            <div class="ligne">
              <strong>v{version}</strong>
              <button class="primaire" onclick={onchercher}>Rechercher une mise à jour</button>
              <button class="mini" onclick={() => ouvrir("journal")}>Voir les nouveautés</button>
            </div>
          </div>
          <div class="reglage" id="reglage-canal">
            <span class="nom">Canal de mise à jour</span>
            <div>
              <div class="choix-ligne" role="radiogroup" aria-label="Canal de mise à jour">
                {#each CANAUX as [code, libelle, aide]}
                  <label class:choisi={canal === code} title={aide}>
                    <input type="radio" name="canal" value={code} checked={canal === code} onchange={() => choisirCanal(code)} />
                    {libelle}
                  </label>
                {/each}
              </div>
              <p class="aide">{CANAUX.find(([c]) => c === canal)?.[2]}</p>
              {#if erreurCanal}<p class="erreur">{erreurCanal}</p>{/if}
            </div>
          </div>
          <p class="aide">Pointo cherche une nouvelle version à chaque lancement, en arrière-plan ; si elle existe, une notification propose de l'installer.</p>
        </section>
      {:else if page === "ressources"}
        <section class="carte">
          <div class="reglage" id="reglage-ressources">
            <span class="nom">Utilisation de la mémoire et du processeur <Aide titre="À propos de ce réglage">Sur un PC bien doté, Pointo garde l'agent IA et la lecture des tickets prêts plus longtemps pour répondre plus vite. Sur un PC modeste, il les arrête vite et allège l'affichage. Dans tous les cas, si la mémoire libre du PC devient rare, il rend aussitôt ce qu'il peut. L'affichage (WebView2, le moteur d'Edge) garde toujours un socle de quelques centaines de Mo.</Aide></span>
            <div>
            <div class="choix-ligne" role="radiogroup" aria-label="Utilisation de la mémoire et du processeur">
              {#each CHOIX_RESSOURCES as [code, libelle, aide]}
                <label class:choisi={(ressources?.choix ?? "automatique") === code} title={aide}>
                  <input type="radio" name="ressources" value={code} checked={(ressources?.choix ?? "automatique") === code} onchange={() => choisirRessources(code)} />
                  {libelle}
                </label>
              {/each}
            </div>
            <p class="aide">{CHOIX_RESSOURCES.find(([c]) => c === (ressources?.choix ?? "automatique"))?.[2]}</p>
            {#if ressources}
              <p class="aide"><strong>En ce moment : {profilEnVigueur(ressources)}</strong>{#if resumeMachine(ressources)}<br />Ce PC : {resumeMachine(ressources)}.{/if}</p>
            {/if}
            {#if erreurRessources}<p class="erreur" role="alert">{erreurRessources}</p>{/if}
            </div>
          </div>
        </section>
      {:else if page === "installation"}
        <section class="carte" id="reglage-installation"><Installation /></section>
      {:else if page === "application"}
        <section class="carte">
          <ul class="seulement">
            {#each SEULEMENT_WINDOWS as [icone, nom, texte]}
              <li><span class="icone"><Icone nom={icone} taille="1.35rem" /></span><span><strong>{nom}</strong><small>{texte}</small></span></li>
            {/each}
          </ul>
          <a class="telecharger" href={LIEN_WINDOWS} target="_blank" rel="noopener">Télécharger Pointo pour Windows</a>
        </section>
      {:else if page === "journal"}
        <Journal {version} titre={false} />
      {:else if page === "diagnostic"}
        <Diagnostic />
      {:else if page === "donnees"}
        <section class="carte">
          <div class="reglage" id="reglage-exports">
            <span class="nom">Exports et sauvegardes</span>
            <div class="ligne">
              <button onclick={() => onaller("exports")} disabled={!fichierOuvert} title={fichierOuvert ? "" : "Ouvrez d'abord un fichier de comptes"}><Icone nom="exports" /> Ouvrir Exports et sauvegardes</button>
              <span class="aide-ligne">{fichierOuvert ? "CSV, Excel, QIF, OFX, archive complète, sauvegardes automatiques." : "Ouvrez d'abord un fichier de comptes : les exports et les sauvegardes portent sur le fichier ouvert."}</span>
            </div>
          </div>
          <div class="reglage" id="reglage-chiffrement">
            <span class="nom">Chiffrement</span>
            <div class="ligne">
              <button onclick={() => onaller("chiffrement")} disabled={!fichierOuvert} title={fichierOuvert ? "" : "Ouvrez d'abord un fichier de comptes"}><Icone nom="cadenas" /> Ouvrir Chiffrement</button>
              <span class="aide-ligne">{fichierOuvert ? "Mot de passe, fichier-clé." : "Ouvrez d'abord un fichier de comptes : le mot de passe protège le fichier ouvert."}</span>
            </div>
          </div>
        </section>
        <ReglagesFichiers />
      {/if}
    {/if}
  </div>
</div>
</div>

<style>
  .cadre-parametres { container-type: inline-size; }
  .parametres {
    display: grid; grid-template-columns: 15rem minmax(0, 1fr); gap: 1.25rem; align-items: start;
  }
  .navigation { position: sticky; top: 0.5rem; display: grid; gap: 0.5rem; min-width: 0; }
  .retour {
    display: flex; align-items: center; gap: 0.45rem; width: 100%; min-width: 0; text-align: left;
    padding: 0.45rem 0.6rem; font-weight: 600;
  }
  .retour span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .recherche {
    display: flex; align-items: center; gap: 0.4rem; padding: 0 0.6rem;
    border: 1px solid var(--bordure); border-radius: 8px; background: var(--surface); color: var(--texte-doux);
  }
  .recherche:focus-within { outline: 2px solid var(--encre-texte); outline-offset: 1px; }
  .recherche input { flex: 1; min-width: 0; width: 100%; border: 0; background: none; padding: 0.45rem 0; color: var(--texte); outline: none; box-shadow: none; }
  .categories { display: grid; gap: 0.1rem; min-width: 0; }
  .categories hr { border: 0; border-top: 1px solid var(--bordure); margin: 0.35rem 0; width: 100%; }
  .categorie {
    display: flex; align-items: center; gap: 0.6rem; width: 100%; text-align: left;
    padding: 0.45rem 0.55rem; border: 0; border-radius: 8px; background: none; box-shadow: none;
    color: var(--texte); font-weight: 500;
  }
  .categorie:hover:not(:disabled) { background: color-mix(in srgb, var(--encre) 8%, transparent); transform: none; box-shadow: none; }
  .categorie.active { background: color-mix(in srgb, var(--encre) 14%, transparent); color: var(--encre-texte); font-weight: 650; }
  .categorie .icone { display: grid; place-items: center; width: 1.4rem; color: var(--texte-doux); }
  .categorie.active .icone { color: var(--encre-texte); }
  .categorie .libelle { flex: 1; min-width: 0; }
  .etat {
    flex: none; font-size: 0.7rem; font-weight: 500; white-space: nowrap; padding: 0.05rem 0.45rem;
    border-radius: 999px; border: 1px solid var(--bordure); color: var(--texte-doux);
  }
  .etat.ok { color: color-mix(in srgb, var(--succes) 85%, var(--texte)); border-color: color-mix(in srgb, var(--succes) 45%, transparent); background: color-mix(in srgb, var(--succes) 10%, transparent); }
  .etat.alerte { color: var(--avertissement); border-color: color-mix(in srgb, var(--avertissement) 45%, transparent); background: color-mix(in srgb, var(--avertissement) 10%, transparent); }
  .etat.nouveau { color: var(--encre-texte); border-color: var(--encre-texte); }

  .contenu { min-width: 0; scroll-margin-top: 1rem; }
  .tete-page { display: flex; align-items: center; gap: 0.5rem 0.75rem; flex-wrap: wrap; }
  .tete-page h2 { margin: 0; }
  .droite { margin-left: auto; display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; }
  .stockage { font-size: 0.8rem; color: var(--texte-doux); }
  .intro { color: var(--texte-doux); font-size: 0.92rem; margin: 0.3rem 0 0.9rem; }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.5rem 0 0; }
  .aide-ligne { color: var(--texte-doux); font-size: 0.88rem; }

  .reglage {
    display: grid; grid-template-columns: minmax(9rem, 13rem) minmax(0, 1fr); gap: 0.4rem 1rem; align-items: center;
    padding: 0.7rem 0; border-top: 1px solid var(--bordure); border-radius: 4px;
    scroll-margin-top: 1rem; transition: outline-color var(--vitesse);
  }
  .reglage:first-child { border-top: 0; padding-top: 0; }
  .reglage:last-child { padding-bottom: 0; }
  .reglage > .precision { grid-column: -2 / -1; color: var(--texte-doux); }
  .reglage > .nom { font-weight: 600; display: flex; align-items: center; gap: 0.4rem; flex-wrap: wrap; }
  .parametres :global(.evidence) { outline: 2px solid var(--encre-texte); outline-offset: 4px; }

  .ligne { display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap; }
  .apercu-texte { color: var(--texte-doux); }
  .themes { display: grid; grid-template-columns: repeat(auto-fill, minmax(8.5rem, 1fr)); gap: 0.5rem; }
  .theme {
    display: grid; gap: 0.35rem; justify-items: start; cursor: pointer; padding: 0.45rem;
    border: 2px solid var(--bordure); border-radius: 10px;
    transition: border-color var(--vitesse), transform var(--vitesse);
  }
  .theme:hover { transform: translateY(-2px); }
  .theme.choisi { border-color: var(--encre-texte); }
  .theme input, .choix-ligne input { position: absolute; opacity: 0; pointer-events: none; }
  .theme:has(input:focus-visible), .choix-ligne label:has(input:focus-visible) { outline: 2px solid var(--encre-texte); outline-offset: 2px; }
  .vignette { display: grid; grid-template-columns: 1fr 2fr; gap: 3px; width: 100%; height: 2.6rem; border-radius: 6px; padding: 4px; box-sizing: border-box; }
  .vignette i:first-child { grid-row: span 2; border-radius: 3px; background: var(--encre); }
  .vignette i { border-radius: 3px; }
  .vignette.clair { background: #f6f7fb; } .vignette.clair i:not(:first-child) { background: #dfe3ef; }
  .vignette.sombre { background: #12151d; } .vignette.sombre i:not(:first-child) { background: #2a3040; }
  .vignette.nuit { background: #000; } .vignette.nuit i:not(:first-child) { background: #444; }
  .vignette.systeme { background: linear-gradient(135deg, #f6f7fb 50%, #12151d 50%); }
  .vignette.systeme i:not(:first-child) { background: #8890a8; }
  .choix-ligne { display: flex; gap: 0.4rem; flex-wrap: wrap; }
  .choix-ligne label { position: relative; border: 2px solid var(--bordure); border-radius: 8px; padding: 0.3rem 0.75rem; cursor: pointer; }
  .choix-ligne label.choisi { border-color: var(--encre-texte); font-weight: 600; }
  .palette { display: flex; flex-wrap: wrap; gap: 0.55rem; align-items: center; }
  .pastille {
    width: 2rem; height: 2rem; min-height: 0; border-radius: 50%; padding: 0; cursor: pointer;
    background: var(--c); border: 3px solid var(--surface); box-shadow: 0 0 0 2px var(--bordure);
    transition: transform var(--vitesse), box-shadow var(--vitesse);
  }
  .pastille:hover { transform: scale(1.1); }
  .pastille.choisie { box-shadow: 0 0 0 3px var(--c); transform: scale(1.08); }
  .autre { position: relative; display: grid; place-items: center; overflow: hidden; color: #fff; font-weight: 700;
    background: conic-gradient(#e11d48, #ea580c, #a16207, #15803d, #0f766e, #1d3bd1, #7c3aed, #c026d3, #e11d48); }
  .autre.choisie { background: var(--c); }
  .autre input { position: absolute; inset: 0; opacity: 0; cursor: pointer; width: 100%; height: 100%; padding: 0; border: 0; }
  .densite { display: grid; gap: 0.2rem; }
  .densite small { color: var(--texte-doux); }
  .vignette-densite { display: grid; align-content: start; gap: 3px; padding: 6px; width: 100%; height: 2.6rem; box-sizing: border-box; border: 1px solid var(--bordure); border-radius: 6px; background: var(--papier); }
  .vignette-densite i { display: block; height: 5px; border-radius: 2px; background: var(--bordure); }
  .vignette-densite.confortable { gap: 6px; }

  .interrupteur { display: flex; align-items: center; gap: 0.6rem; cursor: pointer; }
  .interrupteur input { position: absolute; opacity: 0; pointer-events: none; }
  .piste { flex: none; width: 2.4rem; height: 1.35rem; border-radius: 999px; background: var(--bordure); position: relative; transition: background var(--vitesse); }
  .bouton { position: absolute; top: 0.15rem; left: 0.15rem; width: 1.05rem; height: 1.05rem; border-radius: 50%; background: #fff; transition: left var(--vitesse); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3); }
  .interrupteur input:checked + .piste { background: var(--encre); }
  .interrupteur input:checked + .piste .bouton { left: 1.2rem; }
  .interrupteur:has(input:focus-visible) .piste { outline: 2px solid var(--encre-texte); outline-offset: 2px; }

  .seulement { list-style: none; margin: 0 0 1rem; padding: 0; display: grid; gap: 0.9rem; }
  .seulement li { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 0.8rem; align-items: center; }
  .seulement .icone { display: grid; place-items: center; width: 2.4rem; height: 2.4rem; border-radius: 10px; color: var(--encre-texte); background: color-mix(in srgb, var(--encre) 12%, transparent); }
  .seulement li > span:last-child { display: grid; }
  .seulement small { color: var(--texte-doux); font-size: 0.9rem; }
  .telecharger { display: inline-block; padding: 0.5rem 1.1rem; border-radius: 8px; background: var(--encre); color: var(--sur-encre); font-weight: 600; text-decoration: none; }
  .telecharger:hover { filter: brightness(1.08); }
  .resultats { list-style: none; padding: 0; margin: 0; display: grid; gap: 0.35rem; }
  .resultats button {
    display: flex; align-items: center; gap: 1rem; width: 100%; text-align: left; font-weight: 400;
    padding: 0.55rem 0.75rem; border: 1px solid var(--bordure); border-radius: 8px; background: var(--surface); box-shadow: none; color: var(--texte);
  }
  .resultats button:hover { border-color: var(--encre-texte); transform: none; }
  .resultats button > span:first-child { flex: 1; display: grid; gap: 0.1rem; min-width: 0; }
  .resultats small { color: var(--texte-doux); }
  .fil { color: var(--texte-doux); font-size: 0.85rem; white-space: nowrap; }

  /* Place réduite : les catégories passent en onglets défilants au-dessus de la page. */
  @container (max-width: 720px) {
    .parametres { grid-template-columns: minmax(0, 1fr); gap: 0.75rem; }
    .navigation { position: static; }
    .categories { display: flex; gap: 0.35rem; overflow-x: auto; padding-bottom: 0.3rem; scrollbar-width: thin; }
    .categories hr { display: none; }
    .categorie { flex: none; width: auto; border: 1px solid var(--bordure); padding: 0.3rem 0.6rem; }
    .reglage { grid-template-columns: minmax(0, 1fr); }
    .fil { white-space: normal; text-align: right; }
  }
</style>

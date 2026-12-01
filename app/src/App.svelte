<script>
  import { onMount } from "svelte";
  import { actualiserTauxBce, version, demarragePret, verifierMiseAJour, installerMiseAJour, rechercherMajModuleOcr, mettreAJourModuleOcr, traiterEcheances, etatFichier, fermerFichier, ouvrirFichier, erreurLancement, ouvertureEnCours, ecouterOuvertureExterne, etatAnnuler, annuler, refaire, listeBrouillons, ecouterBrouillons } from "./lib/api.js";
  import AValider from "./AValider.svelte";
  import Bienvenue from "./Bienvenue.svelte";
  import Accueil from "./Accueil.svelte";
  import Comptes from "./Comptes.svelte";
  import Registre from "./Registre.svelte";
  import Categories from "./Categories.svelte";
  import Regles from "./Regles.svelte";
  import Taux from "./Taux.svelte";
  import Import from "./Import.svelte";
  import Echeances from "./Echeances.svelte";
  import Rapprochement from "./Rapprochement.svelte";
  import Recapitulatif from "./Recapitulatif.svelte";
  import Budgets from "./Budgets.svelte";
  import Exports from "./Exports.svelte";
  import Parametres from "./Parametres.svelte";
  import { fly, slide } from "svelte/transition";
  import Guide from "./Guide.svelte";
  import Visite from "./Visite.svelte";
  import Chargement from "./Chargement.svelte";
  import { appliquer, duree } from "./lib/reglages.svelte.js";
  import { compteActif } from "./lib/compteActif.svelte.js";

  appliquer();

  // Les écrans de tous les jours restent visibles (Ctrl+1 à Ctrl+7) ; les réglages occasionnels
  // se rangent sous « Gérer ».
  const PRINCIPAUX = [
    ["accueil", "Accueil"],
    ["registre", "Registre"],
    ["import", "Importer"],
    ["rapprochement", "Rapprochement"],
    ["echeances", "Échéances"],
    ["recapitulatif", "Récapitulatif"],
    ["budgets", "Budgets"],
  ];
  const GERER = [
    ["comptes", "Comptes"],
    ["categories", "Catégories"],
    ["regles", "Règles"],
    ["taux", "Devises"],
    ["exports", "Exports"],
  ];
  const ONGLETS = [...PRINCIPAUX, ...GERER];
  const dansGerer = $derived(GERER.some(([c]) => c === onglet));
  let gererOuvert = $state(false);
  let boutonGerer = $state(null);
  let panneauGerer = $state(null);
  let placeGerer = $state("");
  function basculerGerer() {
    const r = boutonGerer?.getBoundingClientRect();
    if (r) placeGerer = `top:${r.bottom + 6}px;left:${Math.min(r.left, window.innerWidth - 224)}px`;
    gererOuvert = !gererOuvert;
  }
  let menuOuvert = $state(false);
  let defile = $state(false);
  // Barre adaptative : si les onglets ne tiennent pas dans la largeur de la fenêtre (taille du
  // texte comprise), ils se replient derrière un bouton « menu ».
  let largeurBarre = $state(0);
  let largeurMarque = $state(0);
  let largeurActions = $state(0);
  let largeurOnglets = $state(0);
  // Le nom du fichier se raccourcit d'abord (au moins 6 rem gardés) avant de replier les onglets.
  const replie = $derived(largeurOnglets + largeurMarque + largeurActions + 140 > largeurBarre);
  $effect(() => {
    if (!replie) menuOuvert = false;
  });

  function aller(o) {
    onglet = o;
    menuOuvert = false;
    gererOuvert = false;
  }

  /** Accueil : un clic sur un compte ouvre son registre. */
  function ouvrirCompte(id) {
    compteActif.id = id;
    aller("registre");
  }

  // Le menu replié est un panneau compact ancré sous son bouton ; il se ferme par Échap ou par
  // un clic ailleurs.
  let boutonMenu = $state(null);
  let panneauMenu = $state(null);
  let gaucheMenu = $state(0);
  function basculerMenu() {
    gaucheMenu = boutonMenu?.offsetLeft ?? 0;
    menuOuvert = !menuOuvert;
  }
  function clicAilleurs(e) {
    if (gererOuvert && !panneauGerer?.contains(e.target) && !boutonGerer?.contains(e.target)) {
      gererOuvert = false;
    }
    if (menuOuvert && !panneauMenu?.contains(e.target) && !boutonMenu?.contains(e.target)) {
      menuOuvert = false;
    }
  }

  let numero = $state("");
  let fichier = $state(null);
  let onglet = $state("accueil");
  let erreur = $state("");

  // Compteur incrémenté à chaque modification : les écrans qui l'écoutent se rechargent.
  let rafraichir = $state(0);
  let peutAnnuler = $state(false);
  let peutRefaire = $state(false);

  // Mise à jour automatique : { statut, version, notes } (voir src-tauri/src/maj.rs).
  let maj = $state(null);
  let majMessage = $state("");
  let majEnCours = $state(false);
  let majMasquee = $state(false);

  async function chercherMiseAJour(manuel = false) {
    majMessage = "";
    try {
      maj = await verifierMiseAJour();
      if (manuel) {
        majMasquee = false;
        majMessage = {
          a_jour: "Pointo est à jour.",
          portable: "Recherche impossible pour cette version portable (release trop ancienne) : téléchargez la nouvelle version à la main.",
          inactive: "La mise à jour automatique n'est pas activée dans cette version.",
          disponible: "",
        }[maj.statut];
      }
    } catch (e) {
      // Hors ligne ou serveur injoignable : silencieux au démarrage, signalé sur demande.
      if (manuel) majMessage = `Recherche impossible : ${e}`;
    }
  }

  // La notification d'information se referme seule.
  $effect(() => {
    if (!majMessage) return;
    const t = setTimeout(() => (majMessage = ""), 8000);
    return () => clearTimeout(t);
  });

  async function installerMaj() {
    majEnCours = true;
    majMessage = "";
    try {
      await installerMiseAJour(); // l'application redémarre à la fin
    } catch (e) {
      majMessage = `Mise à jour impossible : ${e}`;
      majEnCours = false;
    }
  }

  // Module de lecture des tickets : recherche discrète au lancement (au plus une fois par jour,
  // silencieuse hors ligne), puis proposition de mise à jour.
  let majOcr = $state(null); // { version, taille } ou null
  let majOcrEnCours = $state(false);
  async function chercherMajOcr() {
    try {
      majOcr = (await rechercherMajModuleOcr(false)).maj ?? null;
    } catch {
      // Rien à signaler : la recherche recommencera au prochain lancement.
    }
  }
  async function installerMajOcr() {
    majOcrEnCours = true;
    majMessage = "";
    try {
      const vue = await mettreAJourModuleOcr();
      majOcr = null;
      majMessage = `Module de lecture mis à jour (version ${vue.version}).` +
        (vue.redemarrage ? " Il servira au prochain lancement de Pointo." : "");
    } catch (e) {
      majMessage = `Mise à jour du module impossible : ${e}. La version actuelle reste en service.`;
    }
    majOcrEnCours = false;
  }

  // Boîte « À valider » : opérations proposées par un assistant (serveur MCP).
  let brouillons = $state(0);
  let boiteOuverte = $state(false);
  async function compterBrouillons() {
    brouillons = fichier?.ouvert ? (await listeBrouillons().catch(() => [])).length : 0;
  }
  $effect(() => {
    rafraichir;
    fichier?.chemin;
    compterBrouillons();
  });
  onMount(() => ecouterBrouillons(() => compterBrouillons()));

  // Fichier .pointo ouvert depuis Windows (double-clic) : au lancement ou Pointo déjà ouvert.
  let erreurOuverture = $state("");
  // Fichier en cours d'ouverture (double-clic dans Windows) : son nom, affiché en attendant.
  let enOuverture = $state(null);
  let delaiOuverture;
  // Au-delà, on cesse d'attendre : message clair et écran d'accueil, au lieu d'un écran vide.
  const DELAI_OUVERTURE_MS = 60_000;

  let ouvertureTerminee = false;
  function finOuverture() {
    ouvertureTerminee = true;
    enOuverture = null;
    clearTimeout(delaiOuverture);
  }

  // L'état peut ne pas être prêt dans les tout premiers instants : quelques nouvelles tentatives.
  async function avecReessais(f, essais = 20) {
    for (let i = 1; ; i++) {
      try {
        return await f();
      } catch (e) {
        if (i >= essais) throw e;
        await new Promise((ok) => setTimeout(ok, 250));
      }
    }
  }

  onMount(() => {
    let arret = () => {};
    let fini = false;
    (async () => {
      try {
        const f = await ecouterOuvertureExterne(({ etat, erreur }) => {
          finOuverture();
          erreurOuverture = erreur ?? "";
          if (etat) {
            const autre = etat.chemin !== fichier?.chemin;
            fichier = etat;
            if (autre) {
              onglet = "accueil";
              modifie();
            }
          }
        });
        if (fini) f();
        else arret = f;
      } catch {
        // Sans écoute, les ouvertures suivantes ne seront pas relayées ; le reste fonctionne.
      }
      try {
        numero = await version();
        const nom = await avecReessais(ouvertureEnCours);
        const etat = await avecReessais(etatFichier);
        // L'événement de fin d'ouverture a pu arriver entre-temps : ne pas l'écraser.
        if (!fichier?.ouvert) fichier = etat;
        if (nom && !etat.ouvert && !ouvertureTerminee) {
          enOuverture = nom;
          delaiOuverture = setTimeout(() => {
            if (!enOuverture) return;
            erreurOuverture = `L'ouverture de « ${enOuverture} » prend anormalement longtemps. Le fichier est peut-être sur un disque réseau ou dans un dossier synchronisé (OneDrive…) indisponible. Vous pouvez en ouvrir un autre ci-dessous.`;
            enOuverture = null;
          }, DELAI_OUVERTURE_MS);
        }
        erreurOuverture = (await erreurLancement()) ?? erreurOuverture;
      } catch (e) {
        // Jamais d'écran bloqué sur « Chargement… » : l'erreur est affichée, avec l'écran d'accueil.
        fichier ??= { ouvert: false };
        erreurOuverture = `Pointo n'a pas pu se préparer : ${e}`;
      } finally {
        // Deux images plus tard, l'interface est peinte : la fenêtre peut apparaître sans éclair blanc.
        requestAnimationFrame(() => requestAnimationFrame(() => demarragePret().catch(() => {})));
      }
      chercherMiseAJour();
      chercherMajOcr();
    })();
    return () => {
      fini = true;
      arret();
      clearTimeout(delaiOuverture);
    };
  });

  async function majAnnuler() {
    try {
      const e = await etatAnnuler();
      peutAnnuler = e.annuler;
      peutRefaire = e.refaire;
    } catch {
      peutAnnuler = peutRefaire = false;
    }
  }

  function modifie() {
    rafraichir += 1;
    majAnnuler();
  }

  async function defaire(f) {
    erreur = "";
    try {
      await f();
      modifie();
    } catch (e) {
      erreur = String(e);
    }
  }

  // Ctrl+Z / Ctrl+Y (ou Ctrl+Maj+Z) : sauf dans un champ de saisie, où ils gardent leur sens.
  // Guide (F1, bouton « ? ») et visite guidée, proposée d'office à la première démonstration.
  let guideOuvert = $state(false);
  let visiteOuverte = $state(false);
  function lancerVisite() {
    guideOuvert = false;
    onglet = "accueil";
    visiteOuverte = true;
  }
  $effect(() => {
    if (!fichier?.demo || !fichier.ouvert) return;
    let dejaVue = true;
    try {
      dejaVue = localStorage.getItem("pointo.visite") === "vue";
      localStorage.setItem("pointo.visite", "vue");
    } catch {}
    if (!dejaVue) setTimeout(lancerVisite, 400);
  });

  function clavier(e) {
    if (e.key === "F1") {
      e.preventDefault();
      if (!visiteOuverte) guideOuvert = !guideOuvert;
      return;
    }
    if (e.key === "Escape" && guideOuvert) {
      guideOuvert = false;
      return;
    }
    if (e.key === "Escape" && gererOuvert) {
      gererOuvert = false;
      boutonGerer?.focus();
      return;
    }
    if (e.key === "Escape" && menuOuvert) {
      menuOuvert = false;
      boutonMenu?.focus();
      return;
    }
    // Ctrl+1 à Ctrl+7 : écrans principaux, même depuis un champ de saisie.
    if (fichier?.ouvert && (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && /^[1-7]$/.test(e.key)) {
      e.preventDefault();
      aller(PRINCIPAUX[Number(e.key) - 1][0]);
      return;
    }
    if (!fichier?.ouvert || fichier.lecture_seule || !(e.ctrlKey || e.metaKey)) return;
    const dansChamp = ["INPUT", "TEXTAREA", "SELECT"].includes(e.target?.tagName);
    if (dansChamp) return;
    const k = e.key.toLowerCase();
    if (k === "z" && !e.shiftKey) {
      e.preventDefault();
      defaire(annuler);
    } else if (k === "y" || (k === "z" && e.shiftKey)) {
      e.preventDefault();
      defaire(refaire);
    }
  }

  $effect(() => {
    if (fichier?.ouvert) majAnnuler();
  });

  // À l'ouverture d'un fichier : création des échéances automatiques échues, rappels à valider.
  let echeancesInfo = $state(null);
  let fichierTraite = "";
  $effect(() => {
    const cle = fichier?.ouvert ? (fichier.chemin ?? fichier.nom) : "";
    if (!cle || cle === fichierTraite) return;
    fichierTraite = cle;
    traiterEcheances()
      .then((r) => {
        if (r.creees) modifie();
        echeancesInfo = r.creees || r.a_valider.length ? r : null;
      })
      .catch(() => {});
    // Taux BCE du jour (silencieux : hors connexion, les taux connus continuent de servir).
    actualiserTauxBce(false)
      .then((message) => {
        if (message) modifie();
      })
      .catch(() => {});
  });

  async function fermer() {
    fichier = await fermerFichier();
    compteActif.id = null;
    onglet = "accueil";
  }

  async function reprendreVerrou() {
    erreur = "";
    try {
      fichier = await ouvrirFichier(fichier.chemin, true);
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<svelte:window onkeydown={clavier} onpointerdown={clicAilleurs} onscroll={() => (defile = window.scrollY > 4)} />

<header class:defile class:replie bind:clientWidth={largeurBarre}>
  <div class="marque">
    <span class="logo" bind:clientWidth={largeurMarque}><img src="/logo.svg" alt="" width="30" height="30" /><h1>Pointo</h1></span>
    {#if fichier?.ouvert}
      <span class="fichier" title={fichier.chemin ?? fichier.nom}>{fichier.nom}{fichier.demo ? " (démonstration)" : ""}</span>
    {/if}
  </div>
  {#if fichier?.ouvert}
    <button class="menu" bind:this={boutonMenu} aria-expanded={menuOuvert} aria-controls="navigation" onclick={basculerMenu}>
      <span class="hamburger" class:croix={menuOuvert} aria-hidden="true"><i></i><i></i><i></i></span>
      {ONGLETS.find(([c]) => c === onglet)?.[1] ?? "Menu"}
    </button>
    <div class="mesure" aria-hidden="true" bind:clientWidth={largeurOnglets}>
      {#each PRINCIPAUX as [, libelle]}<span>{libelle}</span>{/each}<span>Gérer ▾</span>
    </div>
    <nav id="navigation" class:ouvert={menuOuvert} bind:this={panneauMenu} style:--gauche-menu="{gaucheMenu}px">
      {#each PRINCIPAUX as [code, libelle], i}
        <button class:actif={onglet === code} aria-current={onglet === code ? "page" : undefined} onclick={() => aller(code)} title="{libelle} (Ctrl+{i + 1})">{libelle}</button>
      {/each}
      <button
        class="gerer"
        class:actif={dansGerer}
        bind:this={boutonGerer}
        aria-haspopup="true"
        aria-expanded={gererOuvert}
        aria-controls="menu-gerer"
        onclick={basculerGerer}
        title="Comptes, catégories, règles, devises, exports"
      >{dansGerer ? GERER.find(([c]) => c === onglet)[1] : "Gérer"} <span aria-hidden="true">▾</span></button>
      <span class="titre-gerer" aria-hidden="true">Gérer</span>
      <div id="menu-gerer" class="gerer-liste" class:ouvert={gererOuvert} bind:this={panneauGerer} style={placeGerer}>
        {#each GERER as [code, libelle]}
          <button class:actif={onglet === code} aria-current={onglet === code ? "page" : undefined} onclick={() => aller(code)}>{libelle}</button>
        {/each}
      </div>
    </nav>
  {/if}
  <div class="actions" bind:clientWidth={largeurActions}>
    {#if fichier?.ouvert && !fichier.lecture_seule}
      <button class="icone" onclick={() => defaire(annuler)} disabled={!peutAnnuler} title="Annuler (Ctrl+Z)" aria-label="Annuler">↶</button>
      <button class="icone" onclick={() => defaire(refaire)} disabled={!peutRefaire} title="Rétablir (Ctrl+Y)" aria-label="Rétablir">↷</button>
    {/if}
    {#if brouillons > 0}
      <button class="icone boite" onclick={() => (boiteOuverte = true)} title="{brouillons} opération{brouillons > 1 ? 's' : ''} proposée{brouillons > 1 ? 's' : ''} par un assistant, à valider" aria-label="À valider">📥<span class="compte">{brouillons}</span></button>
    {/if}
    <button class="icone" class:actif={onglet === "parametres"} onclick={() => aller("parametres")} title="Paramètres" aria-label="Paramètres">⚙</button>
    <button class="icone" class:actif={guideOuvert} onclick={() => (guideOuvert = !guideOuvert)} title="Guide (F1)" aria-label="Guide">?</button>
    <button class="icone" onclick={() => chercherMiseAJour(true)} title="Rechercher une mise à jour (v{numero})" aria-label="Rechercher une mise à jour">⟳</button>
    {#if fichier?.ouvert}
      <button class="fermer" onclick={fermer}>Fermer le fichier</button>
    {/if}
    <span class="version">v{numero}</span>
  </div>
</header>

<!-- Mise à jour : notification flottante en bas à droite (recherche à chaque lancement). -->
<div class="notifs" aria-live="polite">
  {#if maj?.statut === "disponible" && !majMasquee}
    <div class="notif" role="dialog" aria-labelledby="notif-maj" in:fly={{ x: 40, y: 10, duration: duree(320) }} out:fly={{ x: 40, duration: duree(200) }}>
      <div class="notif-tete">
        <span class="notif-icone" aria-hidden="true">⬆</span>
        <div>
          <strong id="notif-maj">Mise à jour disponible</strong>
          <span class="notif-sous">Pointo {maj.version} (vous avez la v{numero})</span>
        </div>
        <button class="notif-fermer" onclick={() => (majMasquee = true)} disabled={majEnCours} aria-label="Fermer">✕</button>
      </div>
      {#if maj.portable}<p>Version portable : seul le dossier de pointo.exe est modifié, puis Pointo se relance.</p>{/if}
      {#if maj.notes}<details><summary>Nouveautés</summary><pre>{maj.notes}</pre></details>{/if}
      <div class="notif-actions">
        <button onclick={() => (majMasquee = true)} disabled={majEnCours}>Plus tard</button>
        <button class="primaire" onclick={installerMaj} disabled={majEnCours}>
          {majEnCours ? (maj.portable ? "Remplacement…" : "Installation…") : maj.portable ? "Remplacer pointo.exe" : "Installer et redémarrer"}
        </button>
      </div>
    </div>
  {/if}
  {#if majOcr}
    <div class="notif" role="dialog" aria-labelledby="notif-maj-ocr" in:fly={{ x: 40, y: 10, duration: duree(320) }} out:fly={{ x: 40, duration: duree(200) }}>
      <div class="notif-tete">
        <span class="notif-icone" aria-hidden="true">⬆</span>
        <div>
          <strong id="notif-maj-ocr">Mise à jour du module de lecture disponible</strong>
          <span class="notif-sous">Version {majOcr.version} · {Math.max(1, Math.round(majOcr.taille / 1_000_000))} Mo à télécharger</span>
        </div>
        <button class="notif-fermer" onclick={() => (majOcr = null)} disabled={majOcrEnCours} aria-label="Fermer">✕</button>
      </div>
      <p>La version actuelle reste en service jusqu'à ce que la nouvelle soit téléchargée et vérifiée.</p>
      <div class="notif-actions">
        <button onclick={() => (majOcr = null)} disabled={majOcrEnCours}>Plus tard</button>
        <button class="primaire" onclick={installerMajOcr} disabled={majOcrEnCours}>{majOcrEnCours ? "Mise à jour…" : "Mettre à jour"}</button>
      </div>
    </div>
  {/if}
  {#if majMessage}
    <div class="notif" role="status" in:fly={{ x: 40, y: 10, duration: duree(320) }} out:fly={{ x: 40, duration: duree(200) }}>
      <div class="notif-tete">
        <span class="notif-icone" aria-hidden="true">ℹ</span>
        <span class="notif-texte">{majMessage}</span>
        <button class="notif-fermer" onclick={() => (majMessage = "")} aria-label="Fermer">✕</button>
      </div>
    </div>
  {/if}
</div>

{#if echeancesInfo}
  <div class="bandeau" role="status" transition:slide={{ duration: duree(200) }}>
    {#if echeancesInfo.creees}<span><strong>{echeancesInfo.creees}</strong> opération(s) créée(s) par vos échéances.</span>{/if}
    {#if echeancesInfo.a_valider.length}<span><strong>{echeancesInfo.a_valider.length}</strong> échéance(s) à valider.</span>{/if}
    <button onclick={() => { onglet = "echeances"; echeancesInfo = null; }}>Voir les échéances</button>
    <button onclick={() => (echeancesInfo = null)}>Fermer</button>
  </div>
{/if}

{#if erreurOuverture}
  <div class="bandeau" role="alert" transition:slide={{ duration: duree(200) }}>
    <span class="negatif">{erreurOuverture}</span>
    <button onclick={() => (erreurOuverture = "")}>Fermer</button>
  </div>
{/if}

{#if fichier?.ouvert && fichier.lecture_seule}
  <div class="bandeau" role="alert">
    <strong>Lecture seule.</strong> Ce fichier est déjà ouvert ailleurs ({fichier.occupant}). Aucune
    modification n'est possible.
    {#if fichier.chemin}
      <button onclick={reprendreVerrou}>Reprendre la main</button>
      <small>À n'utiliser que si Pointo s'est mal fermé : sinon deux PC écriraient en même temps.</small>
    {/if}
    {#if erreur}<span class="negatif">{erreur}</span>{/if}
  </div>
{/if}

<main>
  {#key onglet}
  <div class="page" in:fly={{ y: 10, duration: duree(220) }}>

  {#if onglet === "parametres"}
    <Parametres onfermer={() => aller("accueil")} version={numero} onchercher={() => chercherMiseAJour(true)} />
  {:else if !fichier}
    <p>Chargement…</p>
  {:else if enOuverture}
    <p class="attente-ouverture" role="status"><span class="roue" aria-hidden="true"></span>Ouverture de « {enOuverture} »…</p>
  {:else if !fichier.ouvert}
    <Bienvenue onouvert={(e) => (fichier = e)} />
  {:else if onglet === "accueil"}
    <Accueil lectureSeule={fichier.lecture_seule} {rafraichir} onouvrir={ouvrirCompte} onaller={aller} onmodifie={modifie} />
  {:else if onglet === "registre"}
    <Registre lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} onaller={aller} />
  {:else if onglet === "exports"}
    <Exports lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} />
  {:else if onglet === "recapitulatif"}
    <Recapitulatif {rafraichir} />
  {:else if onglet === "budgets"}
    <Budgets lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} />
  {:else if onglet === "rapprochement"}
    <Rapprochement lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} onaller={aller} />
  {:else if onglet === "echeances"}
    <Echeances lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} />
  {:else if onglet === "import"}
    <Import lectureSeule={fichier.lecture_seule} onmodifie={modifie} onaller={aller} />
  {:else if onglet === "categories"}
    <Categories lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} />
  {:else if onglet === "regles"}
    <Regles lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} />
  {:else if onglet === "taux"}
    <Taux lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} />
  {:else}
    <Comptes lectureSeule={fichier.lecture_seule} onmodifie={modifie} />
  {/if}
  </div>
  {/key}
</main>

{#if guideOuvert}
  <Guide
    onglet={fichier?.ouvert ? onglet : "bienvenue"}
    onfermer={() => (guideOuvert = false)}
    onvisite={fichier?.ouvert ? lancerVisite : null}
  />
{/if}
{#if visiteOuverte}
  <Visite onfermer={() => (visiteOuverte = false)} />
{/if}

{#if boiteOuverte}
  <AValider lectureSeule={fichier?.lecture_seule} onferme={() => (boiteOuverte = false)} onmodifie={modifie} />
{/if}

<Chargement />

<style>
  .attente-ouverture { display: flex; align-items: center; gap: 0.6rem; color: var(--texte-doux); }
  .roue {
    width: 1rem; height: 1rem; border-radius: 50%; border: 2px solid currentColor; border-right-color: transparent;
    animation: tourne 0.8s linear infinite;
  }
  @keyframes tourne { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .roue { animation: none; } }
  .boite { position: relative; }
  .boite .compte {
    position: absolute; top: -0.2rem; right: -0.3rem; min-width: 1.05rem; height: 1.05rem; padding: 0 0.2rem;
    border-radius: 999px; background: var(--crayon); color: #fff; font-size: 0.68rem; font-weight: 700;
    line-height: 1.05rem; text-align: center; box-sizing: border-box;
  }
  header {
    position: sticky;
    top: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    min-height: var(--hauteur-barre);
    padding: 0 clamp(0.75rem, 2vw, 1.5rem);
    background: var(--encre);
    background-image: linear-gradient(120deg, rgba(255, 255, 255, 0.12), rgba(255, 255, 255, 0) 45%);
    color: var(--sur-encre);
    box-sizing: border-box;
    transition: box-shadow var(--vitesse), background-color var(--vitesse);
  }
  /* Contour clavier : dans la barre, l'accent se confondrait avec le fond. */
  header :global(:focus-visible) {
    outline-color: var(--sur-encre);
  }
  header.defile {
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.18);
  }
  .logo {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex-shrink: 0;
  }
  .marque {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-width: 0;
    flex-shrink: 1;
  }
  h1 {
    font-family: "Archivo Variable", "Archivo", sans-serif;
    font-weight: 800;
    font-size: 1.35rem;
    margin: 0;
    letter-spacing: -0.01em;
  }
  .fichier {
    font-weight: 600;
    opacity: 0.85;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 16rem;
    padding-left: 0.6rem;
    border-left: 1px solid color-mix(in srgb, currentColor 35%, transparent);
  }
  nav {
    display: flex;
    gap: 0.15rem;
    flex: 1;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }
  nav::-webkit-scrollbar {
    display: none;
  }
  /* Onglets dépliés : c'est le nom du fichier qui se raccourcit, pas la liste d'onglets. */
  header:not(.replie) nav {
    flex: 0 0 auto;
  }
  nav button,
  .fermer,
  .icone,
  .menu {
    position: relative;
    white-space: nowrap;
    background: transparent;
    color: inherit;
    border: 1px solid transparent;
    border-radius: 8px;
    padding: var(--esp-onglet);
    cursor: pointer;
    font: inherit;
    box-shadow: none;
    transform: none;
  }
  nav button::after {
    content: "";
    position: absolute;
    left: 0.6rem;
    right: 0.6rem;
    bottom: 0.15rem;
    height: 2px;
    border-radius: 2px;
    background: currentColor;
    transform: scaleX(0);
    transition: transform var(--vitesse) ease-out;
  }
  nav button:hover,
  .icone:not(:disabled):hover,
  .fermer:hover,
  .menu:hover {
    background: color-mix(in srgb, currentColor 14%, transparent);
  }
  nav button.actif {
    background: color-mix(in srgb, currentColor 18%, transparent);
    font-weight: 600;
  }
  nav button.actif::after {
    transform: scaleX(1);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    margin-left: auto;
    flex-shrink: 0;
  }
  .icone {
    font-size: 1.1rem;
    line-height: 1;
    padding: 0.35rem 0.55rem;
  }
  .icone.actif {
    background: color-mix(in srgb, currentColor 18%, transparent);
  }
  .icone:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .fermer {
    border-color: color-mix(in srgb, currentColor 45%, transparent);
    margin-left: 0.25rem;
  }
  .version {
    opacity: 0.7;
    font-size: 0.8rem;
    margin-left: 0.4rem;
  }
  .menu {
    display: none;
    align-items: center;
    gap: 0.5rem;
    font-weight: 600;
  }
  .hamburger {
    display: inline-grid;
    gap: 3px;
    width: 1rem;
  }
  .hamburger i {
    display: block;
    height: 2px;
    border-radius: 2px;
    background: currentColor;
    transition: transform var(--vitesse), opacity var(--vitesse);
  }
  .hamburger.croix i:nth-child(1) {
    transform: translateY(5px) rotate(45deg);
  }
  .hamburger.croix i:nth-child(2) {
    opacity: 0;
  }
  .hamburger.croix i:nth-child(3) {
    transform: translateY(-5px) rotate(-45deg);
  }

  /* Mesure invisible de la largeur de tous les onglets (mêmes marges que les boutons). */
  .mesure {
    position: absolute;
    visibility: hidden;
    pointer-events: none;
    display: flex;
    gap: 0.15rem;
    white-space: nowrap;
  }
  .mesure span {
    padding: 0.35rem 0.6rem;
    border: 1px solid transparent;
  }

  /* Pas assez de place : le menu se replie derrière un bouton et se déroule sous la barre. */
  header.replie .menu {
    display: inline-flex;
  }
  /* Panneau compact sous le bouton : largeur limitée, hauteur bornée à la fenêtre (défilement
     au besoin), sans déborder à droite. */
  header.replie nav {
    position: absolute;
    top: calc(100% + 6px);
    left: min(var(--gauche-menu, 0px), calc(100vw - 15rem - 1rem));
    flex: none;
    width: max-content;
    min-width: 13rem;
    max-width: min(15rem, calc(100vw - 1.5rem));
    max-height: calc(100vh - var(--hauteur-barre) - 1.5rem);
    overflow-x: hidden;
    overflow-y: auto;
    flex-direction: column;
    gap: 1px;
    padding: 0.35rem;
    box-sizing: border-box;
    background: var(--encre);
    border: 1px solid color-mix(in srgb, var(--sur-encre) 18%, transparent);
    border-radius: 12px;
    box-shadow: 0 14px 32px rgba(0, 0, 0, 0.3);
    opacity: 0;
    visibility: hidden;
    transform: translateY(-6px) scale(0.98);
    transform-origin: top left;
    pointer-events: none;
    transition:
      opacity var(--vitesse),
      transform var(--vitesse) ease-out,
      visibility 0s linear var(--vitesse);
  }
  header.replie nav.ouvert {
    opacity: 1;
    visibility: visible;
    transform: none;
    pointer-events: auto;
    transition:
      opacity var(--vitesse),
      transform var(--vitesse) ease-out;
  }
  header.replie nav button {
    flex: none;
    text-align: left;
    padding: 0.45rem 0.75rem;
  }
  header.replie nav button::after {
    display: none;
  }
  /* « Gérer » : petit menu déroulant sous son bouton ; dans le menu replié, simple rubrique. */
  .titre-gerer {
    display: none;
  }
  .gerer-liste {
    position: fixed;
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 12rem;
    padding: 0.35rem;
    background: var(--encre);
    color: var(--sur-encre);
    border: 1px solid color-mix(in srgb, var(--sur-encre) 18%, transparent);
    border-radius: 12px;
    box-shadow: 0 14px 32px rgba(0, 0, 0, 0.3);
    opacity: 0;
    visibility: hidden;
    transform: translateY(-6px);
    transition: opacity var(--vitesse), transform var(--vitesse) ease-out, visibility 0s linear var(--vitesse);
  }
  .gerer-liste.ouvert {
    opacity: 1;
    visibility: visible;
    transform: none;
    transition: opacity var(--vitesse), transform var(--vitesse) ease-out;
  }
  nav .gerer-liste button {
    text-align: left;
    padding: 0.45rem 0.75rem;
  }
  nav .gerer-liste button::after {
    display: none;
  }
  header.replie nav .gerer {
    display: none;
  }
  header.replie .titre-gerer {
    display: block;
    margin: 0.4rem 0.75rem 0.15rem;
    padding-top: 0.4rem;
    border-top: 1px solid color-mix(in srgb, var(--sur-encre) 25%, transparent);
    font-size: 0.75rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    opacity: 0.75;
  }
  header.replie .gerer-liste {
    position: static;
    min-width: 0;
    padding: 0;
    border: 0;
    box-shadow: none;
    background: none;
    opacity: 1;
    visibility: inherit;
    transform: none;
  }
  @media (max-width: 640px) {
    h1,
    .fichier,
    .version {
      display: none;
    }
    .fermer {
      padding: 0.35rem 0.5rem;
      font-size: 0.85rem;
    }
  }

  .bandeau pre {
    white-space: pre-wrap;
    margin: 0.25rem 0 0;
    font: inherit;
  }
  .bandeau {
    background: color-mix(in srgb, #ffb703 22%, var(--surface));
    color: var(--texte);
    border-bottom: 1px solid color-mix(in srgb, #ffb703 45%, transparent);
    padding: 0.6rem clamp(0.75rem, 2vw, 1.5rem);
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: center;
  }
  main {
    padding: var(--esp-page);
    max-width: 1400px;
    margin: 0 auto;
  }

  .notifs {
    position: fixed;
    right: clamp(0.75rem, 2vw, 1.5rem);
    bottom: clamp(0.75rem, 2vw, 1.5rem);
    z-index: 70;
    display: grid;
    gap: 0.6rem;
    width: min(23rem, calc(100vw - 1.5rem));
    pointer-events: none;
  }
  .notif {
    pointer-events: auto;
    background: var(--surface);
    color: var(--texte);
    border: 1px solid var(--bordure);
    border-left: 4px solid var(--encre);
    border-radius: 12px;
    padding: 0.8rem 0.9rem;
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.22);
  }
  .notif-tete {
    display: flex;
    gap: 0.7rem;
    align-items: flex-start;
  }
  .notif-tete > div,
  .notif-texte {
    flex: 1;
    display: grid;
    gap: 0.1rem;
  }
  .notif-sous {
    color: var(--texte-doux);
    font-size: 0.9rem;
  }
  .notif-icone {
    display: grid;
    place-items: center;
    flex: none;
    width: 2rem;
    height: 2rem;
    border-radius: 50%;
    background: var(--encre);
    color: var(--sur-encre);
    font-weight: 700;
    animation: pulse 1.8s ease-out 2;
  }
  .notif-fermer {
    flex: none;
    padding: 0.1rem 0.45rem !important;
    line-height: 1;
  }
  .notif p,
  .notif details {
    margin: 0.5rem 0 0 2.7rem;
    font-size: 0.9rem;
  }
  .notif pre {
    white-space: pre-wrap;
    font: inherit;
    max-height: 10rem;
    overflow-y: auto;
  }
  .notif-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 0.7rem;
  }
  @keyframes pulse {
    from { box-shadow: 0 0 0 0 color-mix(in srgb, var(--encre) 55%, transparent); }
    to { box-shadow: 0 0 0 12px transparent; }
  }
  @media (prefers-reduced-motion: reduce) {
    .notif-icone { animation: none; }
  }
</style>

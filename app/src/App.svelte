<script>
  import { onMount } from "svelte";
  import { version, verifierMiseAJour, installerMiseAJour, traiterEcheances, etatFichier, fermerFichier, ouvrirFichier, etatAnnuler, annuler, refaire } from "./lib/api.js";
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
  import Exports from "./Exports.svelte";
  import Parametres from "./Parametres.svelte";
  import { fly, slide } from "svelte/transition";
  import { appliquer, duree } from "./lib/reglages.svelte.js";

  appliquer();

  const ONGLETS = [
    ["accueil", "Accueil"],
    ["registre", "Registre"],
    ["recapitulatif", "Récapitulatif"],
    ["rapprochement", "Rapprochement"],
    ["echeances", "Échéances"],
    ["import", "Importer"],
    ["categories", "Catégories"],
    ["regles", "Règles"],
    ["taux", "Devises"],
    ["exports", "Exports"],
    ["comptes", "Comptes"],
  ];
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

  onMount(async () => {
    numero = await version();
    fichier = await etatFichier();
    chercherMiseAJour();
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
  function clavier(e) {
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
  });

  async function fermer() {
    fichier = await fermerFichier();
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

<svelte:window onkeydown={clavier} onscroll={() => (defile = window.scrollY > 4)} />

<header class:defile class:replie bind:clientWidth={largeurBarre}>
  <div class="marque">
    <span class="logo" bind:clientWidth={largeurMarque}><img src="/logo.svg" alt="" width="30" height="30" /><h1>Pointo</h1></span>
    {#if fichier?.ouvert}
      <span class="fichier" title={fichier.chemin ?? fichier.nom}>{fichier.nom}{fichier.demo ? " (démonstration)" : ""}</span>
    {/if}
  </div>
  {#if fichier?.ouvert}
    <button class="menu" aria-expanded={menuOuvert} aria-controls="navigation" onclick={() => (menuOuvert = !menuOuvert)}>
      <span class="hamburger" class:croix={menuOuvert} aria-hidden="true"><i></i><i></i><i></i></span>
      {ONGLETS.find(([c]) => c === onglet)?.[1] ?? "Menu"}
    </button>
    <div class="mesure" aria-hidden="true" bind:clientWidth={largeurOnglets}>
      {#each ONGLETS as [, libelle]}<span>{libelle}</span>{/each}
    </div>
    <nav id="navigation" class:ouvert={menuOuvert}>
      {#each ONGLETS as [code, libelle]}
        <button class:actif={onglet === code} aria-current={onglet === code ? "page" : undefined} onclick={() => aller(code)}>{libelle}</button>
      {/each}
    </nav>
  {/if}
  <div class="actions" bind:clientWidth={largeurActions}>
    {#if fichier?.ouvert && !fichier.lecture_seule}
      <button class="icone" onclick={() => defaire(annuler)} disabled={!peutAnnuler} title="Annuler (Ctrl+Z)" aria-label="Annuler">↶</button>
      <button class="icone" onclick={() => defaire(refaire)} disabled={!peutRefaire} title="Rétablir (Ctrl+Y)" aria-label="Rétablir">↷</button>
    {/if}
    <button class="icone" class:actif={onglet === "parametres"} onclick={() => aller("parametres")} title="Paramètres" aria-label="Paramètres">⚙</button>
    <button class="icone" onclick={() => chercherMiseAJour(true)} title="Rechercher une mise à jour (v{numero})" aria-label="Rechercher une mise à jour">⟳</button>
    {#if fichier?.ouvert}
      <button class="fermer" onclick={fermer}>Fermer le fichier</button>
    {/if}
    <span class="version">v{numero}</span>
  </div>
</header>

{#if maj?.statut === "disponible" && !majMasquee}
  <div class="bandeau" role="status" transition:slide={{ duration: duree(200) }}>
    <strong>Pointo {maj.version} est disponible.</strong>
    <button onclick={installerMaj} disabled={majEnCours}>
      {majEnCours ? (maj.portable ? "Remplacement…" : "Installation…") : maj.portable ? "Télécharger et remplacer pointo.exe" : "Installer et redémarrer"}
    </button>
    <button onclick={() => (majMasquee = true)} disabled={majEnCours}>Plus tard</button>
    {#if maj.portable}<span>Version portable : seul le dossier de pointo.exe est modifié, puis Pointo se relance.</span>{/if}
    {#if maj.notes}<details><summary>Nouveautés</summary><pre>{maj.notes}</pre></details>{/if}
  </div>
{/if}
{#if majMessage}
  <div class="bandeau" role="status" transition:slide={{ duration: duree(200) }}>{majMessage} <button onclick={() => (majMessage = "")}>OK</button></div>
{/if}

{#if echeancesInfo}
  <div class="bandeau" role="status" transition:slide={{ duration: duree(200) }}>
    {#if echeancesInfo.creees}<span><strong>{echeancesInfo.creees}</strong> opération(s) créée(s) par vos échéances.</span>{/if}
    {#if echeancesInfo.a_valider.length}<span><strong>{echeancesInfo.a_valider.length}</strong> échéance(s) à valider.</span>{/if}
    <button onclick={() => { onglet = "echeances"; echeancesInfo = null; }}>Voir les échéances</button>
    <button onclick={() => (echeancesInfo = null)}>Fermer</button>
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
    <Parametres onfermer={() => aller("accueil")} />
  {:else if !fichier}
    <p>Chargement…</p>
  {:else if !fichier.ouvert}
    <Bienvenue onouvert={(e) => (fichier = e)} />
  {:else if onglet === "accueil"}
    <Accueil {rafraichir} />
  {:else if onglet === "registre"}
    <Registre lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} />
  {:else if onglet === "exports"}
    <Exports lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} />
  {:else if onglet === "recapitulatif"}
    <Recapitulatif {rafraichir} />
  {:else if onglet === "rapprochement"}
    <Rapprochement lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} />
  {:else if onglet === "echeances"}
    <Echeances lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} />
  {:else if onglet === "import"}
    <Import lectureSeule={fichier.lecture_seule} onmodifie={modifie} />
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

<style>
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
    padding: 0.35rem 0.6rem;
    cursor: pointer;
    font: inherit;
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
  header.replie nav {
    position: absolute;
    top: 100%;
    left: 0;
    right: 0;
    flex-direction: column;
    gap: 0;
    padding: 0.4rem;
    background: var(--encre);
    box-shadow: 0 12px 24px rgba(0, 0, 0, 0.25);
    overflow: hidden;
    max-height: 0;
    padding-block: 0;
    opacity: 0;
    pointer-events: none;
    transition: max-height calc(var(--vitesse) * 1.5) ease, opacity var(--vitesse), padding var(--vitesse);
  }
  header.replie nav.ouvert {
    max-height: 80vh;
    overflow-y: auto;
    padding-block: 0.4rem;
    opacity: 1;
    pointer-events: auto;
  }
  header.replie nav button {
    text-align: left;
    padding: 0.55rem 0.9rem;
  }
  header.replie nav button::after {
    display: none;
  }
  @media (max-width: 640px) {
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
    padding: clamp(0.75rem, 2.5vw, 1.75rem);
    max-width: 1400px;
    margin: 0 auto;
  }
</style>

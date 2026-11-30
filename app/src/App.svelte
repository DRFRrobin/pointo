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

<svelte:window onkeydown={clavier} />

<header>
  <img src="/logo.svg" alt="" width="32" height="32" />
  <h1>Pointo</h1>
  {#if fichier?.ouvert}
    <span class="fichier">{fichier.nom}{fichier.demo ? " (démonstration)" : ""}</span>
    <nav>
      <button class:actif={onglet === "accueil"} onclick={() => (onglet = "accueil")}>Accueil</button>
      <button class:actif={onglet === "registre"} onclick={() => (onglet = "registre")}>Registre</button>
      <button class:actif={onglet === "recapitulatif"} onclick={() => (onglet = "recapitulatif")}>Récapitulatif</button>
      <button class:actif={onglet === "rapprochement"} onclick={() => (onglet = "rapprochement")}>Rapprochement</button>
      <button class:actif={onglet === "echeances"} onclick={() => (onglet = "echeances")}>Échéances</button>
      <button class:actif={onglet === "import"} onclick={() => (onglet = "import")}>Importer</button>
      <button class:actif={onglet === "categories"} onclick={() => (onglet = "categories")}>Catégories</button>
      <button class:actif={onglet === "regles"} onclick={() => (onglet = "regles")}>Règles</button>
      <button class:actif={onglet === "taux"} onclick={() => (onglet = "taux")}>Taux de change</button>
      <button class:actif={onglet === "exports"} onclick={() => (onglet = "exports")}>Exports et sauvegardes</button>
      <button class:actif={onglet === "comptes"} onclick={() => (onglet = "comptes")}>Comptes</button>
    </nav>
    {#if !fichier.lecture_seule}
      <span class="annuler">
        <button onclick={() => defaire(annuler)} disabled={!peutAnnuler} title="Annuler (Ctrl+Z)">↶ Annuler</button>
        <button onclick={() => defaire(refaire)} disabled={!peutRefaire} title="Rétablir (Ctrl+Y)">↷ Rétablir</button>
      </span>
    {/if}
    <button class="fermer" onclick={fermer}>Fermer le fichier</button>
  {/if}
  <span class="version">v{numero}</span>
  <button class="majbtn" onclick={() => chercherMiseAJour(true)} title="Rechercher une mise à jour">⟳</button>
</header>

{#if maj?.statut === "disponible" && !majMasquee}
  <div class="bandeau" role="status">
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
  <div class="bandeau" role="status">{majMessage} <button onclick={() => (majMessage = "")}>OK</button></div>
{/if}

{#if echeancesInfo}
  <div class="bandeau" role="status">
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
  {#if !fichier}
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
</main>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.75rem 1.25rem;
    background: var(--encre);
    color: var(--papier);
  }
  h1 {
    font-family: "Archivo Variable", "Archivo", sans-serif;
    font-weight: 800;
    font-size: 1.4rem;
    margin: 0;
  }
  .fichier {
    font-weight: 600;
    margin-left: 1rem;
  }
  nav {
    display: flex;
    gap: 0.25rem;
    margin-left: 1rem;
  }
  nav button,
  .fermer {
    white-space: nowrap;
    background: transparent;
    color: inherit;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 0.3rem 0.75rem;
    cursor: pointer;
    font: inherit;
  }
  nav button.actif {
    background: rgba(255, 255, 255, 0.2);
  }
  .annuler {
    margin-left: 1rem;
    display: flex;
    gap: 0.25rem;
  }
  .annuler button {
    background: transparent;
    color: inherit;
    border: 1px solid rgba(255, 255, 255, 0.4);
    border-radius: 6px;
    padding: 0.25rem 0.6rem;
    cursor: pointer;
  }
  .annuler button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .fermer {
    margin-left: auto;
    border-color: rgba(255, 255, 255, 0.5);
  }
  .version {
    opacity: 0.7;
    font-size: 0.85rem;
    margin-left: auto;
  }
  .fermer + .version {
    margin-left: 0;
  }
  .majbtn {
    background: transparent;
    color: inherit;
    border: 1px solid rgba(255, 255, 255, 0.4);
    border-radius: 6px;
    cursor: pointer;
    padding: 0.1rem 0.5rem;
  }
  .bandeau pre {
    white-space: pre-wrap;
    margin: 0.25rem 0 0;
    font: inherit;
  }
  .bandeau {
    background: #fff4d6;
    color: #4a3500;
    padding: 0.6rem 1.25rem;
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: center;
  }
  main {
    padding: 1.25rem;
  }
</style>

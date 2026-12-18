<script>
  import { onMount } from "svelte";
  import {
    fichiersRecents,
    oublierFichierRecent,
    viderFichiersRecents,
    ouvrirFichier,
    ouvrirDemo,
    choisirFichierExistant,
    fichierProtegeEnAttente,
  } from "./lib/api.js";
  import NouveauFichier from "./NouveauFichier.svelte";
  import Icone from "./Icone.svelte";
  import { flip } from "svelte/animate";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import DemandeMotDePasse from "./DemandeMotDePasse.svelte";
  import { erreurProtege } from "./lib/chiffrement.js";
  import { versionWeb, reprises, reprendre, oublierReprise } from "./lib/web.js";
  import Installation from "./Installation.svelte";

  let { onouvert } = $props();
  let recents = $state([]);
  let erreur = $state("");
  // Pointo en ligne : copies gardées dans le navigateur.
  let copies = $state([]);
  let aOublier = $state(null);
  let assistant = $state(false);
  // Fichier protégé dont on attend le mot de passe.
  let protege = $state(null);

  onMount(async () => {
    // Pointo en ligne : le lien « Essayer la démonstration » du site ouvre directement la démo.
    if (versionWeb && new URLSearchParams(location.search).has("demo")) {
      history.replaceState(null, "", location.pathname);
      return demo();
    }
    if (versionWeb) copies = await reprises();
    recents = await fichiersRecents();
    protege = (await fichierProtegeEnAttente().catch(() => null)) ?? null;
  });

  async function essayer(action, chemin = null) {
    erreur = "";
    try {
      const etat = await action();
      if (etat) onouvert(etat);
    } catch (e) {
      if (chemin && erreurProtege(e)) {
        protege = chemin;
        return;
      }
      erreur = String(e);
      recents = await fichiersRecents();
    }
  }

  const nouveau = () => {
    erreur = "";
    assistant = true;
  };
  async function ouvrir() {
    const chemin = await choisirFichierExistant();
    if (chemin) await essayer(() => ouvrirFichier(chemin), chemin);
  }
  const ouvrirRecent = (chemin) => essayer(() => ouvrirFichier(chemin), chemin);
  const demo = () => essayer(ouvrirDemo);
  async function ouvrirCopie(c) {
    const chemin = await reprendre(c.id).catch((e) => void (erreur = String(e?.message ?? e)));
    if (chemin) await essayer(() => ouvrirFichier(chemin), chemin);
  }
  async function oublierCopie(c) {
    // Une copie qui n'est dans aucun fichier serait perdue : on demande avant.
    if (!c.enregistre && aOublier !== c.id) return void (aOublier = c.id);
    await oublierReprise(c.id);
    copies = await reprises();
  }
  const quand = (d) => new Date(d).toLocaleString(document.documentElement.lang || "fr", { dateStyle: "medium", timeStyle: "short" });

  /** « C:\\Comptes\\Maison.pointo » → nom du fichier et dossier, affichés l'un sous l'autre. */
  const decouper = (chemin) => {
    const i = Math.max(chemin.lastIndexOf("\\"), chemin.lastIndexOf("/"));
    return { nom: chemin.slice(i + 1).replace(/\.pointo$/i, ""), dossier: chemin.slice(0, Math.max(0, i)) };
  };

  // La liste ne fait que mémoriser des chemins : la vider ne supprime aucun fichier.
  let confirmerVider = $state(false);
  async function oublier(chemin) {
    erreur = "";
    try {
      recents = await oublierFichierRecent(chemin);
    } catch (e) {
      erreur = String(e);
    }
  }
  async function vider() {
    erreur = "";
    try {
      recents = await viderFichiersRecents();
    } catch (e) {
      erreur = String(e);
    }
    confirmerVider = false;
  }
</script>

{#if protege}
  <DemandeMotDePasse chemin={protege} onouvert={(e) => { protege = null; onouvert(e); }} onannuler={() => (protege = null)} />
{/if}

{#if assistant}
  <NouveauFichier onouvert={onouvert} onannuler={() => (assistant = false)} />
{:else}
<section>
  <h2>Bienvenue dans Pointo</h2>
  <p>{versionWeb ? "Tenez vos comptes, pointez, rapprochez. Tout reste sur votre appareil, dans un seul fichier." : "Tenez vos comptes, pointez, rapprochez. Tout reste sur votre PC, dans un seul fichier."}</p>

  {#if copies.length}
    <h3>Reprendre</h3>
    <ul class="copies">
      {#each copies as c (c.id)}
        <li out:slide={{ duration: duree(160) }}>
          <button class="recent" onclick={() => ouvrirCopie(c)}><Icone nom="document" taille="1.4rem" /><span><strong translate="no">{c.nom.replace(/\.pointo$/i, "")}</strong><small>{c.enregistre ? "Copie gardée dans ce navigateur" : "Pas encore enregistré dans un fichier"} · <span translate="no">{quand(c.date)}</span></small></span></button>
          {#if aOublier === c.id}
            <button class="danger" onclick={() => oublierCopie(c)}>Supprimer</button>
            <button onclick={() => (aOublier = null)}>Annuler</button>
          {:else}
            <button class="oublier" onclick={() => oublierCopie(c)} aria-label="Retirer cette copie du navigateur" title="Retirer cette copie du navigateur"><Icone nom="fermer" taille="1em" /></button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  <div class="actions">
    <button class="choix principal" onclick={nouveau}>
      <Icone nom="plus" taille="1.6rem" /><span><strong>Nouveau fichier de comptes</strong><small>Quatre étapes, deux minutes</small></span>
    </button>
    <button class="choix" onclick={ouvrir}>
      <Icone nom="dossier" taille="1.6rem" /><span><strong>Ouvrir un fichier…</strong><small>Un fichier .pointo déjà créé</small></span>
    </button>
    <button class="choix" onclick={demo}>
      <Icone nom="visite" taille="1.6rem" /><span><strong>Essayer la démonstration</strong><small>Des comptes fictifs, rien n'est enregistré</small></span>
    </button>
  </div>

  {#if versionWeb}<Installation replie />{/if}

  {#if erreur}<p class="negatif" role="alert">{erreur}</p>{/if}

  {#if recents.length}
    <div class="tete-recents">
      <h3>Fichiers récents</h3>
      {#if !confirmerVider}
        <button class="mini" onclick={() => (confirmerVider = true)}>Vider la liste…</button>
      {/if}
    </div>
    {#if confirmerVider}
      <div class="confirmation" role="alertdialog" aria-label="Vider la liste des fichiers récents">
        <span>Retirer {recents.length > 1 ? `les ${recents.length} fichiers` : "ce fichier"} de la liste ? Les fichiers eux-mêmes ne sont pas supprimés.</span>
        <button class="primaire" onclick={vider}>Vider la liste</button>
        <button onclick={() => (confirmerVider = false)}>Annuler</button>
      </div>
    {/if}
    <ul>
      {#each recents as chemin (chemin)}
        {@const f = decouper(chemin)}
        <li animate:flip={{ duration: duree(180) }} out:slide={{ duration: duree(160) }}>
          <button class="recent" onclick={() => ouvrirRecent(chemin)} title="Ouvrir {chemin}"><Icone nom="document" taille="1.4rem" /><span translate="no"><strong>{f.nom}</strong><small>{f.dossier}</small></span></button>
          <button
            class="oublier"
            onclick={() => oublier(chemin)}
            title="Retirer de la liste (le fichier n'est pas supprimé)"
            aria-label="Retirer {chemin} de la liste"
          ><Icone nom="fermer" taille="1em" /></button>
        </li>
      {/each}
    </ul>
  {/if}
</section>
{/if}

<style>
  section {
    max-width: 640px;
    margin: 2rem auto;
  }
  .actions { display: grid; grid-template-columns: repeat(auto-fit, minmax(15rem, 1fr)); gap: 0.75rem; margin: 1.5rem 0 2rem; }
  .choix { display: flex; align-items: center; gap: 0.8rem; padding: 0.9rem 1rem; border-radius: 14px; text-align: left; }
  .choix > :global(svg) { color: var(--encre-texte); transition: transform var(--vitesse); }
  .choix:hover > :global(svg) { transform: scale(1.12); }
  .choix > span, .recent > span { display: grid; min-width: 0; }
  .choix small, .recent small { color: var(--texte-doux); font-weight: 400; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .choix.principal { grid-column: 1 / -1; background: var(--encre); color: var(--sur-encre); border-color: var(--encre); }
  .choix.principal > :global(svg) { color: inherit; }
  .choix.principal small { color: inherit; opacity: 0.85; }
  ul {
    list-style: none;
    padding: 0;
  }
  ul {
    display: grid;
    gap: 0.4rem;
  }
  li {
    display: flex;
    gap: 0.4rem;
    align-items: stretch;
  }
  .tete-recents {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;
  }
  .confirmation {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    padding: 0.6rem 0.8rem;
    margin-bottom: 0.6rem;
    border: 1px solid var(--bordure);
    border-left: 4px solid var(--encre);
    border-radius: var(--rayon);
    background: var(--surface);
  }
  .confirmation span {
    flex: 1 1 18rem;
  }
  .oublier {
    flex: none;
    width: 2.2rem;
    padding: 0;
    color: var(--texte-doux);
  }
  .recent {
    display: flex; align-items: center; gap: 0.7rem; padding: 0.45rem 0.8rem;
    flex: 1;
    min-width: 0;
    width: 100%;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>

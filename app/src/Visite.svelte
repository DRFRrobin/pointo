<script>
  // Visite guidée (F-56) : quelques étapes qui mettent en valeur les éléments de la barre et
  // de l'écran, avec une bulle d'explication. Échap ou « Terminer » la ferme.
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import { zoneDefilement } from "./lib/defilement.js";
  import { versionWeb } from "./lib/web.js";

  let { onfermer } = $props();

  // Chaque étape vise le premier sélecteur visible de sa liste.
  const ETAPES = [
    {
      cibles: [".marque"],
      titre: "Bienvenue dans Pointo",
      texte: "Le nom du fichier ouvert s'affiche ici. Ce fichier de démonstration contient trois mois fictifs : modifiez tout ce que vous voulez, rien n'est enregistré.",
    },
    {
      cibles: [".laterale", "button.menu"],
      titre: "La barre latérale",
      texte: versionWeb ? "Les écrans de tous les jours, puis tous vos comptes avec leur solde : un clic ouvre le registre du compte. Comptes, catégories et tiers, règles et devises sont rangés sous « Gérer ». Dans une fenêtre étroite, la barre s'ouvre avec le bouton menu." : "Les écrans de tous les jours (Ctrl+1 à Ctrl+7), puis tous vos comptes avec leur solde : un clic ouvre le registre du compte. Comptes, catégories et tiers, règles, devises et exports sont rangés sous « Gérer ». Dans une fenêtre étroite, la barre s'ouvre avec le bouton menu.",
    },
    {
      cibles: ["header .chercher"],
      titre: "Rechercher et aller à (Ctrl+K)",
      texte: "Tapez quelques lettres : un compte, un écran, une action (« rapprocher », « nouvelle échéance ») ou une opération de n'importe quel compte. Les flèches ‹ › à côté (ou Alt+← / Alt+→) reviennent à l'écran précédent.",
    },
    {
      cibles: [".modules", "main"],
      titre: "L'accueil",
      texte: "Factures à payer, dépenses du mois, prévision de solde, budgets, points à vérifier et vos comptes. « Personnaliser » choisit les modules et leur ordre.",
    },
    {
      cibles: ['button[aria-label="Annuler"]'],
      titre: "Annuler, rétablir",
      texte: versionWeb ? "Une erreur ? Ctrl+Z l'annule, Ctrl+Y la rétablit. Le bouton « Fichier » enregistre vos comptes (Ctrl+S) ou en fait une copie ailleurs." : "Chaque modification est enregistrée tout de suite. Une erreur ? Ctrl+Z l'annule, Ctrl+Y la rétablit. Le bouton « Fichier » propose Enregistrer (Ctrl+S), Enregistrer sous… pour une copie sur une clé, et Enregistrer et quitter.",
    },
    {
      cibles: ['button[aria-label="Paramètres"]'],
      titre: "Paramètres",
      texte: "Taille du texte, thème clair ou sombre, couleur d'accent.",
    },
    {
      cibles: ['button[aria-label="Guide"]'],
      titre: "Besoin d'aide ?",
      texte: "Ce bouton, ou la touche F1, ouvre le guide sur l'écran en cours, avec une recherche.",
    },
  ];

  let index = $state(0);
  let cadre = $state(null);
  const etape = $derived(ETAPES[index]);

  function visible(el) {
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== "hidden";
  }

  function mesurer() {
    const el = etape.cibles
      .flatMap((s) => [...document.querySelectorAll(s)])
      .find(visible);
    if (!el) {
      cadre = null;
      return;
    }
    const r = el.getBoundingClientRect();
    const marge = 6;
    cadre = {
      x: Math.max(4, r.left - marge),
      y: Math.max(4, r.top - marge),
      l: Math.min(r.width + 2 * marge, innerWidth - 8),
      h: Math.min(r.height + 2 * marge, innerHeight * 0.6),
    };
  }

  $effect(() => {
    index;
    mesurer();
  });
  onMount(() => {
    zoneDefilement().scrollTo({ top: 0 });
    addEventListener("resize", mesurer);
    return () => removeEventListener("resize", mesurer);
  });

  // Bulle sous la cible si la place le permet, sinon au-dessus ; centrée si pas de cible.
  const bulle = $derived.by(() => {
    if (!cadre) return "top: 30%; left: 50%; transform: translateX(-50%);";
    const largeur = Math.min(340, innerWidth - 24);
    const gauche = Math.min(Math.max(12, cadre.x), innerWidth - largeur - 12);
    const dessous = cadre.y + cadre.h + 12;
    return dessous + 180 < innerHeight
      ? `top: ${dessous}px; left: ${gauche}px;`
      : `bottom: ${innerHeight - cadre.y + 12}px; left: ${gauche}px;`;
  });

  function clavier(e) {
    if (e.key === "Escape") onfermer();
    else if (e.key === "ArrowRight" && index < ETAPES.length - 1) index++;
    else if (e.key === "ArrowLeft" && index > 0) index--;
  }
</script>

<svelte:window onkeydown={clavier} />

<div class="visite" transition:fade={{ duration: duree(180) }}>
  {#if cadre}
    <div class="cadre" style="left: {cadre.x}px; top: {cadre.y}px; width: {cadre.l}px; height: {cadre.h}px;"></div>
  {:else}
    <div class="voile"></div>
  {/if}
  <div class="bulle" style={bulle} role="dialog" aria-modal="true" aria-labelledby="visite-titre">
    <small>Étape {index + 1} sur {ETAPES.length}</small>
    <h3 id="visite-titre">{etape.titre}</h3>
    <p>{etape.texte}</p>
    <div class="boutons">
      <button class="mini" onclick={onfermer}>Passer</button>
      <span></span>
      {#if index > 0}<button class="mini" onclick={() => index--}>Précédent</button>{/if}
      {#if index < ETAPES.length - 1}
        <button class="primaire" onclick={() => index++}>Suivant</button>
      {:else}
        <button class="primaire" onclick={onfermer}>Terminer</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .visite {
    position: fixed;
    inset: 0;
    z-index: 100;
    /* La visite assombrit tout, bandeau compris, sauf les boutons de la fenêtre (Réduire,
       Agrandir, Fermer : 3 × 46 px dans le coin) qui restent nets et cliquables. */
    clip-path: polygon(0 0, calc(100% - 138px) 0, calc(100% - 138px) var(--haut-bandeau), 100% var(--haut-bandeau), 100% 100%, 0 100%);
  }
  .voile {
    position: absolute;
    inset: 0;
    background: rgba(0, 0, 0, 0.5);
  }
  .cadre {
    position: absolute;
    border-radius: 10px;
    box-shadow: 0 0 0 9999px rgba(0, 0, 0, 0.5);
    outline: 2px solid var(--sur-encre);
    transition: all calc(var(--vitesse) * 1.5) ease;
    pointer-events: none;
  }
  .bulle {
    position: absolute;
    width: min(340px, calc(100vw - 24px));
    box-sizing: border-box;
    padding: 0.9rem 1rem;
    background: var(--surface);
    color: var(--texte);
    border-radius: 12px;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.35);
    transition: top var(--vitesse), left var(--vitesse), bottom var(--vitesse);
  }
  small {
    color: var(--texte-doux);
  }
  h3 {
    margin: 0.2rem 0 0.4rem;
  }
  p {
    margin: 0 0 0.8rem;
    line-height: 1.45;
  }
  .boutons {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }
  .boutons span {
    flex: 1;
  }
</style>

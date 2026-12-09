<script>
  // Pièce envoyée à l'IA dans la discussion (photo de ticket ou PDF) : une vignette cliquable,
  // qui ouvre la photo ou le document en grand dans la visionneuse. Si le fichier n'est plus
  // lisible (déplacé, supprimé), la pièce reste affichée par son nom et son icône.
  import Icone from "./Icone.svelte";
  import MiniaturePdf from "./MiniaturePdf.svelte";
  import { apercuTicket, contenuPdf } from "./lib/api.js";
  import { iconePiece } from "./lib/assistant.js";
  import { vignettePiece } from "./lib/piecesDiscussion.js";

  let { chemin, nom, onvoir, compacte = false } = $props();

  const pdf = $derived(iconePiece(chemin) === "document");
  let vignette = $state(null);
  let illisible = $state(false);

  $effect(() => {
    vignette = null;
    illisible = false;
    if (pdf || !chemin) return;
    let fini = false;
    vignettePiece(chemin, apercuTicket)
      .then((u) => !fini && (vignette = u))
      .catch(() => !fini && (illisible = true));
    return () => (fini = true);
  });

  const libelle = $derived(`Voir ${pdf ? "le PDF" : "la photo"} « ${nom} » en grand`);
</script>

<button type="button" class="piece-discussion" class:compacte class:avec-vignette={!compacte && (pdf || !illisible)}
  title={libelle} aria-label={libelle} onclick={() => onvoir({ chemin, nom, pdf })}>
  {#if !compacte && pdf}
    <span class="vignette pdf"><MiniaturePdf charger={() => contenuPdf(chemin)} {nom} /></span>
  {:else if !compacte && !illisible}
    <!-- Cadre de taille fixe dès le départ : le fil ne saute pas quand la vignette arrive. -->
    <span class="vignette">{#if vignette}<img src={vignette} alt="" />{/if}</span>
  {/if}
  <span class="nom">
    <Icone nom={iconePiece(chemin)} taille="1em" />
    <span class="texte">{nom}</span>
    {#if illisible}<span class="manquant">(introuvable)</span>{/if}
  </span>
  <span class="loupe" aria-hidden="true"><Icone nom="oeil" taille="0.95em" /></span>
</button>

<style>
  .piece-discussion {
    position: relative; display: inline-flex; flex-direction: column; align-items: stretch; gap: 0.35rem;
    max-width: 100%; padding: 0.3rem 0.6rem; font: inherit; font-size: 0.85em; text-align: left;
    border: 1px solid var(--bordure); border-radius: 10px; background: var(--surface); color: var(--texte-doux);
    cursor: zoom-in; transition: border-color 0.15s, box-shadow 0.15s;
  }
  .piece-discussion.avec-vignette { width: 10rem; padding: 0.35rem; border-radius: 14px; }
  .piece-discussion:hover, .piece-discussion:focus-visible {
    transform: none; border-color: var(--encre); color: var(--texte);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--encre) 14%, transparent);
  }
  .vignette { display: block; height: 8rem; overflow: hidden; border-radius: 10px; background: var(--brume); }
  .vignette img { display: block; width: 100%; height: 100%; object-fit: cover; object-position: top; }
  .vignette.pdf :global(.miniature-pdf) { width: 100%; height: 100%; }
  .vignette.pdf :global(.miniature-pdf img), .vignette.pdf :global(.miniature-pdf .vide) { width: 100%; height: 8rem; object-fit: cover; object-position: top; border: none; border-radius: 0; }
  .nom { display: inline-flex; align-items: center; gap: 0.35rem; min-width: 0; }
  .avec-vignette .nom { padding: 0 0.25rem 0.1rem; }
  .texte { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .manquant { flex: none; font-size: 0.9em; opacity: 0.8; }
  .loupe {
    position: absolute; top: 0.55rem; right: 0.55rem; display: none; place-items: center;
    width: 1.7rem; height: 1.7rem; border-radius: 50%; background: color-mix(in srgb, var(--surface) 88%, transparent);
    color: var(--encre-texte); box-shadow: var(--ombre);
  }
  .avec-vignette:hover .loupe, .avec-vignette:focus-visible .loupe { display: grid; }
  .compacte { flex-direction: row; padding: 0.1rem 0.4rem; border-color: transparent; background: none; font-size: 1em; color: inherit; }
  .compacte .nom { max-width: 16rem; }
</style>

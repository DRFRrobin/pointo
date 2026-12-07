<script>
  // Fenêtre « Chargement… » : apparaît quand une action dure plus d'une demi-seconde (ouverture,
  // fermeture, import, lecture d'un ticket, export, mise à jour…), et reste au moins 0,4 s pour ne
  // pas clignoter. Barre réelle quand l'avancement est connu, barre animée sinon. Pendant ce temps,
  // le clavier et la souris sont mis en pause pour éviter une double action.
  import { chargement } from "./lib/chargement.svelte.js";
  import { notifsAuPremierPlan } from "./lib/notifs.js";

  const DELAI = 500;
  const MINIMUM = 400;

  let visible = $state(false);
  let affichee = 0; // moment où la fenêtre est apparue
  let maintenant = $state(Date.now());
  let boite = $state();
  let focusAvant = null;

  const tache = $derived(chargement.taches.at(-1));
  const pourcent = $derived(tache?.total ? Math.min(100, Math.floor((tache.recus * 100) / tache.total)) : null);
  const secondes = $derived(tache ? Math.floor((maintenant - tache.debut) / 1000) : 0);

  $effect(() => {
    const occupe = chargement.taches.length > 0;
    if (occupe && !visible) {
      const t = setTimeout(() => {
        visible = true;
        affichee = Date.now();
      }, DELAI);
      return () => clearTimeout(t);
    }
    if (!occupe && visible) {
      const t = setTimeout(() => (visible = false), Math.max(0, affichee + MINIMUM - Date.now()));
      return () => clearTimeout(t);
    }
  });

  // Fenêtre modale native (au-dessus des autres fenêtres modales, comme la lecture d'un ticket),
  // les notifications restant par-dessus, compteur de secondes, puis focus rendu à l'élément d'avant.
  $effect(() => {
    if (!visible || !boite) return;
    focusAvant = document.activeElement;
    maintenant = Date.now();
    boite.showModal();
    // Notifications en bas à droite nettes, au-dessus du fond flouté (lib/notifs.js).
    notifsAuPremierPlan(true);
    const horloge = setInterval(() => (maintenant = Date.now()), 1000);
    return () => {
      clearInterval(horloge);
      boite.close();
      notifsAuPremierPlan(false);
      if (focusAvant?.isConnected) focusAvant.focus();
    };
  });

  function bloquer(e) {
    if (!visible) return;
    e.preventDefault();
    e.stopPropagation();
    // Action annulable (lecture d'un ticket) : Échap l'arrête.
    if (e.key === "Escape" && tache?.annuler) annuler();
  }

  function annuler() {
    if (!tache?.annuler || tache.annulee) return;
    tache.annulee = true;
    tache.annuler();
  }

  const mo = (o) => (o / 1_000_000).toLocaleString("fr-FR", { maximumFractionDigits: 1 });
</script>

<svelte:window onkeydowncapture={bloquer} />

<dialog
  class="chargement"
  bind:this={boite}
  aria-labelledby="chargement-message"
  aria-busy="true"
  oncancel={(e) => e.preventDefault()}
>
  {#if visible && tache}
    <p id="chargement-message" aria-live="polite">{tache.message}</p>
    {#if pourcent !== null}
      <progress max="100" value={pourcent} aria-labelledby="chargement-message"></progress>
      <p class="detail">{pourcent} % · {mo(tache.recus)} Mo sur {mo(tache.total)} Mo</p>
    {:else}
      <div class="barre" role="progressbar" aria-labelledby="chargement-message"><span></span></div>
      {#if secondes >= 3}<p class="detail">{secondes} s{#if secondes >= 15} · merci de patienter, cela peut prendre une minute{/if}</p>{/if}
    {/if}
    {#if chargement.taches.length > 1}<p class="detail">{chargement.taches.length} actions en cours</p>{/if}
    {#if tache.annuler}
      <div class="actions">
        <button onclick={annuler} disabled={tache.annulee}>{tache.annulee ? "Arrêt en cours…" : "Annuler"}</button>
        <span class="detail">ou Échap</span>
      </div>
    {/if}
  {/if}
</dialog>

<style>
  dialog.chargement {
    width: min(26rem, calc(100% - 2rem)); box-sizing: border-box; padding: 1.1rem 1.25rem 1rem; border-radius: 12px;
    background: var(--surface); color: var(--texte); border: 1px solid var(--bordure);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.25); outline: none; cursor: progress;
  }
  dialog.chargement[open] { animation: apparait 0.15s ease-out; }
  dialog.chargement::backdrop { background: rgba(0, 0, 0, 0.28); cursor: progress; }
  p { margin: 0 0 0.75rem; font-weight: 600; }
  .actions { display: flex; align-items: center; justify-content: flex-end; gap: 0.6rem; margin-top: 0.8rem; cursor: default; }
  .actions .detail { font-size: 0.85rem; color: var(--texte-doux); }
  p.detail { margin: 0.5rem 0 0; font-weight: 400; font-size: 0.85rem; color: var(--texte-doux); font-variant-numeric: tabular-nums; }
  progress { display: block; width: 100%; height: 0.55rem; accent-color: var(--encre); }
  .barre {
    position: relative; height: 0.55rem; border-radius: 999px; overflow: hidden;
    background: color-mix(in srgb, var(--encre) 18%, transparent);
  }
  .barre span {
    position: absolute; top: 0; bottom: 0; width: 35%; border-radius: inherit; background: var(--encre);
    animation: va-et-vient 1.2s ease-in-out infinite;
  }
  @keyframes va-et-vient {
    0% { left: -35%; }
    100% { left: 100%; }
  }
  @keyframes apparait {
    from { opacity: 0; }
  }
  @media (prefers-reduced-motion: reduce) {
    .barre span { animation-duration: 3s; }
    dialog.chargement[open] { animation: none; }
  }
</style>

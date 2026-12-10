<script>
  // Menu contextuel de Pointo (clic droit, touche Menu, Maj+F10), affiché par-dessus tout.
  // Les écrans le remplissent avec ouvrirMenu() (lib/menuContextuel.svelte.js). Flèches, Début,
  // Fin et Entrée pour choisir au clavier ; Échap, un clic ailleurs ou un défilement le ferment.
  import { tick } from "svelte";
  import Icone from "./Icone.svelte";
  import { menuContextuel, fermerMenu } from "./lib/menuContextuel.svelte.js";
  import { SEPARATEUR, placerMenu, entreeSuivante } from "./lib/menuContextuel.js";
  import { zoneDefilement } from "./lib/defilement.js";

  let boite = $state();
  let position = $state({ gauche: -9999, haut: -9999 });
  let actif = $state(-1);
  let ouvertLe = 0;

  // À chaque ouverture : mesurer le menu, le garder dans la fenêtre, et prendre le clavier.
  $effect(() => {
    if (!menuContextuel.ouvert) return;
    menuContextuel.entrees;
    actif = -1;
    ouvertLe = performance.now();
    position = { gauche: -9999, haut: -9999 };
    tick().then(() => {
      if (!boite) return;
      // Couche du dessus (popover) : le menu passe aussi devant les fenêtres modales.
      if (!boite.matches(":popover-open")) boite.showPopover?.();
      const r = boite.getBoundingClientRect();
      position = placerMenu(menuContextuel.x, menuContextuel.y, r.width, r.height, window.innerWidth, window.innerHeight);
      boite.focus({ preventScroll: true });
    });
  });

  function choisir(e) {
    if (!e || e === SEPARATEUR || e.desactive) return;
    fermerMenu(true);
    e.action?.();
  }

  function focaliser(i) {
    actif = i;
    boite?.querySelector(`[data-index="${i}"]`)?.focus({ preventScroll: true });
  }

  function clavier(e) {
    const liste = menuContextuel.entrees;
    switch (e.key) {
      case "Escape": e.preventDefault(); e.stopPropagation(); fermerMenu(true); break;
      case "ArrowDown": e.preventDefault(); focaliser(entreeSuivante(liste, actif < 0 ? -1 : actif, 1)); break;
      case "ArrowUp": e.preventDefault(); focaliser(entreeSuivante(liste, actif < 0 ? liste.length : actif, -1)); break;
      case "Home": e.preventDefault(); focaliser(entreeSuivante(liste, -1, 1)); break;
      case "End": e.preventDefault(); focaliser(entreeSuivante(liste, liste.length, -1)); break;
      case "Enter":
      case " ":
        e.preventDefault();
        if (actif >= 0) choisir(liste[actif]);
        break;
      case "Tab": e.preventDefault(); fermerMenu(true); break;
      default: {
        // Lettre : première entrée qui commence par elle (comme les menus de Windows).
        if (e.key.length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey) {
          const k = e.key.toLowerCase();
          const n = liste.length;
          for (let pas = 1; pas <= n; pas++) {
            const i = (actif + pas + n) % n;
            const x = liste[i];
            if (x !== SEPARATEUR && !x.desactive && x.libelle.toLowerCase().startsWith(k)) {
              e.preventDefault();
              focaliser(i);
              break;
            }
          }
        }
      }
    }
    // Le menu garde le clavier : les raccourcis des écrans (Suppr, Espace…) ne passent pas dessous.
    e.stopPropagation();
  }

  function dehors(e) {
    if (menuContextuel.ouvert && !boite?.contains(e.target)) fermerMenu();
  }
  function fermer() {
    fermerMenu();
  }
  // Un clic droit sur une ligne peut la faire défiler juste avant l'ouverture (ligne amenée à
  // l'écran) : ce défilement-là ne ferme pas le menu.
  function defilement() {
    if (performance.now() - ouvertLe > 250) fermerMenu();
  }
  // Défilement de la page (la zone sous la barre bleue) : le menu se ferme.
  $effect(() => {
    const zone = zoneDefilement();
    zone?.addEventListener("scroll", defilement);
    return () => zone?.removeEventListener("scroll", defilement);
  });
</script>

<svelte:window onpointerdown={dehors} onblur={fermer} onresize={fermer} onwheel={fermer} />

{#if menuContextuel.ouvert}
  <div
    class="menu-contextuel"
    popover="manual"
    role="menu"
    tabindex="-1"
    aria-label={menuContextuel.titre || "Actions"}
    bind:this={boite}
    style:left="{position.gauche}px"
    style:top="{position.haut}px"
    onkeydown={clavier}
    oncontextmenu={(e) => e.preventDefault()}
  >
    {#if menuContextuel.titre}<p class="titre" aria-hidden="true">{menuContextuel.titre}</p>{/if}
    {#each menuContextuel.entrees as e, i}
      {#if e === SEPARATEUR}
        <hr />
      {:else}
        <button
          role={e.coche === undefined ? "menuitem" : "menuitemcheckbox"}
          aria-checked={e.coche === undefined ? undefined : !!e.coche}
          tabindex="-1"
          data-index={i}
          class:danger={e.danger}
          class:actif={i === actif}
          disabled={e.desactive}
          title={e.aide || undefined}
          onpointerenter={() => { if (!e.desactive) { actif = i; } }}
          onclick={() => choisir(e)}
        >
          <span class="icone" aria-hidden="true">{#if e.coche}<Icone nom="coche" taille="1em" />{:else if e.icone}<Icone nom={e.icone} taille="1em" />{/if}</span>
          <span class="libelle">{e.libelle}</span>
          {#if e.raccourci}<kbd>{e.raccourci}</kbd>{/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .menu-contextuel {
    position: fixed; z-index: 1000; inset: auto; margin: 0; overflow: visible;
    display: grid; min-width: 13.5rem; max-width: 22rem; padding: 0.3rem;
    border: 1px solid var(--bordure); border-radius: 10px;
    background: var(--surface); color: var(--texte);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.22);
    font-size: 0.9rem; user-select: none;
    animation: ouvrir calc(var(--vitesse) * 0.7) ease-out;
  }
  .menu-contextuel:focus { outline: none; }
  .titre {
    margin: 0.2rem 0.55rem 0.3rem; max-width: 20rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
    font-size: 0.72rem; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--texte-doux);
  }
  button {
    display: flex; align-items: center; gap: 0.5rem; width: 100%; padding: 0.38rem 0.55rem;
    border: 0; border-radius: 6px; background: transparent; color: inherit; box-shadow: none; transform: none;
    font: inherit; text-align: left; cursor: default; white-space: nowrap;
  }
  button.actif:not(:disabled), button:focus-visible { background: color-mix(in srgb, var(--encre) 12%, transparent); outline: none; }
  button:disabled { opacity: 0.45; }
  button.danger { color: var(--crayon); }
  button.danger.actif:not(:disabled) { background: color-mix(in srgb, var(--crayon) 12%, transparent); }
  .icone { width: 1rem; display: inline-grid; place-items: center; flex: none; color: var(--texte-doux); }
  button.danger .icone { color: inherit; }
  .libelle { flex: 1; overflow: hidden; text-overflow: ellipsis; }
  kbd { font: inherit; font-size: 0.78rem; color: var(--texte-doux); margin-left: 1.2rem; }
  hr { border: 0; border-top: 1px solid var(--bordure); margin: 0.3rem 0.2rem; }
  @keyframes ouvrir { from { opacity: 0; transform: translateY(-3px); } to { opacity: 1; transform: none; } }
</style>

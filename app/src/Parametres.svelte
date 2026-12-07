<script>
  import { reglages, appliquer, reinitialiser, TAILLES, THEMES, PALETTE, DENSITES, COLONNES } from "./lib/reglages.svelte.js";
  import ReglagesIa from "./ReglagesIa.svelte";
  import ReglagesAssistant from "./ReglagesAssistant.svelte";
  import ReglagesOcr from "./ReglagesOcr.svelte";
  import ReglagesMcp from "./ReglagesMcp.svelte";
  import ReglagesFichiers from "./ReglagesFichiers.svelte";
  import Journal from "./Journal.svelte";
  import { MODES_NOEL } from "./lib/noel.js";

  let { onfermer = () => {}, version = "", onchercher = () => {} } = $props();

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
    appliquer();
  });

  const personnalisee = $derived(!PALETTE.some(([c]) => c === reglages.accent));
</script>

<div class="entete">
  <h2>Paramètres</h2>
  <button class="mini" onclick={onfermer}><span aria-hidden="true">←</span> Retour</button>
</div>
<p class="aide">Ces réglages sont mémorisés sur ce PC et s'appliquent tout de suite.</p>

<section class="carte">
  <h3>Taille du texte</h3>
  <label class="ligne">
    <select bind:value={reglages.taille} aria-label="Taille du texte">
      {#each TAILLES as t}<option value={t}>{t} %{t === 100 ? " (normale)" : ""}</option>{/each}
    </select>
    <span class="apercu-texte">Aperçu : Courses du samedi <strong class="montant negatif">-42,50 €</strong></span>
  </label>
</section>

<section class="carte">
  <h3>Densité</h3>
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
  <p class="aide">La taille du texte ne change pas : seuls les espaces autour se resserrent.</p>
</section>

<section class="carte">
  <h3>Thème</h3>
  <div class="themes" role="radiogroup" aria-label="Thème">
    {#each THEMES as [code, libelle]}
      <label class="theme" class:choisi={reglages.theme === code}>
        <input type="radio" name="theme" value={code} bind:group={reglages.theme} />
        <span class="vignette {code}" aria-hidden="true"><i></i><i></i><i></i></span>
        {libelle}
      </label>
    {/each}
  </div>
</section>

<section class="carte">
  <h3>Thème de Noël</h3>
  <div class="themes" role="radiogroup" aria-label="Thème de Noël">
    {#each MODES_NOEL as [code, libelle, aide]}
      <label class="theme densite" class:choisi={(reglages.noel ?? "auto") === code}>
        <input type="radio" name="noel" value={code} bind:group={reglages.noel} />
        <strong>{libelle}</strong>
        <small>{aide}</small>
      </label>
    {/each}
  </div>
  <p class="aide">
    Quelques touches discrètes : un bonnet sur le logo, une fine guirlande sous la barre du haut et des flocons
    sur l'écran de démarrage. Le registre, les formulaires et la couleur des montants ne changent pas.
  </p>
</section>

<section class="carte">
  <h3>Couleur d'accent</h3>
  <div class="palette" role="radiogroup" aria-label="Couleur d'accent">
    {#each PALETTE as [couleur, nom]}
      <button
        class="pastille"
        class:choisie={reglages.accent === couleur}
        style="--c: {couleur}"
        role="radio"
        aria-checked={reglages.accent === couleur}
        title={nom}
        aria-label={nom}
        onclick={() => (reglages.accent = couleur)}
      ></button>
    {/each}
    <label class="pastille autre" class:choisie={personnalisee} title="Autre couleur" style="--c: {reglages.accent}">
      <input type="color" bind:value={reglages.accent} aria-label="Autre couleur" />
      <span aria-hidden="true">+</span>
    </label>
  </div>
  <p class="aide">La barre du haut, les boutons principaux et les liens prennent cette couleur.</p>
</section>

<section class="carte">
  <h3>Animations</h3>
  <label class="ligne">
    <input type="checkbox" bind:checked={reglages.animations} />
    Animer les changements d'écran et les menus
  </label>
  <p class="aide">Désactivées automatiquement si Windows demande de réduire les animations.</p>
</section>

<section class="carte">
  <h3>Registre</h3>
  <div class="themes" role="radiogroup" aria-label="Colonnes des montants">
    {#each COLONNES as [code, libelle, aide]}
      <label class="theme densite" class:choisi={reglages.colonnes === code}>
        <input type="radio" name="colonnes" value={code} bind:group={reglages.colonnes} />
        <strong>{libelle}</strong>
        <small>{aide}</small>
      </label>
    {/each}
  </div>
  <label class="ligne"><input type="checkbox" bind:checked={reglages.memo_seconde_ligne} /> Mémo sur une seconde ligne, sous le tiers</label>
  <label class="ligne"><input type="checkbox" bind:checked={reglages.prevision_registre} /> Courbe de prévision du solde au-dessus du registre</label>
</section>

<section class="carte">
  <h3>Barre latérale</h3>
  <label class="ligne">
    <input type="checkbox" checked={reglages.barre === "icones"} onchange={(e) => (reglages.barre = e.currentTarget.checked ? "icones" : "complete")} />
    Réduire la barre latérale à des icônes
  </label>
  <p class="aide">Les comptes et leurs soldes restent à un clic : survolez ou cliquez la barre pour la déplier.</p>
</section>

<button onclick={reinitialiser}>Rétablir les réglages par défaut</button>

<ReglagesIa />
<ReglagesAssistant />
<ReglagesOcr />
<ReglagesMcp />
<ReglagesFichiers />

<section class="carte">
  <h3>Mises à jour</h3>
  <p class="aide">
    Version installée : v{version}. Pointo cherche une nouvelle version à chaque lancement, en arrière-plan ;
    si elle existe, une notification propose de l'installer.
  </p>
  <div class="ligne">
    <button onclick={onchercher}>Rechercher une mise à jour maintenant</button>
    <button class="mini" onclick={() => document.getElementById("journal")?.scrollIntoView({ behavior: "smooth", block: "start" })}>
      Voir les nouveautés
    </button>
  </div>
</section>

<Journal {version} />

<style>
  .entete { display: flex; align-items: baseline; justify-content: space-between; }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.3rem 0 0.8rem; }
  .carte h3 { margin-top: 0; }
  .ligne { display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap; }
  .apercu-texte { color: var(--texte-doux); }
  .themes { display: grid; grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr)); gap: 0.6rem; }
  .theme {
    display: grid; gap: 0.4rem; justify-items: start; cursor: pointer; padding: 0.5rem;
    border: 2px solid var(--bordure); border-radius: 10px;
    transition: border-color var(--vitesse), transform var(--vitesse);
  }
  .theme:hover { transform: translateY(-2px); }
  .theme.choisi { border-color: var(--encre-texte); }
  .theme input { position: absolute; opacity: 0; pointer-events: none; }
  .theme:has(input:focus-visible) { outline: 2px solid var(--encre-texte); outline-offset: 2px; }
  .vignette { display: grid; grid-template-columns: 1fr 2fr; gap: 3px; width: 100%; height: 3.2rem; border-radius: 6px; padding: 4px; box-sizing: border-box; }
  .vignette i:first-child { grid-row: span 2; border-radius: 3px; background: var(--encre); }
  .vignette i { border-radius: 3px; }
  .vignette.clair { background: #f6f7fb; } .vignette.clair i:not(:first-child) { background: #dfe3ef; }
  .vignette.sombre { background: #12151d; } .vignette.sombre i:not(:first-child) { background: #2a3040; }
  .vignette.nuit { background: #000; } .vignette.nuit i:not(:first-child) { background: #444; }
  .vignette.systeme { background: linear-gradient(135deg, #f6f7fb 50%, #12151d 50%); }
  .vignette.systeme i:not(:first-child) { background: #8890a8; }
  .palette { display: flex; flex-wrap: wrap; gap: 0.6rem; align-items: center; }
  .pastille {
    width: 2.2rem; height: 2.2rem; border-radius: 50%; padding: 0; cursor: pointer;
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
  .vignette-densite { display: grid; align-content: start; gap: 3px; padding: 6px; width: 100%; height: 3.2rem; box-sizing: border-box; border: 1px solid var(--bordure); border-radius: 6px; background: var(--papier); }
  .vignette-densite i { display: block; height: 6px; border-radius: 2px; background: var(--bordure); }
  .vignette-densite.confortable { gap: 7px; }
</style>

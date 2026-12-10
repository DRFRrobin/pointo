<script>
  // Journal des modifications (Paramètres) : le CHANGELOG.md du dépôt, intégré à la construction
  // pour être lisible hors ligne. Les versions arrivées depuis la dernière visite sont marquées « Nouveau ».
  import brut from "../../CHANGELOG.md?raw";
  import { lireJournal, nouveautes, enLigne, dateLisible, comparerVersions } from "./lib/journal.js";
  import { langueCourante } from "./lib/traduction.js";

  // titre : false quand la page qui l'accueille porte déjà le titre (Paramètres › Journal).
  let { version = "", titre = true } = $props();

  const CLE = "pointo.journal.vu";
  const journal = lireJournal(brut);

  function lireVue() {
    try {
      return localStorage.getItem(CLE);
    } catch {
      return null;
    }
  }

  // Version vue lors de la visite précédente, lue une seule fois à l'ouverture des Paramètres.
  const vuePrecedente = lireVue();
  const installee = $derived(version || journal[0]?.version || "");
  const nouvelles = $derived(nouveautes(journal, vuePrecedente, installee));

  // On retient la version installée comme vue (sans jamais revenir en arrière).
  $effect(() => {
    if (!installee) return;
    try {
      const vue = localStorage.getItem(CLE);
      if (!vue || comparerVersions(installee, vue) > 0) localStorage.setItem(CLE, installee);
    } catch {
      // Stockage indisponible : rien n'est marqué comme nouveau à la prochaine visite.
    }
  });

  let recherche = $state("");
  let toutAfficher = $state(false);
  const LIMITE = 10;

  const texteVersion = (v) =>
    [v.version, ...v.sections.flatMap((s) => [s.titre, ...s.paragraphes, ...s.elements.flatMap((e) => [e.texte, ...e.sous])])]
      .join(" ")
      .toLocaleLowerCase("fr");
  const index = journal.map(texteVersion);
  const sansAccents = (t) => t.normalize("NFD").replace(/\p{Diacritic}/gu, "");

  const filtrees = $derived.by(() => {
    const q = sansAccents(recherche.trim().toLocaleLowerCase("fr"));
    if (!q) return journal;
    return journal.filter((_, i) => sansAccents(index[i]).includes(q));
  });
  const affichees = $derived(recherche.trim() || toutAfficher ? filtrees : filtrees.slice(0, LIMITE));
  const ouverte = (v) => v.version === installee || nouvelles.has(v.version) || (recherche.trim() && filtrees.length <= 3);
</script>

<section class="carte" id="journal" aria-labelledby={titre ? "journal-titre" : undefined} aria-label={titre ? undefined : "Journal des modifications"}>
  <div class="tete">
    {#if titre}<h3 id="journal-titre">Journal des modifications</h3>{:else}<p class="aide intro-journal">
      Ce qui a changé à chaque version de Pointo.
      {#if nouvelles.size}
        <strong class="resume">{nouvelles.size === 1 ? "1 nouvelle version" : `${nouvelles.size} nouvelles versions`} depuis votre dernière visite.</strong>
      {/if}
    </p>{/if}
    <input type="search" placeholder="Chercher dans le journal" aria-label="Chercher dans le journal" bind:value={recherche} />
  </div>
  {#if titre}<p class="aide">
    Ce qui a changé à chaque version de Pointo.
    {#if nouvelles.size}
      <strong class="resume">{nouvelles.size === 1 ? "1 nouvelle version" : `${nouvelles.size} nouvelles versions`} depuis votre dernière visite.</strong>
    {/if}
  </p>{/if}

  {#if !journal.length}
    <p class="aide">Le journal n'est pas disponible dans cette version.</p>
  {:else if !filtrees.length}
    <p class="aide">Aucune version ne parle de « {recherche.trim()} ».</p>
  {/if}

  {#if langueCourante() !== "fr"}<p class="aide">Le détail des versions est rédigé en français.</p>{/if}

  <div class="versions">
    {#each affichees as v (v.version)}
      <details class="version" class:installee={v.version === installee} open={ouverte(v)}>
        <summary>
          <span class="numero">v{v.version}</span>
          {#if v.date}<span class="date">{dateLisible(v.date)}</span>{/if}
          {#if v.version === installee}<span class="etiquette installee-etiquette">Version installée</span>{/if}
          {#if nouvelles.has(v.version)}<span class="etiquette nouveau">Nouveau</span>{/if}
        </summary>
        <div class="contenu">
          {#each v.sections as s}
            {#if s.titre}<h4>{s.titre}</h4>{/if}
            {#each s.paragraphes as p}<p translate="no">{@html enLigne(p)}</p>{/each}
            {#if s.elements.length}
              <ul translate="no">
                {#each s.elements as e}
                  <li>
                    {@html enLigne(e.texte)}
                    {#if e.sous.length}
                      <ul>{#each e.sous as sous}<li>{@html enLigne(sous)}</li>{/each}</ul>
                    {/if}
                  </li>
                {/each}
              </ul>
            {/if}
          {:else}
            <p class="aide">Pas de détail pour cette version.</p>
          {/each}
        </div>
      </details>
    {/each}
  </div>

  {#if !recherche.trim() && filtrees.length > LIMITE}
    <button class="mini" onclick={() => (toutAfficher = !toutAfficher)}>
      {toutAfficher ? "Afficher moins" : `Afficher les ${filtrees.length - LIMITE} versions plus anciennes`}
    </button>
  {/if}
</section>

<style>
  .carte h3 { margin: 0; }
  .tete { display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap; }
  .tete input { flex: 0 1 16rem; min-width: 10rem; }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.3rem 0 0.8rem; }
  .intro-journal { margin: 0; flex: 1 1 14rem; }
  .resume { color: var(--texte); }
  .versions { display: grid; gap: 0.4rem; margin-bottom: 0.6rem; }
  .version { border: 1px solid var(--bordure); border-radius: 8px; padding: 0 0.75rem; }
  .version.installee { border-color: var(--encre-texte); box-shadow: inset 3px 0 0 var(--encre-texte); }
  summary { cursor: pointer; display: flex; align-items: baseline; gap: 0.6rem; flex-wrap: wrap; padding: 0.5rem 0; }
  summary:focus-visible { outline: 2px solid var(--encre-texte); outline-offset: 2px; border-radius: 4px; }
  .numero { font-weight: 700; font-variant-numeric: tabular-nums; }
  .date { color: var(--texte-doux); font-size: 0.9rem; }
  .etiquette { font-size: 0.75rem; font-weight: 600; padding: 0.05rem 0.5rem; border-radius: 999px; }
  .installee-etiquette { background: var(--encre); color: var(--sur-encre); }
  .nouveau { border: 1px solid var(--succes); color: var(--succes); }
  .contenu { padding-bottom: 0.6rem; line-height: 1.45; }
  .contenu h4 { margin: 0.6rem 0 0.2rem; font-size: 0.95rem; }
  .contenu p { margin: 0.3rem 0; }
  .contenu ul { margin: 0.2rem 0; padding-left: 1.3rem; }
  .contenu li { margin: 0.15rem 0; }
  .contenu :global(code) { font-size: 0.88em; padding: 0 0.25em; border-radius: 4px; background: var(--brume, var(--papier)); }
</style>

<script>
  // Barre latérale façon Money : les grandes zones, puis tous les comptes groupés avec leur
  // solde, puis le patrimoine et « Gérer ». Un clic sur un compte ouvre son registre.
  // Réduite à des icônes (réglage ou fenêtre moyenne), elle se déplie au survol ; en fenêtre
  // étroite, elle s'ouvre en tiroir depuis le bouton menu de la barre du haut.
  import { crossfade, slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import { versionWeb } from "./lib/web.js";
  import Icone from "./Icone.svelte";
  import { chat } from "./lib/discussion.svelte.js";
  import { compteActif, demander } from "./lib/compteActif.svelte.js";
  import { ouvrirMenu } from "./lib/menuContextuel.svelte.js";

  let {
    onglet,
    compteId = null,
    resume = null,
    reduite = false,
    tiroir = false,
    zones = [],
    gerer = [],
    onaller = () => {},
    oncompte = () => {},
    onnouveaucompte = () => {},
    onreduire = () => {},
    ontri = () => {},
    lectureSeule = false,
  } = $props();

  // Clic droit sur un compte : ses actions courantes sans passer par le registre.
  function menuCompte(e, c) {
    const ouvrir = (nom, valeur) => {
      compteActif.id = c.id;
      if (nom) demander(nom, valeur);
      onaller("registre");
    };
    ouvrirMenu(e, [
      { libelle: "Ouvrir le registre", icone: "registre", action: () => oncompte(c.id) },
      "-",
      !lectureSeule && { libelle: "Nouvelle opération", icone: "plus", action: () => ouvrir("saisie") },
      !lectureSeule && { libelle: "Nouveau virement", action: () => ouvrir("saisie", "virement") },
      !lectureSeule && { libelle: c.rapprochement_en_cours ? "Reprendre le rapprochement" : "Rapprocher…", icone: "rapprochement", action: () => ouvrir("rapprocher") },
      !lectureSeule && !versionWeb && { libelle: "Importer un relevé…", icone: "import", action: () => { compteActif.id = c.id; onaller("import"); } },
      "-",
      { libelle: "Gérer les comptes…", icone: "gerer", action: () => onaller("comptes") },
      { libelle: "Trier les comptes…", icone: "trier", action: ouvrirTri },
    ], c.nom);
  }

  // Tri des comptes dans chaque catégorie (enregistré dans le fichier).
  const TRIS = [
    ["manuel", "Ordre personnalisé", "L'ordre choisi dans Gérer › Comptes"],
    ["nom", "Nom (A à Z)", ""],
    ["solde", "Solde (du plus élevé au plus bas)", ""],
    ["type", "Type de compte", ""],
    ["activite", "Dernière opération", "Le compte utilisé le plus récemment en premier"],
  ];
  let triOuvert = $state(false);
  let menuTri = $state(null);
  let boutonTri = $state(null);
  const triActuel = $derived(resume?.tri ?? "manuel");
  const libelleTri = $derived(TRIS.find(([c]) => c === triActuel)?.[1] ?? "");
  function ouvrirTri() {
    triOuvert = !triOuvert;
    if (triOuvert) queueMicrotask(() => menuTri?.querySelector('[aria-checked="true"]')?.focus());
  }
  function fermerTri(rendreFocus = true) {
    triOuvert = false;
    if (rendreFocus) boutonTri?.focus();
  }
  function choisirTri(code) {
    fermerTri();
    if (code !== triActuel) ontri(code);
  }
  function clavierTri(e) {
    const items = [...menuTri.querySelectorAll('[role="menuitemradio"], [role="menuitem"]')];
    const i = items.indexOf(document.activeElement);
    if (e.key === "Escape") { e.preventDefault(); fermerTri(); }
    else if (e.key === "ArrowDown") { e.preventDefault(); items[(i + 1) % items.length]?.focus(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); items[(i - 1 + items.length) % items.length]?.focus(); }
    else if (e.key === "Home") { e.preventDefault(); items[0]?.focus(); }
    else if (e.key === "End") { e.preventDefault(); items.at(-1)?.focus(); }
    else if (e.key === "Tab") fermerTri(false);
  }
  function clicDehors(e) {
    if (triOuvert && !menuTri?.contains(e.target) && !boutonTri?.contains(e.target)) triOuvert = false;
  }

  // Le repère de l'écran ouvert glisse d'une entrée à l'autre.
  const [envoyer, recevoir] = crossfade({ duration: () => duree(220) });

  let gererOuvert = $state(false);
  // « Gérer » est en bas de la barre : sa liste, une fois dépliée, est amenée à l'écran.
  const montrerGerer = (e) => e.currentTarget.scrollIntoView({ block: "nearest", behavior: duree(1) ? "smooth" : "auto" });
  const dansGerer = $derived(gerer.some(([c]) => c === onglet));
  $effect(() => {
    if (dansGerer) gererOuvert = true;
  });
  const badge = $derived(resume?.echeances_a_valider ?? 0);
</script>

<svelte:window onpointerdown={clicDehors} />

{#snippet repere()}
  <span class="repere" aria-hidden="true" in:recevoir={{ key: "repere" }} out:envoyer={{ key: "repere" }}></span>
{/snippet}

<nav class="laterale" class:reduite class:tiroir aria-label="Navigation principale">
  <ul class="zones">
    {#each zones as [code, libelle, icone, raccourci, debut]}
      <li class:debut>
        <button
          class="zone"
          class:actif={onglet === code}
          aria-current={onglet === code ? "page" : undefined}
          title={raccourci ? `${libelle} (${raccourci})` : libelle}
          onclick={() => onaller(code)}
        >
          {#if onglet === code}{@render repere()}{/if}
          <Icone nom={icone} />
          <span class="texte">{libelle}</span>
          {#if code === "assistant" && chat.envoi}
            <span class="ia-travail" title="Pointo prépare une réponse : vous pouvez continuer ailleurs" aria-label="Réponse en cours"></span>
          {:else if code === "assistant" && chat.nonLue}
            <span class="ia-point" title="Nouvelle réponse de Pointo" aria-label="Nouvelle réponse"></span>
          {/if}
          {#if code === "echeances" && badge > 0}
            <span class="badge" class:retard={resume?.echeances_en_retard > 0} title="{badge} échéance{badge > 1 ? 's' : ''} à valider{resume?.echeances_en_retard ? `, dont ${resume.echeances_en_retard} en retard` : ''}">{badge}</span>
          {/if}
        </button>
      </li>
    {/each}
  </ul>

  <div class="comptes" aria-label="Comptes">
    {#if resume?.groupes.length}
      <div class="entete-comptes">
        <span class="titre-groupe">Comptes</span>
        <button
          class="tri"
          class:personnalise={triActuel !== "manuel"}
          bind:this={boutonTri}
          aria-haspopup="menu"
          aria-expanded={triOuvert}
          title="Trier les comptes : {libelleTri}"
          aria-label="Trier les comptes (actuellement : {libelleTri})"
          onclick={ouvrirTri}
        ><Icone nom="trier" taille="0.95em" /><span class="texte-tri">{triActuel === "manuel" ? "Trier" : libelleTri.split(" (")[0]}</span></button>
        {#if triOuvert}
          <!-- svelte-ignore a11y_interactive_supports_focus -->
          <div class="menu-tri" role="menu" aria-label="Trier les comptes" tabindex="-1" bind:this={menuTri} onkeydown={clavierTri}>
            <p class="menu-titre" aria-hidden="true">Trier les comptes</p>
            {#each TRIS as [code, libelle, aide]}
              <button role="menuitemradio" aria-checked={triActuel === code} tabindex="-1" onclick={() => choisirTri(code)} title={aide || undefined}>
                <span class="coche" aria-hidden="true">{#if triActuel === code}<Icone nom="coche" taille="1em" />{/if}</span>
                <span>{libelle}</span>
              </button>
            {/each}
            <hr />
            <button role="menuitem" tabindex="-1" onclick={() => { fermerTri(false); onaller("comptes"); }}>
              <span class="coche" aria-hidden="true"><Icone nom="gerer" taille="1em" /></span>
              <span>Organiser les catégories…</span>
            </button>
          </div>
        {/if}
      </div>
    {/if}
    {#if resume}
      {#each resume.groupes as g (g.id)}
        <div class="groupe">
          <span class="titre-groupe">{g.titre}</span>
          <button class="ajout" title="Nouveau compte" aria-label="Nouveau compte" onclick={onnouveaucompte}><Icone nom="plus" taille="0.95em" /></button>
        </div>
        <ul>
          {#each g.comptes as c (c.id)}
            <li>
              <button
                class="compte"
                class:actif={onglet === "registre" && compteId === c.id}
                aria-current={onglet === "registre" && compteId === c.id ? "page" : undefined}
                title="Ouvrir le registre de {c.nom}"
                onclick={() => oncompte(c.id)}
                oncontextmenu={(e) => menuCompte(e, c)}
              >
                {#if onglet === "registre" && compteId === c.id}{@render repere()}{/if}
                <span class="initiale" aria-hidden="true">{c.nom.slice(0, 1).toUpperCase()}</span>
                <span class="nom"><span translate="no">{c.nom}</span>{#if c.rapprochement_en_cours}<span class="pause" title="Rapprochement en pause"> ◔</span>{/if}</span>
                <span class="solde" class:negatif={c.actuel_centimes < 0}>{c.solde_actuel}</span>
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="vide">Aucun compte.<br /><button class="lien" onclick={onnouveaucompte}>Créer un compte</button></p>
      {/each}
      {#if resume.patrimoine}
        <div class="patrimoine" title="Patrimoine : total de tous les comptes ouverts">
          <span class="texte">Patrimoine</span>
          <strong class:negatif={resume.patrimoine_centimes < 0}>{resume.patrimoine}</strong>
        </div>
      {/if}
    {/if}
  </div>

  <div class="pied">
    <button class="zone" class:contient={dansGerer} aria-expanded={gererOuvert} onclick={() => (gererOuvert = !gererOuvert)} title={gerer.map(([, l]) => l).join(", ")}>
      <Icone nom="gerer" />
      <span class="texte">Gérer</span>
      <span class="chevron" class:ouvert={gererOuvert} aria-hidden="true"><Icone nom="chevron" taille="1.1em" /></span>
    </button>
    {#if gererOuvert}
      <ul class="gerer" transition:slide={{ duration: duree(180) }} onintroend={montrerGerer}>
        {#each gerer as [code, libelle, icone]}
          <li>
            <button class="zone sous" class:actif={onglet === code} aria-current={onglet === code ? "page" : undefined} onclick={() => onaller(code)} title={libelle}>
              {#if onglet === code}{@render repere()}{/if}
              <Icone nom={icone} />
              <span class="texte">{libelle}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if !tiroir}
      <button class="zone reduire" onclick={onreduire} title={reduite ? "Déplier la barre latérale" : "Réduire la barre latérale"} aria-label={reduite ? "Déplier la barre latérale" : "Réduire la barre latérale"}>
        <Icone nom={reduite ? "deplier" : "reduire"} />
        <span class="texte">Réduire</span>
      </button>
    {/if}
  </div>
</nav>

<style>
  .laterale {
    position: sticky;
    top: 0;
    height: calc(100vh - var(--haut-bandeau));
    width: var(--largeur-barre);
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    padding: 0.6rem 0 0.4rem;
    overflow-y: auto;
    overflow-x: hidden;
    background: var(--lateral, color-mix(in srgb, var(--encre) 5%, var(--papier)));
    border-right: 1px solid var(--bordure);
    z-index: 30;
    scrollbar-width: thin;
    transition: width var(--vitesse) ease-out, box-shadow var(--vitesse);
  }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: minmax(0, 1fr); gap: 1px; }
  button.zone, button.compte {
    position: relative;
    isolation: isolate;
    width: 100%;
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.38rem 0.9rem;
    border: 0;
    border-radius: 0;
    background: transparent;
    color: var(--texte);
    font: inherit;
    text-align: left;
    box-shadow: none;
    transform: none;
    cursor: pointer;
    white-space: nowrap;
  }
  button.zone:hover, button.compte:hover { background: color-mix(in srgb, var(--encre) 9%, transparent); }
  button.actif { color: var(--encre-texte); font-weight: 600; }
  button.contient { color: var(--encre-texte); }
  .repere {
    position: absolute; inset: 0; z-index: -1;
    background: color-mix(in srgb, var(--encre) 15%, transparent); box-shadow: inset 3px 0 0 var(--encre);
  }
  li.debut { margin-top: 0.35rem; padding-top: 0.35rem; border-top: 1px solid color-mix(in srgb, var(--bordure) 70%, transparent); }
  .texte, .nom { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .badge {
    min-width: 1.2rem; height: 1.2rem; padding: 0 0.3rem; box-sizing: border-box; border-radius: 999px;
    background: var(--encre); color: var(--sur-encre); font-size: 0.72rem; font-weight: 700;
    display: inline-grid; place-items: center;
  }
  .ia-travail {
    width: 0.8rem; height: 0.8rem; box-sizing: border-box; border-radius: 50%; flex: none;
    border: 2px solid color-mix(in srgb, var(--encre-texte) 25%, transparent); border-top-color: var(--encre-texte);
    animation: ia-tourner 0.9s linear infinite;
  }
  .ia-point { width: 0.55rem; height: 0.55rem; border-radius: 50%; background: var(--encre-texte); flex: none; box-shadow: 0 0 0 3px color-mix(in srgb, var(--encre) 18%, transparent); }
  @keyframes ia-tourner { to { transform: rotate(360deg); } }
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) :is(.ia-travail, .ia-point) { position: absolute; margin-left: 0.9rem; margin-top: -0.9rem; }
  .badge.retard { background: var(--crayon); color: var(--surface); }
  .comptes { display: grid; grid-template-columns: minmax(0, 1fr); gap: 0.1rem; align-content: start; flex: 1; }
  .groupe {
    display: flex; align-items: center; justify-content: space-between;
    padding: 0.55rem 0.6rem 0.15rem 0.9rem;
    font-size: 0.7rem; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--texte-doux);
  }
  .titre-groupe { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .entete-comptes {
    position: relative; display: flex; align-items: center; justify-content: space-between; gap: 0.4rem;
    margin-top: 0.3rem; padding: 0.35rem 0.6rem 0 0.9rem; border-top: 1px solid var(--bordure);
    font-size: 0.7rem; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--texte-doux);
  }
  button.tri {
    display: inline-flex; align-items: center; gap: 0.3rem; max-width: 60%;
    padding: 0.15rem 0.4rem; border: 1px solid transparent; border-radius: 6px; background: transparent;
    color: var(--texte-doux); box-shadow: none; transform: none; font: inherit; font-size: 0.72rem;
    letter-spacing: 0; text-transform: none; font-weight: 500; cursor: pointer;
  }
  button.tri:hover, button.tri[aria-expanded="true"] { background: color-mix(in srgb, var(--encre) 12%, transparent); color: var(--texte); }
  button.tri.personnalise { color: var(--encre-texte); border-color: color-mix(in srgb, var(--encre) 35%, transparent); }
  .texte-tri { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .menu-tri {
    position: absolute; top: calc(100% + 0.25rem); left: 0.5rem; right: 0.5rem; z-index: 40;
    display: grid; padding: 0.3rem; border: 1px solid var(--bordure); border-radius: 10px;
    background: var(--surface); box-shadow: 0 10px 28px rgba(0, 0, 0, 0.22);
    text-transform: none; letter-spacing: 0; font-weight: 400; font-size: 0.9rem; color: var(--texte);
  }
  .menu-titre { margin: 0.2rem 0.55rem 0.3rem; font-size: 0.72rem; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--texte-doux); }
  .menu-tri button {
    display: flex; align-items: center; gap: 0.5rem; width: 100%; padding: 0.4rem 0.55rem;
    border: 0; border-radius: 6px; background: transparent; color: inherit; box-shadow: none; transform: none;
    font: inherit; text-align: left; cursor: pointer; white-space: normal;
  }
  .menu-tri button:hover, .menu-tri button:focus-visible { background: color-mix(in srgb, var(--encre) 12%, transparent); outline: none; }
  .menu-tri button[aria-checked="true"] { color: var(--encre-texte); font-weight: 600; }
  .menu-tri .coche { width: 1rem; display: inline-grid; place-items: center; flex: none; }
  .menu-tri hr { border: 0; border-top: 1px solid var(--bordure); margin: 0.3rem 0.2rem; }
  button.ajout {
    padding: 0.1rem 0.25rem; border: 0; background: transparent; color: var(--texte-doux); box-shadow: none;
    transform: none; border-radius: 4px; line-height: 1; opacity: 0.6;
  }
  button.ajout:hover { opacity: 1; background: color-mix(in srgb, var(--encre) 12%, transparent); }
  button.compte { padding-left: 1.2rem; gap: 0.5rem; font-size: 0.93rem; }
  .solde { flex: none; font-variant-numeric: tabular-nums; color: var(--texte-doux); font-size: 0.88rem; }
  button.compte.actif .solde { color: var(--texte); }
  .negatif { color: var(--crayon) !important; }
  /* Fond teinté du compte ouvert : rouge un peu renforcé pour rester lisible. */
  button.compte.actif .negatif { color: color-mix(in srgb, var(--crayon) 85%, var(--texte)) !important; }
  .initiale {
    display: none; width: 1.6rem; height: 1.6rem; border-radius: 6px; flex: none;
    background: color-mix(in srgb, var(--encre) 14%, var(--surface)); color: var(--encre-texte);
    font-weight: 700; font-size: 0.8rem; place-items: center;
  }
  .pause { color: var(--texte-doux); }
  .patrimoine {
    display: flex; gap: 0.5rem; align-items: baseline; margin: 0.4rem 0.9rem 0; padding-top: 0.5rem;
    border-top: 1px solid var(--bordure); font-size: 0.93rem; font-variant-numeric: tabular-nums;
  }
  .vide { padding: 0 0.9rem; color: var(--texte-doux); font-size: 0.9rem; }
  .pied { border-top: 1px solid var(--bordure); padding-top: 0.3rem; display: grid; gap: 1px; }
  .sous { padding-left: 1.6rem !important; font-size: 0.93rem; }
  .chevron { display: grid; color: var(--texte-doux); transition: rotate var(--vitesse); }
  .chevron.ouvert { rotate: 180deg; }
  .reduire { color: var(--texte-doux) !important; font-size: 0.9rem; }

  /* Réduite : seulement les icônes et les initiales des comptes ; elle se déplie au survol ou
     au clavier, par-dessus le contenu. :focus-visible (et non :focus-within) : après un clic à
     la souris, le bouton garde le focus et la barre restait dépliée sur le registre. */
  .laterale.reduite { width: var(--largeur-barre-reduite); }
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .texte,
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .nom,
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .solde,
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .chevron,
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .patrimoine,
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .titre-groupe,
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .ajout,
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .entete-comptes,
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .vide { display: none; }
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .initiale { display: inline-grid; }
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .groupe { padding: 0.3rem 0; border-top: 1px solid var(--bordure); margin: 0.2rem 0.6rem; }
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) button.compte { padding-left: 0.9rem; }
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .badge { position: absolute; margin-left: 0.8rem; margin-top: -1rem; transform: scale(0.85); }
  .laterale.reduite:not(:hover):not(:has(:focus-visible)) .sous { padding-left: 0.9rem !important; }
  .laterale.reduite:hover, .laterale.reduite:has(:focus-visible) {
    width: var(--largeur-barre);
    margin-right: calc(var(--largeur-barre-reduite) - var(--largeur-barre));
    box-shadow: 8px 0 24px rgba(0, 0, 0, 0.18);
  }

  /* Tiroir (fenêtre étroite) : posé par-dessus la page, sous la barre du haut. */
  .laterale.tiroir {
    position: fixed;
    left: 0;
    top: var(--haut-bandeau);
    width: min(18rem, 86vw);
    box-shadow: 12px 0 32px rgba(0, 0, 0, 0.3);
  }
</style>

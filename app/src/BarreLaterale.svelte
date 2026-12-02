<script>
  // Barre latérale façon Money : les grandes zones, puis tous les comptes groupés avec leur
  // solde, puis le patrimoine et « Gérer ». Un clic sur un compte ouvre son registre.
  // Réduite à des icônes (réglage ou fenêtre moyenne), elle se déplie au survol ; en fenêtre
  // étroite, elle s'ouvre en tiroir depuis le bouton menu de la barre du haut.
  import Icone from "./Icone.svelte";
  import { chat } from "./lib/discussion.svelte.js";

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
  } = $props();

  let gererOuvert = $state(false);
  const dansGerer = $derived(gerer.some(([c]) => c === onglet));
  $effect(() => {
    if (dansGerer) gererOuvert = true;
  });
  const badge = $derived(resume?.echeances_a_valider ?? 0);
</script>

<nav class="laterale" class:reduite class:tiroir aria-label="Navigation principale">
  <ul class="zones">
    {#each zones as [code, libelle, icone, raccourci]}
      <li>
        <button
          class="zone"
          class:actif={onglet === code}
          aria-current={onglet === code ? "page" : undefined}
          title={raccourci ? `${libelle} (${raccourci})` : libelle}
          onclick={() => onaller(code)}
        >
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
    {#if resume}
      {#each resume.groupes as g (g.code)}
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
              >
                <span class="initiale" aria-hidden="true">{c.nom.slice(0, 1).toUpperCase()}</span>
                <span class="nom">{c.nom}{#if c.rapprochement_en_cours}<span class="pause" title="Rapprochement en pause"> ◔</span>{/if}</span>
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
    <button class="zone" class:actif={dansGerer} aria-expanded={gererOuvert} onclick={() => (gererOuvert = !gererOuvert)} title="Comptes, catégories et tiers, règles, devises, exports">
      <Icone nom="gerer" />
      <span class="texte">Gérer</span>
      <span class="chevron" aria-hidden="true">{gererOuvert ? "▴" : "▾"}</span>
    </button>
    {#if gererOuvert}
      <ul class="gerer">
        {#each gerer as [code, libelle, icone]}
          <li>
            <button class="zone sous" class:actif={onglet === code} aria-current={onglet === code ? "page" : undefined} onclick={() => onaller(code)} title={libelle}>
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
    top: var(--hauteur-barre);
    height: calc(100vh - var(--hauteur-barre));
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
  button.actif {
    background: color-mix(in srgb, var(--encre) 15%, transparent);
    box-shadow: inset 3px 0 0 var(--encre);
    color: var(--encre-texte);
    font-weight: 600;
  }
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
  .badge.retard { background: var(--crayon); color: #fff; }
  .comptes { display: grid; grid-template-columns: minmax(0, 1fr); gap: 0.1rem; align-content: start; flex: 1; }
  .groupe {
    display: flex; align-items: center; justify-content: space-between;
    padding: 0.55rem 0.6rem 0.15rem 0.9rem;
    font-size: 0.7rem; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--texte-doux);
  }
  .titre-groupe { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  button.ajout {
    padding: 0.1rem 0.25rem; border: 0; background: transparent; color: var(--texte-doux); box-shadow: none;
    transform: none; border-radius: 4px; line-height: 1; opacity: 0.6;
  }
  button.ajout:hover { opacity: 1; background: color-mix(in srgb, var(--encre) 12%, transparent); }
  button.compte { padding-left: 1.2rem; gap: 0.5rem; font-size: 0.93rem; }
  .solde { flex: none; font-variant-numeric: tabular-nums; color: var(--texte-doux); font-size: 0.88rem; }
  button.compte.actif .solde { color: var(--texte); }
  .negatif { color: var(--crayon) !important; }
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
  .chevron { font-size: 0.75rem; color: var(--texte-doux); }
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
    top: var(--hauteur-barre);
    width: min(18rem, 86vw);
    box-shadow: 12px 0 32px rgba(0, 0, 0, 0.3);
  }
</style>

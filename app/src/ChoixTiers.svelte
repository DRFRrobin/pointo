<script>
  import { basBandeau } from "./lib/bandeauModal.js";
  import { optionsTiers, tiersCorrespondant } from "./lib/choixTiers.js";
  // Champ Tiers avec la même liste que le choix de catégorie : à l'ouverture, les tiers déjà
  // employés sur le compte (ceux des opérations pointées en tête) ; on tape quelques lettres
  // (« soc »), la liste se réduit, accents et majuscules ignorés ; flèches (ou Tab / Maj+Tab une
  // fois la liste parcourue) puis Entrée. Un nom nouveau reste possible : il suffit de le taper.
  // Les variantes d'écriture d'un même tiers n'apparaissent qu'une fois, sous leur meilleure forme,
  // et le texte tapé (« societe generale ») prend cette forme en quittant le champ.
  // `onchoix(tiers)` : un tiers connu vient d'être choisi (pour préremplir catégorie, montant…).
  let {
    tiers = [],
    value = $bindable(""),
    placeholder = "",
    ariaLabel = "Tiers",
    disabled = false,
    onchoix = () => {},
    onchange = () => {}, // texte modifié à la main puis champ quitté (événement change natif)
  } = $props();

  const id = `choix-tiers-${Math.random().toString(36).slice(2, 9)}`;
  let champ = $state();
  let ouvert = $state(false);
  let actif = $state(-1);
  let saisi = $state(false);
  let parcours = $state(false);
  let liste = $state();

  const options = $derived(ouvert ? optionsTiers(tiers, value ?? "", saisi) : []);

  let place = $state("");
  function placer() {
    if (!champ) return;
    const r = champ.getBoundingClientRect();
    const dessous = window.innerHeight - r.bottom;
    // Au-dessus du champ, la liste s'arrête au bandeau du haut, qui reste toujours visible.
    const dessus = r.top - basBandeau();
    const haut = Math.min(256, Math.max(dessous, dessus) - 8);
    place = dessous >= 200 || dessous >= dessus
      ? `top:${r.bottom + 2}px;left:${r.left}px;min-width:${r.width}px;max-height:${haut}px`
      : `bottom:${window.innerHeight - r.top + 2}px;left:${r.left}px;min-width:${r.width}px;max-height:${haut}px`;
  }
  $effect(() => {
    if (!ouvert) return;
    placer();
    window.addEventListener("scroll", placer, true);
    window.addEventListener("resize", placer);
    return () => {
      window.removeEventListener("scroll", placer, true);
      window.removeEventListener("resize", placer);
    };
  });

  function ouvrir() {
    if (disabled || ouvert) return;
    ouvert = true;
    saisi = false;
    parcours = false;
    // Le tiers déjà saisi est surligné ; sinon rien (Entrée ne choisit pas au hasard).
    actif = options.findIndex((o) => !o.nouveau && tiersCorrespondant([o], value));
    champ?.select();
  }

  /** Ferme la liste ; un texte qui désigne un tiers connu prend sa forme retenue. */
  function fermer() {
    const avant = value;
    ouvert = false;
    saisi = false;
    parcours = false;
    actif = -1;
    const t = tiersCorrespondant(tiers, avant);
    if (t && t.nom !== avant) {
      value = t.nom;
      onchoix(t);
    }
  }

  function choisir(o) {
    if (!o) return;
    value = o.nom;
    ouvert = false;
    saisi = false;
    parcours = false;
    actif = -1;
    if (!o.nouveau) onchoix(o);
  }

  function montrerActif() {
    document.getElementById(`${id}-${actif}`)?.scrollIntoView({ block: "nearest" });
  }

  function clic() {
    if (disabled) return;
    ouvrir();
    parcours = true;
  }

  function quitter(e) {
    if (liste && e.relatedTarget && liste.contains(e.relatedTarget)) {
      champ?.focus();
      return;
    }
    setTimeout(() => { if (document.activeElement !== champ && ouvert) fermer(); }, 0);
  }

  function frappe() {
    if (!ouvert) ouvrir();
    saisi = true;
    parcours = true;
    actif = 0;
  }

  /** Indice suivant (flèches, Tab), en bouclant ; depuis « rien », la première ou la dernière. */
  function deplacer(arriere) {
    const n = options.length;
    if (!n) return;
    actif = actif < 0 ? (arriere ? n - 1 : 0) : (actif + (arriere ? n - 1 : 1)) % n;
    montrerActif();
  }

  function touche(e) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!ouvert) return ouvrir();
      parcours = true;
      deplacer(e.key === "ArrowUp");
    } else if (e.key === "Enter") {
      if (!ouvert) return; // Entrée sans liste ouverte : laisse valider le formulaire.
      const o = options[actif];
      // Rien de surligné, ou le tiers déjà saisi : Entrée garde le texte et valide le formulaire.
      if (!o || (!saisi && o.nom === value)) return fermer();
      e.preventDefault();
      e.stopPropagation();
      choisir(o);
    } else if (e.key === "Tab") {
      if (!ouvert || !parcours || !options.length) {
        if (ouvert) fermer(); // Tab passe au champ suivant, en gardant le texte.
        return;
      }
      e.preventDefault();
      deplacer(e.shiftKey);
    } else if (e.key === "Escape") {
      if (ouvert) {
        e.preventDefault();
        e.stopPropagation();
        fermer(); // Le texte tapé reste.
      }
    }
  }
</script>

<div class="choix-tiers">
  <input
    bind:this={champ}
    bind:value
    {placeholder}
    {disabled}
    role="combobox"
    aria-label={ariaLabel}
    aria-expanded={ouvert && options.length > 0}
    aria-controls="{id}-liste"
    aria-autocomplete="list"
    aria-activedescendant={ouvert && actif >= 0 && options.length ? `${id}-${actif}` : undefined}
    autocomplete="off"
    spellcheck="false"
    onfocus={ouvrir}
    onclick={clic}
    oninput={frappe}
    onkeydown={touche}
    onblur={quitter}
    {onchange}
  />
  {#if ouvert && options.length}
    <ul
      bind:this={liste}
      id="{id}-liste"
      role="listbox"
      aria-label={ariaLabel}
      tabindex="-1"
      style={place}
      onmousedown={(e) => e.preventDefault()}
    >
      {#each options as o, i (o.nouveau ? "+" : o.nom)}
        {#if o.groupe}<li class="groupe" role="presentation">{o.groupe}</li>{/if}
        <li
          id="{id}-{i}"
          role="option"
          aria-selected={i === actif}
          class:actif={i === actif}
          class:choisie={!o.nouveau && o.nom === value}
          class:nouveau={o.nouveau}
          title={o.variantes?.length ? `Aussi écrit : ${o.variantes.join(", ")}` : undefined}
          onmousedown={(e) => { e.preventDefault(); choisir(o); }}
          onmousemove={() => (actif = i)}
        >{#if o.nouveau}Nouveau tiers « {o.nom} »{:else}{o.nom}{/if}</li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  /* Même apparence que la liste des catégories (ChoixCategorie.svelte). */
  .choix-tiers { position: relative; min-width: 9rem; }
  input { width: 100%; box-sizing: border-box; text-overflow: ellipsis; }
  ul {
    position: fixed; z-index: 60; width: max-content; max-width: 26rem; box-sizing: border-box; overflow-y: auto; margin: 0; padding: 0.25rem; list-style: none;
    background: var(--surface); color: var(--texte); border: 1px solid var(--bordure); border-radius: 8px;
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.18);
  }
  li[role="option"] { padding: 0.25rem 0.5rem; border-radius: 6px; cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  li.actif { background: color-mix(in srgb, var(--encre) 16%, transparent); }
  li.choisie { font-weight: 600; }
  li.nouveau { color: var(--texte-doux); font-style: italic; }
  li.groupe {
    padding: 0.35rem 0.5rem 0.15rem; font-size: 0.75rem; font-weight: 600; text-transform: uppercase;
    letter-spacing: 0.04em; color: var(--texte-doux);
  }
</style>

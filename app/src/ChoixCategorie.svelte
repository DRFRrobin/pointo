<script>
  import { basBandeau } from "./lib/bandeauModal.js";
  import { indiceApresTab } from "./lib/choixCategorie.js";
  // Choix d'une catégorie au clavier : on tape quelques lettres (« cour »), la liste se réduit
  // aux catégories qui les contiennent, les plus utilisées en tête ; flèches (ou Tab / Maj+Tab
  // une fois la liste ouverte d'un clic ou parcourue) puis Entrée.
  // Remplace la longue liste déroulante dans le registre, l'import, les tickets et les échéances.
  // Avec `comptes` (lignes de ventilation), on peut aussi choisir « → compte » : la ligne vire
  // alors sa part vers ce compte (`compte`), sans catégorie.
  let {
    categories = [],
    comptes = [],
    compte = $bindable(),
    value = $bindable(null),
    vide = "— sans catégorie —",
    placeholder = "Catégorie",
    ariaLabel = "Catégorie",
    disabled = false,
    onchange = () => {},
  } = $props();

  const id = `choix-categorie-${Math.random().toString(36).slice(2, 9)}`;
  let champ = $state();
  let texte = $state("");
  let ouvert = $state(false);
  let actif = $state(0);
  let saisi = $state(false); // l'utilisateur a tapé depuis l'ouverture
  // La liste a été ouverte d'un clic, ou parcourue (frappe, flèches) : Tab s'y déplace alors au
  // lieu de passer au champ suivant.
  let parcours = $state(false);
  let liste = $state();

  const versComptes = $derived(comptes.map((c) => ({ id: `compte:${c.id}`, compte: c.id, libelle: `→ ${c.nom}`, usages: 0 })));
  const elements = $derived([...categories, ...versComptes]);
  const cle = $derived(compte != null ? `compte:${compte}` : value);
  const libelleDe = (v) => elements.find((c) => c.id === v)?.libelle ?? "";
  // Le champ affiche la catégorie choisie tant qu'on ne tape pas.
  $effect(() => {
    if (!ouvert) texte = libelleDe(cle);
  });

  const normal = (s) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
  const POPULAIRES = 6;

  /** Options affichées : { id, libelle, groupe? } ; null = « sans catégorie ». */
  const options = $derived.by(() => {
    const q = saisi ? normal(texte.trim()) : "";
    if (!q) {
      const populaires = [...categories].filter((c) => c.usages > 0).sort((a, b) => b.usages - a.usages).slice(0, POPULAIRES);
      const ids = new Set(populaires.map((c) => c.id));
      return [
        { id: null, libelle: vide },
        ...populaires.map((c, i) => ({ ...c, groupe: i === 0 ? "Les plus utilisées" : null })),
        ...categories.filter((c) => !ids.has(c.id)).map((c, i) => ({ ...c, groupe: i === 0 && populaires.length ? "Toutes" : null })),
        ...versComptes.map((c, i) => ({ ...c, groupe: i === 0 ? "Virement vers un compte" : null })),
      ];
    }
    const mots = q.split(/\s+/);
    return elements
      .map((c) => {
        const l = normal(c.libelle);
        if (!mots.every((m) => l.includes(m))) return null;
        // Un mot qui commence par la saisie passe devant une simple inclusion.
        const debut = mots.every((m) => l.startsWith(m) || l.includes(` ${m}`) || l.includes(`:${m}`));
        return { c, score: (debut ? 1_000_000 : 0) + (c.usages ?? 0) };
      })
      .filter(Boolean)
      .sort((a, b) => b.score - a.score)
      .map(({ c }) => c);
  });

  // La liste est placée en position fixe : un tableau (overflow: hidden) ne la coupe pas.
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
    const i = options.findIndex((o) => o.id === cle);
    actif = Math.max(0, i);
    champ?.select();
  }

  function fermer() {
    ouvert = false;
    saisi = false;
    parcours = false;
    texte = libelleDe(cle);
  }

  function choisir(o) {
    if (!o) return;
    const change = o.id !== cle;
    if (o.compte != null) {
      compte = o.compte;
      value = null;
    } else {
      value = o.id;
      compte = null;
    }
    fermer();
    if (change) onchange(o.id);
  }

  function montrerActif() {
    document.getElementById(`${id}-${actif}`)?.scrollIntoView({ block: "nearest" });
  }

  function clic() {
    if (disabled) return;
    ouvrir();
    parcours = true;
  }

  // Un clic dans la liste (sur sa barre de défilement notamment) ne doit pas la fermer : la
  // liste défilante peut prendre le focus, on le rend au champ.
  function quitter(e) {
    if (liste && e.relatedTarget && liste.contains(e.relatedTarget)) {
      champ?.focus();
      return;
    }
    setTimeout(() => { if (document.activeElement !== champ) fermer(); }, 0);
  }

  function frappe() {
    if (!ouvert) ouvrir();
    saisi = true;
    parcours = true;
    actif = 0;
  }

  function touche(e) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!ouvert) return ouvrir();
      parcours = true;
      const n = options.length;
      if (!n) return;
      actif = (actif + (e.key === "ArrowDown" ? 1 : n - 1)) % n;
      montrerActif();
    } else if (e.key === "Enter") {
      if (!ouvert) return; // Entrée sans liste ouverte : laisse valider la ligne (registre).
      // Liste ouverte par le seul passage du curseur : Entrée garde la catégorie et valide la ligne.
      if (!saisi && options[actif]?.id === cle) return fermer();
      e.preventDefault();
      e.stopPropagation();
      choisir(options[actif]);
    } else if (e.key === "Tab") {
      const i = indiceApresTab({ ouvert, parcours, actif, n: options.length, arriere: e.shiftKey });
      if (i === null) {
        if (ouvert) fermer(); // Tab passe au champ suivant, sans changer la catégorie.
        return;
      }
      e.preventDefault();
      actif = i;
      montrerActif();
    } else if (e.key === "Escape") {
      if (ouvert) {
        e.preventDefault();
        e.stopPropagation();
        fermer();
      }
    }
  }
</script>

<div class="choix-categorie">
  <input
    bind:this={champ}
    bind:value={texte}
    {placeholder}
    {disabled}
    role="combobox"
    aria-label={ariaLabel}
    aria-expanded={ouvert}
    aria-controls="{id}-liste"
    aria-autocomplete="list"
    aria-activedescendant={ouvert && options.length ? `${id}-${actif}` : undefined}
    autocomplete="off"
    spellcheck="false"
    onfocus={ouvrir}
    onclick={clic}
    oninput={frappe}
    onkeydown={touche}
    onblur={quitter}
  />
  {#if ouvert}
    <ul
      bind:this={liste}
      id="{id}-liste"
      role="listbox"
      aria-label={ariaLabel}
      tabindex="-1"
      style={place}
      onmousedown={(e) => e.preventDefault()}
    >
      {#each options as o, i (o.id ?? "vide")}
        {#if o.groupe}<li class="groupe" role="presentation">{o.groupe}</li>{/if}
        <li
          id="{id}-{i}"
          role="option"
          aria-selected={i === actif}
          class:actif={i === actif}
          class:choisie={o.id === cle}
          class:vide={o.id === null}
          onmousedown={(e) => { e.preventDefault(); choisir(o); }}
          onmousemove={() => (actif = i)}
        >{o.libelle}</li>
      {:else}
        <li class="aucune" role="presentation">Aucune catégorie ne contient « {texte.trim()} »</li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .choix-categorie { position: relative; min-width: 9rem; }
  input { width: 100%; box-sizing: border-box; text-overflow: ellipsis; }
  ul {
    position: fixed; z-index: 60; width: max-content; max-width: 26rem; box-sizing: border-box; overflow-y: auto; margin: 0; padding: 0.25rem; list-style: none;
    background: var(--surface); color: var(--texte); border: 1px solid var(--bordure); border-radius: 8px;
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.18);
  }
  li[role="option"] { padding: 0.25rem 0.5rem; border-radius: 6px; cursor: pointer; white-space: nowrap; }
  li.actif { background: color-mix(in srgb, var(--encre) 16%, transparent); }
  li.choisie { font-weight: 600; }
  li.vide, li.aucune { color: var(--texte-doux); }
  li.aucune { padding: 0.3rem 0.5rem; white-space: normal; }
  li.groupe {
    padding: 0.35rem 0.5rem 0.15rem; font-size: 0.75rem; font-weight: 600; text-transform: uppercase;
    letter-spacing: 0.04em; color: var(--texte-doux);
  }
</style>

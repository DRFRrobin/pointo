<script>
  import { untrack } from "svelte";
  // Montant avec un choix Débit / Crédit : on tape le montant sans signe et on choisit le sens.
  // La valeur liée reste signée comme avant (« -12,50 » pour un débit, « 12,50 » pour un crédit).
  // Au clavier, dans le champ : « - » choisit Débit, « + » choisit Crédit. Un signe tapé ou collé
  // devant le montant est aussi compris.
  let {
    value = $bindable(""),
    defaut = "debit",
    disabled = false,
    placeholder = "12,50",
    size = undefined,
    label = "Montant",
    onchange = () => {},
  } = $props();

  const SENS = { debit: "Débit", credit: "Crédit" };

  function lire(v) {
    const t = String(v ?? "").trim();
    if (t.startsWith("-") || t.startsWith("−")) return { sens: "debit", texte: t.slice(1).trim() };
    if (t.startsWith("+")) return { sens: "credit", texte: t.slice(1).trim() };
    return { sens: t ? "credit" : null, texte: t };
  }
  const composer = (sens, texte) => (texte.trim() ? (sens === "debit" ? "-" : "") + texte.trim() : "");

  // Valeur de départ ; les changements suivants passent par l'effet ci-dessous.
  const depart = untrack(() => ({ ...lire(value), defaut }));
  let sens = $state(depart.sens ?? depart.defaut);
  let texte = $state(depart.texte);

  // Valeur changée de l'extérieur (opération chargée, ticket lu par l'IA…) : on la relit.
  $effect(() => {
    const v = value ?? "";
    untrack(() => {
      if (v === composer(sens, texte)) return;
      const l = lire(v);
      texte = l.texte;
      if (l.sens) sens = l.sens;
    });
  });

  function publier() {
    const v = composer(sens, texte);
    if (v !== value) value = v;
  }

  // `onchange` suit l'événement « change » du champ (fin de saisie) et chaque changement de sens.
  function choisir(s) {
    if (disabled || s === sens) return;
    sens = s;
    publier();
    onchange(value);
  }

  function saisie(e) {
    texte = e.currentTarget.value;
    const l = lire(texte);
    if (l.sens && l.texte !== texte) {
      sens = l.sens;
      texte = l.texte;
    }
    publier();
  }

  function touche(e) {
    if (e.key === "-" || e.key === "+") {
      e.preventDefault();
      choisir(e.key === "-" ? "debit" : "credit");
    }
  }
</script>

<span class="montant-sens" class:credit={sens === "credit"}>
  <span class="sens" role="radiogroup" aria-label="Sens de l'opération">
    {#each Object.entries(SENS) as [cle, libelle]}
      <button
        type="button"
        role="radio"
        aria-checked={sens === cle}
        class={cle}
        class:choisi={sens === cle}
        {disabled}
        title={cle === "debit" ? "Débit : argent qui sort (touche -)" : "Crédit : argent qui entre (touche +)"}
        onclick={() => choisir(cle)}
      >{libelle}</button>
    {/each}
  </span>
  <input
    class="montant"
    bind:value={texte}
    oninput={saisie}
    onchange={() => onchange(value)}
    onkeydown={touche}
    {disabled}
    {placeholder}
    {size}
    inputmode="decimal"
    aria-label="{label} ({SENS[sens].toLowerCase()})"
  />
</span>

<style>
  .montant-sens { display: inline-flex; align-items: stretch; gap: 0.3rem; min-width: 0; }
  .montant-sens input { flex: 1 1 auto; min-width: 5rem; text-align: right; color: var(--crayon); }
  .montant-sens.credit input { color: var(--succes); }
  .sens { display: inline-flex; flex: none; border: 1px solid var(--bordure); border-radius: 6px; overflow: hidden; }
  .sens button {
    border: 0; border-radius: 0; margin: 0; padding: 0.15rem 0.5rem; font-size: 0.85rem; font-weight: 500;
    background: transparent; color: var(--texte-doux); cursor: pointer;
  }
  .sens button + button { border-left: 1px solid var(--bordure); }
  .sens button.debit.choisi { background: color-mix(in srgb, var(--crayon) 14%, transparent); color: var(--crayon); font-weight: 600; }
  .sens button.credit.choisi { background: color-mix(in srgb, var(--succes) 16%, transparent); color: var(--succes); font-weight: 600; }
  /* Le groupe coupe ce qui dépasse (coins arrondis) : le contour de focus se dessine à l'intérieur. */
  .sens button:focus-visible { outline-offset: -3px; border-radius: 4px; }
  .sens button:disabled { cursor: default; opacity: 0.6; }
</style>

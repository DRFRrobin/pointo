<script>
  import { appareil } from "./lib/appareil.svelte.js";
  import { sansDoublon } from "./lib/garde.js";
  // Formulaire de saisie ancré sous le registre, comme dans Money : des onglets Dépense,
  // Recette, Virement, Ventilée (Alt+D / Alt+R / Alt+V / Alt+E), une ligne de champs, Entrée pour
  // enregistrer. Une ligne choisie dans le registre s'y charge pour être corrigée ; Échap revient à
  // une nouvelle saisie. Raccourcis : + / − / T et Page préc. / suiv. dans la date, petits calculs
  // dans le montant (« 12,50+3,20 »). Après Entrée, le curseur revient sur la date.
  // Pas de champ N° (numéro de chèque) : le numéro d'une opération importée ou saisie avant la
  // v0.1.88 reste dans f.numero et est renvoyé tel quel à l'enregistrement.
  import { untrack } from "svelte";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import ChoixCategorie from "./ChoixCategorie.svelte";
  import ChoixTiers from "./ChoixTiers.svelte";
  import {
    aujourdHui, detailOperation, detailVirement, enregistrerOperation, enregistrerVirement, tiersDuCompte,
  } from "./lib/api.js";
  import { versFr, interpreterDate, raccourciDate, calculerMontant, estCalcul, formaterCentimes } from "./lib/saisie.js";

  let {
    compteId,
    comptes = [],
    categories = [],
    operationId = null, // ligne à corriger, sinon nouvelle saisie
    demandeMode = null, // { mode } : onglet demandé depuis l'extérieur (Ctrl+K « Nouveau virement »)
    onenregistre = () => {},
    onnouvelle = () => {},
    onplus = () => {},
  } = $props();

  const MOYENS = [
    ["carte", "Carte"], ["prelevement", "Prélèvement"], ["virement", "Virement"],
    ["cheque", "Chèque"], ["especes", "Espèces"], ["tip", "TIP"],
  ];
  const ONGLETS = [
    ["depense", "Dépense", "D"], ["recette", "Recette", "R"], ["virement", "Virement", "V"], ["ventilee", "Ventilée", "E"],
  ];

  const nouvelle = (date = aujourdHui()) => ({
    id: 0, date, tiers: "", categorie_id: null, montant: "", memo: "", moyen_paiement: null, numero: "",
    etat: "non_pointe", ventilation: [], virement_id: null, origine_devise: "", origine_montant: "", origine_taux: "",
    // Virement
    compte_autre: null, sortant: true, montant_credite: "",
  });

  let mode = $state("depense");
  let f = $state(nouvelle());
  let texteDate = $state(versFr(aujourdHui()));
  let erreur = $state("");
  let tiersCompte = $state([]); // tiers proposés dans « Payé à » / « Reçu de »
  let confirme = $state(false);
  let caseRapproche = $state();
  const MESSAGE_RAPPROCHE = "Cochez « Je confirme » ci-dessous pour modifier cette opération rapprochée.";
  let champDate = $state();
  let racine = $state();
  let chargee = $state(null); // id de l'opération chargée

  const compte = $derived(comptes.find((c) => c.id === compteId));
  const autres = $derived(comptes.filter((c) => c.id !== compteId && !c.ferme));
  const autreCompte = $derived(comptes.find((c) => c.id === f.compte_autre));
  const devisesDifferentes = $derived(mode === "virement" && autreCompte && compte && autreCompte.devise !== compte.devise);
  const enEdition = $derived(f.id !== 0 || (f.virement_id ?? 0) !== 0);
  const rapprochee = $derived(f.etat === "rapproche");

  const centimes = $derived(calculerMontant(f.montant));
  const calcul = $derived(estCalcul(f.montant) && centimes !== null ? formaterCentimes(centimes) : "");
  const totalLignes = $derived(f.ventilation.reduce((s, l) => s + (calculerMontant(l.montant) ?? 0), 0));
  const reste = $derived(centimes !== null ? Math.abs(centimes) - totalLignes : 0);

  // Ligne choisie dans le registre : chargée dans le formulaire.
  $effect(() => {
    const id = operationId;
    untrack(() => {
      if (id && id !== chargee) charger(id);
      else if (!id && chargee) reinitialiser(f.date);
    });
  });
  $effect(() => {
    const d = demandeMode;
    if (d?.mode) untrack(() => { reinitialiser(f.date); changerMode(d.mode); });
  });
  // Tiers du compte, rechargés avec le compte et après chaque enregistrement.
  async function chargerTiers() {
    const id = compteId;
    const t = await tiersDuCompte(id).catch(() => []);
    if (id === compteId) tiersCompte = t;
  }
  // Compte changé : nouvelle saisie.
  $effect(() => {
    compteId;
    untrack(chargerTiers);
    untrack(() => {
      if (f.virement_id || f.id) reinitialiser(f.date);
      if (mode === "virement" && !f.compte_autre) f.compte_autre = autres[0]?.id ?? null;
    });
  });

  function reinitialiser(date = aujourdHui()) {
    f = nouvelle(date);
    texteDate = versFr(date);
    chargee = null;
    erreur = "";
    confirme = false;
    if (mode === "virement") f.compte_autre = autres[0]?.id ?? null;
    if (mode === "ventilee") mode = "depense";
  }

  async function charger(id) {
    erreur = "";
    confirme = false;
    try {
      const op = await detailOperation(id);
      chargee = id;
      const montant = String(op.montant ?? "").trim();
      const debit = montant.startsWith("-");
      const base = { ...nouvelle(op.date), ...op, montant: montant.replace(/^[-+]/, ""), compte_autre: null, sortant: debit, montant_credite: "" };
      base.ventilation = (op.ventilation ?? []).map((l) => ({ ...l, montant: String(l.montant ?? "").replace(/^[-+]/, "") }));
      if (op.virement_id) {
        const v = await detailVirement(op.virement_id);
        base.sortant = v.compte_source === compteId;
        base.compte_autre = base.sortant ? v.compte_destination : v.compte_source;
        base.montant = String(base.sortant ? v.montant_debite : v.montant_credite).replace(/^[-+]/, "");
        base.montant_credite = String(base.sortant ? v.montant_credite : v.montant_debite).replace(/^[-+]/, "");
        base.memo = v.memo ?? base.memo;
        base.virement_id = v.id;
        mode = "virement";
      } else if (base.ventilation.length) {
        mode = "ventilee";
      } else {
        mode = debit ? "depense" : "recette";
      }
      base.sens_ventilee = debit ? "depense" : "recette";
      f = base;
      texteDate = versFr(op.date);
    } catch (e) {
      erreur = String(e);
    }
  }

  function changerMode(m) {
    if (m === mode) return;
    if (m === "ventilee" && !f.ventilation.length) {
      f.sens_ventilee = mode === "recette" ? "recette" : "depense";
      f.ventilation = [{ categorie_id: f.categorie_id, montant: f.montant, memo: "" }];
      f.categorie_id = null;
    }
    if (m !== "ventilee" && mode === "ventilee") {
      f.categorie_id = f.ventilation[0]?.categorie_id ?? null;
      f.ventilation = [];
    }
    if (m === "virement" && !f.compte_autre) f.compte_autre = autres[0]?.id ?? null;
    mode = m;
  }

  // --- Date ---
  function toucheDate(e) {
    const nouvelleDate = raccourciDate(e.key, f.date, aujourdHui());
    if (nouvelleDate && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      f.date = nouvelleDate;
      texteDate = versFr(nouvelleDate);
    }
  }
  function lireDate() {
    const d = interpreterDate(texteDate, f.date);
    if (d) {
      f.date = d;
      texteDate = versFr(d);
    } else if (texteDate.trim()) {
      erreur = `Date incomprise : « ${texteDate} » (exemples : 27, 27/11, 27/11/2026).`;
    }
    return d;
  }

  // --- Tiers ---
  // Tiers connu choisi : sa dernière catégorie, son dernier montant et son moyen de paiement
  // remplissent les champs encore vides (nouvelle saisie seulement).
  function choisirTiers(t) {
    if (enEdition) return;
    if (f.categorie_id === null && t.categorie_id && mode !== "ventilee") f.categorie_id = t.categorie_id;
    if (!f.montant && t.montant) {
      f.montant = t.montant.replace(/^-/, "");
      if (mode === "depense" || mode === "recette") mode = t.montant.startsWith("-") ? "depense" : "recette";
    }
    if (!f.moyen_paiement && t.moyen_paiement) f.moyen_paiement = t.moyen_paiement;
  }

  // --- Montant : le calcul est fait en sortant du champ ---
  function finirMontant() {
    if (calcul) f.montant = calcul;
  }

  function signe(m, debit) {
    const c = calculerMontant(m);
    if (c === null) return m;
    return formaterCentimes(debit ? -Math.abs(c) : Math.abs(c));
  }

  const enregistrer = sansDoublon(enregistrerSansGarde);

  async function enregistrerSansGarde() {
    erreur = "";
    if (rapprochee && !confirme) {
      erreur = MESSAGE_RAPPROCHE;
      caseRapproche?.focus();
      return;
    }
    if (!lireDate()) return;
    finirMontant();
    if (centimes === null && mode !== "ventilee") {
      erreur = f.montant.trim() ? `Montant incompris : « ${f.montant} ».` : "Indiquez un montant.";
      return;
    }
    const date = f.date;
    let resume = "";
    try {
      if (mode === "virement") {
        if (!f.compte_autre) {
          erreur = "Choisissez l'autre compte du virement.";
          return;
        }
        const debite = formaterCentimes(Math.abs(centimes));
        const credite = devisesDifferentes ? f.montant_credite : debite;
        await enregistrerVirement({
          id: f.virement_id ?? 0, date,
          compte_source: f.sortant ? compteId : f.compte_autre,
          compte_destination: f.sortant ? f.compte_autre : compteId,
          montant_debite: f.sortant ? debite : credite,
          montant_credite: f.sortant ? credite : debite,
          memo: f.memo,
        }, confirme);
        resume = `Virement ${f.sortant ? "vers" : "depuis"} ${autreCompte?.nom ?? ""}, ${debite}`;
      } else {
        const debit = mode === "depense" || (mode === "ventilee" && f.sens_ventilee !== "recette");
        const ventilation = mode === "ventilee"
          ? f.ventilation.filter((l) => l.montant.trim()).map((l) => ({ categorie_id: l.compte_virement ? null : l.categorie_id, compte_virement: l.compte_virement ?? null, montant: signe(l.montant, debit), memo: l.memo ?? "" }))
          : [];
        if (mode === "ventilee" && reste !== 0) {
          erreur = `Les lignes ne font pas le total : il reste ${formaterCentimes(reste)} à répartir.`;
          return;
        }
        const montant = signe(f.montant, debit);
        await enregistrerOperation({
          id: f.id, compte_id: compteId, date, tiers: f.tiers, montant,
          moyen_paiement: f.moyen_paiement, numero: f.numero, memo: f.memo,
          categorie_id: mode === "ventilee" ? null : f.categorie_id, ventilation,
          origine_devise: f.origine_devise ?? "", origine_montant: f.origine_montant ?? "", origine_taux: f.origine_taux ?? "",
        }, confirme);
        resume = [f.tiers.trim(), montant].filter(Boolean).join(", ");
      }
      const etaitEdition = enEdition;
      reinitialiser(date);
      chargerTiers();
      onenregistre(`${etaitEdition ? "Opération modifiée" : "Opération enregistrée"}${resume ? ` (${resume})` : ""}.`, etaitEdition);
      champDate?.focus();
      champDate?.select();
    } catch (e) {
      erreur = String(e);
    }
  }

  function touche(e) {
    if (e.altKey && !e.ctrlKey && !e.metaKey) {
      const o = ONGLETS.find(([, , k]) => k === e.key.toUpperCase());
      if (o) {
        e.preventDefault();
        changerMode(o[0]);
        return;
      }
    }
    if (e.key === "Escape") {
      e.preventDefault();
      reinitialiser(f.date);
      onnouvelle();
      champDate?.focus();
      return;
    }
    if (e.key === "Enter" && !e.shiftKey && e.target.tagName !== "BUTTON" && e.target.tagName !== "TEXTAREA") {
      e.preventDefault();
      enregistrer();
    }
  }

  /** Alt+D / R / V / E depuis le registre : change d'onglet et place le curseur. */
  export function choisirMode(m) {
    if (enEdition && (m === "virement") !== (mode === "virement")) return;
    changerMode(m);
    champDate?.focus();
  }

  /** Appelé par le registre (Ctrl+N, ou ligne vide) : nouvelle saisie, curseur sur la date. */
  export function focaliser(nouveau = false) {
    if (nouveau && enEdition) {
      reinitialiser(f.date);
      onnouvelle();
    }
    champDate?.focus();
    champDate?.select();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="formulaire" class:edition={enEdition} bind:this={racine} onkeydown={touche} aria-label={enEdition ? "Correction de l'opération" : "Nouvelle opération"}>
  <div class="tete">
    <div class="onglets" role="tablist" aria-label="Type d'opération">
      {#each ONGLETS as [m, libelle, k]}
        <button
          role="tab"
          aria-selected={mode === m}
          class:actif={mode === m}
          disabled={(enEdition && (m === "virement") !== (mode === "virement")) || (m === "virement" && !autres.length)}
          title="{libelle} (Alt+{k})"
          onclick={() => changerMode(m)}
        >{libelle}</button>
      {/each}
    </div>
    <span class="etat">
      {#if enEdition}
        <strong>Correction</strong> de l'opération du {versFr(f.date)}
        {#if rapprochee}<span class="cadenas" title="Rapprochée">🔒 rapprochée</span>{/if}
        <button class="lien" onclick={() => { reinitialiser(f.date); onnouvelle(); }}>Nouvelle saisie (Échap)</button>
      {:else}
        Nouvelle opération dans <strong>{compte?.nom ?? ""}</strong>
      {/if}
    </span>
  </div>

  <div class="champs" class:virement={mode === "virement"}>
    <label class="date">Date
      <input bind:this={champDate} bind:value={texteDate} onkeydown={toucheDate} onblur={lireDate} title="+ / − : jour suivant / précédent · T : aujourd'hui · Page préc. / suiv. : ± 1 mois" autocomplete="off" />
    </label>
    {#if mode !== "virement"}
      <label class="tiers">{mode === "recette" ? "Reçu de" : "Payé à"}
        <ChoixTiers tiers={tiersCompte} bind:value={f.tiers} onchoix={choisirTiers} ariaLabel={mode === "recette" ? "Reçu de" : "Payé à"} />
      </label>
      {#if mode !== "ventilee"}
        <label class="categorie">Catégorie
          <ChoixCategorie {categories} bind:value={f.categorie_id} />
        </label>
      {:else}
        <label class="categorie">Sens
          <select bind:value={f.sens_ventilee}>
            <option value="depense">Dépense</option>
            <option value="recette">Recette</option>
          </select>
        </label>
      {/if}
    {:else}
      <label class="sens">Sens
        <select bind:value={f.sortant} disabled={enEdition}>
          <option value={true}>Vers</option>
          <option value={false}>Depuis</option>
        </select>
      </label>
      <label class="tiers">Autre compte
        <select bind:value={f.compte_autre} disabled={enEdition}>
          {#each autres as c}<option value={c.id}>{c.nom}{c.devise !== compte?.devise ? ` (${c.devise})` : ""}</option>{/each}
        </select>
      </label>
    {/if}
    <label class="montant-champ"><span>Montant{#if compte}{" "}<small translate="no">{compte.devise}</small>{/if}</span>
      <input class="montant" inputmode={appareil.tactile ? "decimal" : undefined} bind:value={f.montant} onblur={finirMontant} placeholder="0,00" autocomplete="off" title="Calculs possibles : 12,50+3,20 · 3*4,99 · (100-12,5)/2" />
      {#if calcul}<small class="calcul">= {calcul}</small>{/if}
    </label>
    {#if devisesDifferentes}
      <label class="montant-champ"><span>Crédité <small translate="no">{f.sortant ? autreCompte?.devise : compte?.devise}</small></span>
        <input class="montant" inputmode="decimal" bind:value={f.montant_credite} placeholder="0,00" />
      </label>
    {/if}
    <button class="primaire enregistrer" onclick={enregistrer} title={rapprochee && !confirme ? MESSAGE_RAPPROCHE : "Enregistrer l'opération (Entrée)"}>{enEdition ? "Enregistrer" : "Ajouter"} <span class="touche" aria-hidden="true">↵</span></button>
  </div>

  <div class="champs second">
    {#if mode !== "virement"}
      <label class="moyen">Moyen
        <select bind:value={f.moyen_paiement}>
          <option value={null}>—</option>
          {#each MOYENS as [code, nom]}<option value={code}>{nom}</option>{/each}
        </select>
      </label>
    {/if}
    <label class="memo">Mémo <input bind:value={f.memo} autocomplete="off" /></label>
    <span class="liens">
      {#if mode !== "virement"}
        <button class="lien" onclick={() => onplus(f.id || 0)} title="Devise étrangère, pièces jointes, suppression…">Plus…</button>
      {/if}
    </span>
  </div>

  {#if mode === "ventilee"}
    <div class="ventilation" transition:slide={{ duration: duree(180) }}>
      {#each f.ventilation as l, i}
        <div class="ligne-ventilation">
          <ChoixCategorie {categories} comptes={autres.filter((c) => c.devise === compte?.devise)} bind:value={l.categorie_id} bind:compte={l.compte_virement} ariaLabel="Catégorie ou compte de la ligne {i + 1}" />
          <input class="montant" inputmode={appareil.tactile ? "decimal" : undefined} bind:value={l.montant} placeholder="0,00" aria-label="Montant de la ligne {i + 1}" size="9" />
          <input bind:value={l.memo} placeholder="Mémo" aria-label="Mémo de la ligne {i + 1}" />
          <button class="mini" onclick={() => f.ventilation.splice(i, 1)} disabled={f.ventilation.length <= 1} aria-label="Retirer la ligne {i + 1}">✕</button>
        </div>
      {/each}
      <div class="pied-ventilation">
        <button class="mini" onclick={() => f.ventilation.push({ categorie_id: null, montant: reste > 0 ? formaterCentimes(reste) : "", memo: "" })}>+ Ligne</button>
        <span class:negatif={reste !== 0}>{reste === 0 ? "Réparti en entier ✓" : `Reste à répartir : ${formaterCentimes(reste)}`}</span>
      </div>
    </div>
  {/if}

  {#if f.placement}
    <p class="confirme">Cette ligne est un mouvement de titres : son montant et sa date se modifient dans l'écran Placements.</p>
  {/if}
  {#if f.ventilation_source}
    <p class="confirme">Cette ligne vient de la ventilation d'une opération du compte « {f.ventilation_source} » : son montant et sa date se modifient là-bas.</p>
  {/if}
  {#if rapprochee}
    <label class="confirme-rapproche" class:cochee={confirme}>
        <input type="checkbox" bind:this={caseRapproche} bind:checked={confirme} />
        <span><strong>Opération rapprochée.</strong> Je confirme vouloir la modifier (le rapprochement ne tombera plus juste).</span>
      </label>
  {/if}
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
</section>

<style>
  .formulaire {
    transition: border-color var(--vitesse), box-shadow var(--vitesse);
    position: sticky; bottom: 0; z-index: 5; margin-top: 0.5rem;
    background: var(--surface); border: 1px solid var(--bordure); border-radius: var(--rayon) var(--rayon) 0 0;
    box-shadow: 0 -6px 18px -10px rgba(0, 0, 0, 0.35); padding: 0.45rem 0.75rem 0.55rem;
  }
  .formulaire.edition { border-color: var(--encre); box-shadow: 0 -6px 18px -10px color-mix(in srgb, var(--encre) 60%, transparent); }
  .tete { display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap; margin-bottom: 0.35rem; }
  .onglets { display: flex; gap: 0.15rem; }
  .onglets button {
    padding: 0.2rem 0.7rem; border-radius: 6px 6px 0 0; box-shadow: none; transform: none; font-size: 0.92rem;
    border-bottom: 2px solid transparent;
  }
  .onglets button.actif { border-bottom-color: var(--encre); color: var(--encre-texte); font-weight: 600; background: color-mix(in srgb, var(--encre) 9%, transparent); }
  .etat { font-size: 0.88rem; color: var(--texte-doux); display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
  .cadenas { color: var(--texte); }
  .champs { display: grid; grid-template-columns: 7.5rem minmax(9rem, 1.3fr) minmax(10rem, 1.2fr) 8.5rem auto; gap: 0.5rem; align-items: end; }
  .champs.virement { grid-template-columns: 7.5rem 6rem minmax(10rem, 1.5fr) 8.5rem auto auto; }
  .champs.second { grid-template-columns: 9rem minmax(0, 1fr) auto; margin-top: 0.35rem; }
  label { display: grid; gap: 0.1rem; font-size: 0.78rem; color: var(--texte-doux); min-width: 0; position: relative; }
  label :global(input), label :global(select) { width: 100%; box-sizing: border-box; font-size: 0.95rem; }
  .montant { text-align: right; }
  .calcul { position: absolute; right: 0.2rem; bottom: -1.05rem; font-size: 0.78rem; color: var(--encre-texte); }
  .enregistrer { white-space: nowrap; align-self: end; }
  .touche { opacity: 0.75; }
  .liens { display: flex; gap: 0.4rem; align-items: end; }
  .ventilation { display: grid; gap: 0.3rem; margin-top: 0.5rem; padding-top: 0.4rem; border-top: 1px dashed var(--bordure); max-height: 12rem; overflow-y: auto; }
  .ligne-ventilation { display: grid; grid-template-columns: minmax(10rem, 1.4fr) 8rem minmax(8rem, 1fr) auto; gap: 0.4rem; }
  .pied-ventilation { display: flex; gap: 1rem; align-items: center; font-size: 0.9rem; }
  .negatif { color: var(--crayon); }
  .confirme { display: flex; gap: 0.4rem; align-items: center; font-size: 0.88rem; color: var(--crayon); margin-top: 0.35rem; }
  .erreur { margin: 0.35rem 0 0; }
  @media (max-width: 900px) {
    .champs, .champs.virement { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .champs.second { grid-template-columns: 1fr 1fr; }
    .enregistrer { grid-column: 1 / -1; }
  }
</style>

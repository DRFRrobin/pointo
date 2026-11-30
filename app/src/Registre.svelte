<script>
  import { onMount } from "svelte";
  import {
    listeComptes, registre, listeCategories, suggestionsTiers, enregistrerOperation,
    genererPrelevementsCarte, aujourdHui, basculerPointage, choisirPhotos, lireTicket, reglagesIa,
  } from "./lib/api.js";
  import TicketValidation from "./TicketValidation.svelte";
  import OperationEdition from "./OperationEdition.svelte";
  import VirementFormulaire from "./VirementFormulaire.svelte";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {} } = $props();

  let comptes = $state([]);
  let categories = $state([]);
  let compteId = $state(null);
  let lignes = $state([]);
  let erreur = $state("");
  let info = $state("");
  let tri = $state("date");
  let decroissant = $state(false);
  let filtre = $state({ texte: "", montant_min: "", montant_max: "", du: "", au: "", categorie_id: null, etat: null });
  let suggestions = $state([]);
  let edition = $state(null); // id d'opération en cours de modification (0 = nouvelle, ventilée)
  let virement = $state(null); // null | { id } pour la boîte de virement
  // Tickets photographiés à valider, un par un (F-62 : jusqu'à 20 à la fois).
  const LOT_MAX = 20;
  let lot = $state(null); // { chemins, index, lectures: Map chemin → Promise, valides }

  async function photographie() {
    let chemins = await choisirPhotos("Photos de tickets de caisse");
    if (!chemins.length) return;
    info = "";
    if (chemins.length > LOT_MAX) {
      info = `${chemins.length} photos choisies : les ${LOT_MAX} premières sont traitées.`;
      chemins = chemins.slice(0, LOT_MAX);
    }
    // En lot, les lectures s'enchaînent d'avance, une à la fois, pendant que vous validez.
    const lectures = new Map();
    let actif = false;
    if (chemins.length > 1) {
      actif = await reglagesIa().then((v) => v.reglages.fournisseur !== "desactivee").catch(() => false);
    }
    if (actif) {
      let chaine = Promise.resolve();
      for (const c of chemins) {
        const p = chaine.then(() => lireTicket(c));
        p.catch(() => {});
        lectures.set(c, p);
        chaine = p.catch(() => {});
      }
    }
    lot = { chemins, index: 0, lectures, valides: 0 };
  }

  function suivant(valide) {
    if (!lot) return;
    if (valide) lot.valides += 1;
    if (lot.index + 1 < lot.chemins.length) lot.index += 1;
    else terminerLot();
  }

  function terminerLot() {
    if (lot && lot.chemins.length > 1) {
      info = `${lot.valides} ticket${lot.valides > 1 ? "s" : ""} enregistré${lot.valides > 1 ? "s" : ""} sur ${lot.chemins.length}.`;
    }
    lot = null;
  }

  const vide = () => ({
    date: aujourdHui(), tiers: "", categorie_id: null, depense: "", recette: "", memo: "",
    moyen_paiement: null, numero: "",
  });
  let saisie = $state(vide());
  let champDate = $state();

  const compte = $derived(comptes.find((c) => c.id === compteId));

  async function charger() {
    erreur = "";
    try {
      comptes = (await listeComptes()).filter((c) => !c.ferme);
      categories = await listeCategories();
      if (compteId === null || !comptes.some((c) => c.id === compteId)) compteId = comptes[0]?.id ?? null;
      await recharger();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function recharger() {
    if (compteId === null) return (lignes = []);
    try {
      lignes = await registre(compteId, filtre, tri, decroissant);
      erreur = "";
    } catch (e) {
      erreur = String(e);
    }
  }

  onMount(charger);
  $effect(() => {
    rafraichir;
    charger();
  });

  function trier(colonne) {
    if (tri === colonne) decroissant = !decroissant;
    else {
      tri = colonne;
      decroissant = false;
    }
    recharger();
  }

  async function chercherTiers() {
    suggestions = saisie.tiers.length >= 1 ? await suggestionsTiers(saisie.tiers, compteId).catch(() => []) : [];
    // Pré-remplissage dès qu'un nom correspond exactement à une suggestion (dernière catégorie, dernier montant).
    const exacte = suggestions.find((s) => s.nom.toLowerCase() === saisie.tiers.toLowerCase());
    if (exacte) {
      if (saisie.categorie_id === null && exacte.categorie_id) saisie.categorie_id = exacte.categorie_id;
      if (!saisie.depense && !saisie.recette && exacte.montant) {
        if (exacte.montant.startsWith("-")) saisie.depense = exacte.montant.slice(1);
        else saisie.recette = exacte.montant;
      }
      if (!saisie.moyen_paiement && exacte.moyen_paiement) saisie.moyen_paiement = exacte.moyen_paiement;
    }
  }

  async function valider() {
    erreur = "";
    const montant = saisie.depense ? `-${saisie.depense.replace(/^-/, "")}` : saisie.recette;
    try {
      await enregistrerOperation({
        id: 0, compte_id: compteId, date: saisie.date, tiers: saisie.tiers, montant,
        moyen_paiement: saisie.moyen_paiement, numero: saisie.numero, memo: saisie.memo,
        categorie_id: saisie.categorie_id, ventilation: [],
      });
      saisie = { ...vide(), date: saisie.date };
      suggestions = [];
      await recharger();
      onmodifie();
      champDate?.focus();
    } catch (e) {
      erreur = String(e);
    }
  }

  function touche(e) {
    if (e.key === "Enter") {
      e.preventDefault();
      valider();
    }
  }

  /** Clic ou barre d'espace sur l'état : non pointé ↔ pointé (F-38). */
  async function pointer(l) {
    erreur = "";
    try {
      await basculerPointage(l.id);
      await recharger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function prelevement() {
    const [a, m] = aujourdHui().split("-").map(Number);
    try {
      const n = await genererPrelevementsCarte(a, m);
      info = n ? `${n} prélèvement(s) de carte généré(s).` : "Rien à prélever pour ce mois (ou déjà généré).";
      await recharger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }

  const MOYENS = [
    ["carte", "Carte"], ["prelevement", "Prélèvement"], ["virement", "Virement"],
    ["cheque", "Chèque"], ["especes", "Espèces"], ["tip", "TIP"],
  ];
  const fleche = (c) => (tri === c ? (decroissant ? " ▼" : " ▲") : "");
</script>

{#if comptes.length === 0}
  <p>Créez d'abord un compte (onglet Comptes).</p>
{:else}
  <div class="barre">
    <label>Compte
      <select bind:value={compteId} onchange={recharger}>
        {#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}
      </select>
    </label>
    <input placeholder="Rechercher…" bind:value={filtre.texte} oninput={recharger} />
    <input type="date" title="Du" bind:value={filtre.du} onchange={recharger} />
    <input type="date" title="Au" bind:value={filtre.au} onchange={recharger} />
    <input placeholder="Montant min" size="9" bind:value={filtre.montant_min} onchange={recharger} />
    <input placeholder="Montant max" size="9" bind:value={filtre.montant_max} onchange={recharger} />
    <select bind:value={filtre.categorie_id} onchange={recharger}>
      <option value={null}>Toutes catégories</option>
      {#each categories as c}<option value={c.id}>{c.libelle}</option>{/each}
    </select>
    <select bind:value={filtre.etat} onchange={recharger}>
      <option value={null}>Tous états</option>
      <option value="non_pointe">Non pointées</option>
      <option value="pointe">Pointées</option>
      <option value="rapproche">Rapprochées</option>
    </select>
    {#if !lectureSeule}
      <button onclick={() => (edition = 0)}>Saisie ventilée…</button>
      <button onclick={() => (virement = { id: 0 })}>Virement…</button>
      <button onclick={photographie} title="Une ou plusieurs photos (20 au plus) : créer les opérations, ou joindre chaque photo à une opération existante">📷 Tickets…</button>
      {#if compte?.type_compte === "carte_debit_differe"}
        <button onclick={prelevement} title="Calcule le prélèvement du mois sur le compte rattaché">Générer le prélèvement</button>
      {/if}
    {/if}
  </div>
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  {#if info}<p>{info}</p>{/if}

  <table>
    <thead>
      <tr>
        <th><button class="lien" onclick={() => trier("etat")}>É{fleche("etat")}</button></th>
        <th><button class="lien" onclick={() => trier("date")}>Date{fleche("date")}</button></th>
        <th><button class="lien" onclick={() => trier("tiers")}>Tiers{fleche("tiers")}</button></th>
        <th><button class="lien" onclick={() => trier("categorie")}>Catégorie{fleche("categorie")}</button></th>
        <th>Mémo</th>
        <th class="montant"><button class="lien" onclick={() => trier("montant")}>Montant{fleche("montant")}</button></th>
        <th class="montant">Solde</th>
      </tr>
    </thead>
    <tbody>
      {#each lignes as l (l.id)}
        <tr ondblclick={() => (edition = l.id)} title="Double-clic pour modifier">
          <td>
            <button
              class="etat"
              onclick={() => pointer(l)}
              disabled={lectureSeule || l.etat === "rapproche"}
              title={l.etat === "rapproche" ? "Rapprochée" : l.etat === "pointe" ? "Pointée : cliquer pour dépointer" : "Cliquer pour pointer"}
              aria-label={l.etat === "rapproche" ? "Rapprochée" : l.etat === "pointe" ? "Pointée" : "Non pointée"}
            >{l.symbole || "○"}</button>
          </td>
          <td>{l.date}</td>
          <td>
            {l.tiers}{#if l.virement} <small>(virement)</small>{/if}
            {#if l.moyen_paiement === "cheque" && l.numero} <small>n° {l.numero}</small>{/if}
          </td>
          <td>{l.categorie}</td>
          <td>{l.memo}</td>
          <td class="montant" class:negatif={l.centimes < 0}>
            {l.montant}{#if l.devise_origine} <small>({l.devise_origine})</small>{/if}
          </td>
          <td class="montant" class:negatif={l.solde_centimes < 0}>{l.solde}</td>
          <td><button class="mini" onclick={() => (edition = l.id)}>Modifier</button></td>
        </tr>
      {/each}
    </tbody>
    {#if !lectureSeule}
      <tfoot>
        <tr onkeydown={touche}>
          <td></td>
          <td><input type="date" bind:value={saisie.date} bind:this={champDate} aria-label="Date" /></td>
          <td>
            <input list="tiers-suggestions" placeholder="Tiers" bind:value={saisie.tiers} oninput={chercherTiers} onchange={chercherTiers} aria-label="Tiers" />
            <datalist id="tiers-suggestions">{#each suggestions as s}<option value={s.nom}></option>{/each}</datalist>
          </td>
          <td>
            <select bind:value={saisie.categorie_id} aria-label="Catégorie">
              <option value={null}>—</option>
              {#each categories as c}<option value={c.id}>{c.libelle}</option>{/each}
            </select>
          </td>
          <td>
            <select bind:value={saisie.moyen_paiement} aria-label="Moyen de paiement">
              <option value={null}>Moyen…</option>
              {#each MOYENS as [code, nom]}<option value={code}>{nom}</option>{/each}
            </select>
            {#if saisie.moyen_paiement === "cheque"}<input placeholder="N° chèque" size="8" bind:value={saisie.numero} />{/if}
            <input placeholder="Mémo" bind:value={saisie.memo} aria-label="Mémo" />
          </td>
          <td class="montant">
            <input class="montant" placeholder="Dépense" size="8" bind:value={saisie.depense} aria-label="Dépense" />
            <input class="montant" placeholder="Recette" size="8" bind:value={saisie.recette} aria-label="Recette" />
          </td>
          <td><button class="primaire" onclick={valider}>Entrée ↵</button></td>
        </tr>
      </tfoot>
    {/if}
  </table>
{/if}

{#if edition !== null}
  <OperationEdition
    id={edition}
    {compteId}
    {categories}
    {lectureSeule}
    onferme={() => (edition = null)}
    onmodifie={() => { edition = null; recharger(); onmodifie(); }}
    onvirement={(id) => { edition = null; virement = { id }; }}
  />
{/if}
{#if lot && compteId !== null}
  {#key lot.index}
    <TicketValidation
      chemin={lot.chemins[lot.index]}
      {compteId}
      {categories}
      position={lot.chemins.length > 1 ? `${lot.index + 1} sur ${lot.chemins.length}` : null}
      lectureEnCours={lot.lectures.get(lot.chemins[lot.index]) ?? null}
      onpasser={lot.chemins.length > 1 ? () => suivant(false) : null}
      onferme={terminerLot}
      onmodifie={() => { recharger(); onmodifie(); suivant(true); }}
    />
  {/key}
{/if}
{#if virement}
  <VirementFormulaire
    id={virement.id}
    {comptes}
    {compteId}
    onferme={() => (virement = null)}
    onmodifie={() => { virement = null; recharger(); onmodifie(); }}
  />
{/if}

<style>
  tfoot td { vertical-align: top; }
  tfoot td input, tfoot td select { width: 100%; box-sizing: border-box; margin-bottom: 2px; }
  tfoot td.montant input { display: block; min-width: 6.5rem; text-align: right; }
  td button.mini { white-space: nowrap; }
  td button.etat { min-width: 1.6rem; text-align: center; }
  table { table-layout: auto; }
  td, th { overflow-wrap: anywhere; }
</style>

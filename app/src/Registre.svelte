<script>
  import { dateFr } from "./lib/format.js";
  import { compteActif, choisirCompte } from "./lib/compteActif.svelte.js";
  import { onMount, tick } from "svelte";
  import {
    listeComptes, registre, listeCategories, suggestionsTiers, enregistrerOperation,
    genererPrelevementsCarte, aujourdHui, annuler, basculerPointage, pointerOperations, supprimerOperation, choisirPhotos, lireTicket, reglagesIa,
  } from "./lib/api.js";
  import TicketValidation from "./TicketValidation.svelte";
  import OperationEdition from "./OperationEdition.svelte";
  import ChoixCategorie from "./ChoixCategorie.svelte";
  import VirementFormulaire from "./VirementFormulaire.svelte";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {}, onaller = () => {} } = $props();

  let comptes = $state([]);
  let categories = $state([]);
  let compteId = $state(null);
  let lignes = $state([]);
  let erreur = $state("");
  let info = $state("");
  let tri = $state("date");
  let decroissant = $state(false);
  const FILTRE_VIDE = { texte: "", montant_min: "", montant_max: "", du: "", au: "", categorie_id: null, etat: null };
  let filtre = $state({ ...FILTRE_VIDE });
  let filtresOuverts = $state(false);
  const ETATS = { non_pointe: "non pointées", pointe: "pointées", rapproche: "rapprochées" };
  const fr = (d) => d.split("-").reverse().join("/");
  /** Filtres en cours, en clair, chacun avec ce qu'il faut remettre à zéro pour l'enlever. */
  const filtresActifs = $derived.by(() => {
    const f = filtre;
    const l = [];
    if (f.texte.trim()) l.push([`« ${f.texte.trim()} »`, { texte: "" }]);
    if (f.du) l.push([`depuis le ${fr(f.du)}`, { du: "" }]);
    if (f.au) l.push([`jusqu'au ${fr(f.au)}`, { au: "" }]);
    if (f.montant_min) l.push([`montant ≥ ${f.montant_min}`, { montant_min: "" }]);
    if (f.montant_max) l.push([`montant ≤ ${f.montant_max}`, { montant_max: "" }]);
    if (f.categorie_id !== null) l.push([categories.find((c) => c.id === f.categorie_id)?.libelle ?? "catégorie", { categorie_id: null }]);
    if (f.etat) l.push([ETATS[f.etat], { etat: null }]);
    return l;
  });
  function retirerFiltre(remise) {
    Object.assign(filtre, remise);
    recharger();
  }
  function effacerFiltres() {
    Object.assign(filtre, FILTRE_VIDE);
    recharger();
  }

  // Confirmation discrète après une saisie, avec « Annuler » (comme Ctrl+Z).
  let confirmation = $state("");
  let minuterie;
  function confirmer(texte) {
    confirmation = texte;
    clearTimeout(minuterie);
    minuterie = setTimeout(() => (confirmation = ""), 8000);
  }
  async function annulerDerniere() {
    confirmation = "";
    try {
      await annuler();
      await recharger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }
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
      // Le compte actif (choisi ailleurs, ou d'un clic à l'accueil) prime sur le compte affiché.
      if (compteId === null || compteId !== compteActif.id || !comptes.some((c) => c.id === compteId)) compteId = choisirCompte(comptes);
      await recharger();
    } catch (e) {
      erreur = String(e);
    }
  }

  // Défilement : boutons « ↑ Début » / « ↓ Dernières opérations » (Ctrl+Début / Ctrl+Fin), et à
  // l'ouverture d'un compte, la liste se place sur les opérations les plus récentes.
  let tableau = $state();
  let enHaut = $state(true);
  let enBas = $state(true);
  let dernierCompteAffiche = null;

  /** Élément qui fait défiler le registre (la page, ou un parent avec un ascenseur). */
  function defileur() {
    for (let el = tableau?.parentElement; el; el = el.parentElement) {
      const o = getComputedStyle(el).overflowY;
      if ((o === "auto" || o === "scroll") && el.scrollHeight > el.clientHeight) return el;
    }
    return document.scrollingElement ?? document.documentElement;
  }
  function majPosition() {
    const d = defileur();
    enHaut = d.scrollTop < 40;
    enBas = d.scrollHeight - d.clientHeight - d.scrollTop < 40;
  }
  function defiler(versLeBas, doux = true) {
    const d = defileur();
    d.scrollTo({ top: versLeBas ? d.scrollHeight : 0, behavior: doux ? "smooth" : "auto" });
  }
  // Les opérations les plus récentes : en bas si la liste est triée par date croissante.
  const recentesEnBas = $derived(!(tri === "date" && decroissant));
  $effect(() => {
    window.addEventListener("scroll", majPosition, true);
    window.addEventListener("resize", majPosition);
    return () => {
      window.removeEventListener("scroll", majPosition, true);
      window.removeEventListener("resize", majPosition);
    };
  });

  async function recharger() {
    if (compteId === null) return (lignes = []);
    try {
      lignes = await registre(compteId, filtre, tri, decroissant);
      erreur = "";
      await tick();
      if (dernierCompteAffiche !== compteId) {
        dernierCompteAffiche = compteId;
        if (tri === "date") defiler(recentesEnBas, false);
      }
      majPosition();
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
      const resume = [saisie.tiers.trim(), saisie.depense ? `-${saisie.depense.replace(/^-/, "")}` : saisie.recette].filter(Boolean).join(", ");
      saisie = { ...vide(), date: saisie.date };
      suggestions = [];
      await recharger();
      onmodifie();
      confirmer(`Opération enregistrée${resume ? ` (${resume})` : ""}.`);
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

  // Sélection et déplacement au clavier dans la liste (flèches, Maj pour étendre).
  let curseur = $state(-1); // index de la ligne active, -1 = aucune
  let selection = $state(new Set()); // ids sélectionnés
  let ancre = -1; // début d'une sélection étendue (Maj+flèche ou Maj+clic)
  let corps = $state();
  let champRecherche = $state();
  const pointables = $derived(lignes.filter((l) => l.etat !== "rapproche"));
  const toutesPointees = $derived(pointables.length > 0 && pointables.every((l) => l.etat === "pointe"));
  const certainesPointees = $derived(pointables.some((l) => l.etat === "pointe"));

  // La liste change (filtre, compte, tri) : la sélection ne garde que les lignes encore visibles.
  $effect(() => {
    const ids = new Set(lignes.map((l) => l.id));
    if ([...selection].some((id) => !ids.has(id))) selection = new Set([...selection].filter((id) => ids.has(id)));
    if (curseur >= lignes.length) curseur = lignes.length - 1;
  });

  function activer(i, etendre = false) {
    if (!lignes.length) return;
    i = Math.max(0, Math.min(lignes.length - 1, i));
    if (etendre && ancre >= 0) {
      const [a, b] = ancre < i ? [ancre, i] : [i, ancre];
      selection = new Set(lignes.slice(a, b + 1).map((l) => l.id));
    } else {
      ancre = i;
      selection = new Set([lignes[i].id]);
    }
    curseur = i;
    corps?.querySelectorAll("tr")[i]?.scrollIntoView({ block: "nearest" });
  }

  function clicLigne(e, i) {
    if (e.target.closest("button, input, select, a")) return;
    if (e.shiftKey && ancre >= 0) activer(i, true);
    else if (e.ctrlKey || e.metaKey) {
      const s = new Set(selection);
      s.has(lignes[i].id) ? s.delete(lignes[i].id) : s.add(lignes[i].id);
      selection = s;
      curseur = ancre = i;
    } else activer(i);
    corps?.focus({ preventScroll: true });
  }

  /** Lignes visées par une action : la sélection, sinon la ligne active. */
  function visees() {
    if (selection.size) return lignes.filter((l) => selection.has(l.id));
    return curseur >= 0 && lignes[curseur] ? [lignes[curseur]] : [];
  }

  async function appliquerPointage(liste, pointe) {
    erreur = "";
    info = "";
    try {
      const n = await pointerOperations(liste.map((l) => l.id), pointe);
      await recharger();
      onmodifie();
      if (liste.length > 1) {
        info = n
          ? `${n} opération${n > 1 ? "s" : ""} ${pointe ? "pointée" : "dépointée"}${n > 1 ? "s" : ""}. Ctrl+Z pour annuler.`
          : `Rien à changer : ces opérations sont déjà ${pointe ? "pointées" : "dépointées"} ou rapprochées.`;
      }
    } catch (e) {
      erreur = String(e);
    }
  }

  /** Espace : bascule la ligne active ; plusieurs lignes prennent l'état inverse de la première. */
  function basculerVisees() {
    const liste = visees().filter((l) => l.etat !== "rapproche");
    if (!liste.length) return;
    return appliquerPointage(liste, liste[0].etat !== "pointe");
  }

  /** Clic sur une case (F-38) ; Maj+clic applique le même état à toutes les lignes entre les deux. */
  async function pointer(e, l, i) {
    if (e.shiftKey && ancre >= 0 && ancre !== i) {
      const [a, b] = ancre < i ? [ancre, i] : [i, ancre];
      const plage = lignes.slice(a, b + 1).filter((x) => x.etat !== "rapproche");
      curseur = i;
      selection = new Set(lignes.slice(a, b + 1).map((x) => x.id));
      return appliquerPointage(plage, l.etat !== "pointe");
    }
    ancre = curseur = i;
    erreur = "";
    try {
      await basculerPointage(l.id);
      await recharger();
      onmodifie();
    } catch (err) {
      erreur = String(err);
    }
  }

  function pointerTout() {
    return appliquerPointage(pointables, !toutesPointees);
  }

  async function supprimerActive() {
    const l = lignes[curseur];
    if (!l || l.etat === "rapproche") return;
    erreur = "";
    try {
      await supprimerOperation(l.id);
      info = `Opération « ${l.tiers || l.memo || l.montant} » supprimée. Ctrl+Z pour la rétablir.`;
      selection = new Set();
      await recharger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }

  function toucheListe(e) {
    if (e.target !== corps) return;
    const page = 10;
    switch (e.key) {
      case "ArrowDown": e.preventDefault(); activer(curseur + 1, e.shiftKey); break;
      case "ArrowUp": e.preventDefault(); activer(curseur < 0 ? lignes.length - 1 : curseur - 1, e.shiftKey); break;
      case "PageDown": e.preventDefault(); activer(curseur + page, e.shiftKey); break;
      case "PageUp": e.preventDefault(); activer(curseur - page, e.shiftKey); break;
      case "Home": e.preventDefault(); activer(0, e.shiftKey); break;
      case "End": e.preventDefault(); activer(lignes.length - 1, e.shiftKey); break;
      case " ": e.preventDefault(); if (!lectureSeule) basculerVisees(); break;
      case "Enter": e.preventDefault(); if (lignes[curseur]) edition = lignes[curseur].id; break;
      case "Delete": e.preventDefault(); if (!lectureSeule) supprimerActive(); break;
      case "Escape": selection = new Set(); break;
      case "a":
        if (e.ctrlKey || e.metaKey) { e.preventDefault(); selection = new Set(lignes.map((l) => l.id)); }
        break;
    }
  }

  function focusListe() {
    if (curseur < 0 && lignes.length) activer(lignes.length - 1);
  }

  // Raccourcis de l'écran : Ctrl+N (nouvelle opération), Ctrl+F (rechercher).
  function raccourcis(e) {
    if (!(e.ctrlKey || e.metaKey) || e.altKey || edition !== null || virement || lot) return;
    const k = e.key.toLowerCase();
    if ((e.key === "End" || e.key === "Home") && !/^(INPUT|TEXTAREA|SELECT)$/.test(e.target?.tagName ?? "")) {
      e.preventDefault();
      defiler(e.key === "End");
      return;
    }
    if (k === "n" && !lectureSeule) {
      e.preventDefault();
      champDate?.focus();
      champDate?.scrollIntoView({ block: "nearest" });
    } else if (k === "f") {
      e.preventDefault();
      champRecherche?.focus();
      champRecherche?.select();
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

<svelte:window onkeydown={raccourcis} />

{#if comptes.length === 0}
  <div class="vide-ecran">
    <p>Le registre liste les opérations d'un compte. Commencez par créer votre premier compte.</p>
    {#if !lectureSeule}<button class="primaire" onclick={() => onaller("comptes")}>Créer un compte</button>{/if}
  </div>
{:else}
  <div class="barre">
    <label>Compte
      <select bind:value={compteId} onchange={() => { compteActif.id = compteId; recharger(); }}>
        {#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}
      </select>
    </label>
    <input placeholder="Rechercher… (Ctrl+F)" bind:value={filtre.texte} oninput={recharger} bind:this={champRecherche} aria-label="Rechercher" />
    <button
      class:actif={filtresOuverts}
      aria-expanded={filtresOuverts}
      aria-controls="filtres-registre"
      onclick={() => (filtresOuverts = !filtresOuverts)}
    >Filtres{filtresActifs.length - (filtre.texte.trim() ? 1 : 0) > 0 ? ` (${filtresActifs.length - (filtre.texte.trim() ? 1 : 0)})` : ""} {filtresOuverts ? "▴" : "▾"}</button>
    {#if !lectureSeule}
      <button onclick={() => (edition = 0)}>Saisie ventilée…</button>
      <button onclick={() => (virement = { id: 0 })}>Virement…</button>
      <button onclick={photographie} title="Une ou plusieurs photos (20 au plus) : créer les opérations, ou joindre chaque photo à une opération existante">📷 Tickets…</button>
      {#if compte?.type_compte === "carte_debit_differe"}
        <button onclick={prelevement} title="Calcule le prélèvement du mois sur le compte rattaché">Générer le prélèvement</button>
      {/if}
    {/if}
  </div>
  {#if filtresOuverts}
    <div class="barre filtres" id="filtres-registre">
      <label>Du <input type="date" bind:value={filtre.du} onchange={recharger} /></label>
      <label>Au <input type="date" bind:value={filtre.au} onchange={recharger} /></label>
      <label>Montant de <input size="7" bind:value={filtre.montant_min} onchange={recharger} placeholder="min" /></label>
      <label>à <input size="7" bind:value={filtre.montant_max} onchange={recharger} placeholder="max" /></label>
      <label>Catégorie
        <select bind:value={filtre.categorie_id} onchange={recharger}>
          <option value={null}>Toutes</option>
          {#each categories as c}<option value={c.id}>{c.libelle}</option>{/each}
        </select>
      </label>
      <label>Pointage
        <select bind:value={filtre.etat} onchange={recharger}>
          <option value={null}>Toutes</option>
          <option value="non_pointe">Non pointées</option>
          <option value="pointe">Pointées</option>
          <option value="rapproche">Rapprochées</option>
        </select>
      </label>
    </div>
  {/if}
  {#if filtresActifs.length}
    <div class="barre actifs" aria-label="Filtres actifs">
      <span>Filtré :</span>
      {#each filtresActifs as [texte, remise]}
        <button class="pastille" onclick={() => retirerFiltre(remise)} title="Retirer ce filtre" aria-label="Retirer le filtre {texte}">{texte} <span aria-hidden="true">✕</span></button>
      {/each}
      <button class="lien" onclick={effacerFiltres}>Tout effacer</button>
    </div>
  {/if}
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  {#if info}<p role="status">{info}</p>{/if}
  {#if confirmation}
    <p class="confirmation" role="status">
      <span aria-hidden="true">✓</span> {confirmation}
      {#if !lectureSeule}<button class="lien" onclick={annulerDerniere}>Annuler (Ctrl+Z)</button>{/if}
    </p>
  {/if}
  {#if selection.size > 1 && !lectureSeule}
    <div class="barre selection" role="toolbar" aria-label="Lignes sélectionnées">
      <strong>{selection.size} lignes sélectionnées</strong>
      <button onclick={() => appliquerPointage(visees(), true)}>Pointer</button>
      <button onclick={() => appliquerPointage(visees(), false)}>Dépointer</button>
      <button class="mini" onclick={() => (selection = new Set())}>Désélectionner</button>
    </div>
  {/if}
  <table class="registre" bind:this={tableau}>
    <thead>
      <tr>
        <th class="col-pointage">
          <span class="tete-pointage">
            {#if !lectureSeule}
              <button
                class="case"
                class:cochee={toutesPointees}
                class:partielle={!toutesPointees && certainesPointees}
                disabled={!pointables.length}
                onclick={pointerTout}
                title={toutesPointees ? "Dépointer toutes les lignes affichées" : "Pointer toutes les lignes affichées (non rapprochées)"}
                aria-label={toutesPointees ? "Dépointer toutes les lignes affichées" : "Pointer toutes les lignes affichées"}
              >{toutesPointees ? "✓" : certainesPointees ? "–" : ""}</button>
            {/if}
            <button class="lien" onclick={() => trier("etat")} title="Trier par état de pointage">Pointé{fleche("etat")}</button>
          </span>
        </th>
        <th><button class="lien" onclick={() => trier("date")}>Date{fleche("date")}</button></th>
        <th><button class="lien" onclick={() => trier("tiers")}>Tiers{fleche("tiers")}</button></th>
        <th><button class="lien" onclick={() => trier("categorie")}>Catégorie{fleche("categorie")}</button></th>
        <th>Mémo</th>
        <th class="montant"><button class="lien" onclick={() => trier("montant")}>Montant{fleche("montant")}</button></th>
        <th class="montant">Solde</th>
        <th><span class="visuellement-cache">Actions</span></th>
      </tr>
    </thead>
    <tbody
      bind:this={corps}
      tabindex="0"
      aria-label="Opérations : flèches pour se déplacer, Espace pour pointer, Entrée pour modifier, Suppr pour supprimer"
      onkeydown={toucheListe}
      onfocus={focusListe}
    >
      {#each lignes as l, i (l.id)}
        <tr
          class:active={i === curseur}
          class:choisie={selection.has(l.id)}
          onclick={(e) => clicLigne(e, i)}
          ondblclick={() => (edition = l.id)}
          aria-selected={selection.has(l.id)}
        >
          <td class="col-pointage">
            <button
              class="case"
              class:cochee={l.etat !== "non_pointe"}
              class:verrou={l.etat === "rapproche"}
              tabindex="-1"
              onclick={(e) => pointer(e, l, i)}
              disabled={lectureSeule || l.etat === "rapproche"}
              title={l.etat === "rapproche" ? "Rapprochée : verrouillée par un rapprochement terminé" : l.etat === "pointe" ? "Pointée : cliquer pour dépointer (Maj+clic : toute une plage)" : "Non pointée : cliquer pour pointer (Maj+clic : toute une plage)"}
              aria-label={l.etat === "rapproche" ? "Rapprochée" : l.etat === "pointe" ? "Pointée" : "Non pointée"}
              aria-pressed={l.etat !== "non_pointe"}
            >{l.etat === "rapproche" ? "🔒" : l.etat === "pointe" ? "✓" : ""}</button>
          </td>
          <td>{dateFr(l.date)}</td>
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
          <td class="col-action"><button class="mini" tabindex="-1" onclick={() => (edition = l.id)}>Modifier</button></td>
        </tr>
      {:else}
        <tr class="vide">
          <td colspan="8">
            {#if filtresActifs.length}
              Aucune opération ne correspond aux filtres.
              <button class="lien" onclick={effacerFiltres}>Effacer les filtres</button>
            {:else}
              Aucune opération dans ce compte pour l'instant.
              {#if !lectureSeule}
                Importez un relevé de votre banque, ou saisissez une première opération sur la ligne ci-dessous.
                <button onclick={() => onaller("import")}>Importer un relevé…</button>
              {/if}
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
    {#if !lectureSeule}
      <tfoot>
        <tr onkeydown={touche}>
          <td></td>
          <td><input type="date" bind:value={saisie.date} bind:this={champDate} aria-label="Date" title="Nouvelle opération (Ctrl+N)" /></td>
          <td>
            <input list="tiers-suggestions" placeholder="Tiers" bind:value={saisie.tiers} oninput={chercherTiers} onchange={chercherTiers} aria-label="Tiers" />
            <datalist id="tiers-suggestions">{#each suggestions as s}<option value={s.nom}></option>{/each}</datalist>
          </td>
          <td>
            <ChoixCategorie {categories} bind:value={saisie.categorie_id} />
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
  {#if lignes.length && !(enHaut && enBas)}
    <div class="aller" role="group" aria-label="Aller dans la liste">
      {#if !enHaut}<button onclick={() => defiler(false)} title="Haut de la liste (Ctrl+Début)">↑ {recentesEnBas ? "Début" : "Dernières opérations"}</button>{/if}
      {#if !enBas}<button onclick={() => defiler(true)} title="Bas de la liste (Ctrl+Fin)">↓ {recentesEnBas ? "Dernières opérations" : "Fin"}</button>{/if}
    </div>
  {/if}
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
  /* Titres de colonnes et ligne de saisie restent visibles pendant le défilement. */
  .registre thead th { position: sticky; top: var(--hauteur-barre); z-index: 2; }
  .registre tfoot td {
    position: sticky; bottom: 0; z-index: 2; background: var(--surface);
    box-shadow: 0 -1px 0 var(--bordure), 0 -6px 12px -8px rgba(0, 0, 0, 0.25);
  }
  tbody:focus { outline: none; }
  tbody:focus-visible tr.active { outline: 2px solid var(--encre-texte); outline-offset: -2px; }
  tr.active { background: color-mix(in srgb, var(--encre-texte) 12%, transparent); }
  tr.choisie { background: color-mix(in srgb, var(--encre-texte) 20%, transparent); }
  tbody tr { cursor: default; user-select: none; }
  /* « Modifier » n'apparaît que sur la ligne survolée ou active. */
  td.col-action button { visibility: hidden; }
  tr:hover td.col-action button, tr.active td.col-action button, tr.choisie td.col-action button { visibility: visible; }
  th.col-pointage, td.col-pointage { width: 1%; white-space: nowrap; text-align: center; }
  .tete-pointage { display: inline-flex; align-items: center; gap: 0.15rem; }
  /* Case de pointage : grande, carrée, lisible ; cochée = pointée, cadenas = rapprochée. */
  button.case {
    width: 1.35rem; height: 1.35rem; min-width: 0; padding: 0; border-radius: 5px;
    display: inline-grid; place-items: center; font-size: 0.9rem; font-weight: 700; line-height: 1;
    border: 2px solid color-mix(in srgb, var(--texte-doux) 70%, transparent); background: var(--surface);
    box-shadow: none; transform: none; position: relative;
  }
  /* Zone cliquable d'environ 30 px autour de la case. */
  button.case::before { content: ""; position: absolute; inset: -0.35rem; }
  button.case:not(:disabled):hover { border-color: var(--encre); transform: none; box-shadow: none; }
  button.case.cochee { background: var(--encre); border-color: var(--encre); color: var(--sur-encre); }
  button.case.partielle { border-color: var(--encre); color: var(--encre-texte); }
  button.case.verrou { background: var(--brume); border-color: var(--bordure); font-size: 0.7rem; opacity: 1; }
  .selection {
    position: sticky; top: calc(var(--hauteur-barre) + 0.25rem); z-index: 3; padding: 0.3rem 0.6rem;
    background: var(--surface); border: 1px solid var(--encre); border-radius: var(--rayon); box-shadow: var(--ombre);
  }
  .visuellement-cache { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  tr.vide td { padding: 1.2rem 0.8rem; color: var(--texte-doux); text-align: center; }
  tr.vide button { margin-left: 0.5rem; }
  .vide-ecran { padding: 2rem 0; display: grid; gap: 0.8rem; justify-items: start; }
  .filtres label { display: inline-flex; align-items: center; gap: 0.3rem; color: var(--texte-doux); font-size: 0.9rem; }
  .actifs { font-size: 0.9rem; color: var(--texte-doux); }
  button.pastille {
    padding: 0.05rem 0.55rem; border-radius: 999px; font-size: 0.85rem;
    background: color-mix(in srgb, var(--encre) 12%, var(--surface)); border-color: color-mix(in srgb, var(--encre) 35%, var(--bordure));
    color: var(--texte); box-shadow: none;
  }
  button.actif { border-color: var(--encre); color: var(--encre-texte); }
  .confirmation { color: var(--succes); margin: 0.3rem 0; }
  tfoot td { vertical-align: top; }
  tfoot td input, tfoot td select { width: 100%; box-sizing: border-box; margin-bottom: 2px; }
  tfoot td.montant input { display: block; min-width: 6.5rem; text-align: right; }
  td button.mini { white-space: nowrap; }
  table { table-layout: auto; }
  td, th { overflow-wrap: anywhere; }
  .aller {
    position: fixed; right: clamp(0.75rem, 2vw, 1.5rem); bottom: 6.5rem; z-index: 40;
    display: flex; flex-direction: column; gap: 0.35rem; align-items: flex-end;
  }
  .aller button {
    border-radius: 999px; padding: 0.35rem 0.8rem; font-size: 0.85rem;
    background: var(--surface); color: var(--encre-texte); border: 1px solid var(--bordure);
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.16); opacity: 0.92;
  }
  .aller button:hover { opacity: 1; }
</style>

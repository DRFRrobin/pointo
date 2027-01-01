<script>
  import { sansDoublon } from "./lib/garde.js";
  // « Catégories et tiers » façon Money : la liste à gauche (catégories, tiers, et parmi eux les
  // bénéficiaires de virements ; recherche), la fiche
  // de l'élément choisi à droite : totaux du mois et de l'année, douze mois en barres, dernières
  // opérations (clic : ouvertes dans leur registre), budget. Les actions (renommer, fusionner,
  // catégorie par défaut d'un tiers, supprimer) se font depuis la fiche.
  import { onMount, tick } from "svelte";
  import { ouvrirMenu } from "./lib/menuContextuel.svelte.js";
  import Barres from "./Barres.svelte";
  import Segments from "./Segments.svelte";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import { annoncerAnnulable } from "./lib/annonces.svelte.js";
  import { dateFr } from "./lib/format.js";
  import {
    listeCategories, creerCategorie, renommerCategorie, fusionnerCategories, supprimerCategorie,
    listeTiers, renommerTiers, fusionnerTiers, supprimerTiers, definirCategorieTiers, creerBeneficiaire, definirBeneficiaire, ficheCategorie, ficheTiers,
  } from "./lib/api.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {}, onoperation = () => {}, onaller = () => {} } = $props();

  let vue = $state("categories"); // ou "tiers", ou "beneficiaires" (les tiers proposés dans l'onglet Virement)
  let categories = $state([]);
  let tiers = $state([]);
  let filtre = $state("");
  let choix = $state(null); // id choisi dans la vue courante
  let fiche = $state(null);
  let erreur = $state("");
  let nouveau = $state({ nom: "", parent: null, nature: "depense" });
  let ajout = $state(false);
  let nouveauBeneficiaire = $state("");
  let renomme = $state(null); // texte en cours
  let fusion = $state(null); // id cible

  const racines = $derived(categories.filter((c) => c.parent_id === null));
  const enfants = (id) => categories.filter((c) => c.parent_id === id);
  const normal = (s) => String(s ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
  const garde = (texte) => !filtre.trim() || normal(texte).includes(normal(filtre.trim()));
  const tiersFiltres = $derived(tiers.filter((t) => (vue !== "beneficiaires" || t.beneficiaire) && garde(`${t.nom} ${t.libelles.join(" ")} ${t.categorie}`)).sort((a, b) => a.nom.localeCompare(b.nom, "fr")));
  const beneficiaires = $derived(tiers.filter((t) => t.beneficiaire));
  const element = $derived(vue === "categories" ? categories.find((c) => c.id === choix) : tiers.find((t) => t.id === choix));

  async function charger() {
    try {
      [categories, tiers] = await Promise.all([listeCategories(), listeTiers()]);
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(charger);
  $effect(() => {
    rafraichir;
    charger();
  });

  async function chargerFiche() {
    if (choix == null) {
      fiche = null;
      return;
    }
    try {
      fiche = vue === "categories" ? await ficheCategorie(choix) : await ficheTiers(choix);
    } catch (e) {
      fiche = null;
      erreur = String(e);
    }
  }
  $effect(() => {
    rafraichir;
    vue;
    choix;
    renomme = null;
    fusion = null;
    chargerFiche();
  });

  function changerVue(v) {
    vue = v;
    choix = null;
    filtre = "";
    ajout = false;
  }

  const agir = sansDoublon(agirSansGarde);

  async function agirSansGarde(f, message = "") {
    erreur = "";
    try {
      await f();
      await charger();
      onmodifie();
      if (message) annoncerAnnulable(message);
    } catch (e) {
      erreur = String(e);
    }
  }

  function renommer() {
    const nom = renomme;
    agir(async () => {
      if (vue === "categories") await renommerCategorie(choix, nom);
      else await renommerTiers(choix, nom);
      renomme = null;
    }, "Renommé.");
  }
  function fusionner() {
    const source = choix;
    const cible = fusion;
    agir(async () => {
      if (vue === "categories") await fusionnerCategories(source, cible);
      else await fusionnerTiers(source, cible);
      fusion = null;
      choix = cible;
    }, "Fusion faite : toutes les opérations ont suivi.");
  }
  function supprimer() {
    const id = choix;
    agir(async () => {
      if (vue === "categories") await supprimerCategorie(id);
      else await supprimerTiers(id);
      choix = null;
    }, "Supprimé.");
  }
  function ajouterBeneficiaire() {
    const nom = nouveauBeneficiaire.trim();
    if (!nom) return;
    agir(async () => {
      choix = await creerBeneficiaire(nom);
      nouveauBeneficiaire = "";
      ajout = false;
    }, "Bénéficiaire ajouté : il est proposé dans l'onglet Virement.");
  }
  function marquerBeneficiaire(id, oui) {
    agir(async () => {
      await definirBeneficiaire(id, oui);
      if (!oui && vue === "beneficiaires") choix = null;
    }, oui ? "Bénéficiaire ajouté : il est proposé dans l'onglet Virement." : "Retiré des bénéficiaires. Ses opérations ne changent pas.");
  }
  function categorieParDefaut(id) {
    agir(() => definirCategorieTiers(choix, id), "Catégorie par défaut enregistrée : elle sera proposée à la saisie.");
  }

  /** « 12 opérations, 2 sous-catégories » : pourquoi l'élément ne peut pas être supprimé. */
  function utilisation(x) {
    const ops = x.usages > 1 ? `${x.usages} opérations` : `${x.usages} opération`;
    const filles = vue === "categories" ? enfants(x.id).length : 0;
    if (!filles) return ops;
    return `${ops}, ${filles > 1 ? `${filles} sous-catégories` : `${filles} sous-catégorie`}`;
  }
  const peutSupprimer = (x) => x.usages === 0 && (vue !== "categories" || !enfants(x.id).length);
  const supprimable = $derived(element && peutSupprimer(element));

  // Clic droit sur une catégorie ou un tiers : ses actions, sans passer par la fiche.
  let champFusion = $state();
  let champNouveau = $state();
  async function choisirPuis(x, f) {
    choix = x.id;
    await tick();
    f();
  }
  function menuElement(e, x) {
    const categorie = vue === "categories";
    ouvrirMenu(e, [
      { libelle: "Afficher la fiche", icone: "oeil", action: () => (choix = x.id) },
      "-",
      !lectureSeule && { libelle: "Renommer…", icone: "crayon", action: () => choisirPuis(x, () => (renomme = x.nom)) },
      !lectureSeule && { libelle: "Fusionner dans…", action: () => choisirPuis(x, () => champFusion?.focus()) },
      !lectureSeule && categorie && x.parent_id === null && {
        libelle: "Nouvelle sous-catégorie…", icone: "plus",
        action: async () => { nouveau.parent = x.id; ajout = true; await tick(); champNouveau?.focus(); },
      },
      !lectureSeule && !categorie && { libelle: x.beneficiaire ? "Retirer des bénéficiaires" : "Ajouter aux bénéficiaires", icone: "virement", action: () => marquerBeneficiaire(x.id, !x.beneficiaire) },
      "-",
      !lectureSeule && {
        libelle: "Supprimer", icone: "corbeille", danger: true, desactive: !peutSupprimer(x),
        aide: peutSupprimer(x) ? "" : "Encore utilisée : fusionnez-la dans une autre pour la faire disparaître",
        action: () => choisirPuis(x, supprimer),
      },
    ], categorie ? x.libelle ?? x.nom : x.nom);
  }
</script>

<h2>Catégories et tiers</h2>
{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

<div class="volets">
  <section class="liste carte" aria-label="Liste">
    <Segments large etiquette="Catégories, tiers ou bénéficiaires" options={[["categories", "Catégories", categories.length], ["tiers", "Tiers", tiers.length], ["beneficiaires", "Bénéficiaires", beneficiaires.length]]} valeur={vue} onchoisir={changerVue} />
    <div class="outils">
      <input type="search" placeholder={vue === "categories" ? "Filtrer les catégories" : vue === "tiers" ? "Filtrer les tiers" : "Filtrer les bénéficiaires"} bind:value={filtre} aria-label="Filtrer" />
      {#if vue !== "tiers" && !lectureSeule}
        <button class="mini" onclick={async () => { ajout = !ajout; await tick(); if (ajout) champNouveau?.focus(); }} aria-expanded={ajout}>{vue === "categories" ? "+ Nouvelle" : "+ Nouveau"}</button>
      {/if}
    </div>
    {#if ajout && vue === "categories"}
      <div class="ajout" transition:slide={{ duration: duree(160) }}>
        <input placeholder="Nom de la catégorie" bind:value={nouveau.nom} bind:this={champNouveau} />
        <select bind:value={nouveau.parent} aria-label="Niveau">
          <option value={null}>Premier niveau</option>
          {#each racines as r}<option value={r.id}>Sous-catégorie de « {r.nom} »</option>{/each}
        </select>
        {#if nouveau.parent === null}
          <select bind:value={nouveau.nature} aria-label="Nature"><option value="depense">Dépense</option><option value="revenu">Revenu</option></select>
        {/if}
        <button class="primaire" disabled={!nouveau.nom.trim()} onclick={() => agir(async () => { await creerCategorie(nouveau.parent, nouveau.nom, nouveau.nature); nouveau.nom = ""; ajout = false; }, "Catégorie créée.")}>Ajouter</button>
      </div>
    {/if}
    {#if ajout && vue === "beneficiaires"}
      <div class="ajout" transition:slide={{ duration: duree(160) }}>
        <input placeholder="Nom de la personne" aria-label="Nom du bénéficiaire" bind:value={nouveauBeneficiaire} bind:this={champNouveau} onkeydown={(e) => e.key === "Enter" && ajouterBeneficiaire()} />
        <button class="primaire" disabled={!nouveauBeneficiaire.trim()} onclick={ajouterBeneficiaire}>Ajouter</button>
      </div>
    {/if}
    <ul class="elements">
      {#if vue === "categories"}
        {#each racines as r}
          {#if garde(r.libelle) || enfants(r.id).some((e) => garde(e.libelle))}
            {@render ligne(r, false)}
            {#each enfants(r.id) as e}
              {#if garde(e.libelle)}{@render ligne(e, true)}{/if}
            {/each}
          {/if}
        {/each}
      {:else}
        {#each tiersFiltres as t}
          {@render ligne(t, false)}
        {:else}
          <li class="doux">{vue === "tiers" ? "Aucun tiers." : "Aucun bénéficiaire."}</li>
        {/each}
      {/if}
    </ul>
  </section>

  <section class="fiche" aria-live="polite">
    {#if !element}
      <div class="carte vide">
        {#if vue === "beneficiaires"}<p>Les bénéficiaires sont les personnes à qui vous faites des virements sans suivre leur compte dans Pointo. Dans le registre, onglet Virement, choisissez-les à la place d'un de vos comptes.</p>{/if}
        <p>Choisissez {vue === "categories" ? "une catégorie" : vue === "tiers" ? "un tiers" : "un bénéficiaire"} à gauche pour voir ses totaux, ses douze derniers mois et ses dernières opérations.</p>
        {#if vue === "tiers"}<p><button class="lien" onclick={() => onaller("rapports", { rapport: "tiers" })}>Voir le rapport « Qui je paie » →</button></p>{/if}
      </div>
    {:else}
      {#key choix}
      <div class="carte arrive">
        <div class="titre">
          {#if renomme !== null}
            <input bind:value={renomme} aria-label="Nouveau nom" onkeydown={(e) => e.key === "Enter" && renommer()} />
            <button class="primaire" onclick={renommer}>OK</button>
            <button onclick={() => (renomme = null)}>Annuler</button>
          {:else}
            <h3>{fiche?.titre ?? element.libelle ?? element.nom}</h3>
            {#if vue === "categories"}<span class="etiquette">{element.nature === "revenu" ? "Revenu" : "Dépense"}</span>{/if}
          {/if}
        </div>
        {#if fiche}
          <div class="chiffres">
            <div><small>Ce mois-ci</small><strong class:negatif={fiche.total_mois.startsWith("-")}>{fiche.total_mois}</strong></div>
            <div><small>Depuis le 1er janvier</small><strong class:negatif={fiche.total_annee.startsWith("-")}>{fiche.total_annee}</strong></div>
            <div><small>Moyenne sur 12 mois</small><strong>{fiche.moyenne_12_mois}</strong></div>
            {#if fiche.budget}<div><small>Budget</small><strong>{fiche.budget}</strong></div>{/if}
          </div>
          {#each fiche.details as d}<p class="doux detail">{d}</p>{/each}
          {#if fiche.serie.length}
            <Barres titre="Douze derniers mois" devise={fiche.devise} series={["Montant"]} groupes={fiche.serie.map((p) => ({ libelle: p.libelle, valeurs: [p.centimes] }))} hauteur={140} />
          {/if}
        {/if}
      </div>
      {/key}

      {#if !lectureSeule}
        <div class="carte actions">
          <button class="mini" onclick={() => (renomme = element.nom)}>Renommer</button>
          <span class="fusion">
            <select bind:value={fusion} aria-label="Fusionner dans" bind:this={champFusion}>
              <option value={null}>Fusionner dans…</option>
              {#if vue === "categories"}
                {#each categories.filter((x) => x.id !== element.id) as x}<option value={x.id}>{x.libelle}</option>{/each}
              {:else}
                {#each tiers.filter((x) => x.id !== element.id).sort((a, b) => a.nom.localeCompare(b.nom, "fr")) as x}<option value={x.id}>{x.nom}</option>{/each}
              {/if}
            </select>
            {#if fusion !== null}<button class="primaire mini" onclick={fusionner}>Fusionner</button>{/if}
          </span>
          {#if vue !== "categories"}
            <label class="defaut"><input type="checkbox" checked={element.beneficiaire} onchange={(e) => marquerBeneficiaire(element.id, e.currentTarget.checked)} /> Bénéficiaire de virements</label>
            <label class="defaut">Catégorie par défaut
              <select value={element.categorie_id ?? ""} onchange={(e) => categorieParDefaut(e.currentTarget.value === "" ? null : Number(e.currentTarget.value))}>
                <option value="">Aucune</option>
                {#each categories as c}<option value={c.id}>{c.libelle}</option>{/each}
              </select>
            </label>
          {/if}
          {#if supprimable}
            <button class="mini danger" onclick={supprimer}>Supprimer</button>
          {:else}
            <small class="doux">{utilisation(element)} : fusionnez pour le faire disparaître.</small>
          {/if}
        </div>
      {/if}

      {#if fiche}
        <div class="carte">
          <h3>Dernières opérations <small class="doux">({fiche.nombre_operations} en tout)</small></h3>
          <ul class="operations">
            {#each fiche.dernieres as o}
              <li>
                <button class="ligne-op" onclick={() => onoperation(o)} title="Ouvrir dans le registre">
                  <span>{dateFr(o.date)}</span>
                  <span class="op-texte">{vue === "categories" ? o.tiers || o.memo : o.categorie || o.memo}<small>{o.compte}{o.memo && vue === "categories" && o.tiers ? ` · ${o.memo}` : ""}</small></span>
                  <span class="montant" class:negatif={o.centimes < 0}>{o.montant}</span>
                </button>
              </li>
            {:else}
              <li class="doux">Aucune opération.</li>
            {/each}
          </ul>
        </div>
      {/if}
    {/if}
  </section>
</div>

{#snippet ligne(x, sous)}
  <li>
    <button class="element" class:sous class:actif={choix === x.id} aria-current={choix === x.id ? "true" : undefined} onclick={() => (choix = x.id)} oncontextmenu={(e) => menuElement(e, x)}>
      <span class="nom">{vue === "categories" ? x.nom : x.nom}{#if vue !== "categories" && x.categorie}<small>{x.categorie}</small>{/if}</span>
      <span class="usages" title="Nombre d'opérations">{x.usages}</span>
    </button>
  </li>
{/snippet}

<style>
  .volets { display: grid; grid-template-columns: minmax(15rem, 22rem) minmax(0, 1fr); gap: 1rem; align-items: start; }
  @media (max-width: 820px) { .volets { grid-template-columns: 1fr; } }
  .liste { padding: 0.5rem; position: sticky; top: 0.5rem; max-height: calc(100vh - var(--haut-bandeau) - 2rem); display: flex; flex-direction: column; }
  .outils { display: flex; gap: 0.4rem; margin: 0.5rem 0; }
  .outils input { flex: 1; min-width: 0; }
  .ajout { display: grid; gap: 0.35rem; margin-bottom: 0.5rem; }
  .elements { list-style: none; margin: 0; padding: 0; overflow-y: auto; overscroll-behavior: contain; flex: 1; }
  .element {
    width: 100%; display: flex; gap: 0.5rem; align-items: center; text-align: left; font: inherit; color: inherit;
    background: transparent; border: 0; box-shadow: none; transform: none; padding: 0.35rem 0.5rem; border-radius: 6px;
  }
  .element.sous { padding-left: 1.4rem; font-size: 0.94rem; }
  .element:hover { background: color-mix(in srgb, var(--encre) 8%, transparent); }
  .element.actif { background: color-mix(in srgb, var(--encre) 15%, transparent); font-weight: 600; }
  .nom { flex: 1; min-width: 0; display: grid; }
  .nom small { color: var(--texte-doux); font-weight: 400; font-size: 0.8rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .usages { font-size: 0.78rem; color: var(--texte-doux); font-variant-numeric: tabular-nums; }
  .fiche { display: grid; gap: var(--marge-carte); }
  .fiche .carte { margin: 0; }
  .arrive { animation: monter calc(var(--vitesse) * 1.2) ease-out; }
  .vide { color: var(--texte-doux); }
  .titre { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; }
  .titre h3 { margin: 0; font-size: 1.2rem; }
  .etiquette { font-size: 0.75rem; padding: 0.05rem 0.45rem; border-radius: 999px; background: var(--brume); color: var(--texte-doux); }
  .chiffres { display: flex; flex-wrap: wrap; gap: 0.75rem 2rem; margin: 0.75rem 0; }
  .chiffres div { display: grid; }
  .chiffres small { color: var(--texte-doux); }
  .chiffres strong { font-size: 1.15rem; font-variant-numeric: tabular-nums; }
  .detail { margin: 0 0 0.5rem; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.6rem; align-items: center; }
  .fusion { display: inline-flex; gap: 0.3rem; }
  .defaut { display: inline-flex; gap: 0.4rem; align-items: center; font-size: 0.9rem; }
  .defaut select { max-width: 16rem; }
  .operations { list-style: none; margin: 0; padding: 0; display: grid; gap: 1px; }
  .ligne-op {
    width: 100%; display: grid; grid-template-columns: 6rem minmax(0, 1fr) auto; gap: 0.6rem; align-items: center;
    text-align: left; background: transparent; border: 0; box-shadow: none; transform: none; padding: 0.35rem 0.4rem; border-radius: 6px; font: inherit; color: inherit;
  }
  .ligne-op:hover { background: color-mix(in srgb, var(--encre) 8%, transparent); }
  .op-texte { display: grid; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .op-texte small { color: var(--texte-doux); }
  .negatif { color: var(--crayon); }
  .doux { color: var(--texte-doux); }
</style>

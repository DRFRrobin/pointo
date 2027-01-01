<script>
  import { enFiches } from "./lib/fiches.js";
  import { sansDoublon } from "./lib/garde.js";
  // Échéancier façon Money : les factures et dépôts à venir rangés par urgence (en retard,
  // aujourd'hui, cette semaine, ce mois-ci, plus tard), avec Payer / Déposer (montant ajustable)
  // et Ignorer ; ou un calendrier du mois. Puis la liste des échéances et les abonnements détectés.
  import { dateFr, montantDevise } from "./lib/format.js";
  import { prendre, demande } from "./lib/compteActif.svelte.js";
  import { decalerJours, decalerMois } from "./lib/saisie.js";
  import ChoixCategorie from "./ChoixCategorie.svelte";
  import MontantSens from "./MontantSens.svelte";
  import { onMount } from "svelte";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import { annoncerAnnulable } from "./lib/annonces.svelte.js";
  import Aide from "./Aide.svelte";
  import Icone from "./Icone.svelte";
  import Segments from "./Segments.svelte";
  import {
    listeEcheances, enregistrerEcheance, supprimerEcheance, traiterEcheances,
    validerOccurrence, ignorerOccurrence, listeComptes, listeCategories, aujourdHui,
    abonnementsDetectes, creerEcheanceAbonnement, ecarterAbonnement, retablirAbonnements, echeancesAVenir,
  } from "./lib/api.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {}, onaller = () => {} } = $props();

  const auj = aujourdHui();
  let aVenir = $state([]);
  let affichage = $state("liste"); // ou "calendrier"
  let moisCal = $state(`${auj.slice(0, 7)}-01`);
  let jourChoisi = $state(null);
  let ajuste = $state(null);
  let pret = $state(false);
  // « Nouvelle échéance » depuis Ctrl+K (même si l'écran est déjà affiché).
  $effect(() => {
    if (pret && demande.nom === "nouvelle-echeance" && prendre("nouvelle-echeance") != null && !lectureSeule) nouvelle();
  }); // clé de l'occurrence dont on ajuste le montant

  /** Occurrences à traiter : rappels en retard (une ligne par échéance, avec leur nombre), puis celles des 400 prochains jours, sans doublon. */
  const occurrences = $derived.by(() => {
    const vues = new Set();
    const toutes = [];
    for (const o of [...aValider, ...aVenir]) {
      const k = cle(o);
      if (!vues.has(k)) {
        vues.add(k);
        toutes.push(o);
      }
    }
    toutes.sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0));
    // Seule la plus proche occurrence de chaque échéance peut être payée ou ignorée.
    const premiere = new Set();
    return toutes.map((o) => {
      const actionnable = !premiere.has(o.echeance_id);
      premiere.add(o.echeance_id);
      return { ...o, actionnable };
    });
  });
  const finSemaine = decalerJours(auj, 7);
  const finMois = decalerJours(decalerMois(`${auj.slice(0, 7)}-01`, 1), -1);
  const GROUPES = [
    ["retard", "En retard", (d) => d < auj],
    ["aujourdhui", "Aujourd'hui", (d) => d === auj],
    ["semaine", "Cette semaine", (d) => d > auj && d <= finSemaine],
    ["mois", "Ce mois-ci", (d) => d > finSemaine && d <= finMois],
    ["plus_tard", "Plus tard", (d) => d > finSemaine && d > finMois && d <= decalerJours(auj, 60)],
  ];
  const groupes = $derived(GROUPES.map(([code, titre, garde]) => ({ code, titre, lignes: occurrences.filter((o) => garde(o.date)) })).filter((g) => g.lignes.length));
  const totalMois = $derived(occurrences.filter((o) => o.date <= finMois).reduce((s, o) => s + o.centimes * o.nombre, 0));

  // Calendrier : semaines du lundi au dimanche couvrant le mois affiché.
  const semaines = $derived.by(() => {
    const premier = new Date(Number(moisCal.slice(0, 4)), Number(moisCal.slice(5, 7)) - 1, 1);
    const decal = (premier.getDay() + 6) % 7;
    let jour = decalerJours(moisCal, -decal);
    const fin = decalerJours(decalerMois(moisCal, 1), -1);
    const s = [];
    while (s.length < 6 && (s.length === 0 || jour <= fin)) {
      const semaine = [];
      for (let i = 0; i < 7; i++) {
        semaine.push({ date: jour, dansMois: jour.slice(0, 7) === moisCal.slice(0, 7), items: occurrences.filter((o) => o.date === jour) });
        jour = decalerJours(jour, 1);
      }
      s.push(semaine);
    }
    return s;
  });
  const NOMS_MOIS = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
  const titreMois = $derived(`${NOMS_MOIS[Number(moisCal.slice(5, 7)) - 1]} ${moisCal.slice(0, 4)}`);
  const lignesJour = $derived(jourChoisi ? occurrences.filter((o) => o.date === jourChoisi) : []);

  let echeances = $state([]);
  let aValider = $state([]);
  let comptes = $state([]);
  let categories = $state([]);
  let erreur = $state("");
  let formulaire = $state(null);
  let montantsAjustes = $state({}); // "id|date" -> montant saisi
  let abonnements = $state(null); // abonnements détectés (3.5)

  const JOURS_SEMAINE = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
  const PERIODES = { jours: ["jour", "jours"], semaines: ["semaine", "semaines"], mois: ["mois", "mois"] };

  async function charger() {
    try {
      echeances = await listeEcheances();
      const t = await traiterEcheances();
      aValider = t.a_valider;
      aVenir = await echeancesAVenir(400).catch(() => []);
      if (t.creees) onmodifie();
      abonnements = await abonnementsDetectes().catch(() => null);
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(async () => {
    comptes = (await listeComptes().catch(() => [])).filter((c) => !c.ferme);
    categories = await listeCategories().catch(() => []);
    charger();
    pret = true;
  });
  $effect(() => {
    rafraichir;
    charger();
  });

  /** Le formulaire s'ouvre sous le titre : on le montre, prêt à taper. */
  function montrerFormulaire() {
    setTimeout(() => {
      const f = document.getElementById("formulaire-echeance");
      f?.scrollIntoView({ block: "center", behavior: duree(1) ? "smooth" : "auto" });
      (f?.querySelector("[data-premier] input") ?? f?.querySelector("select"))?.focus({ preventScroll: true });
    }, duree(200));
  }

  function nouvelle() {
    montrerFormulaire();
    formulaire = {
      id: 0, compte_id: comptes[0]?.id, compte_destination: null, tiers: "", categorie_id: null,
      montant: "", memo: "", frequence: { periode: "mois", intervalle: 1 }, jour: "comme_la_date_de_debut",
      date_debut: aujourdHui(), duree: "sans_fin", date_fin: aujourdHui(), occurrences: 12,
      mode: "rappel", report_jour_ouvre: false,
      // champs d'édition du jour
      jour_type: "comme_debut", jour_fixe: 1, jour_rang: 1, jour_semaine: "lundi", virement: false,
    };
  }

  function modifier(e) {
    const j = e.jour;
    const jour_type = typeof j === "string" ? (j === "dernier_du_mois" ? "dernier" : "comme_debut") : "fixe" in j ? "fixe" : "nieme";
    formulaire = {
      // $state.snapshot : structuredClone échoue sur une donnée réactive (bug : « Modifier » ne
      // faisait rien).
      ...$state.snapshot(e),
      jour_type,
      jour_fixe: typeof j === "object" && "fixe" in j ? j.fixe : 1,
      jour_rang: typeof j === "object" && "nieme_jour_semaine" in j ? j.nieme_jour_semaine.rang : 1,
      jour_semaine: typeof j === "object" && "nieme_jour_semaine" in j ? j.nieme_jour_semaine.jour : "lundi",
      duree: typeof e.duree === "string" ? "sans_fin" : "jusqu_au" in e.duree ? "jusqu_au" : "occurrences",
      date_fin: typeof e.duree === "object" && "jusqu_au" in e.duree ? e.duree.jusqu_au : e.date_debut,
      occurrences: typeof e.duree === "object" && "occurrences" in e.duree ? e.duree.occurrences : 12,
      virement: e.compte_destination !== null,
    };
    montrerFormulaire();
  }

  function versDto(f) {
    const jour =
      f.jour_type === "fixe" ? { fixe: Number(f.jour_fixe) }
      : f.jour_type === "dernier" ? "dernier_du_mois"
      : f.jour_type === "nieme" ? { nieme_jour_semaine: { rang: Number(f.jour_rang), jour: f.jour_semaine } }
      : "comme_la_date_de_debut";
    const duree =
      f.duree === "jusqu_au" ? { jusqu_au: f.date_fin }
      : f.duree === "occurrences" ? { occurrences: Number(f.occurrences) }
      : "sans_fin";
    return {
      id: f.id, compte_id: Number(f.compte_id),
      compte_destination: f.virement && f.compte_destination ? Number(f.compte_destination) : null,
      tiers: f.virement ? "" : f.tiers, categorie_id: f.virement ? null : f.categorie_id,
      // Un virement récurrent a toujours un montant positif (le sens est donné par les comptes).
      montant: f.virement ? String(f.montant ?? "").trim().replace(/^[-−+]\s*/, "") : f.montant, memo: f.memo,
      frequence: { periode: f.frequence.periode, intervalle: Number(f.frequence.intervalle) },
      jour, date_debut: f.date_debut, duree, mode: f.mode, report_jour_ouvre: f.report_jour_ouvre,
    };
  }

  const agir = sansDoublon(agirSansGarde);

  async function agirSansGarde(f, message = "") {
    erreur = "";
    try {
      await f();
      if (message) annoncerAnnulable(message);
      await charger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }

  const enregistrer = sansDoublon(enregistrerSansGarde);

  async function enregistrerSansGarde() {
    const message = formulaire.id ? "Échéance modifiée." : "Échéance créée.";
    await agir(async () => {
      await enregistrerEcheance(versDto(formulaire));
      formulaire = null;
    }, message);
  }

  const payer = (o) =>
    agir(async () => { await validerOccurrence(o.echeance_id, o.date, montantAjuste(o)); ajuste = null; },
      o.compte_destination ? `Virement « ${o.libelle} » enregistré.` : o.centimes < 0 ? `« ${o.libelle} » payée.` : `« ${o.libelle} » déposée.`);
  const deviseCompte = $derived(comptes[0]?.devise ?? "EUR");
  const cle = (o) => `${o.echeance_id}|${o.date}`;
  // Montant ajusté d'un rappel : tapé sans signe, il garde le sens de l'échéance (bug : « 92 »
  // pour un prélèvement de -89,00 devenait une recette de 92,00).
  function montantAjuste(o) {
    const t = String(montantsAjustes[cle(o)] ?? "").trim();
    if (!t) return null;
    if (/^[-−+]/.test(t) || o.compte_destination) return t;
    return o.centimes < 0 ? `-${t}` : t;
  }
  let aSupprimer = $state(null); // id de l'échéance dont on confirme la suppression
  const libelleJour = (j) =>
    typeof j === "string" ? (j === "dernier_du_mois" ? "dernier jour du mois" : "même jour que le début")
    : "fixe" in j ? `le ${j.fixe}` : `${j.nieme_jour_semaine.rang === 5 ? "dernier" : j.nieme_jour_semaine.rang + "e"} ${j.nieme_jour_semaine.jour}`;
  const libelleFreq = ({ intervalle: n, periode }) =>
    periode === "jours" ? (n > 1 ? `tous les ${n} jours` : "tous les jours")
    : periode === "semaines" ? (n > 1 ? `toutes les ${n} semaines` : "toutes les semaines")
    : n > 1 ? `tous les ${n} mois` : "tous les mois";
</script>

<div class="entete-page">
  <h2>Échéancier</h2>
  <span class="aide-titre"><Aide titre="À propos de l'échéancier">Loyer, abonnements, salaire, virements réguliers. En « saisie automatique », l'opération est créée à la date prévue (même si Pointo était fermé) ; en « rappel », vous la validez avec « Payer » ou « Déposer », avec un montant ajusté si besoin. Une échéance se traite dans l'ordre des dates.</Aide></span>
  <Segments etiquette="Affichage" options={[["liste", "À payer"], ["calendrier", "Calendrier"]]} valeur={affichage} onchoisir={(v) => (affichage = v)} />
  {#if !lectureSeule && !formulaire}
    <button class="primaire" onclick={nouvelle} disabled={!comptes.length}>Nouvelle échéance</button>
  {/if}
</div>
{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

{#if formulaire}{@render edition()}{/if}

{#if affichage === "liste"}
  {#if groupes.length}
    <p class="resume">D'ici la fin du mois : <strong class:negatif={totalMois < 0}>{montantDevise(totalMois, deviseCompte)}</strong> <small class="doux">(dépôts moins factures)</small></p>
    {#each groupes as g (g.code)}
      <section class="groupe {g.code}">
        <h3>{g.titre} <small>({g.lignes.reduce((s, o) => s + o.nombre, 0)})</small></h3>
        <ul>
          {#each g.lignes as o (cle(o))}
            {@render occurrence(o)}
          {/each}
        </ul>
      </section>
    {/each}
  {:else}
    <div class="carte ecran-vide">
      <Icone nom="echeancier" taille="2.2rem" />
      <p>Rien à payer ni à recevoir dans les 60 prochains jours.</p>
      {#if !echeances.length && !lectureSeule}<button class="primaire" onclick={nouvelle} disabled={!comptes.length}>Ajouter un loyer, un salaire, un abonnement…</button>{/if}
    </div>
  {/if}
{:else}
  <div class="calendrier carte">
    <div class="tete-cal">
      <button class="mini" onclick={() => { moisCal = decalerMois(moisCal, -1); jourChoisi = null; }} aria-label="Mois précédent">‹</button>
      <strong>{titreMois}</strong>
      <button class="mini" onclick={() => { moisCal = decalerMois(moisCal, 1); jourChoisi = null; }} aria-label="Mois suivant">›</button>
      <button class="lien" onclick={() => { moisCal = `${auj.slice(0, 7)}-01`; jourChoisi = auj; }}>Aujourd'hui</button>
    </div>
    <div class="grille" role="grid" aria-label="Échéances de {titreMois}">
      {#each ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."] as j}<div class="nom-jour" role="columnheader">{j}</div>{/each}
      {#each semaines as semaine}
        {#each semaine as jour}
          <button
            class="jour"
            class:hors={!jour.dansMois}
            class:auj={jour.date === auj}
            class:choisi={jour.date === jourChoisi}
            class:passe={jour.date < auj}
            role="gridcell"
            aria-label="{dateFr(jour.date)} : {jour.items.length > 1 ? `${jour.items.length} échéances` : `${jour.items.length} échéance`}"
            onclick={() => (jourChoisi = jour.date)}
          >
            <span class="num">{Number(jour.date.slice(8))}</span>
            {#each jour.items.slice(0, 3) as o}
              <span class="puce" class:depot={o.centimes > 0} class:retard={o.date < auj} title="{o.libelle} {o.montant}">{o.libelle || "(sans libellé)"}</span>
            {/each}
            {#if jour.items.length > 3}<span class="plus">+{jour.items.length - 3}</span>{/if}
          </button>
        {/each}
      {/each}
    </div>
  </div>
  {#if jourChoisi}
    <section class="groupe">
      <h3>Le {dateFr(jourChoisi)}</h3>
      <ul>
        {#each lignesJour as o (cle(o))}
          {@render occurrence(o)}
        {:else}
          <li class="doux">Aucune échéance ce jour-là.</li>
        {/each}
      </ul>
    </section>
  {/if}
{/if}

{#snippet occurrence(o)}
  <li class="occurrence" class:retard={o.date < auj} out:slide={{ duration: duree(200) }}>
    <span class="date">{dateFr(o.date)}</span>
    <span class="libelle">
      {o.libelle || "(sans libellé)"}
      <small>{o.compte}{o.compte_destination ? ` → ${o.compte_destination}` : ""} · {o.mode === "automatique" ? "automatique" : "rappel"}</small>
      {#if o.nombre > 1}<small>{o.nombre} en attente depuis cette date</small>{/if}
    </span>
    {#if ajuste === cle(o)}
      <input class="montant" size="9" placeholder={o.montant} bind:value={montantsAjustes[cle(o)]} aria-label="Montant réel" onkeydown={(e) => { if (e.key === "Enter") payer(o); if (e.key === "Escape") ajuste = null; }} />
    {:else}
      <span class="montant" class:negatif={o.centimes < 0}>{o.montant}</span>
    {/if}
    <span class="actions">
      {#if !lectureSeule && o.actionnable}
        <button class="mini primaire" onclick={() => payer(o)} title="Créer l'opération maintenant">{o.compte_destination ? "Virer" : o.centimes < 0 ? "Payer" : "Déposer"}</button>
        {#if ajuste !== cle(o)}<button class="mini" onclick={() => (ajuste = cle(o))} title="Payer un autre montant (facture variable)">Montant…</button>{/if}
        <button class="mini" onclick={() => agir(() => ignorerOccurrence(o.echeance_id, o.date), `« ${o.libelle} » ignorée cette fois.`)} title="Sauter cette occurrence sans rien créer">Ignorer</button>
      {:else if !o.actionnable}
        <small class="doux" title="Traitez d'abord l'occurrence précédente de cette échéance">ensuite</small>
      {/if}
    </span>
  </li>
{/snippet}

<h3 class="titre-liste">Toutes les échéances</h3>

{#snippet edition()}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <form class="carte edition" id="formulaire-echeance" transition:slide={{ duration: duree(200) }} onsubmit={(e) => { e.preventDefault(); enregistrer(); }}
    onkeydown={(e) => { if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); formulaire = null; } }}>
    <h3>{formulaire.id ? "Modifier l'échéance" : "Nouvelle échéance"}</h3>
    <div class="champs-ligne">
      <label>Compte
        <select bind:value={formulaire.compte_id}>{#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}</select>
      </label>
      <span class="coche"><label><input type="checkbox" bind:checked={formulaire.virement} /> C'est un virement vers un autre compte</label></span>
      {#if formulaire.virement}
        <select bind:value={formulaire.compte_destination} aria-label="Compte de destination">
          <option value={null}>— compte —</option>
          {#each comptes.filter((c) => c.id !== Number(formulaire.compte_id)) as c}<option value={c.id}>{c.nom}</option>{/each}
        </select>
      {/if}
    </div>
    <div class="champs-ligne">
      {#if !formulaire.virement}
        <label data-premier>Tiers <input bind:value={formulaire.tiers} placeholder="Propriétaire" /></label>
        <label>Catégorie
          <ChoixCategorie {categories} bind:value={formulaire.categorie_id} />
        </label>
      {/if}
      {#if formulaire.virement}
        <label>Montant <input size="10" bind:value={formulaire.montant} placeholder="200,00" /></label>
      {:else}
        <div class="champ">Montant <MontantSens bind:value={formulaire.montant} size="10" placeholder="750,00" /></div>
      {/if}
      <label>Mémo <input bind:value={formulaire.memo} /></label>
    </div>
    <div class="champs-ligne">
      <div class="champ">Tous les
        <span class="paire">
          <input type="number" min="1" style="width:4rem" bind:value={formulaire.frequence.intervalle} aria-label="Intervalle" />
          <select bind:value={formulaire.frequence.periode} aria-label="Période">{#each Object.entries(PERIODES) as [k, v]}<option value={k}>{v[formulaire.frequence.intervalle > 1 ? 1 : 0]}</option>{/each}</select>
        </span>
      </div>
      {#if formulaire.frequence.periode === "mois"}
        <label>Jour
          <select bind:value={formulaire.jour_type}>
            <option value="comme_debut">même jour que le début</option>
            <option value="fixe">jour fixe</option>
            <option value="dernier">dernier jour du mois</option>
            <option value="nieme">n-ième jour de semaine</option>
          </select>
        </label>
        {#if formulaire.jour_type === "fixe"}<input type="number" min="1" max="31" style="width:4rem" bind:value={formulaire.jour_fixe} aria-label="Jour du mois" />{/if}
        {#if formulaire.jour_type === "nieme"}
          <select bind:value={formulaire.jour_rang}>{#each [1, 2, 3, 4, 5] as r}<option value={r}>{r === 5 ? "dernier" : r + "e"}</option>{/each}</select>
          <select bind:value={formulaire.jour_semaine}>{#each JOURS_SEMAINE as j}<option>{j}</option>{/each}</select>
        {/if}
      {/if}
      <label>À partir du <input type="date" min="1900-01-01" max="2100-12-31" bind:value={formulaire.date_debut} /></label>
    </div>
    <div class="champs-ligne">
      <label>Durée
        <select bind:value={formulaire.duree}>
          <option value="sans_fin">sans fin</option>
          <option value="jusqu_au">jusqu'au</option>
          <option value="occurrences">nombre d'occurrences</option>
        </select>
      </label>
      {#if formulaire.duree === "jusqu_au"}<input type="date" min="1900-01-01" max="2100-12-31" bind:value={formulaire.date_fin} />{/if}
      {#if formulaire.duree === "occurrences"}<input type="number" min="1" style="width:5rem" bind:value={formulaire.occurrences} />{/if}
      <label>Mode
        <select bind:value={formulaire.mode}>
          <option value="rappel">rappel à valider</option>
          <option value="automatique">saisie automatique</option>
        </select>
      </label>
      <span class="coche"><label><input type="checkbox" bind:checked={formulaire.report_jour_ouvre} /> Reporter au jour ouvré suivant</label></span>
    </div>
    <p><button class="primaire" type="submit">Enregistrer</button> <button class="mini" type="button" onclick={() => (formulaire = null)}>Annuler</button></p>
  </form>
{/snippet}

<div class="defile-x">
<table {@attach enFiches}>
  <thead><tr><th>Échéance</th><th>Récurrence</th><th class="montant">Montant</th><th>Prochaine</th><th></th></tr></thead>
  <tbody>
    {#each echeances as e}
      <tr>
        <td>{e.tiers || e.memo || "(sans libellé)"} <small>{e.compte_nom}{e.destination_nom ? ` → ${e.destination_nom}` : ""} · {e.mode === "automatique" ? "automatique" : "rappel"}</small></td>
        <td>{libelleFreq(e.frequence)}{e.frequence.periode === "mois" ? `, ${libelleJour(e.jour)}` : ""}</td>
        <td class="montant">{e.montant}</td>
        <td>{e.prochaine ? dateFr(e.prochaine) : "terminée"}</td>
        <td>
          {#if !lectureSeule}
            {#if aSupprimer === e.id}
              <span class="confirmer" role="group" aria-label="Confirmer la suppression">
                Supprimer ? <small>(les opérations déjà créées restent)</small>
                <button class="mini danger" onclick={() => agir(async () => { await supprimerEcheance(e.id); aSupprimer = null; if (formulaire?.id === e.id) formulaire = null; }, "Échéance supprimée.")}>Oui, supprimer</button>
                <button class="mini" onclick={() => (aSupprimer = null)}>Non</button>
              </span>
            {:else}
              <button class="mini" onclick={() => modifier(e)}>Modifier</button>
              <button class="mini danger" onclick={() => (aSupprimer = e.id)}>Supprimer</button>
            {/if}
          {/if}
        </td>
      </tr>
    {:else}
      <tr><td colspan="5"><small>Aucune échéance.</small></td></tr>
    {/each}
  </tbody>
</table>
</div>

{#if abonnements && (abonnements.abonnements.length || abonnements.nombre_ecartes)}
  <div class="tete-abonnements">
    <h3>Abonnements détectés</h3>
    {#if abonnements.abonnements.length}
      <span>Coût sur un an : <strong>{abonnements.total_annuel}</strong></span>
    {/if}
  </div>
  <p><small>
    Paiements réguliers au même tiers (chaque mois, trimestre ou année) qui n'ont pas encore d'échéance.
    « Créer l'échéance » l'ajoute en mode rappel à partir du prochain paiement attendu ; vous pourrez la modifier.
  </small></p>
  {#if abonnements.abonnements.length}
    <div class="defile-x">
    <table {@attach enFiches}>
      <thead><tr><th>Tiers</th><th>Rythme</th><th class="montant">Montant</th><th>Paiements</th><th>Prochain attendu</th><th class="montant">Sur un an</th><th></th></tr></thead>
      <tbody>
        {#each abonnements.abonnements as a (a.cle)}
          <tr>
            <td>{a.tiers} <small>{a.compte}{a.categorie ? ` · ${a.categorie}` : ""}</small></td>
            <td>{a.rythme_libelle}</td>
            <td class="montant negatif">{a.montant}</td>
            <td>{a.nombre_paiements} <small>depuis le {dateFr(a.premier_paiement)}</small></td>
            <td>{dateFr(a.prochain_paiement)}</td>
            <td class="montant">{a.cout_annuel}</td>
            <td class="actions">
              {#if !lectureSeule}
                <button class="mini primaire" onclick={() => agir(() => creerEcheanceAbonnement(a.cle), `Échéance « ${a.tiers} » créée.`)}>Créer l'échéance</button>
                <button class="mini" onclick={() => agir(() => ecarterAbonnement(a.cle), `« ${a.tiers} » ne sera plus proposé.`)} title="Ne plus proposer cet abonnement">Écarter</button>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    </div>
  {/if}
  {#if abonnements.nombre_ecartes && !lectureSeule}
    <p><button class="lien" onclick={() => agir(retablirAbonnements)}>
      Proposer de nouveau {abonnements.nombre_ecartes === 1 ? "l'abonnement écarté" : `les ${abonnements.nombre_ecartes} abonnements écartés`}
    </button></p>
  {/if}
{/if}

<style>
  .edition { border-color: var(--encre); }
  .edition h3 { margin-top: 0; }
  .edition .champs-ligne { margin-bottom: 0.7rem; }
  .edition p { margin-bottom: 0; }
  .coche { padding-bottom: 0.25rem; }
  .coche label { display: inline-flex; align-items: center; gap: 0.35rem; }
  .paire { display: inline-flex; gap: 0.3rem; }
  .doux { color: var(--texte-doux); }
  .negatif { color: var(--crayon); }
  .resume { margin: 0.2rem 0 0.6rem; }
  .groupe h3 { margin: 0.9rem 0 0.35rem; font-size: 0.82rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--texte-doux); }
  .groupe.retard h3 { color: var(--crayon); }
  .groupe.aujourdhui h3 { color: var(--encre-texte); }
  .groupe ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.3rem; }
  .occurrence {
    display: grid; grid-template-columns: 6.5rem minmax(0, 1fr) 8rem auto; gap: 0.75rem; align-items: center;
    background: var(--surface); border: 1px solid var(--bordure); border-left: 4px solid var(--bordure); border-radius: var(--rayon); padding: 0.4rem 0.75rem;
  }
  .occurrence.retard { border-left-color: var(--crayon); }
  .groupe.aujourdhui .occurrence { border-left-color: var(--encre); }
  .occurrence .libelle { display: grid; min-width: 0; }
  .occurrence .libelle small { color: var(--texte-doux); }
  .occurrence .montant { text-align: right; font-variant-numeric: tabular-nums; }
  .occurrence .actions { display: flex; gap: 0.3rem; justify-content: flex-end; white-space: nowrap; }
  @media (max-width: 760px) { .occurrence { grid-template-columns: 5.5rem 1fr auto; } .occurrence .actions { grid-column: 1 / -1; justify-content: flex-start; } }
  .calendrier { padding: 0.6rem; }
  .tete-cal { display: flex; align-items: center; gap: 0.6rem; margin-bottom: 0.5rem; }
  .tete-cal strong { min-width: 9rem; text-align: center; text-transform: capitalize; }
  .grille { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 2px; }
  .nom-jour { font-size: 0.75rem; color: var(--texte-doux); text-align: center; padding: 0.2rem 0; }
  .jour {
    min-height: 5.2rem; display: flex; flex-direction: column; align-items: stretch; gap: 2px; padding: 0.2rem; text-align: left;
    background: var(--surface); border: 1px solid var(--bordure); border-radius: 6px; box-shadow: none; transform: none; font: inherit; color: inherit; overflow: hidden;
  }
  .jour.hors { opacity: 0.45; }
  .jour.passe .num { color: var(--texte-doux); }
  .jour.auj { border-color: var(--encre); box-shadow: inset 0 0 0 1px var(--encre); }
  .jour.choisi { background: color-mix(in srgb, var(--encre) 10%, var(--surface)); }
  .num { font-size: 0.8rem; font-weight: 600; }
  .puce {
    font-size: 0.72rem; padding: 0 0.3rem; border-radius: 4px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
    background: color-mix(in srgb, var(--crayon) 14%, transparent);
  }
  .puce.depot { background: color-mix(in srgb, var(--succes) 16%, transparent); }
  .puce.retard { outline: 1px solid var(--crayon); }
  .plus { font-size: 0.7rem; color: var(--texte-doux); }
  .titre-liste { margin-top: 1.8rem; }
  .tete-abonnements { display: flex; align-items: baseline; justify-content: space-between; gap: 1rem; margin-top: 1.5rem; }
  .actions { white-space: nowrap; }
</style>

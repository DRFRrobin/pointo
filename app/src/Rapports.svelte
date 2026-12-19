<script>
  // Galerie de rapports façon Money : des vignettes, puis le rapport choisi en plein écran, avec
  // ses réglages (compte, devise, période). Clic sur un total : les opérations derrière, puis
  // l'opération dans son registre. Les rapports favoris (étoile) passent en tête de galerie et
  // sont gardés dans le fichier de comptes.
  import { onMount } from "svelte";
  import Recapitulatif from "./Recapitulatif.svelte";
  import Courbe from "./Courbe.svelte";
  import Barres from "./Barres.svelte";
  import Icone from "./Icone.svelte";
  import { dateFr } from "./lib/format.js";
  import { regrouper, couleur } from "./lib/graphiques.js";
  import {
    listeComptes, rapportMensuel, rapportTiers, operationsRapport, rapportPatrimoine, rapportPrevision,
    rapportsFavoris, enregistrerRapportsFavoris, aujourdHui,
  } from "./lib/api.js";

  let { params = null, rafraichir = 0, onaller = () => {}, onoperation = () => {} } = $props();

  const RAPPORTS = [
    { id: "ou-va", titre: "Où va mon argent", texte: "Dépenses et revenus par catégorie, sur un mois, une année ou une période.", famille: "Dépenses" },
    { id: "mensuel", titre: "Évolution mois par mois", texte: "Les dépenses des douze derniers mois, et la moyenne.", famille: "Dépenses" },
    { id: "revenus", titre: "Revenus et dépenses", texte: "Ce qui rentre, ce qui sort, et ce qu'il reste chaque mois.", famille: "Revenus" },
    { id: "tiers", titre: "Qui je paie", texte: "Les tiers classés par montant sur la période.", famille: "Dépenses" },
    { id: "patrimoine", titre: "Évolution du patrimoine", texte: "Le total de vos comptes à chaque fin de mois.", famille: "Patrimoine" },
    { id: "prevision", titre: "Prévision de trésorerie", texte: "Le solde attendu des comptes courants sur 30 jours à 12 mois, avec les échéances à venir et les budgets.", famille: "Prévision" },
  ];
  const parId = Object.fromEntries(RAPPORTS.map((r) => [r.id, r]));

  const aujourd = aujourdHui();
  let comptes = $state([]);
  let favoris = $state([]); // [{ rapport, compte_id }]
  let compteId = $state(null);
  let devise = $state("");
  let nombre = $state(12);
  let jours = $state(91);
  let avecBudgets = $state(true);
  const HORIZONS = [
    { jours: 30, libelle: "30 jours" },
    { jours: 91, libelle: "3 mois" },
    { jours: 182, libelle: "6 mois" },
    { jours: 365, libelle: "12 mois" },
  ];
  const horizon = $derived(HORIZONS.find((h) => h.jours === Number(jours))?.libelle ?? `${jours} jours`);
  let debut = $state(`${Number(aujourd.slice(0, 4)) - 1}${aujourd.slice(4, 8)}${aujourd.slice(8)}`);
  let fin = $state(aujourd);
  let donnees = $state(null);
  let detail = $state(null); // { titre, operations }
  let moisActif = $state(null);
  let erreur = $state("");
  let chargement = $state(false);

  const rapport = $derived(params?.rapport && parId[params.rapport] ? params.rapport : null);
  const devises = $derived([...new Set(comptes.map((c) => c.devise))]);
  const estFavori = $derived(favoris.some((f) => f.rapport === rapport && (f.compte_id ?? null) === compteId));
  const galerie = $derived([
    ...favoris.filter((f) => parId[f.rapport]).map((f) => ({ ...parId[f.rapport], favori: f, nomCompte: comptes.find((c) => c.id === f.compte_id)?.nom })),
    ...RAPPORTS,
  ]);

  onMount(async () => {
    comptes = (await listeComptes().catch(() => [])).filter((c) => !c.ferme);
    favoris = await rapportsFavoris().catch(() => []);
  });

  // Réglages portés par l'historique (favori, palette) : compte choisi.
  $effect(() => {
    if (params && "compte_id" in params) compteId = params.compte_id ?? null;
  });

  const param = () => ({ compte_id: compteId, devise: compteId ? "" : devise, nombre: rapport === "prevision" ? Number(jours) : Number(nombre), debut, fin, annee: 0, mois: 0, budgets: avecBudgets });

  async function charger() {
    if (!rapport || rapport === "ou-va") return;
    erreur = "";
    detail = null;
    moisActif = null;
    chargement = true;
    try {
      const p = param();
      donnees = await { mensuel: rapportMensuel, revenus: rapportMensuel, tiers: rapportTiers, patrimoine: rapportPatrimoine, prevision: rapportPrevision }[rapport](p);
    } catch (e) {
      erreur = String(e);
      donnees = null;
    }
    chargement = false;
  }
  $effect(() => {
    rafraichir;
    rapport;
    compteId;
    devise;
    nombre;
    jours;
    avecBudgets;
    debut;
    fin;
    donnees = null;
    charger();
  });

  function ouvrir(id, f = null) {
    onaller("rapports", f ? { rapport: id, compte_id: f.compte_id ?? null } : { rapport: id });
  }

  async function basculerFavori() {
    const suivant = estFavori
      ? favoris.filter((f) => !(f.rapport === rapport && (f.compte_id ?? null) === compteId))
      : [...favoris, { rapport, compte_id: compteId }];
    try {
      await enregistrerRapportsFavoris(suivant);
      favoris = suivant;
    } catch (e) {
      erreur = String(e);
    }
  }

  async function voirTiers(l) {
    try {
      detail = { titre: l.nom, operations: await operationsRapport(param(), l.tiers_id ?? null) };
    } catch (e) {
      erreur = String(e);
    }
  }

  // Mois par mois : les catégories principales de 10 % ou plus de la période, le reste en « Autres ».
  const empilement = $derived.by(() => {
    if (rapport !== "mensuel" || !donnees?.mois) return null;
    const totaux = new Map();
    for (const m of donnees.mois) for (const c of m.categories ?? []) totaux.set(c.libelle, (totaux.get(c.libelle) ?? 0) + c.centimes);
    const { parts } = regrouper([...totaux].map(([libelle, centimes]) => ({ libelle, centimes })), 0.1, 6);
    const noms = parts.filter((p) => p.rang != null).map((p) => p.libelle);
    const autres = parts.some((p) => p.rang == null);
    const groupes = donnees.mois.map((m) => {
      const valeurs = noms.map((n) => m.categories?.find((c) => c.libelle === n)?.centimes ?? 0);
      if (autres) valeurs.push(m.depenses_centimes - valeurs.reduce((s, v) => s + v, 0));
      return { libelle: m.libelle, valeurs };
    });
    return {
      series: autres ? [...noms, "Autres"] : noms,
      couleurs: [...noms.map((_, i) => couleur(i)), ...(autres ? [couleur(null)] : [])],
      groupes,
    };
  });
  const moyenneDepenses = $derived(donnees?.mois?.length ? Math.round(donnees.mois.reduce((s, m) => s + m.depenses_centimes, 0) / donnees.mois.length) : 0);
  const maxTiers = $derived(rapport === "tiers" && donnees?.lignes ? Math.max(1, ...donnees.lignes.map((l) => Math.abs(l.centimes))) : 1);
  const pointBas = $derived(rapport === "prevision" && donnees?.point_bas ? donnees.points.findIndex((p) => p.date === donnees.point_bas.date) : null);
</script>

{#if !rapport}
  <div class="entete">
    <h2>Rapports</h2>
    <p class="doux">Choisissez un rapport. L'étoile, dans un rapport, le garde en tête de cette page avec ses réglages.</p>
  </div>
  <div class="galerie">
    {#each galerie as r, rang}
      <button class="vignette carte" class:favori={!!r.favori} style:--rang={rang} onclick={() => ouvrir(r.id, r.favori)}>
        <span class="famille">{r.favori ? "★ Favori" : r.famille}</span>
        <strong>{r.titre}</strong>
        <span class="doux">{r.favori && r.nomCompte ? `Compte : ${r.nomCompte}` : r.texte}</span>
        <svg class="apercu" viewBox="0 0 120 36" aria-hidden="true">
          {#if r.id === "patrimoine" || r.id === "prevision"}
            <path d={r.id === "patrimoine" ? "M2 30 L20 27 L38 28 L56 20 L74 18 L92 12 L118 6" : "M2 12 L18 12 L22 24 L40 22 L46 8 L70 9 L76 20 L118 14"} fill="none" stroke="currentColor" stroke-width="2.2" stroke-linejoin="round" />
          {:else if r.id === "tiers"}
            {#each [34, 24, 16, 10, 6] as w, i}<rect x="2" y={2 + i * 7} width={w * 3.4} height="5" rx="1.5" fill="currentColor" opacity={1 - i * 0.15} />{/each}
          {:else if r.id === "ou-va"}
            <circle cx="18" cy="18" r="14" fill="none" stroke-width="7" stroke-dasharray="38 50" style:stroke={couleur(0)} />
            <circle cx="18" cy="18" r="14" fill="none" stroke-width="7" stroke-dasharray="20 68" stroke-dashoffset="-40" style:stroke={couleur(1)} />
            <circle cx="18" cy="18" r="14" fill="none" stroke-width="7" stroke-dasharray="26 62" stroke-dashoffset="-62" style:stroke={couleur(null)} />
            {#each [0, 1, 2] as i}<rect x="42" y={6 + i * 9} width={70 - i * 18} height="5" rx="1.5" fill="currentColor" opacity="0.6" />{/each}
          {:else}
            {#each [18, 26, 14, 30, 22, 20, 28, 16] as hgt, i}
              {#if r.id === "mensuel"}
                <rect x={4 + i * 14.5} y={34 - hgt} width="8" height={hgt * 0.5} style:fill={couleur(0)} />
                <rect x={4 + i * 14.5} y={34 - hgt * 0.8} width="8" height={hgt * 0.3 - 1} style:fill={couleur(1)} />
                <rect x={4 + i * 14.5} y={34 - hgt} width="8" height={hgt * 0.2 - 1} rx="1" style:fill={couleur(null)} />
              {:else}
                <rect x={4 + i * 14.5} y={34 - hgt} width="5.5" height={hgt} rx="1" fill="currentColor" opacity="0.85" />
              {/if}
              {#if r.id === "revenus"}<rect x={10 + i * 14.5} y="8" width="5.5" height="26" rx="1" fill="currentColor" opacity="0.35" />{/if}
            {/each}
          {/if}
        </svg>
      </button>
    {/each}
  </div>
{:else}
  <div class="entete">
    <button class="retour" onclick={() => onaller("rapports")}><Icone nom="precedent" taille="1em" /> Tous les rapports</button>
    <h2>{parId[rapport].titre}</h2>
    {#if rapport !== "ou-va"}
      <button class="etoile" class:actif={estFavori} onclick={basculerFavori} aria-pressed={estFavori} title={estFavori ? "Retirer des favoris" : "Ajouter aux favoris (avec ces réglages)"}>{#key estFavori}<span class="etoile-forme"><Icone nom="etoile" plein={estFavori} taille="1.25rem" /></span>{/key}</button>
    {/if}
  </div>
  <!-- Passer d'un rapport à l'autre sans revenir à la galerie. -->
  <nav class="autres" aria-label="Autres rapports">
    {#each RAPPORTS as r (r.id)}
      <button class:actif={r.id === rapport} aria-current={r.id === rapport ? "page" : undefined} onclick={() => r.id !== rapport && ouvrir(r.id)}>{r.titre}</button>
    {/each}
  </nav>

  {#if rapport === "ou-va"}
    <Recapitulatif {rafraichir} />
  {:else}
    <div class="reglages carte">
      {#if rapport !== "patrimoine"}
        <label>Compte
          <select bind:value={compteId}>
            <option value={null}>{rapport === "prevision" ? "Tous les comptes courants" : "Tous les comptes"}</option>
            {#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}
          </select>
        </label>
      {/if}
      {#if !compteId && devises.length > 1 && rapport !== "prevision"}
        <label>Devise
          <select bind:value={devise}>
            <option value="">Devise de référence</option>
            {#each devises as d}<option value={d}>{d}</option>{/each}
          </select>
        </label>
      {/if}
      {#if rapport === "mensuel" || rapport === "revenus" || rapport === "patrimoine"}
        <label>Période
          <select bind:value={nombre}>
            <option value={6}>6 derniers mois</option>
            <option value={12}>12 derniers mois</option>
            <option value={24}>24 derniers mois</option>
          </select>
        </label>
      {:else if rapport === "tiers"}
        <label>Du <input type="date" min="1900-01-01" max="2100-12-31" bind:value={debut} /></label>
        <label>au <input type="date" min="1900-01-01" max="2100-12-31" bind:value={fin} /></label>
      {:else if rapport === "prevision"}
        <label>Horizon
          <select bind:value={jours}>
            {#each HORIZONS as h}<option value={h.jours}>{h.libelle}</option>{/each}
          </select>
        </label>
        <label class="case" title="Ajoute ce qui reste à dépenser de chaque budget, réparti jour par jour"><input type="checkbox" bind:checked={avecBudgets} /> Compter les budgets</label>
      {/if}
    </div>

    {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
    {#if chargement && !donnees}<p class="doux">Calcul…</p>{/if}

    {#if donnees && (rapport === "mensuel" || rapport === "revenus")}
      <div class="carte">
        {#if rapport === "mensuel" && empilement?.series.length}
          <Barres
            titre="{parId[rapport].titre}, par catégorie"
            devise={donnees.devise}
            series={empilement.series}
            couleurs={empilement.couleurs}
            groupes={empilement.groupes}
            empile
            reference={{ centimes: moyenneDepenses, libelle: "Moyenne" }}
            hauteur={240}
            actif={moisActif}
            onchoisir={(_, i) => (moisActif = moisActif === i ? null : i)}
          />
        {:else}
          <Barres
            titre={parId[rapport].titre}
            devise={donnees.devise}
            series={rapport === "revenus" ? ["Dépenses", "Revenus"] : ["Dépenses"]}
            couleurs={["var(--crayon)", "var(--succes)"]}
            groupes={donnees.mois.map((m) => ({ libelle: m.libelle, valeurs: rapport === "revenus" ? [m.depenses_centimes, m.revenus_centimes] : [m.depenses_centimes] }))}
            reference={{ centimes: moyenneDepenses, libelle: "Dépenses moyennes" }}
            hauteur={220}
            actif={moisActif}
            onchoisir={(_, i) => (moisActif = moisActif === i ? null : i)}
          />
        {/if}
        <p class="totaux">
          <span>Dépenses : <strong class="negatif">{donnees.total_depenses}</strong> <small>(moyenne {donnees.moyenne_depenses} par mois)</small></span>
          {#if rapport === "revenus"}<span>Revenus : <strong>{donnees.total_revenus}</strong> <small>(moyenne {donnees.moyenne_revenus} par mois)</small></span>{/if}
        </p>
      </div>
      <table>
        <thead><tr><th>Mois</th><th class="montant">Dépenses</th>{#if rapport === "revenus"}<th class="montant">Revenus</th><th class="montant">Reste</th>{/if}</tr></thead>
        <tbody>
          {#each donnees.mois as m, i}
            <tr class:actif={moisActif === i}>
              <td>{m.libelle}</td>
              <td class="montant negatif">{m.depenses}</td>
              {#if rapport === "revenus"}<td class="montant">{m.revenus}</td><td class="montant" class:negatif={m.solde_centimes < 0}>{m.solde}</td>{/if}
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="doux"><small>Les virements entre vos comptes ne sont comptés ni en dépense ni en revenu. Le détail par catégorie d'un mois est dans « <button class="lien" onclick={() => ouvrir("ou-va")}>Où va mon argent</button> ».</small></p>
    {:else if donnees && rapport === "tiers"}
      <p class="ligne-totaux">Du {dateFr(donnees.debut)} au {dateFr(donnees.fin)} · Dépenses <strong class="negatif">{donnees.total_depenses}</strong> · Revenus <strong>{donnees.total_revenus}</strong></p>
      <div class="deux">
        <table class="tiers">
          <thead><tr><th>Tiers</th><th class="montant">Opérations</th><th class="montant">Total</th></tr></thead>
          <tbody>
            {#each donnees.lignes as l}
              <tr class="cliquable" class:actif={detail?.titre === l.nom} onclick={() => voirTiers(l)}>
                <td>
                  <span class="nom-tiers">{l.nom}</span>
                  <span class="jauge" class:revenu={l.centimes > 0} style:width="{(Math.abs(l.centimes) / maxTiers) * 100}%"></span>
                </td>
                <td class="montant">{l.nombre}</td>
                <td class="montant" class:negatif={l.centimes < 0}>{l.total}</td>
              </tr>
            {:else}
              <tr><td colspan="3" class="doux">Aucune opération sur la période.</td></tr>
            {/each}
          </tbody>
        </table>
        {#if detail}
          {@render operations(detail)}
        {/if}
      </div>
    {:else if donnees && rapport === "patrimoine"}
      <div class="carte">
        <p class="totaux">Sur la période : <strong class:negatif={donnees.evolution_centimes < 0}>{donnees.evolution}</strong></p>
        <Courbe titre="Patrimoine" devise={donnees.devise} points={donnees.mois.map((m) => ({ libelle: m.libelle, centimes: m.centimes }))} hauteur={200} />
      </div>
      {#if donnees.devises_sans_taux?.length}
        <p class="avertissement">Sans taux de change connu, ces devises ne sont pas comptées : {donnees.devises_sans_taux.join(", ")}.</p>
      {/if}
      <table>
        <thead><tr><th>Fin de mois</th>{#each donnees.mois.at(-1)?.groupes ?? [] as g}<th class="montant">{g.titre}</th>{/each}<th class="montant">Total</th></tr></thead>
        <tbody>
          {#each [...donnees.mois].reverse() as m}
            <tr>
              <td>{m.libelle}</td>
              {#each donnees.mois.at(-1)?.groupes ?? [] as g}
                {@const v = m.groupes.find((x) => x.titre === g.titre)}
                <td class="montant" class:negatif={v?.centimes < 0}>{v?.montant ?? "—"}</td>
              {/each}
              <td class="montant" class:negatif={m.centimes < 0}><strong>{m.total}</strong></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if donnees && rapport === "prevision"}
      <div class="carte">
        <p class="totaux">
          <span>Aujourd'hui : <strong>{donnees.depart}</strong></span>
          <span>Point le plus bas : <strong class:negatif={donnees.point_bas?.centimes < 0}>{donnees.point_bas_texte}</strong>{#if donnees.point_bas}{" "}<small>le {dateFr(donnees.point_bas.date)}</small>{/if}</span>
          <span>Dans {horizon} : <strong>{donnees.solde_fin}</strong></span>
          {#if donnees.avec_budgets && donnees.budgets.length}<span>Dépenses budgétées : <strong>{donnees.total_budgets}</strong></span>{/if}
        </p>
        <Courbe titre="Prévision de trésorerie" devise={donnees.devise} points={donnees.points} repere={pointBas >= 0 ? pointBas : null} hauteur={200} />
        <p class="doux"><small>{donnees.comptes.join(", ")}. Les échéances (et les rappels en retard) sont ajoutées à leur date ; les opérations déjà saisies dans le futur aussi.{#if donnees.avec_budgets}{" "}Ce qui reste à dépenser de chaque budget est réparti jour par jour, déduction faite de ce qui est déjà dépensé ou prévu dans la catégorie.{/if}</small></p>
      </div>
      <table>
        <thead><tr><th>Date</th><th>Échéance</th><th>Compte</th><th class="montant">Montant</th></tr></thead>
        <tbody>
          {#each donnees.evenements as ev}
            <tr class:retard={ev.en_retard}>
              <td>{dateFr(ev.date)}{#if ev.en_retard}{" "}<span class="etiquette">en retard</span>{#if ev.nombre > 1}{" "}<small translate="no">× {ev.nombre}</small>{/if}{/if}</td>
              <td>{ev.libelle}</td>
              <td class="doux">{ev.compte}</td>
              <td class="montant" class:negatif={ev.centimes < 0}>{ev.montant}</td>
            </tr>
          {:else}
            <tr><td colspan="4" class="doux">Aucune échéance sur la période.</td></tr>
          {/each}
        </tbody>
      </table>
      {#if donnees.avec_budgets && donnees.budgets.length}
        <table>
          <thead><tr><th>Budget</th><th class="montant">Reste à dépenser sur {horizon}</th></tr></thead>
          <tbody>
            {#each donnees.budgets as b}
              <tr><td>{b.categorie}</td><td class="montant negatif">{b.montant}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
      <p>
        <button class="lien" onclick={() => onaller("echeances")}>Gérer les échéances →</button>
        <button class="lien" onclick={() => onaller("budgets")}>Gérer les budgets →</button>
      </p>
    {/if}
  {/if}
{/if}

{#snippet operations(d)}
  <div class="detail carte">
    <h3>{d.titre} <small class="doux">({d.operations.length})</small></h3>
    <ul>
      {#each d.operations as o}
        <li>
          <button class="ligne-op" onclick={() => onoperation(o)} title="Ouvrir dans le registre">
            <span>{dateFr(o.date)}</span>
            <span class="op-texte">{o.memo || o.tiers}<small>{o.compte}</small></span>
            <span class="montant" class:negatif={o.centimes < 0}>{o.montant}</span>
          </button>
        </li>
      {:else}
        <li class="doux">Aucune opération.</li>
      {/each}
    </ul>
  </div>
{/snippet}

<style>
  .entete { display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap; }
  .entete h2 { margin-right: auto; }
  .entete p { flex-basis: 100%; margin: -0.3rem 0 0.6rem; }
  .doux { color: var(--texte-doux); }
  .galerie { display: grid; grid-template-columns: repeat(auto-fill, minmax(15rem, 1fr)); gap: 0.8rem; }
  .vignette {
    animation: monter calc(var(--vitesse) * 1.8) ease-out both; animation-delay: calc(var(--rang, 0) * var(--vitesse) * 0.2);
    display: grid; gap: 0.3rem; align-content: start; text-align: left; font: inherit; color: var(--texte);
    cursor: pointer; padding: 0.9rem 1rem; transition: transform var(--vitesse), box-shadow var(--vitesse), border-color var(--vitesse);
  }
  .vignette:hover { transform: translateY(-2px); border-color: var(--encre); }
  .vignette:hover .apercu { transform: scale(1.04); }
  .vignette.favori { border-color: color-mix(in srgb, var(--encre) 50%, var(--bordure)); }
  .famille { font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--encre-texte); font-weight: 600; }
  .vignette strong { font-size: 1.05rem; }
  .vignette .doux { font-size: 0.88rem; }
  .apercu { transition: transform var(--vitesse); width: 100%; height: 2.6rem; margin-top: 0.4rem; color: var(--encre-texte); }
  .retour { display: inline-flex; align-items: center; gap: 0.3rem; padding: var(--esp-bouton-mini); }
  .autres { display: flex; flex-wrap: wrap; gap: 0.3rem; margin: -0.1rem 0 0.7rem; }
  .autres button { border-color: transparent; background: transparent; box-shadow: none; transform: none; font-size: 0.9rem; border-radius: 999px; color: var(--texte-doux); }
  .autres button:hover { background: color-mix(in srgb, var(--encre) 8%, transparent); color: var(--texte); }
  .autres button.actif { background: color-mix(in srgb, var(--encre) 14%, transparent); color: var(--encre-texte); font-weight: 600; }
  .etoile { display: grid; padding: 0.25rem 0.4rem; color: var(--texte-doux); }
  .etoile-forme { display: grid; animation: cocher calc(var(--vitesse) * 1.6) ease-out; }
  .etoile.actif { color: #e6a700; }
  .reglages { display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: end; }
  .reglages label { display: grid; gap: 0.2rem; font-size: 0.88rem; color: var(--texte-doux); }
  .ligne-totaux { margin: 0.6rem 0; }
  .reglages label.case { display: flex; align-items: center; gap: 0.35rem; padding-bottom: 0.4rem; }
  .totaux { display: flex; flex-wrap: wrap; gap: 0.5rem 1.5rem; margin: 0.6rem 0; }
  table { width: 100%; border-collapse: collapse; margin-top: var(--marge-carte); }
  th, td { padding: var(--esp-cellule); border-bottom: 1px solid var(--bordure); text-align: left; }
  th.montant, td.montant { text-align: right; }
  tr.actif td { background: color-mix(in srgb, var(--encre) 10%, transparent); }
  tr.cliquable { cursor: pointer; }
  tr.cliquable:hover td { background: color-mix(in srgb, var(--encre) 6%, transparent); }
  tr.retard td { color: var(--crayon); }
  .negatif { color: var(--crayon); }
  .deux { display: grid; grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr); gap: 1rem; align-items: start; }
  @media (max-width: 900px) { .deux { grid-template-columns: 1fr; } }
  .tiers td:first-child { position: relative; }
  .nom-tiers { position: relative; z-index: 1; }
  .jauge { position: absolute; left: 0; bottom: 1px; height: 4px; border-radius: 0 4px 4px 0; background: var(--crayon); opacity: 0.8; }
  .jauge.revenu { background: var(--succes); }
  .detail { margin-top: var(--marge-carte); }
  .detail h3 { margin-top: 0; }
  .detail ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 1px; max-height: 28rem; overflow-y: auto; }
  .ligne-op {
    width: 100%; display: grid; grid-template-columns: 6rem minmax(0, 1fr) auto; gap: 0.6rem; align-items: center;
    text-align: left; background: transparent; border: 0; box-shadow: none; transform: none; padding: 0.35rem 0.4rem; border-radius: 6px; font: inherit; color: inherit;
  }
  .ligne-op:hover { background: color-mix(in srgb, var(--encre) 8%, transparent); }
  .op-texte { display: grid; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .op-texte small { color: var(--texte-doux); }
  .etiquette { font-size: 0.75rem; padding: 0 0.35rem; border-radius: 999px; background: color-mix(in srgb, var(--crayon) 15%, transparent); }
  .avertissement { color: var(--crayon); }
</style>

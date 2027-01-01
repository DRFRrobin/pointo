<script>
  // Accueil façon Money : des modules que l'on réordonne ou masque (« Personnaliser ») :
  // factures et dépôts à venir, dépenses du mois, prévision de solde, budgets, points à
  // vérifier, mes comptes. L'ordre est gardé sur ce PC (Paramètres d'affichage).
  import { dateFr } from "./lib/format.js";
  import { onMount } from "svelte";
  import {
    accueil, ecarterAnomalie, retablirAnomalies, traiterEcheances, echeancesAVenir, validerOccurrence, ignorerOccurrence, recapitulatif, rapportPrevision, aujourdHui, plusGrossesDepenses,
  } from "./lib/api.js";
  import { reglages, MODULES_ACCUEIL } from "./lib/reglages.svelte.js";
  import Courbe from "./Courbe.svelte";
  import Repartition from "./Repartition.svelte";
  import { regrouper, parRacine, ecart, couleur } from "./lib/graphiques.js";
  import { montantCourt, montantDevise, symbole } from "./lib/format.js";
  import { flip } from "svelte/animate";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import { annoncerAnnulable } from "./lib/annonces.svelte.js";
  import { maconnerie } from "./lib/maconnerie.js";
  import { versionWeb } from "./lib/web.js";
  import { demander } from "./lib/compteActif.svelte.js";
  import Icone from "./Icone.svelte";
  import Objectifs from "./Objectifs.svelte";
  import Segments from "./Segments.svelte";
  import MontantAnime from "./MontantAnime.svelte";

  // onouvrir(id) : ouvre le registre de ce compte ; onaller(onglet) : change d'écran ;
  // onoperation(op) : ouvre une opération dans son registre.
  let { lectureSeule = false, rafraichir = 0, onouvrir = () => {}, onaller = () => {}, onmodifie = () => {}, onoperation = () => {}, onsaisir = () => {} } = $props();
  let donnees = $state(null);
  let erreur = $state("");
  let personnaliser = $state(false);
  let factures = $state([]);
  let enRetard = $state(0);
  let toutVerifier = $state(false); // au-delà de 10 points à vérifier, la suite est à la demande
  let depenses = $state(null);
  let prevision = $state(null);
  let grosses = $state(null);

  const auj = aujourdHui();
  const NOMS = Object.fromEntries(MODULES_ACCUEIL);
  const devise = $derived(donnees?.patrimoine?.devise ?? donnees?.totaux?.[0]?.devise ?? "EUR");
  const visibles = $derived(reglages.accueil.filter((m) => m.visible));

  async function charger() {
    try {
      donnees = await accueil();
    } catch (e) {
      erreur = String(e);
      return;
    }
    const actif = (id) => reglages.accueil.some((m) => m.id === id && m.visible);
    if (actif("factures") || actif("verifier")) chargerFactures();
    if (actif("grosses")) {
      plusGrossesDepenses({ compte_id: null, devise, debut: `${auj.slice(0, 8)}01`, fin: auj }, 5)
        .then((r) => (grosses = r))
        .catch(() => (grosses = null));
    }
    {
      // Toujours lu : les chiffres du mois, en tête de page, s'en servent.
      recapitulatif({ compte_id: null, devise, mode: "mois", annee: Number(auj.slice(0, 4)), mois: Number(auj.slice(5, 7)), debut: auj, fin: auj })
        .then((r) => (depenses = r))
        .catch(() => (depenses = null));
    }
    {
      rapportPrevision({ nombre: 60 }).then((r) => (prevision = r)).catch(() => (prevision = null));
    }
  }
  async function chargerFactures() {
    try {
      const t = await traiterEcheances();
      if (t.creees) onmodifie();
      const venir = await echeancesAVenir(14).catch(() => []);
      const vues = new Set();
      const premiere = new Set();
      factures = [...t.a_valider, ...venir]
        .filter((o) => !vues.has(`${o.echeance_id}|${o.date}`) && vues.add(`${o.echeance_id}|${o.date}`))
        .sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0))
        .map((o) => {
          const actionnable = !premiere.has(o.echeance_id);
          premiere.add(o.echeance_id);
          return { ...o, actionnable };
        });
      enRetard = t.en_retard;
    } catch {
      factures = [];
    }
  }
  async function agir(f, message = "") {
    try {
      await f();
      if (message) annoncerAnnulable(message);
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(charger);
  $effect(() => {
    rafraichir;
    reglages.accueil.map((m) => m.visible).join();
    charger();
  });

  function deplacer(i, sens) {
    const l = [...reglages.accueil];
    const j = i + sens;
    if (j < 0 || j >= l.length) return;
    [l[i], l[j]] = [l[j], l[i]];
    reglages.accueil = l;
  }
  function basculer(i) {
    const l = reglages.accueil.map((m) => ({ ...m }));
    l[i].visible = !l[i].visible;
    reglages.accueil = l;
  }

  const depensesMois = $derived((depenses?.lignes ?? []).filter((l) => l.centimes < 0).sort((a, b) => a.centimes - b.centimes));
  // Dépenses du mois par catégorie principale : les parts de 20 % ou plus ont leur nom.
  const racines = $derived(parRacine(depensesMois.map((l) => ({ ...l, moyenne: l.moyenne_12_mois_centimes ?? 0 }))));
  const repartition = $derived(regrouper(racines, 0.2, 5));
  // Ce mois-ci et d'habitude : les cinq plus grosses catégories, comparées à leur moyenne.
  const habitude = $derived(racines.slice(0, 5));
  const maxHabitude = $derived(Math.max(1, ...habitude.flatMap((l) => [Math.abs(l.centimes), Math.abs(l.moyenne)])));
  const maxGrosse = $derived(Math.max(1, ...(grosses ?? []).map((o) => Math.abs(o.centimes))));
  // Le mois en deux barres : ce qui est entré, ce qui est sorti, et ce qu'il reste.
  const recuMois = $derived((depenses?.lignes ?? []).reduce((s, l) => s + Math.max(0, l.centimes), 0));
  const sortiMois = $derived((depenses?.lignes ?? []).reduce((s, l) => s + Math.min(0, l.centimes), 0));
  const maxMois = $derived(Math.max(1, recuMois, -sortiMois));
  const total = $derived(donnees?.patrimoine ?? (donnees?.totaux?.length === 1 ? donnees.totaux[0] : null));
  const faitPour = (o) => (o.compte_destination ? `Virement « ${o.libelle} » enregistré.` : o.centimes < 0 ? `« ${o.libelle} » payée.` : `« ${o.libelle} » déposée.`);
  const jourDuMois = Number(auj.slice(8, 10));
  const pointBas = $derived(prevision?.point_bas ? prevision.points.findIndex((p) => p.date === prevision.point_bas.date) : null);
  const ICONES = { montant_inhabituel: "↗", frais_nouveaux: "€", double: "⧉", echeance_en_retard: "!" };
  const NOMS_MOIS = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
</script>

<div class="entete">
  <h2>Accueil</h2>
  {#if !lectureSeule}
    <div class="raccourcis-accueil" role="group" aria-label="Actions courantes">
      <button class="grand" onclick={() => onsaisir()} title={versionWeb ? "Nouvelle opération" : "Nouvelle opération (Ctrl+N)"}><Icone nom="plus" taille="1.3em" />Saisir une opération</button>
      {#if !versionWeb}
        <button class="grand" onclick={() => { demander("tickets"); onaller("registre"); }} title="Une photo ou un PDF : Pointo lit le montant, la date et le commerçant"><Icone nom="ticket" taille="1.3em" />Lire un ticket</button>
        <button class="grand" onclick={() => onaller("import")} title="OFX, QIF, CSV ou XLSX"><Icone nom="import" taille="1.3em" />Importer un relevé</button>
      {/if}
    </div>
  {/if}
  <button class:actif={personnaliser} aria-pressed={personnaliser} onclick={() => (personnaliser = !personnaliser)}>{#if !personnaliser}<Icone nom="gerer" taille="1em" />{/if} {personnaliser ? "Terminer" : "Personnaliser"}</button>
</div>

{#if donnees && !erreur}
  <section class="synthese" aria-label="En bref">
    {#if total}
      <div class="chiffre">
        <span class="nom-chiffre">Patrimoine</span>
        <strong class="valeur-chiffre" class:negatif={total.actuel?.startsWith("-")}>{total.actuel}</strong>
        <button class="lien" onclick={() => onaller("rapports", { rapport: "patrimoine" })}>Voir son évolution</button>
      </div>
    {/if}
    {#if depenses}
      <div class="chiffre">
        <span class="nom-chiffre">Reste de {NOMS_MOIS[Number(auj.slice(5, 7)) - 1]}</span>
        <strong class="valeur-chiffre"><MontantAnime centimes={recuMois + sortiMois} texte={montantDevise(recuMois + sortiMois, depenses.devise)} /></strong>
        <span class="duo" title="Reçu : {montantCourt(recuMois)} · Dépensé : {montantCourt(-sortiMois)}">
          <span><i class="recu" style:width="{(recuMois / maxMois) * 100}%"></i></span>
          <span><i class="sorti" style:width="{(-sortiMois / maxMois) * 100}%"></i></span>
        </span>
      </div>
    {/if}
    {#if prevision?.point_bas}
      <div class="chiffre">
        <span class="nom-chiffre">Point bas prévu</span>
        <strong class="valeur-chiffre" class:negatif={prevision.point_bas.centimes < 0}>{prevision.point_bas_texte}</strong>
        <button class="lien" onclick={() => onaller("rapports", { rapport: "prevision" })}>Le {dateFr(prevision.point_bas.date)}, comptes courants</button>
      </div>
    {/if}
  </section>
{/if}

{#if personnaliser}
  <div class="carte personnaliser" transition:slide={{ duration: duree(180) }}>
    <p>Choisissez les modules de l'Accueil et leur ordre.</p>
    <ul>
      {#each reglages.accueil as m, i (m.id)}
        <li animate:flip={{ duration: duree(200) }}>
          <label><input type="checkbox" checked={m.visible} onchange={() => basculer(i)} /> {NOMS[m.id]}</label>
          <button class="mini" onclick={() => deplacer(i, -1)} disabled={i === 0} aria-label="Monter {NOMS[m.id]}"><Icone nom="chevron-haut" taille="1em" /></button>
          <button class="mini" onclick={() => deplacer(i, 1)} disabled={i === reglages.accueil.length - 1} aria-label="Descendre {NOMS[m.id]}"><Icone nom="chevron-bas" taille="1em" /></button>
        </li>
      {/each}
    </ul>
  </div>
{/if}

{#if erreur}
  <p class="negatif">Erreur : {erreur}</p>
{:else if !donnees}
  <div class="modules attente" aria-busy="true" aria-label="Chargement…">
    {#each [11, 9, 8, 10] as h}<div class="module carte squelette" style:height="{h}rem"></div>{/each}
  </div>
{:else}
  <div class="modules" {@attach maconnerie}>
    {#each visibles as m, rang (m.id)}
      <section class="module carte mod-{m.id}" style:--rang={rang} aria-labelledby="module-{m.id}" animate:flip={{ duration: duree(260) }}>
        {#if m.id === "comptes"}
          <div class="tete"><h3 id="module-comptes">Mes comptes</h3><button class="lien" onclick={() => onaller("comptes")}>Gérer les comptes</button></div>
          <table>
            <thead>
              <tr>
                <th>Compte</th>
                <th class="montant">Solde actuel</th>
                <th class="montant">Pointé</th>
                <th class="montant">À venir</th>
                <th class="montant" title="Solde à venir + échéances des 30 prochains jours">Prévu à 30 j</th>
              </tr>
            </thead>
            {#each donnees.groupes as groupe}
              <tbody>
                <tr class="groupe"><th colspan="5">{groupe.titre}</th></tr>
                {#each groupe.comptes as compte}
                  <tr class="compte" onclick={() => onouvrir(compte.id)} title="Ouvrir le registre de {compte.nom}">
                    <td><button class="lien nom" onclick={(e) => { e.stopPropagation(); onouvrir(compte.id); }}>{compte.nom}</button> <small>{compte.type_compte}</small></td>
                    <td class="montant" class:negatif={compte.actuel_centimes < 0}>{compte.solde_actuel}</td>
                    <td class="montant">{compte.solde_pointe}</td>
                    <td class="montant">{compte.solde_a_venir}</td>
                    <td class="montant">{compte.solde_prevu}</td>
                  </tr>
                {/each}
              </tbody>
            {/each}
            <tfoot>
              {#if donnees.patrimoine}
                <tr>
                  <th>Patrimoine ({donnees.patrimoine.devise})</th>
                  <th class="montant">{donnees.patrimoine.actuel}</th>
                  <th class="montant">{donnees.patrimoine.pointe}</th>
                  <th class="montant">{donnees.patrimoine.a_venir}</th>
                  <th></th>
                </tr>
              {/if}
              {#if !donnees.patrimoine || donnees.totaux.length > 1}
                {#each donnees.totaux as total}
                  <tr>
                    <th>Total {total.devise}</th>
                    <th class="montant">{total.actuel}</th>
                    <th class="montant">{total.pointe}</th>
                    <th class="montant">{total.a_venir}</th>
                    <th></th>
                  </tr>
                {/each}
              {/if}
            </tfoot>
          </table>
        {:else if m.id === "factures"}
          <div class="tete"><h3 id="module-factures">Factures et dépôts à venir</h3><button class="lien" onclick={() => onaller("echeances")}>Échéancier</button></div>
          {#if factures.length}
            <ul class="liste">
              {#each factures.slice(0, 7) as o (`${o.echeance_id}|${o.date}`)}
                <li out:slide={{ duration: duree(200) }} class:retard={o.date < auj}>
                  <span class="date">{o.date === auj ? "Aujourd'hui" : dateFr(o.date)}</span>
                  <span class="quoi">{o.libelle || "(sans libellé)"}<small>{o.compte}{o.compte_destination ? ` → ${o.compte_destination}` : ""}</small></span>
                  <span class="montant" class:negatif={o.centimes < 0}>{o.montant}</span>
                  <span class="actions">
                    {#if !lectureSeule && o.actionnable && (o.date <= auj || o.mode === "rappel")}
                      <button class="mini primaire" onclick={() => agir(() => validerOccurrence(o.echeance_id, o.date, null), faitPour(o))}>{o.compte_destination ? "Virer" : o.centimes < 0 ? "Payer" : "Déposer"}</button>
                      <button class="mini" onclick={() => agir(() => ignorerOccurrence(o.echeance_id, o.date), `« ${o.libelle} » ignorée cette fois.`)}>Ignorer</button>
                    {/if}
                  </span>
                </li>
              {/each}
            </ul>
            {#if factures.length > 7}<p class="plus"><button class="lien" onclick={() => onaller("echeances")}>{factures.length - 7 > 1 ? `Et ${factures.length - 7} autres…` : `Et ${factures.length - 7} autre…`}</button></p>{/if}
          {:else}
            <p class="doux">Rien à payer ni à recevoir dans les deux semaines.</p>
          {/if}
        {:else if m.id === "depenses"}
          <div class="tete"><h3 id="module-depenses">Dépenses de {NOMS_MOIS[Number(auj.slice(5, 7)) - 1]}</h3><button class="lien" onclick={() => onaller("rapports", { rapport: "ou-va" })}>Où va mon argent</button></div>
          {#if depenses}
            <p class="total">Dépensé : <strong class="negatif">{depenses.total_depenses} {symbole(depenses.devise)}</strong> · Reçu : <strong>{depenses.total_revenus} {symbole(depenses.devise)}</strong></p>
            {#if depensesMois.length}
              <div class="forme">
                <Segments etiquette="Forme du graphique" options={[["anneau", "Anneau"], ["barre", "Barre"]]} valeur={reglages.forme_depenses === "barre" ? "barre" : "anneau"} onchoisir={(v) => (reglages.forme_depenses = v)} />
              </div>
              <Repartition
                parts={repartition.parts}
                total={repartition.total}
                devise={depenses.devise}
                forme={reglages.forme_depenses === "barre" ? "barre" : "anneau"}
                titre="Dépenses du mois par catégorie"
                onchoisir={() => onaller("rapports", { rapport: "ou-va" })}
              />
            {:else}
              <p class="doux">Aucune dépense ce mois-ci.</p>
            {/if}
          {:else}
            <p class="doux">Calcul…</p>
          {/if}
        {:else if m.id === "grosses"}
          <div class="tete"><h3 id="module-grosses">Plus grosses dépenses de {NOMS_MOIS[Number(auj.slice(5, 7)) - 1]}</h3><button class="lien" onclick={() => onaller("rapports", { rapport: "tiers" })}>Qui je paie</button></div>
          {#if grosses?.length}
            <ol class="grosses">
              {#each grosses as o (o.id)}
                <li>
                  <button class="ligne-grosse" onclick={() => onoperation(o)} title="Ouvrir dans le registre de {o.compte}">
                    <span class="quoi"><span translate="no">{o.tiers || o.memo || "(sans tiers)"}</span><small>{dateFr(o.date)} · <span translate="no">{o.compte}</span></small></span>
                    <span class="montant">{o.montant.replace(/^-/, "")}</span>
                    <span class="trait" style:width="{(Math.abs(o.centimes) / maxGrosse) * 100}%"></span>
                  </button>
                </li>
              {/each}
            </ol>
          {:else if grosses}
            <p class="doux">Aucune dépense ce mois-ci.</p>
          {:else}
            <p class="doux">Calcul…</p>
          {/if}
        {:else if m.id === "habitude"}
          <div class="tete"><h3 id="module-habitude">Ce mois-ci et d'habitude</h3><button class="lien" onclick={() => onaller("rapports", { rapport: "mensuel" })}>Mois par mois</button></div>
          {#if !depenses}
            <p class="doux">Calcul…</p>
          {:else if habitude.length}
            <ul class="habitude">
              {#each habitude as l (l.libelle)}
                {@const e = ecart(l.centimes, l.moyenne)}
                <li title="Ce mois-ci : {montantCourt(Math.abs(l.centimes))} {symbole(depenses.devise)} · moyenne sur 12 mois : {montantCourt(Math.abs(l.moyenne))} {symbole(depenses.devise)}">
                  <span class="nom-barre" translate="no">{l.libelle}</span>
                  <span class="piste">
                    <span class="valeur" style:width="{(Math.abs(l.centimes) / maxHabitude) * 100}%" style:background={couleur(0)}></span>
                    {#if l.moyenne}<span class="repere-moyenne" style:left="{(Math.abs(l.moyenne) / maxHabitude) * 100}%"></span>{/if}
                  </span>
                  <span class="montant">{montantCourt(Math.abs(l.centimes), false)}</span>
                  <span class="ecart" class:plus={e > 0}>{e == null ? "nouveau" : `${e > 0 ? "+" : ""}${e} %`}</span>
                </li>
              {/each}
            </ul>
            <p class="doux legende-habitude"><small><span class="echantillon"></span> moyenne d'un mois sur les 12 derniers · mois en cours au jour {jourDuMois}</small></p>
          {:else}
            <p class="doux">Aucune dépense ce mois-ci.</p>
          {/if}
        {:else if m.id === "prevision"}
          <div class="tete"><h3 id="module-prevision">Prévision de solde</h3><button class="lien" onclick={() => onaller("rapports", { rapport: "prevision" })}>Détail</button></div>
          {#if prevision}
            <p class="total">
              Point bas : <strong class:negatif={prevision.point_bas?.centimes < 0}>{prevision.point_bas_texte}</strong>{#if prevision.point_bas}{" "}<small>le {dateFr(prevision.point_bas.date)}</small>{/if}
              · Dans 60 jours : <strong>{prevision.solde_fin}</strong>
            </p>
            <Courbe points={prevision.points} repere={pointBas >= 0 ? pointBas : null} devise={prevision.devise} hauteur={120} titre="Prévision des comptes courants" />
            <p class="doux"><small>{prevision.comptes.join(", ")}</small></p>
          {:else}
            <p class="doux">Calcul…</p>
          {/if}
        {:else if m.id === "budgets"}
          <div class="tete"><h3 id="module-budgets">Budgets à surveiller</h3><button class="lien" onclick={() => onaller("budgets")}>Tous les budgets</button></div>
          {#if donnees.budgets?.length}
            <ul class="budgets">
              {#each donnees.budgets as b (b.categorie_id)}
                <li>
                  <button class="alerte-budget {b.motif}" onclick={() => onaller("budgets")} title="Ouvrir les budgets">
                    <span class="nom-budget">{b.libelle}{#if b.annuel}{" "}<small>(budget annuel)</small>{/if}</span>
                    <span class="jauge" aria-hidden="true"><span style="width: {Math.min(100, b.pourcent)}%"></span></span>
                    <span class="detail">
                      {b.realise} sur {b.budget} ({b.pourcent} %) ·
                      {#if b.motif === "depasse"}<strong>dépassé de {b.reste.replace("-", "")}</strong>
                      {:else if b.motif === "bientot_atteint"}<strong>reste {b.reste}</strong>
                      {:else}<strong>en avance sur {b.annuel ? "l'année" : "le mois"}</strong> (attendu à ce jour : {b.attendu_a_ce_jour}){/if}
                    </span>
                  </button>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="doux">Tous les budgets sont dans les clous ce mois-ci.</p>
          {/if}
        {:else if m.id === "objectifs"}
          <Objectifs apercu {lectureSeule} {rafraichir} {onaller} />
        {:else if m.id === "verifier"}
          <div class="tete"><h3 id="module-verifier">Points à vérifier</h3></div>
          {#if donnees.anomalies?.anomalies?.length || enRetard}
            <ul class="liste">
              {#if enRetard && !donnees.anomalies?.anomalies?.some((x) => x.genre === "echeance_en_retard")}
                <li class="retard">
                  <span class="date">!</span>
                  <button class="lien quoi" onclick={() => onaller("echeances")}>{enRetard} échéance{enRetard > 1 ? "s" : ""} en retard à valider</button>
                </li>
              {/if}
              {#each (donnees.anomalies?.anomalies ?? []).slice(0, toutVerifier ? undefined : 10) as a (a.cle)}
                <li class="anomalie {a.genre}">
                  <span class="date"><span class="icone-anomalie" aria-hidden="true">{ICONES[a.genre] ?? "!"}</span> {dateFr(a.date)}</span>
                  <button class="lien quoi" onclick={() => (a.genre === "echeance_en_retard" ? onaller("echeances") : onouvrir(a.compte_id))}
                    title={a.genre === "echeance_en_retard" ? "Ouvrir l'échéancier" : "Ouvrir le registre du compte"}>{a.titre}<small>{a.detail} · {a.compte}</small></button>
                  <span></span>
                  <span class="actions">
                    {#if !lectureSeule}<button class="mini" onclick={() => agir(() => ecarterAnomalie(a.cle), "Point écarté.")} title="Ne plus signaler ce point">Écarter</button>{/if}
                  </span>
                </li>
              {/each}
            </ul>
            {#if !toutVerifier && donnees.anomalies?.anomalies?.length > 10}<p class="plus"><button class="lien" onclick={() => (toutVerifier = true)}>{donnees.anomalies.anomalies.length - 10 > 1 ? `Et ${donnees.anomalies.anomalies.length - 10} autres…` : `Et ${donnees.anomalies.anomalies.length - 10} autre…`}</button></p>{/if}
          {:else}
            <p class="doux">Rien à signaler.</p>
          {/if}
          {#if donnees.anomalies?.nombre_ecartees && !lectureSeule}
            <p class="plus"><button class="lien" onclick={() => agir(retablirAnomalies)}>
              Afficher de nouveau {donnees.anomalies.nombre_ecartees === 1 ? "le point écarté" : `les ${donnees.anomalies.nombre_ecartees} points écartés`}
            </button></p>
          {/if}
        {/if}
      </section>
    {:else}
      <p class="doux">Tous les modules sont masqués : « Personnaliser » pour en afficher.</p>
    {/each}
  </div>
  {#if donnees.devises_sans_taux.length}
    <p class="note">
      Patrimoine converti indisponible : saisissez un taux de change pour {donnees.devises_sans_taux.join(", ")}
      (<button class="lien" onclick={() => onaller("taux")}>Devises</button>).
    </p>
  {/if}
{/if}

<style>
  .entete { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; }
  .entete h2 { margin-right: auto; }
  .entete button { display: inline-flex; align-items: center; gap: 0.35rem; }
  /* En bref : trois chiffres et les trois gestes les plus courants, avant les modules. */
  .synthese { display: flex; flex-wrap: wrap; gap: 0.75rem 2.2rem; align-items: center; margin: 0.2rem 0 1rem; padding: 0.2rem 0.1rem; }
  .chiffre { display: grid; gap: 0.1rem; align-content: start; min-width: 9rem; }
  .nom-chiffre { font-size: 0.88rem; color: var(--texte-doux); }
  .valeur-chiffre { font-family: "Archivo Variable", "Archivo", sans-serif; font-size: 1.6rem; line-height: 1.15; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .chiffre .lien { justify-self: start; padding: 0; font-size: 0.85rem; }
  .duo { display: grid; gap: 3px; width: 10rem; padding-top: 0.25rem; }
  .duo > span { height: 5px; border-radius: 3px; background: var(--brume); overflow: hidden; }
  .duo i { display: block; height: 100%; border-radius: 3px; transition: width calc(var(--vitesse) * 2.5) ease-out; }
  .duo .recu { background: var(--succes); }
  .duo .sorti { background: var(--crayon); }
  .raccourcis-accueil { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  .grand { font-weight: 600; }
  .grand :global(svg) { color: var(--encre-texte); transition: transform var(--vitesse); }
  .grand:hover :global(svg) { transform: translateY(-2px); }
  .entete button.actif { border-color: var(--encre); color: var(--encre-texte); }
  .personnaliser ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.25rem; max-width: 26rem; }
  .personnaliser li { display: flex; gap: 0.4rem; align-items: center; }
  .personnaliser label { flex: 1; }
  .modules { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 30rem), 1fr)); column-gap: var(--marge-carte); grid-auto-rows: 4px; align-items: start; }
  .modules.attente { grid-auto-rows: auto; gap: var(--marge-carte); }
  .module { margin: 0; min-width: 0; animation: monter calc(var(--vitesse) * 1.8) ease-out both; animation-delay: calc(var(--rang, 0) * var(--vitesse) * 0.22); }
  .module.mod-comptes { grid-column: 1 / -1; }
  /* Les alertes de budget se replient selon la largeur de leur carte, pas de la fenêtre : en deux
     colonnes, la carte est étroite même sur un grand écran. */
  .module.mod-budgets { container-type: inline-size; }
  .module h3 { margin: 0; }
  .doux { color: var(--texte-doux); }
  .total { margin: 0.3rem 0 0.5rem; }
  .liste { list-style: none; margin: 0.4rem 0 0; padding: 0; display: grid; gap: 1px; }
  .liste li { display: grid; grid-template-columns: 6.2rem minmax(0, 1fr) auto auto; gap: 0.5rem; align-items: center; padding: 0.3rem 0.2rem; border-bottom: 1px solid var(--bordure); }
  .liste li.retard .date { color: var(--crayon); font-weight: 600; }
  .icone-anomalie { display: inline-block; width: 1.1rem; text-align: center; font-weight: 700; color: var(--texte-doux); }
  .liste li.anomalie { grid-template-columns: 7.6rem minmax(0, 1fr) auto auto; }
  .anomalie .date { white-space: nowrap; }
  .anomalie.double .icone-anomalie, .anomalie.montant_inhabituel .icone-anomalie { color: var(--crayon); }
  .quoi { display: grid; min-width: 0; text-align: left; }
  .quoi small { margin: 0; color: var(--texte-doux); opacity: 1; }
  .liste .actions { display: flex; gap: 0.25rem; }
  .plus { margin: 0.3rem 0 0; }
  .nom-barre { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .forme { display: flex; justify-content: flex-end; margin: -0.2rem 0 0.4rem; font-size: 0.92rem; }
  .grosses { list-style: none; margin: 0.3rem 0 0; padding: 0; display: grid; gap: 0.2rem; }
  .ligne-grosse {
    width: 100%; display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0.1rem 0.75rem; align-items: center; text-align: left;
    font: inherit; color: inherit; background: transparent; border: 0; box-shadow: none; transform: none; padding: 0.3rem 0.4rem; border-radius: 6px; cursor: pointer;
  }
  .ligne-grosse:hover { background: color-mix(in srgb, var(--encre) 7%, transparent); }
  .ligne-grosse .montant { font-variant-numeric: tabular-nums; font-weight: 600; }
  .trait { transform-origin: left; animation: pousser calc(var(--vitesse) * 3) ease-out both; grid-column: 1 / -1; height: 4px; border-radius: 0 4px 4px 0; background: var(--serie-1); }
  .habitude { list-style: none; margin: 0.4rem 0 0; padding: 0; display: grid; gap: 0.45rem; }
  .habitude li { display: grid; grid-template-columns: minmax(5rem, 9rem) minmax(4rem, 1fr) 4.5rem 4.2rem; gap: 0.6rem; align-items: center; font-size: 0.92rem; }
  .piste { position: relative; height: 0.9rem; }
  .piste .valeur { transform-origin: left; animation: pousser calc(var(--vitesse) * 3) ease-out both; position: absolute; left: 0; top: 0; bottom: 0; border-radius: 0 4px 4px 0; }
  .repere-moyenne { position: absolute; top: -0.25rem; bottom: -0.25rem; width: 2px; margin-left: -1px; background: var(--texte); border-radius: 1px; }
  .habitude .montant, .ecart { font-variant-numeric: tabular-nums; text-align: right; }
  .ecart { color: var(--texte-doux); font-size: 0.85rem; }
  .ecart.plus { color: var(--crayon); font-weight: 600; }
  .legende-habitude { margin: 0.5rem 0 0; }
  .echantillon { display: inline-block; width: 2px; height: 0.8rem; background: var(--texte); vertical-align: -2px; margin-right: 0.2rem; }
  table {
    border-collapse: collapse;
    width: 100%;
  }
  th,
  td {
    padding: 0.5rem 0.75rem;
    text-align: left;
  }
  th.montant,
  td.montant {
    text-align: right;
  }
  thead th {
    border-bottom: 2px solid var(--encre);
  }
  .groupe th {
    background: var(--brume);
    font-size: 0.85rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  tfoot th {
    border-top: 2px solid var(--encre);
  }
  small {
    color: var(--texte-doux);
    margin-left: 0.5rem;
  }
  tr.compte { cursor: pointer; }
  button.nom { padding: 0; font: inherit; color: inherit; text-align: left; }
  tr.compte:hover button.nom { color: var(--encre-texte); text-decoration: underline; text-underline-offset: 2px; }
  .tete { display: flex; align-items: baseline; justify-content: space-between; gap: 1rem; }
  .budgets { list-style: none; padding: 0; margin: 0 0 1rem; display: grid; gap: 0.35rem; }
  .alerte-budget { display: grid; grid-template-columns: minmax(0, 14rem) minmax(4rem, 1fr) minmax(0, 30rem); gap: 0.3rem 0.75rem; min-width: 0; align-items: center; width: 100%; text-align: left; font: inherit; color: inherit; background: var(--surface); border: 1px solid var(--bordure); border-left: 4px solid #e08a00; border-radius: var(--rayon); padding: 0.45rem 0.75rem; cursor: pointer; }
  .alerte-budget.depasse { border-left-color: var(--crayon); }
  .alerte-budget.en_avance { border-left-color: var(--encre); }
  .alerte-budget:hover .nom-budget { color: var(--encre-texte); text-decoration: underline; text-underline-offset: 2px; }
  .jauge { height: 0.5rem; border-radius: 999px; background: var(--brume); overflow: hidden; }
  .jauge span { display: block; height: 100%; border-radius: inherit; background: #e08a00; transform-origin: left; animation: pousser calc(var(--vitesse) * 3) ease-out both; }
  .depasse .jauge span { background: var(--crayon); }
  .en_avance .jauge span { background: var(--encre); }
  .detail { text-align: right; font-size: 0.9rem; color: var(--texte-doux); font-variant-numeric: tabular-nums; }
  .depasse .detail strong { color: var(--crayon); }
  .nom-budget { min-width: 0; overflow-wrap: anywhere; }
  @container (max-width: 46rem) {
    .alerte-budget { grid-template-columns: minmax(0, 1fr) minmax(4rem, 9rem); }
    .detail { grid-column: 1 / -1; text-align: left; }
  }
  .note {
    opacity: 0.7;
    font-size: 0.85rem;
    margin-top: 2rem;
  }
</style>

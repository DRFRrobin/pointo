<script>
  import { dateFr } from "./lib/format.js";
  import { onMount } from "svelte";
  import { accueil, ecarterAnomalie, retablirAnomalies } from "./lib/api.js";

  // onouvrir(id) : ouvre le registre de ce compte ; onaller(onglet) : change d'écran.
  let { lectureSeule = false, rafraichir = 0, onouvrir = () => {}, onaller = () => {}, onmodifie = () => {} } = $props();
  let donnees = $state(null);
  let erreur = $state("");

  async function charger() {
    try {
      donnees = await accueil();
    } catch (e) {
      erreur = String(e);
    }
  }
  async function agir(f) {
    try {
      await f();
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  }
  const ICONES = { montant_inhabituel: "↗", frais_nouveaux: "€", double: "⧉", echeance_en_retard: "⏰" };
  onMount(charger);
  $effect(() => {
    rafraichir;
    charger();
  });
</script>

<h2>Accueil</h2>

{#if erreur}
  <p class="negatif">Erreur : {erreur}</p>
{:else if !donnees}
  <p>Chargement…</p>
{:else}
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
  {#if donnees.anomalies?.anomalies.length}
    <div class="tete">
      <h3>Points à vérifier</h3>
    </div>
    <ul class="anomalies">
      {#each donnees.anomalies.anomalies as a (a.cle)}
        <li class="anomalie {a.genre}">
          <span class="icone-anomalie" aria-hidden="true">{ICONES[a.genre] ?? "!"}</span>
          <button class="lien titre-anomalie" onclick={() => (a.genre === "echeance_en_retard" ? onaller("echeances") : onouvrir(a.compte_id))}
            title={a.genre === "echeance_en_retard" ? "Ouvrir les échéances" : "Ouvrir le registre du compte"}>
            {a.titre}
          </button>
          <span class="detail-anomalie">{a.detail} · {a.compte} · {dateFr(a.date)}</span>
          {#if !lectureSeule}
            <button class="mini" onclick={() => agir(() => ecarterAnomalie(a.cle))} title="Ne plus signaler ce point">Écarter</button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if donnees.anomalies?.nombre_ecartees && !lectureSeule}
    <p class="note-ecartees"><button class="lien" onclick={() => agir(retablirAnomalies)}>
      Afficher de nouveau {donnees.anomalies.nombre_ecartees === 1 ? "le point écarté" : `les ${donnees.anomalies.nombre_ecartees} points écartés`}
    </button></p>
  {/if}
  {#if donnees.budgets?.length}
    <div class="tete">
      <h3>Budgets à surveiller ce mois-ci</h3>
      <button class="lien" onclick={() => onaller("budgets")}>Voir tous les budgets</button>
    </div>
    <ul class="budgets">
      {#each donnees.budgets as b (b.categorie_id)}
        <li>
          <button class="alerte-budget {b.motif}" onclick={() => onaller("budgets")} title="Ouvrir les budgets">
            <span class="nom-budget">{b.libelle}{#if b.annuel} <small>(budget annuel)</small>{/if}</span>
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
  {/if}
  <div class="tete">
    <h3>Échéances des 30 prochains jours</h3>
    <button class="lien" onclick={() => onaller("echeances")}>Voir toutes les échéances</button>
  </div>
  {#if donnees.a_venir.length}
    <table>
      <tbody>
        {#each donnees.a_venir as o}
          <tr class="compte" onclick={() => onaller("echeances")} title="Ouvrir les échéances">
            <td>{dateFr(o.date)}</td>
            <td>{o.libelle || "(sans libellé)"} <small>{o.compte}{o.compte_destination ? ` → ${o.compte_destination}` : ""}</small></td>
            <td class="montant" class:negatif={o.centimes < 0}>{o.montant}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else}
    <p><small>Aucune échéance dans les 30 prochains jours.</small></p>
  {/if}
  {#if donnees.devises_sans_taux.length}
    <p class="note">
      Patrimoine converti indisponible : saisissez un taux de change pour {donnees.devises_sans_taux.join(", ")}
      (onglet <button class="lien" onclick={() => onaller("taux")}>Devises</button>).
    </p>
  {/if}
{/if}

<style>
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
    opacity: 0.6;
    margin-left: 0.5rem;
  }
  tr.compte { cursor: pointer; }
  button.nom { padding: 0; font: inherit; color: inherit; text-align: left; }
  tr.compte:hover button.nom { color: var(--encre-texte); text-decoration: underline; text-underline-offset: 2px; }
  .tete { display: flex; align-items: baseline; justify-content: space-between; gap: 1rem; }
  .budgets { list-style: none; padding: 0; margin: 0 0 1rem; display: grid; gap: 0.35rem; }
  .alerte-budget { display: grid; grid-template-columns: minmax(8rem, 14rem) minmax(4rem, 1fr) minmax(16rem, 30rem); gap: 0.75rem; align-items: center; width: 100%; text-align: left; font: inherit; color: inherit; background: var(--surface); border: 1px solid var(--bordure); border-left: 4px solid #e08a00; border-radius: var(--rayon); padding: 0.45rem 0.75rem; cursor: pointer; }
  .alerte-budget.depasse { border-left-color: var(--crayon); }
  .alerte-budget.en_avance { border-left-color: var(--encre); }
  .alerte-budget:hover .nom-budget { color: var(--encre-texte); text-decoration: underline; text-underline-offset: 2px; }
  .jauge { height: 0.5rem; border-radius: 999px; background: var(--brume); overflow: hidden; }
  .jauge span { display: block; height: 100%; background: #e08a00; }
  .depasse .jauge span { background: var(--crayon); }
  .en_avance .jauge span { background: var(--encre); }
  .detail { text-align: right; font-size: 0.9rem; color: var(--texte-doux); font-variant-numeric: tabular-nums; }
  .depasse .detail strong { color: var(--crayon); }
  @media (max-width: 700px) { .alerte-budget { grid-template-columns: 1fr; gap: 0.3rem; } .detail { text-align: left; } }
  .anomalies { list-style: none; padding: 0; margin: 0 0 1rem; display: grid; gap: 0.35rem; }
  .anomalie { display: grid; grid-template-columns: 1.6rem minmax(10rem, auto) 1fr auto; gap: 0.6rem; align-items: center; background: var(--surface); border: 1px solid var(--bordure); border-left: 4px solid #e08a00; border-radius: var(--rayon); padding: 0.4rem 0.75rem; }
  .anomalie.double, .anomalie.montant_inhabituel { border-left-color: var(--crayon); }
  .icone-anomalie { text-align: center; font-weight: 700; color: var(--texte-doux); }
  .titre-anomalie { text-align: left; font-weight: 600; padding: 0; }
  .detail-anomalie { font-size: 0.9rem; color: var(--texte-doux); font-variant-numeric: tabular-nums; }
  .note-ecartees { margin: -0.5rem 0 1rem; font-size: 0.9rem; }
  @media (max-width: 700px) { .anomalie { grid-template-columns: 1.6rem 1fr auto; } .detail-anomalie { grid-column: 2 / -1; } .anomalie > .mini { grid-row: 1; grid-column: 3; } }
  .note {
    opacity: 0.7;
    font-size: 0.85rem;
    margin-top: 2rem;
  }
</style>

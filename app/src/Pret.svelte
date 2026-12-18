<script>
  import { sansDoublon } from "./lib/garde.js";
  // Tableau d'amortissement d'un compte de prêt (étape 3, tâche 3.9) : paramètres du prêt,
  // mensualité et coût total, capital restant dû, échéancier année par année (détail des mois
  // au clic). Le calcul se refait à chaque saisie ; « Enregistrer » garde les paramètres dans
  // le fichier de comptes. Avec « Payé depuis », chaque mensualité est inscrite à sa date sur
  // ce compte, en une ligne ventilée (intérêts, assurance, capital → compte de prêt).
  import { onMount } from "svelte";
  import Courbe from "./Courbe.svelte";
  import { dateFr } from "./lib/format.js";
  import { iso } from "./lib/saisie.js";
  import { listeComptes, pretCompte, definirPret, inscrireEcheancesPret, ignorerEcheancesPret } from "./lib/api.js";

  let { params = null, lectureSeule = false, rafraichir = 0, onmodifie = () => {}, onaller = () => {} } = $props();

  let comptes = $state([]);
  let compteId = $state(null);
  let vue = $state(null);
  let saisie = $state(null);
  let erreur = $state("");
  let info = $state("");
  let anneesOuvertes = $state(new Set());
  let minuteur = null;

  const prets = $derived(comptes.filter((c) => c.groupe === "credits" && !c.ferme));
  const devisePret = $derived(comptes.find((c) => c.id === compteId)?.devise ?? null);
  const payeurs = $derived(comptes.filter((c) => c.groupe !== "credits" && !c.ferme && c.devise === devisePret));
  const r = $derived(vue?.resume ?? null);
  const annees = $derived(saisie ? Math.floor(Number(saisie.duree_mois) / 12) : 0);
  const moisEnPlus = $derived(saisie ? Number(saisie.duree_mois) % 12 : 0);
  const pointAujourdhui = $derived(vue ? vue.points.findLastIndex((p) => p.date <= iso(new Date())) : -1);

  async function charger(avecSaisie = false) {
    if (!compteId) return;
    erreur = "";
    try {
      vue = await pretCompte(compteId, avecSaisie ? { ...saisie, duree_mois: Number(saisie.duree_mois) } : null);
      if (!avecSaisie) saisie = { ...vue.parametres };
    } catch (e) {
      erreur = String(e);
    }
  }

  function modifie() {
    info = "";
    clearTimeout(minuteur);
    minuteur = setTimeout(() => charger(true), 250);
  }

  const enregistrer = sansDoublon(enregistrerSansGarde);

  async function enregistrerSansGarde() {
    erreur = "";
    try {
      await definirPret(compteId, { ...saisie, duree_mois: Number(saisie.duree_mois) });
      onmodifie();
      info = "Paramètres du prêt enregistrés.";
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  }

  const passees = sansDoublon(passeesSansGarde);

  async function passeesSansGarde(inscrire) {
    erreur = "";
    try {
      if (inscrire) {
        const n = await inscrireEcheancesPret(compteId);
        info = `${n} mensualité${n > 1 ? "s" : ""} inscrite${n > 1 ? "s" : ""} sur ${vue.payeur}.`;
      } else {
        await ignorerEcheancesPret(compteId);
        info = "Les prochaines mensualités seront inscrites à leur date.";
      }
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  }

  function basculer(annee) {
    const s = new Set(anneesOuvertes);
    s.has(annee) ? s.delete(annee) : s.add(annee);
    anneesOuvertes = s;
  }

  onMount(async () => {
    comptes = await listeComptes();
  });

  $effect(() => {
    const voulu = params?.compte_id ?? null;
    if (!compteId && prets.length) compteId = prets.some((c) => c.id === voulu) ? voulu : prets[0].id;
  });

  $effect(() => {
    compteId;
    rafraichir;
    anneesOuvertes = new Set();
    charger();
  });
</script>

<h2>Tableau d'amortissement</h2>

{#if comptes.length && !prets.length}
  <div class="vide-ecran">
    <p>Le tableau d'amortissement se rattache à un compte de prêt (prêt immobilier, prêt à la consommation…). Créez d'abord ce compte, avec le capital emprunté en solde d'ouverture négatif.</p>
    {#if !lectureSeule}<button class="primaire" onclick={() => onaller("comptes")}>Créer un compte de prêt</button>{/if}
  </div>
{:else if saisie}
  <div class="reglages carte">
    <label>Prêt
      <select bind:value={compteId}>
        {#each prets as c}<option value={c.id}>{c.nom}</option>{/each}
      </select>
    </label>
    <label>Capital emprunté <input bind:value={saisie.capital} oninput={modifie} inputmode="decimal" disabled={lectureSeule} /></label>
    <label>Taux annuel (%) <input bind:value={saisie.taux} oninput={modifie} inputmode="decimal" disabled={lectureSeule} /></label>
    <label>Durée (mois)
      <input type="number" min="1" max="480" bind:value={saisie.duree_mois} oninput={modifie} disabled={lectureSeule} />
      <small class="doux">{annees ? `${annees} an${annees > 1 ? "s" : ""}` : ""}{moisEnPlus ? ` ${moisEnPlus} mois` : ""}</small>
    </label>
    <label>Assurance
      <select bind:value={saisie.assurance_mode} onchange={modifie} disabled={lectureSeule}>
        <option value="aucune">Aucune</option>
        <option value="taux">% du capital par an</option>
        <option value="mensuelle">Montant par mois</option>
      </select>
    </label>
    {#if saisie.assurance_mode !== "aucune"}
      <label>{saisie.assurance_mode === "taux" ? "Taux d'assurance (%)" : "Assurance par mois"} <input bind:value={saisie.assurance_valeur} oninput={modifie} inputmode="decimal" disabled={lectureSeule} /></label>
    {/if}
    <label>Première échéance <input type="date" min="1900-01-01" max="2100-12-31" bind:value={saisie.premiere_echeance} oninput={modifie} disabled={lectureSeule} /></label>
    <label>Payé depuis
      <select bind:value={saisie.compte_payeur} disabled={lectureSeule} onchange={() => (info = "")}>
        <option value={null}>Aucun (rien n'est inscrit)</option>
        {#each payeurs as c}<option value={c.id}>{c.nom}</option>{/each}
      </select>
    </label>
    {#if !lectureSeule}
      <button class="primaire" onclick={enregistrer} disabled={!r}>{vue?.enregistre ? "Enregistrer" : "Enregistrer le prêt"}</button>
    {/if}
  </div>

  {#if vue?.enregistre && vue.payeur}
    {#if vue.en_attente > 0}
      <div class="carte attente">
        <p>{vue.en_attente} mensualité{vue.en_attente > 1 ? "s" : ""} passée{vue.en_attente > 1 ? "s" : ""} ne {vue.en_attente > 1 ? "sont" : "est"} pas inscrite{vue.en_attente > 1 ? "s" : ""} sur {vue.payeur}.</p>
        {#if !lectureSeule}
          <p class="actions">
            <button class="primaire" onclick={() => passees(true)}>Les inscrire</button>
            <button onclick={() => passees(false)}>Elles sont déjà dans mes comptes</button>
          </p>
        {/if}
      </div>
    {:else if vue.inscription_auto}
      <p class="doux"><small>Chaque mensualité est inscrite à sa date sur {vue.payeur}, en une ligne ventilée : intérêts, assurance, et capital versé au compte de prêt ({vue.generees} inscrite{vue.generees > 1 ? "s" : ""}).</small></p>
    {/if}
  {/if}

  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  {#if info}<p class="info" role="status">{info}</p>{/if}

  {#if r}
    <div class="carte">
      <p class="totaux">
        <span>Mensualité : <strong>{r.mensualite}</strong>{#if r.assurance !== r.total_mensuel}{" "}<small class="doux">+ {r.assurance} d'assurance = {r.total_mensuel}</small>{/if}</span>
        <span>Coût du crédit : <strong>{r.cout_total}</strong> <small class="doux">({r.interets_total} d'intérêts{#if r.assurance_total !== r.cout_total && r.assurance !== r.total_mensuel}, {r.assurance_total} d'assurance{/if})</small></span>
      </p>
      <p class="totaux">
        <span>Capital restant dû aujourd'hui : <strong>{r.restant_du}</strong></span>
        <span>{r.echeances_payees} échéance{r.echeances_payees > 1 ? "s" : ""} passée{r.echeances_payees > 1 ? "s" : ""}, {r.echeances_restantes} à venir</span>
        <span>Dernière échéance : <strong>{dateFr(r.derniere_echeance)}</strong></span>
      </p>
      {#if r.ecart_centimes !== 0}
        <p class="doux"><small>Le solde du compte ({vue.solde_compte}) ne correspond pas au capital restant dû : écart de {r.ecart}. Les remboursements passés ne sont peut-être pas encore saisis.</small></p>
      {/if}
      <Courbe titre="Capital restant dû" devise={vue.devise} points={vue.points} repere={pointAujourdhui >= 0 ? pointAujourdhui : null} hauteur={160} />
      {#if !vue.enregistre && !lectureSeule}<p class="doux"><small>Aperçu : rien n'est encore enregistré dans le fichier.</small></p>{/if}
    </div>

    <div class="defile">
    <table>
      <thead>
        <tr><th>Année</th><th class="montant">Mensualité</th><th class="montant">Intérêts</th><th class="montant">Capital</th><th class="montant">Assurance</th><th class="montant" title="En fin d'année, ou après l'échéance du mois">Restant dû</th></tr>
      </thead>
      <tbody>
        {#each vue.annees as a}
          <tr class="annee" onclick={() => basculer(a.annee)}>
            <td><button class="lien" aria-expanded={anneesOuvertes.has(a.annee)}>{anneesOuvertes.has(a.annee) ? "▾" : "▸"} {a.annee}</button></td>
            <td class="montant"><small class="doux">{a.echeances} mois</small></td>
            <td class="montant">{a.interets}</td>
            <td class="montant">{a.capital}</td>
            <td class="montant">{a.assurance}</td>
            <td class="montant">{a.restant_du}</td>
          </tr>
          {#if anneesOuvertes.has(a.annee)}
            {#each vue.lignes.filter((l) => l.date.startsWith(String(a.annee))) as l}
              <tr class="mois" class:passee={l.passee}>
                <td>{l.numero}. {dateFr(l.date)}</td>
                <td class="montant">{l.mensualite}</td>
                <td class="montant">{l.interets}</td>
                <td class="montant">{l.capital}</td>
                <td class="montant">{l.assurance}</td>
                <td class="montant">{l.restant_du}</td>
              </tr>
            {/each}
          {/if}
        {/each}
      </tbody>
    </table>
    </div>
    <p class="doux"><small>Mensualité constante, intérêts du mois sur le capital restant dû, arrondis au centime ; la dernière échéance solde le capital. Une ligne d'année s'ouvre au clic.</small></p>
  {/if}
  <p><button class="lien" onclick={() => onaller("registre")}>← Registre du compte</button></p>
{/if}

<style>
  .reglages { display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: end; }
  .reglages label { display: grid; gap: 0.2rem; font-size: 0.88rem; color: var(--texte-doux); }
  .reglages input:not([type="date" min="1900-01-01" max="2100-12-31"]) { width: 9rem; }
  .attente { border-left: 3px solid var(--crayon); }
  .attente .actions { display: flex; flex-wrap: wrap; gap: 0.5rem; margin: 0.4rem 0 0; }
  .totaux { display: flex; flex-wrap: wrap; gap: 0.5rem 1.5rem; margin: 0.4rem 0; }
  .doux { color: var(--texte-doux); }
  .montant { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
  tr.annee { cursor: pointer; font-weight: 600; }
  tr.mois td { font-size: 0.9rem; }
  tr.mois td:first-child { padding-left: 1.6rem; }
  tr.passee { color: var(--texte-doux); }
  table { width: 100%; }
  .carte, .defile { margin-top: 0.75rem; }
  .defile { overflow-x: auto; }
  @media (max-width: 640px) {
    th:nth-child(2), td:nth-child(2), th:nth-child(5), td:nth-child(5) { display: none; }
    .reglages input:not([type="date" min="1900-01-01" max="2100-12-31"]) { width: 7rem; }
  }
</style>

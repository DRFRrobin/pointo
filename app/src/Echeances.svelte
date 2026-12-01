<script>
  import { dateFr } from "./lib/format.js";
  import ChoixCategorie from "./ChoixCategorie.svelte";
  import MontantSens from "./MontantSens.svelte";
  import { onMount } from "svelte";
  import {
    listeEcheances, enregistrerEcheance, supprimerEcheance, traiterEcheances,
    validerOccurrence, ignorerOccurrence, listeComptes, listeCategories, aujourdHui,
  } from "./lib/api.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {} } = $props();

  let echeances = $state([]);
  let aValider = $state([]);
  let comptes = $state([]);
  let categories = $state([]);
  let erreur = $state("");
  let formulaire = $state(null);
  let montantsAjustes = $state({}); // "id|date" -> montant saisi

  const JOURS_SEMAINE = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
  const PERIODES = { jours: "jour(s)", semaines: "semaine(s)", mois: "mois" };

  async function charger() {
    try {
      echeances = await listeEcheances();
      aValider = (await traiterEcheances()).a_valider;
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(async () => {
    comptes = (await listeComptes().catch(() => [])).filter((c) => !c.ferme);
    categories = await listeCategories().catch(() => []);
    charger();
  });
  $effect(() => {
    rafraichir;
    charger();
  });

  function nouvelle() {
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
      ...structuredClone(e),
      jour_type,
      jour_fixe: typeof j === "object" && "fixe" in j ? j.fixe : 1,
      jour_rang: typeof j === "object" && "nieme_jour_semaine" in j ? j.nieme_jour_semaine.rang : 1,
      jour_semaine: typeof j === "object" && "nieme_jour_semaine" in j ? j.nieme_jour_semaine.jour : "lundi",
      duree: typeof e.duree === "string" ? "sans_fin" : "jusqu_au" in e.duree ? "jusqu_au" : "occurrences",
      date_fin: typeof e.duree === "object" && "jusqu_au" in e.duree ? e.duree.jusqu_au : e.date_debut,
      occurrences: typeof e.duree === "object" && "occurrences" in e.duree ? e.duree.occurrences : 12,
      virement: e.compte_destination !== null,
    };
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
      montant: f.montant, memo: f.memo,
      frequence: { periode: f.frequence.periode, intervalle: Number(f.frequence.intervalle) },
      jour, date_debut: f.date_debut, duree, mode: f.mode, report_jour_ouvre: f.report_jour_ouvre,
    };
  }

  async function agir(f) {
    erreur = "";
    try {
      await f();
      await charger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function enregistrer() {
    await agir(async () => {
      await enregistrerEcheance(versDto(formulaire));
      formulaire = null;
    });
  }

  const cle = (o) => `${o.echeance_id}|${o.date}`;
  const libelleJour = (j) =>
    typeof j === "string" ? (j === "dernier_du_mois" ? "dernier jour du mois" : "même jour que le début")
    : "fixe" in j ? `le ${j.fixe}` : `${j.nieme_jour_semaine.rang === 5 ? "dernier" : j.nieme_jour_semaine.rang + "e"} ${j.nieme_jour_semaine.jour}`;
  const libelleFreq = (f) => `tous les ${f.intervalle === 1 ? "" : f.intervalle + " "}${PERIODES[f.periode]}`;
</script>

<h2>Échéances</h2>
<p><small>Loyer, abonnements, salaire, virements réguliers. En « saisie automatique », l'opération est créée à la date prévue (même si Pointo était fermé) ; en « rappel », vous la validez, avec un montant ajusté si besoin.</small></p>
{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

{#if aValider.length}
  <div class="carte" role="status">
    <h3>À valider ({aValider.length})</h3>
    <p><small>Traitez-les dans l'ordre des dates pour chaque échéance.</small></p>
    <table>
      <tbody>
        {#each aValider as o}
          <tr>
            <td>{dateFr(o.date)}</td>
            <td>{o.libelle || "(sans libellé)"} <small>{o.compte}{o.compte_destination ? ` → ${o.compte_destination}` : ""}</small></td>
            <td class="montant"><input size="9" placeholder={o.montant} bind:value={montantsAjustes[cle(o)]} aria-label="Montant ajusté" /></td>
            <td>
              {#if !lectureSeule}
                <button class="primaire" onclick={() => agir(() => validerOccurrence(o.echeance_id, o.date, montantsAjustes[cle(o)] || null))}>Valider</button>
                <button class="mini" onclick={() => agir(() => ignorerOccurrence(o.echeance_id, o.date))}>Ignorer</button>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

{#if !lectureSeule && !formulaire}
  <p><button class="primaire" onclick={nouvelle} disabled={!comptes.length}>Nouvelle échéance</button></p>
{/if}

{#if formulaire}
  <form class="carte" onsubmit={(e) => { e.preventDefault(); enregistrer(); }}>
    <h3>{formulaire.id ? "Modifier l'échéance" : "Nouvelle échéance"}</h3>
    <div class="barre">
      <label>Compte
        <select bind:value={formulaire.compte_id}>{#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}</select>
      </label>
      <label><input type="checkbox" bind:checked={formulaire.virement} /> Virement récurrent vers</label>
      {#if formulaire.virement}
        <select bind:value={formulaire.compte_destination}>
          <option value={null}>— compte —</option>
          {#each comptes.filter((c) => c.id !== Number(formulaire.compte_id)) as c}<option value={c.id}>{c.nom}</option>{/each}
        </select>
      {/if}
    </div>
    <div class="barre">
      {#if !formulaire.virement}
        <label>Tiers <input bind:value={formulaire.tiers} placeholder="Propriétaire" /></label>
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
    <div class="barre">
      <label>Tous les
        <input type="number" min="1" style="width:4rem" bind:value={formulaire.frequence.intervalle} />
        <select bind:value={formulaire.frequence.periode}>{#each Object.entries(PERIODES) as [k, v]}<option value={k}>{v}</option>{/each}</select>
      </label>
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
      <label>À partir du <input type="date" bind:value={formulaire.date_debut} /></label>
    </div>
    <div class="barre">
      <label>Durée
        <select bind:value={formulaire.duree}>
          <option value="sans_fin">sans fin</option>
          <option value="jusqu_au">jusqu'au</option>
          <option value="occurrences">nombre d'occurrences</option>
        </select>
      </label>
      {#if formulaire.duree === "jusqu_au"}<input type="date" bind:value={formulaire.date_fin} />{/if}
      {#if formulaire.duree === "occurrences"}<input type="number" min="1" style="width:5rem" bind:value={formulaire.occurrences} />{/if}
      <label>Mode
        <select bind:value={formulaire.mode}>
          <option value="rappel">rappel à valider</option>
          <option value="automatique">saisie automatique</option>
        </select>
      </label>
      <label><input type="checkbox" bind:checked={formulaire.report_jour_ouvre} /> Reporter au jour ouvré suivant</label>
    </div>
    <p><button class="primaire" type="submit">Enregistrer</button> <button class="mini" type="button" onclick={() => (formulaire = null)}>Annuler</button></p>
  </form>
{/if}

<table>
  <thead><tr><th>Échéance</th><th>Récurrence</th><th class="montant">Montant</th><th>Prochaine</th><th></th></tr></thead>
  <tbody>
    {#each echeances as e}
      <tr>
        <td>{e.tiers || e.memo || "(sans libellé)"} <small>{e.compte_nom}{e.destination_nom ? ` → ${e.destination_nom}` : ""} · {e.mode === "automatique" ? "automatique" : "rappel"}</small></td>
        <td>{libelleFreq(e.frequence)}{e.frequence.periode === "mois" ? `, ${libelleJour(e.jour)}` : ""}</td>
        <td class="montant">{e.montant}</td>
        <td>{e.prochaine ?? "terminée"}</td>
        <td>
          {#if !lectureSeule}
            <button class="mini" onclick={() => modifier(e)}>Modifier</button>
            <button class="mini danger" onclick={() => agir(() => supprimerEcheance(e.id))}>Supprimer</button>
          {/if}
        </td>
      </tr>
    {:else}
      <tr><td colspan="5"><small>Aucune échéance.</small></td></tr>
    {/each}
  </tbody>
</table>

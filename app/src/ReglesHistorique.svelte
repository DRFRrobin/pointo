<script>
  // « Appliquer à l'historique » : aperçu des opérations que les règles changeraient. Rien n'est
  // modifié avant « Appliquer » ; tout s'annule alors d'un seul Ctrl+Z.
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { sansDoublon } from "./lib/garde.js";
  import { dateFr, montantDevise } from "./lib/format.js";
  import { apercuRegles, appliquerReglesHistorique } from "./lib/api.js";
  import Icone from "./Icone.svelte";

  let { regle = null, categories = [], onferme, onmodifie } = $props();

  const MAX_LIGNES = 300; // au-delà, la fenêtre deviendrait lente
  let dialogue;
  let changements = $state([]);
  let charge = $state(false);
  let occupe = $state(false);
  let erreur = $state("");
  // Par défaut, ce que vous avez déjà classé n'est pas touché.
  let remplacer = $state(false);
  const exclues = new SvelteSet();

  const visibles = $derived(remplacer ? changements : changements.filter((c) => !c.remplace));
  const choisies = $derived(visibles.filter((c) => !exclues.has(c.id)));
  const dejaClassees = $derived(changements.filter((c) => c.remplace).length);
  const rapprochees = $derived(choisies.filter((c) => c.rapprochee).length);
  const nomCategorie = (id) => categories.find((c) => c.id === id)?.libelle ?? "";

  onMount(async () => {
    dialogue?.showModal();
    try {
      changements = await apercuRegles(regle);
    } catch (e) {
      erreur = String(e);
    }
    charge = true;
  });

  function basculer(id) {
    if (!exclues.delete(id)) exclues.add(id);
  }
  function toutBasculer() {
    const tout = choisies.length === visibles.length;
    for (const c of visibles) tout ? exclues.add(c.id) : exclues.delete(c.id);
  }

  const appliquer = sansDoublon(async () => {
    occupe = true;
    erreur = "";
    try {
      const n = await appliquerReglesHistorique(regle, choisies.map((c) => c.id));
      dialogue.close();
      onmodifie(n > 1 ? `${n} opérations modifiées.` : n ? "1 opération modifiée." : "Aucune opération modifiée.");
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  });
</script>

<dialog bind:this={dialogue} onclose={onferme} class="historique">
  <div class="tete-dialogue">
    <h2>Appliquer à l'historique</h2>
    <button onclick={() => dialogue.close()} aria-label="Fermer" title="Fermer (Échap)"><Icone nom="fermer" /></button>
  </div>
  <p class="aide">Opérations déjà enregistrées que {regle ? "cette règle changerait" : "vos règles changeraient"}. Rien n'est modifié avant « Appliquer », et un seul Ctrl+Z annule le tout.</p>
  {#if dejaClassees}
    <label class="case"><input type="checkbox" bind:checked={remplacer} /> Remplacer aussi les catégories et tiers déjà choisis ({dejaClassees})</label>
  {/if}
  {#if charge && !visibles.length && !erreur}
    <div class="ecran-vide"><Icone nom="coche" taille="2.2rem" /><p>Aucune opération à modifier.</p></div>
  {:else if visibles.length}
    <div class="liste">
      <table>
        <thead><tr>
          <th><input type="checkbox" aria-label="Tout cocher" checked={choisies.length === visibles.length} indeterminate={choisies.length > 0 && choisies.length < visibles.length} onchange={toutBasculer} /></th>
          <th>Date</th><th>Opération</th><th class="montant">Montant</th><th>Changement</th>
        </tr></thead>
        <tbody>
          {#each visibles.slice(0, MAX_LIGNES) as c (c.id)}
            <tr>
              <td><input type="checkbox" aria-label="Modifier cette opération" checked={!exclues.has(c.id)} onchange={() => basculer(c.id)} /></td>
              <td>{dateFr(c.date)}</td>
              <td><span translate="no">{c.libelle}</span><br /><small translate="no">{c.compte}</small>{#if c.rapprochee}{" "}<small>· rapprochée</small>{/if}</td>
              <td class="montant">{montantDevise(c.montant_centimes, c.devise)}</td>
              <td>
                {#if c.categorie_apres}<div>{#if c.categorie_avant}<s>{nomCategorie(c.categorie_avant)}</s>{" → "}{/if}<strong>{nomCategorie(c.categorie_apres)}</strong></div>{/if}
                {#if c.tiers_apres}<div>Tiers : {#if c.tiers_avant}<s translate="no">{c.tiers_avant}</s>{" → "}{/if}<strong translate="no">{c.tiers_apres}</strong></div>{/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if visibles.length > MAX_LIGNES}<p class="aide">Les {MAX_LIGNES} plus récentes sont affichées ; les {visibles.length - MAX_LIGNES} autres seront modifiées aussi.</p>{/if}
  {/if}
  {#if rapprochees}<p class="aide">Dont {rapprochees} déjà rapprochées : leur date, leur montant et leur pointage ne changent pas.</p>{/if}
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  <div class="pied-dialogue">
    <button onclick={() => dialogue.close()}>Fermer</button>
    <button class="primaire" disabled={occupe || !choisies.length} onclick={appliquer}>Appliquer ({choisies.length})</button>
  </div>
</dialog>

<style>
  dialog.historique { width: min(56rem, 94vw); }
  .aide, small, s { color: var(--texte-doux); }
  .aide { font-size: 0.9rem; }
  .case { display: flex; gap: 0.4rem; align-items: center; margin-bottom: 0.5rem; }
  .liste { max-height: 50vh; overflow: auto; }
</style>

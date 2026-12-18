<script>
  import ChoixCategorie from "./ChoixCategorie.svelte";
  // Boîte « À valider » (2.5, F-64, F-65) : opérations proposées par un assistant à travers le
  // serveur MCP. Rien n'entre au registre sans votre accord ; chaque décision s'annule (Ctrl+Z).
  import { onMount } from "svelte";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import { dateFr } from "./lib/format.js";
  import Icone from "./Icone.svelte";
  import { listeBrouillons, validerBrouillon, rejeterBrouillon, listeCategories } from "./lib/api.js";

  let { lectureSeule = false, onferme, onmodifie } = $props();

  const MOYENS = [
    ["carte", "Carte"], ["prelevement", "Prélèvement"], ["virement", "Virement"],
    ["cheque", "Chèque"], ["especes", "Espèces"], ["tip", "TIP"],
  ];

  let dialogue;
  let brouillons = $state([]);
  let categories = $state([]);
  let erreur = $state("");
  let occupe = $state(false);

  async function charger() {
    try {
      brouillons = (await listeBrouillons()).map((b) => ({ ...b, tiers: b.tiers ?? "" }));
      erreur = "";
    } catch (e) {
      erreur = String(e);
    }
  }

  onMount(async () => {
    dialogue?.showModal();
    categories = await listeCategories().catch(() => []);
    await charger();
  });

  async function valider(b) {
    occupe = true;
    erreur = "";
    try {
      await validerBrouillon(b.id, {
        id: 0, compte_id: b.compte_id, date: b.date, tiers: b.tiers, montant: b.montant,
        memo: b.memo, moyen_paiement: b.moyen_paiement ?? null, categorie_id: b.ventilation.length ? null : b.categorie_id,
        ventilation: b.ventilation.map((p) => ({ categorie_id: p.categorie_id, montant: p.montant, memo: p.memo })),
      });
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  }

  async function rejeter(b) {
    occupe = true;
    erreur = "";
    try {
      await rejeterBrouillon(b.id);
      onmodifie();
      await charger();
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  }
</script>

<dialog bind:this={dialogue} onclose={onferme} class="boite">
  <div class="tete-dialogue">
    <h2>À valider{#if brouillons.length}{" "}<small>({brouillons.length})</small>{/if}</h2>
    <button onclick={() => dialogue.close()} aria-label="Fermer" title="Fermer (Échap)"><Icone nom="fermer" /></button>
  </div>
  <p class="aide">
    Opérations proposées par un assistant (Claude, LM Studio…). Vérifiez-les, corrigez si besoin, puis validez :
    rien n'entre au registre sans votre accord.
  </p>
  {#if brouillons.length === 0}
    <div class="ecran-vide"><Icone nom="coche" taille="2.2rem" /><p>Plus rien à valider.</p></div>
  {/if}
  {#each brouillons as b (b.id)}
    <article class="carte" out:slide={{ duration: duree(200) }}>
      <header><strong>{b.compte}</strong> <small>· proposée par {b.source}, le {dateFr(b.cree_le.slice(0, 10))}</small></header>
      <div class="grille">
        <label>Date <input type="date" min="1900-01-01" max="2100-12-31" bind:value={b.date} disabled={lectureSeule} /></label>
        <label>Tiers <input bind:value={b.tiers} disabled={lectureSeule} /></label>
        <label>Montant <input class="montant" bind:value={b.montant} disabled={lectureSeule || b.ventilation.length > 0} /></label>
        {#if !b.ventilation.length}
          <label>Catégorie
            <ChoixCategorie {categories} bind:value={b.categorie_id} disabled={lectureSeule} />
          </label>
        {/if}
        <label>Moyen
          <select bind:value={b.moyen_paiement} disabled={lectureSeule}>
            <option value={null}>—</option>
            {#each MOYENS as [code, nom]}<option value={code}>{nom}</option>{/each}
          </select>
        </label>
        <label>Mémo <input bind:value={b.memo} disabled={lectureSeule} /></label>
      </div>
      {#if b.ventilation.length}
        <table>
          <tbody>
            {#each b.ventilation as p}
              <tr><td>{p.categorie}</td><td>{p.memo}</td><td class="montant">{p.montant}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
      {#if !lectureSeule}
        <div class="barre">
          <button class="primaire" onclick={() => valider(b)} disabled={occupe}>Valider</button>
          <button class="danger" onclick={() => rejeter(b)} disabled={occupe}>Rejeter</button>
        </div>
      {/if}
    </article>
  {/each}
  {#if lectureSeule}<p class="aide">Fichier ouvert en lecture seule : validation impossible ici.</p>{/if}
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
</dialog>

<style>
  dialog.boite { width: min(52rem, 94vw); }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin-top: 0; }
  article header { margin-bottom: 0.4rem; }
  article header small { color: var(--texte-doux); }
  .grille { display: grid; grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr)); gap: 0.5rem; margin-bottom: 0.4rem; }
  .grille label { display: flex; flex-direction: column; font-size: 0.85rem; gap: 0.15rem; }
  table { margin-bottom: 0.4rem; }
</style>

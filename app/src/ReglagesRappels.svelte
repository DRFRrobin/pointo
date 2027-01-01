<script>
  // Paramètres › Rappels d'échéances : notification de Windows (lib/rappels.js, rappels.rs).
  import { onMount } from "svelte";
  import { reglages } from "./lib/reglages.svelte.js";
  import { AVANCES, HEURES } from "./lib/rappels.js";
  import { essayerRappel, rappelsAutorises } from "./lib/api.js";
  import { t } from "./lib/traduction.js";
  import Aide from "./Aide.svelte";

  let { protege = false } = $props();

  let autorises = $state(true);
  let erreur = $state("");
  onMount(() => {
    rappelsAutorises().then((v) => (autorises = v)).catch(() => {});
  });

  async function essayer() {
    erreur = "";
    try {
      await essayerRappel(t("Rappels d'échéances"), t("Les rappels de Pointo s'afficheront ici."));
      autorises = await rappelsAutorises();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<section class="carte">
  <div class="reglage" id="reglage-rappels">
    <span class="nom">Notification <Aide titre="À propos des rappels">Pointo confie à Windows les rappels des 60 prochains jours, et les met à jour dès qu'un fichier est ouvert ou modifié. Si le PC est éteint à l'heure du rappel, Windows ne l'affiche pas : choisissez une heure où il est allumé.</Aide></span>
    <div class="ligne">
      <label class="interrupteur">
        <input type="checkbox" role="switch" bind:checked={reglages.rappels} />
        <span class="piste" aria-hidden="true"><span class="bouton"></span></span>
        Annoncer mes échéances dans Windows
      </label>
      <button class="mini" onclick={essayer} disabled={!reglages.rappels}>Essayer</button>
    </div>
  </div>
  {#if reglages.rappels && !autorises}
    <p class="erreur" role="alert">Windows bloque les notifications de Pointo : autorisez-les dans Paramètres de Windows › Système › Notifications.</p>
  {/if}
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  <div class="reglage" id="reglage-rappels-moment">
    <span class="nom">Moment du rappel</span>
    <div class="ligne">
      <select bind:value={reglages.rappels_jours} disabled={!reglages.rappels} aria-label="Jour du rappel">
        {#each AVANCES as [jours, libelle]}<option value={jours}>{libelle}</option>{/each}
      </select>
      <select bind:value={reglages.rappels_heure} disabled={!reglages.rappels} aria-label="Heure du rappel">
        {#each HEURES as h}<option value={h}>{h}:00</option>{/each}
      </select>
    </div>
  </div>
  <div class="reglage" id="reglage-rappels-details">
    <span class="nom">Contenu</span>
    <div>
      <label class="interrupteur">
        <input type="checkbox" role="switch" bind:checked={reglages.rappels_details} disabled={!reglages.rappels} />
        <span class="piste" aria-hidden="true"><span class="bouton"></span></span>
        Afficher le tiers et le montant
      </label>
      <p class="aide">{protege ? "Ce fichier est protégé par un mot de passe : ses rappels n'affichent jamais le tiers ni le montant." : "Un fichier protégé par un mot de passe n'affiche jamais ces détails."}</p>
    </div>
  </div>
</section>

<style>
  /* Mêmes lignes que les autres pages des Paramètres (styles propres à Parametres.svelte). */
  .reglage {
    display: grid; grid-template-columns: minmax(9rem, 13rem) minmax(0, 1fr); gap: 0.4rem 1rem; align-items: center;
    padding: 0.7rem 0; border-top: 1px solid var(--bordure); border-radius: 4px;
    scroll-margin-top: 1rem; transition: outline-color var(--vitesse);
  }
  .reglage:first-child { border-top: 0; padding-top: 0; }
  .reglage:last-child { padding-bottom: 0; }
  .nom { font-weight: 600; display: flex; align-items: center; gap: 0.4rem; flex-wrap: wrap; }
  .ligne { display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap; }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.5rem 0 0; }
  .interrupteur { display: flex; align-items: center; gap: 0.6rem; cursor: pointer; }
  .interrupteur input { position: absolute; opacity: 0; pointer-events: none; }
  .interrupteur:has(input:disabled) { opacity: 0.55; cursor: default; }
  .piste { flex: none; width: 2.4rem; height: 1.35rem; border-radius: 999px; background: var(--bordure); position: relative; transition: background var(--vitesse); }
  .bouton { position: absolute; top: 0.15rem; left: 0.15rem; width: 1.05rem; height: 1.05rem; border-radius: 50%; background: #fff; transition: left var(--vitesse); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3); }
  .interrupteur input:checked + .piste { background: var(--encre); }
  .interrupteur input:checked + .piste .bouton { left: 1.2rem; }
  .interrupteur:has(input:focus-visible) .piste { outline: 2px solid var(--encre-texte); outline-offset: 2px; }
  @container (max-width: 720px) {
    .reglage { grid-template-columns: minmax(0, 1fr); }
  }
</style>

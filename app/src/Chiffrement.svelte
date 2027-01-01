<script>
  // Gérer › Chiffrement : protéger le fichier ouvert, changer de méthode ou de secret, ou
  // retirer la protection. Le fichier est rechiffré sur place (AES-256, SQLCipher).
  import { onMount } from "svelte";
  import SaisieSecret from "./SaisieSecret.svelte";
  import { METHODES, methode, verifierSaisie } from "./lib/chiffrement.js";
  import { reglages, appliquer as appliquerReglages } from "./lib/reglages.svelte.js";
  import { DELAIS_VERROUILLAGE, delaiValide } from "./lib/verrouillage.js";
  import { etatChiffrement, definirChiffrement } from "./lib/api.js";

  let { onmodifie = () => {} } = $props();

  let etat = $state(null);
  let code = $state("mot_de_passe");
  let actuel = $state({ mot_de_passe: "", fichier_cle: null });
  let actuelAvecCle = $state(false);
  let secret = $state({ mot_de_passe: "", fichier_cle: null });
  let confirmation = $state("");
  let erreur = $state("");
  let info = $state("");
  let enCours = $state(false);

  const m = $derived(methode(code));
  const methodes = $derived(METHODES.filter((x) => x.code && (etat?.coffre_disponible || x.code !== "mot_de_passe_memorise")));

  async function charger() {
    etat = await etatChiffrement();
  }
  onMount(charger);

  function vider() {
    actuel = { mot_de_passe: "", fichier_cle: null };
    secret = { mot_de_passe: "", fichier_cle: null };
    confirmation = "";
  }

  async function appliquer(retirer = false) {
    erreur = "";
    info = "";
    if (!retirer) {
      const e = verifierSaisie(code, secret, m.mdp ? confirmation : undefined);
      if (e) return (erreur = e);
    }
    enCours = true;
    try {
      await definirChiffrement(
        { mot_de_passe: actuel.mot_de_passe, fichier_cle: actuelAvecCle ? actuel.fichier_cle : null },
        retirer ? null : code,
        { mot_de_passe: m.mdp ? secret.mot_de_passe : "", fichier_cle: m.cle ? secret.fichier_cle : null },
      );
      const avant = etat.chiffre;
      await charger();
      info = retirer ? "Protection retirée : le fichier s'ouvre maintenant sans mot de passe." : avant ? "Protection changée." : "Le fichier est maintenant chiffré.";
      vider();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    } finally {
      enCours = false;
    }
  }
</script>

<h2>Chiffrement</h2>

{#if etat}
  <div class="carte etat" class:protege={etat.chiffre}>
    <p class="statut">{etat.chiffre ? "🔒 Ce fichier est chiffré." : "🔓 Ce fichier n'est pas protégé."}</p>
    <p class="doux">
      {#if etat.chiffre}
        Son contenu est illisible sans son secret (AES-256).{etat.memorise ? " Le mot de passe est mémorisé sur ce PC : il ne vous est pas demandé ici." : ""}
      {:else}
        N'importe qui ayant accès au fichier peut le lire avec un outil SQLite. Protégez-le s'il est sur un PC partagé, un disque amovible ou dans le nuage.
      {/if}
    </p>
  </div>

  {#if etat.chiffre}
    <div class="carte">
      <h3>Verrouillage automatique</h3>
      {#if etat.memorise}
        <p class="doux">Sans effet ici : le mot de passe est mémorisé sur ce PC, le fichier se rouvrirait sans rien demander.</p>
      {:else}
        <label class="case">
          Redemander le mot de passe sans activité
          <select value={delaiValide(reglages.verrouillage)} onchange={(e) => { reglages.verrouillage = Number(e.currentTarget.value); appliquerReglages(); }}>
            {#each DELAIS_VERROUILLAGE as d}<option value={d}>{d === 0 ? "Jamais" : d === 1 ? "après 1 minute" : `après ${d} minutes`}</option>{/each}
          </select>
        </label>
        <p class="doux">Le fichier est enregistré puis fermé. Une saisie non validée est perdue.</p>
      {/if}
    </div>
  {/if}

  {#if etat.demo}
    <p class="doux">Le fichier de démonstration ne se chiffre pas : créez ou ouvrez votre propre fichier.</p>
  {:else if etat.lecture_seule}
    <p class="doux">Le fichier est ouvert en lecture seule : sa protection ne peut pas changer.</p>
  {:else}
    {#if etat.chiffre && !etat.memorise}
      <div class="carte">
        <h3>Secret actuel</h3>
        <p class="doux">Pour changer ou retirer la protection, redonnez le secret actuel.</p>
        <SaisieSecret bind:secret={actuel} avecCle={actuelAvecCle} etiquette="Mot de passe actuel" />
        <label class="case"><input type="checkbox" bind:checked={actuelAvecCle} /> Il s'ouvre avec un fichier-clé</label>
      </div>
    {/if}

    <div class="carte">
      <h3>{etat.chiffre ? "Changer la protection" : "Protéger ce fichier"}</h3>
      <div class="methodes" role="radiogroup" aria-label="Méthode de protection">
        {#each methodes as x}
          <label class="methode" class:choisie={code === x.code}>
            <input type="radio" name="methode" checked={code === x.code} onchange={() => (code = x.code)} />
            <span><strong>{x.titre}</strong><br /><small class="doux">{x.texte}</small></span>
          </label>
        {/each}
      </div>
      <SaisieSecret bind:secret bind:confirmation avecMotDePasse={m.mdp} avecCle={m.cle} confirmer={m.mdp} creation etiquette="Nouveau mot de passe" />
      <p class="avertissement">Aucun moyen de récupérer un mot de passe ou un fichier-clé perdu. Les sauvegardes du fichier (dossier « Sauvegardes » et copies de ce PC) prennent la même protection.</p>
      <div class="actions">
        <button class="primaire" onclick={() => appliquer(false)} disabled={enCours}>{etat.chiffre ? "Changer la protection" : "Chiffrer le fichier"}</button>
        {#if etat.chiffre}<button onclick={() => appliquer(true)} disabled={enCours}>Retirer la protection</button>{/if}
      </div>
    </div>
  {/if}

  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  {#if info}<p class="info" role="status">{info}</p>{/if}
{/if}

<style>
  .carte { display: grid; gap: 0.6rem; margin-top: 0.75rem; max-width: 46rem; }
  .etat { border-left: 4px solid var(--crayon); }
  .etat.protege { border-left-color: var(--succes); }
  .statut { font-weight: 600; margin: 0; }
  h3 { margin: 0; }
  .doux { color: var(--texte-doux); margin: 0; }
  .methodes { display: grid; gap: 0.4rem; }
  .methode { display: flex; gap: 0.6rem; align-items: flex-start; padding: 0.5rem 0.6rem; border: 1px solid var(--bordure); border-radius: var(--rayon); cursor: pointer; }
  .methode.choisie { border-color: var(--encre); background: var(--brume); }
  .methode input { margin-top: 0.2rem; }
  .avertissement { color: var(--crayon); font-size: 0.88rem; margin: 0; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  .case { display: flex; gap: 0.4rem; align-items: center; font-size: 0.9rem; }
</style>

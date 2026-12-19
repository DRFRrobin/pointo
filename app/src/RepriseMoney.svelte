<script>
  // 2.7 : reprise d'un fichier Microsoft Money (.mny) : mot de passe éventuel, choix des comptes,
  // puis reprise en un seul lot (Ctrl+Z la défait entièrement). Le mot de passe reste en mémoire
  // le temps de l'écran : il n'est jamais enregistré.
  import { choisirFichier, lireMoney, reprendreMoney, annuler } from "./lib/api.js";

  let { chemin = $bindable(""), onmodifie = () => {}, onfermer = () => {} } = $props();

  let motDePasse = $state("");
  let demandeMotDePasse = $state(false);
  let motDePasseFaux = $state(false);
  let lu = $state(null);
  let choisis = $state([]);
  let bilan = $state(null);
  let erreur = $state("");
  let occupe = $state(false);

  const pluriel = (n, mot, motPluriel = `${mot}s`) => `${n} ${n > 1 ? motPluriel : mot}`;

  async function choisir() {
    const c = await choisirFichier("Fichier Microsoft Money", ["mny"]);
    if (!c) return;
    chemin = c;
    motDePasse = "";
    await lire();
  }

  async function lire() {
    erreur = "";
    bilan = null;
    lu = null;
    occupe = true;
    try {
      const r = await lireMoney(chemin, motDePasse || null);
      demandeMotDePasse = r.statut !== "lu";
      motDePasseFaux = r.statut === "mot_de_passe_incorrect";
      if (r.statut === "lu") {
        lu = r;
        choisis = r.comptes.filter((c) => !c.ferme && !c.vide).map((c) => c.id);
      }
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  }

  async function reprendre() {
    erreur = "";
    occupe = true;
    try {
      bilan = await reprendreMoney(chemin, motDePasse || null, choisis);
      motDePasse = "";
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  }

  async function annulerReprise() {
    await annuler();
    bilan = null;
    onmodifie();
  }

  $effect(() => {
    if (chemin && !lu && !demandeMotDePasse && !erreur && !occupe && !bilan) lire();
  });
</script>

<div class="carte reprise-money">
  <h3>Reprendre un fichier Microsoft Money <span class="beta">bêta</span></h3>
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

  {#if bilan}
    <p><strong>Reprise terminée.</strong>
      {pluriel(bilan.comptes, "compte")}, {pluriel(bilan.operations + 2 * bilan.virements, "opération")}
      (dont {pluriel(bilan.virements, "virement")} entre comptes et {pluriel(bilan.ventilees, "opération ventilée", "opérations ventilées")}),
      {pluriel(bilan.categories, "catégorie créée", "catégories créées")}, {pluriel(bilan.tiers, "tiers")},
      {pluriel(bilan.echeances, "échéance")}.</p>
    {#if bilan.titres}<p><small>{pluriel(bilan.titres, "achat de titres repris", "achats de titres repris")} avec quantités et cours : voir l'écran Placements.</small></p>{/if}
    {#if bilan.dates_estimees}<p><small>{pluriel(bilan.dates_estimees, "opération sans date", "opérations sans date")} dans Money : date estimée, à vérifier (c'est noté dans le mémo).</small></p>{/if}
    {#if bilan.dates_passees}<p><small>Les échéances repartent d'aujourd'hui : {pluriel(bilan.dates_passees, "date passée laissée de côté", "dates passées laissées de côté")}. Les échéances terminées depuis ne sont pas reprises.</small></p>{/if}
    {#if bilan.echeances_ignorees}<p><small>{pluriel(bilan.echeances_ignorees, "échéance n'a pas pu être reprise", "échéances n'ont pas pu être reprises")} : recréez-les dans l'écran Échéances.</small></p>{/if}
    {#if bilan.ventilations_en_memo}<p><small>{pluriel(bilan.ventilations_en_memo, "ventilation reprise", "ventilations reprises")} dans le mémo (part sans catégorie ou total différent) : à revoir dans le registre.</small></p>{/if}
    <p><small>Une copie du fichier Pointo a été faite dans le dossier « Sauvegardes ». Toute la reprise s'annule d'un coup (Ctrl+Z). Les échéances sont en mode rappel : rien n'est saisi sans votre accord.</small></p>
    <div class="barre">
      <button onclick={annulerReprise}>Annuler la reprise</button>
      <button class="primaire" onclick={onfermer}>Terminer</button>
    </div>
  {:else if !chemin}
    <p><small>Comptes, catégories, tiers et opérations (pointage, ventilations, virements), ainsi que les échéances, sont repris en une fois. Le fichier Money n'est pas modifié.</small></p>
    <p><small>Cette fonction est encore en bêta : comparez les soldes avec ceux de Money après la reprise.</small></p>
    <div class="barre">
      <button class="primaire" onclick={choisir}>Choisir le fichier .mny…</button>
      <button onclick={onfermer}>Fermer</button>
    </div>
  {:else if demandeMotDePasse}
    <p>Ce fichier Money est protégé par un mot de passe.</p>
    {#if motDePasseFaux}<p class="erreur" role="alert">Mot de passe incorrect.</p>{/if}
    <form class="barre" onsubmit={(e) => { e.preventDefault(); lire(); }}>
      <!-- svelte-ignore a11y_autofocus -->
      <label>Mot de passe <input type="password" bind:value={motDePasse} autocomplete="off" autofocus /></label>
      <button class="primaire" type="submit" disabled={occupe || !motDePasse}>Ouvrir</button>
      <button type="button" onclick={() => { chemin = ""; demandeMotDePasse = false; onfermer(); }}>Annuler</button>
    </form>
    <p><small>Le mot de passe sert seulement à lire le fichier ; Pointo ne l'enregistre pas.</small></p>
  {:else if lu}
    <p>Comptes à reprendre :</p>
    <table>
      <thead><tr><th></th><th>Compte Money</th><th>Type</th><th>Opérations</th><th>Période</th><th class="montant">Solde</th></tr></thead>
      <tbody>
        {#each lu.comptes as c}
          <tr>
            <td><input type="checkbox" value={c.id} bind:group={choisis} aria-label={`Reprendre ${c.nom}`} /></td>
            <td>{c.nom}{#if c.ferme} <small>(fermé)</small>{:else if c.vide} <small>(vide)</small>{/if}</td>
            <td>{c.type_compte}{#if c.devise !== "EUR"} · {c.devise}{/if}</td>
            <td>{c.nb_operations}</td>
            <td>{#if c.premiere}{c.premiere.split("-").reverse().join("/")} – {c.derniere.split("-").reverse().join("/")}{/if}</td>
            <td class="montant">{c.solde}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p><small>
      Dans le fichier : {pluriel(lu.nb_categories, "catégorie")}, {pluriel(lu.nb_tiers, "tiers")}, {pluriel(lu.nb_echeances, "échéance")}.
      Seuls les catégories et tiers utilisés par les comptes choisis sont créés ; ceux qui existent déjà sous le même nom sont réutilisés.
      {#if lu.nb_annulees}{pluriel(lu.nb_annulees, "opération annulée", "opérations annulées")} dans Money ne {lu.nb_annulees > 1 ? "sont" : "est"} pas reprise{lu.nb_annulees > 1 ? "s" : ""}.{/if}
    </small></p>
    <div class="barre">
      <button class="primaire" onclick={reprendre} disabled={occupe || !choisis.length}>Reprendre {pluriel(choisis.length, "compte")}</button>
      <button onclick={() => { chemin = ""; lu = null; onfermer(); }}>Annuler</button>
    </div>
  {/if}
</div>

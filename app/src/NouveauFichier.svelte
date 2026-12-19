<script>
  // Assistant de nouveau fichier : emplacement et devise, protection (chiffrement), premiers
  // comptes, récapitulatif. Rien n'est créé avant « Créer le fichier ».
  import { onMount } from "svelte";
  import SaisieSecret from "./SaisieSecret.svelte";
  import { iso } from "./lib/saisie.js";
  import { versionWeb } from "./lib/web.js";
  import { methodeDisponible } from "./lib/enLigne.js";
  import { METHODES, methode, verifierSaisie } from "./lib/chiffrement.js";
  import { choisirNouveauFichier, nouveauFichierGuide, typesDeCompte } from "./lib/api.js";

  let { onouvert = () => {}, onannuler = () => {}, coffreDisponible = true } = $props();

  const ETAPES = ["Fichier", "Protection", "Comptes", "Récapitulatif"];
  const DEVISES = ["EUR", "CHF", "USD", "GBP", "CAD"];
  const aujourdhui = () => iso(new Date());
  const compteVierge = (nom = "", type = "compte_courant") => ({ nom, type_compte: type, banque: "", solde_ouverture: "", date_ouverture: aujourdhui() });

  let etape = $state(0);
  let chemin = $state("");
  let devise = $state("EUR");
  let code = $state(null);
  let secret = $state({ mot_de_passe: "", fichier_cle: null });
  let confirmation = $state("");
  let comptes = $state([compteVierge("Compte courant")]);
  let types = $state([]);
  let erreur = $state("");
  let enCours = $state(false);

  const m = $derived(methode(code));
  const methodes = $derived(METHODES.filter((x) => methodeDisponible(x.code, versionWeb)).filter((x) => coffreDisponible || x.code !== "mot_de_passe_memorise"));
  const nomFichier = $derived(chemin ? chemin.split(/[\\/]/).pop() : "");

  onMount(async () => {
    try {
      types = await typesDeCompte();
    } catch {
      types = [{ code: "compte_courant", libelle: "Compte courant" }];
    }
  });

  async function choisirEmplacement() {
    erreur = "";
    const c = await choisirNouveauFichier();
    if (c) chemin = c;
  }

  function suivant() {
    erreur = "";
    if (etape === 0 && !chemin) return (erreur = "Choisissez où enregistrer le fichier.");
    if (etape === 0 && !/^[A-Za-z]{3}$/.test(devise.trim())) return (erreur = "La devise est un code de 3 lettres (EUR, CHF…).");
    if (etape === 1) {
      const e = verifierSaisie(code, secret, m.mdp ? confirmation : undefined);
      if (e) return (erreur = e);
    }
    if (etape === 2 && comptes.some((c) => !c.nom.trim())) return (erreur = "Donnez un nom à chaque compte (ou retirez-le).");
    etape += 1;
  }

  async function creer() {
    erreur = "";
    enCours = true;
    try {
      const etat = await nouveauFichierGuide({
        chemin,
        devise: devise.trim().toUpperCase(),
        methode: code,
        secret: { mot_de_passe: m.mdp ? secret.mot_de_passe : "", fichier_cle: m.cle ? secret.fichier_cle : null },
        comptes,
      });
      onouvert(etat);
    } catch (e) {
      erreur = String(e);
    } finally {
      enCours = false;
    }
  }

  const libelleType = (t) => types.find((x) => x.code === t)?.libelle ?? t;
</script>

<section class="assistant">
  <h2>Nouveau fichier de comptes</h2>
  <ol class="etapes" aria-label="Étapes">
    {#each ETAPES as e, i}<li class:faite={i < etape} class:active={i === etape} aria-current={i === etape ? "step" : undefined}>{i + 1}. {e}</li>{/each}
  </ol>

  <div class="carte corps">
    {#if etape === 0}
      <h3>Où ranger vos comptes ?</h3>
      <p class="doux">Tout tient dans un seul fichier, sur votre PC. Choisissez son nom et son dossier.</p>
      <div class="ligne">
        <button onclick={choisirEmplacement}>{chemin ? "Changer…" : "Choisir l'emplacement…"}</button>
        {#if chemin}<span title={chemin}>📄 <strong>{nomFichier}</strong></span>{/if}
      </div>
      <label>Devise principale
        <select bind:value={devise}>
          {#each DEVISES as d}<option value={d}>{d}</option>{/each}
          {#if !DEVISES.includes(devise)}<option value={devise}>{devise}</option>{/if}
        </select>
      </label>
      <p class="doux"><small>Le patrimoine est totalisé dans cette devise. Vous pourrez avoir des comptes dans d'autres devises.</small></p>
    {:else if etape === 1}
      <h3>Protéger le fichier ?</h3>
      <p class="doux">Le fichier est alors entièrement chiffré (AES-256) : sans le secret choisi, il est illisible.</p>
      <div class="methodes" role="radiogroup" aria-label="Protection">
        {#each methodes as x}
          <label class="methode" class:choisie={code === x.code}>
            <input type="radio" name="methode" checked={code === x.code} onchange={() => (code = x.code)} />
            <span><strong>{x.titre}</strong><br /><small class="doux">{x.texte}</small></span>
          </label>
        {/each}
      </div>
      {#if m.mdp || m.cle}
        <SaisieSecret bind:secret bind:confirmation avecMotDePasse={m.mdp} avecCle={m.cle} confirmer={m.mdp} creation />
        <p class="avertissement">{versionWeb ? "Aucun moyen de récupérer un mot de passe perdu : notez-le." : "Aucun moyen de récupérer un mot de passe ou un fichier-clé perdu : notez-le, gardez-en une copie."}</p>
      {/if}
      <p class="doux"><small>{versionWeb ? "Vous pourrez changer d'avis plus tard, dans l'application Windows." : "Vous pourrez changer d'avis plus tard : Gérer › Chiffrement."}</small></p>
    {:else if etape === 2}
      <h3>Vos premiers comptes</h3>
      <p class="doux">Le solde d'ouverture est celui du compte à la date indiquée (négatif pour un prêt). Vous pourrez en ajouter d'autres ensuite.</p>
      {#each comptes as c, i}
        <div class="compte">
          <label>Nom <input bind:value={c.nom} /></label>
          <label>Type
            <select bind:value={c.type_compte}>
              {#each types as t}<option value={t.code}>{t.libelle}</option>{/each}
            </select>
          </label>
          <label>Banque <input bind:value={c.banque} placeholder="Facultatif" /></label>
          <label>Solde d'ouverture <input bind:value={c.solde_ouverture} placeholder="0,00" /></label>
          <label>Au <input type="date" min="1900-01-01" max="2100-12-31" bind:value={c.date_ouverture} /></label>
          <button class="mini" onclick={() => (comptes = comptes.filter((_, j) => j !== i))} aria-label="Retirer le compte {c.nom}">Retirer</button>
        </div>
      {/each}
      <p class="ligne">
        <button onclick={() => (comptes = [...comptes, compteVierge("", "livret_a")])}>+ Ajouter un compte</button>
        {#if !comptes.length}<span class="doux">Aucun compte : vous les créerez depuis Gérer › Comptes.</span>{/if}
      </p>
    {:else}
      <h3>Récapitulatif</h3>
      <dl class="recap">
        <dt>Fichier</dt><dd title={chemin}>{nomFichier}</dd>
        <dt>Devise</dt><dd>{devise}</dd>
        <dt>Protection</dt><dd>{m.titre}{m.cle && secret.fichier_cle ? ` (${secret.fichier_cle.split(/[\\/]/).pop()})` : ""}</dd>
        <dt>Comptes</dt>
        <dd>
          {#if comptes.length}
            <ul>{#each comptes as c}<li>{c.nom} ({libelleType(c.type_compte)}){c.solde_ouverture ? ` : ${c.solde_ouverture} ${devise}` : ""}</li>{/each}</ul>
          {:else}aucun pour l'instant{/if}
        </dd>
      </dl>
    {/if}

    {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

    <div class="navigation">
      {#if etape > 0}<button onclick={() => { erreur = ""; etape -= 1; }}>← Retour</button>{:else}<button onclick={onannuler}>Annuler</button>{/if}
      {#if etape < ETAPES.length - 1}
        <button class="primaire" onclick={suivant}>Suivant →</button>
      {:else}
        <button class="primaire" onclick={creer} disabled={enCours}>Créer le fichier</button>
      {/if}
    </div>
  </div>
</section>

<style>
  .assistant { max-width: 720px; margin: 1.5rem auto; }
  .etapes { display: flex; flex-wrap: wrap; gap: 0.4rem 1rem; list-style: none; padding: 0; margin: 0 0 0.75rem; color: var(--texte-doux); font-size: 0.9rem; }
  .etapes .active { color: var(--encre-texte); font-weight: 600; }
  .etapes .faite { color: var(--succes); }
  .corps { display: grid; gap: 0.75rem; }
  h3 { margin: 0; }
  .doux { color: var(--texte-doux); margin: 0; }
  label { display: grid; gap: 0.2rem; font-size: 0.9rem; color: var(--texte-doux); }
  .ligne { display: flex; flex-wrap: wrap; gap: 0.6rem; align-items: center; margin: 0; }
  .methodes { display: grid; gap: 0.4rem; }
  .methode { display: flex; gap: 0.6rem; align-items: flex-start; padding: 0.5rem 0.6rem; border: 1px solid var(--bordure); border-radius: var(--rayon); color: var(--texte); cursor: pointer; }
  .methode.choisie { border-color: var(--encre); background: var(--brume); }
  .methode input { margin-top: 0.2rem; }
  .avertissement { color: var(--crayon); font-size: 0.88rem; margin: 0; }
  .compte { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0.5rem 0.75rem; align-items: end; padding-bottom: 0.6rem; border-bottom: 1px solid var(--bordure); }
  /* Dans une grille, un champ garde sa largeur naturelle : sans ceci il déborde sur le voisin. */
  .compte :is(input, select) { width: 100%; height: 2.1rem; box-sizing: border-box; }
  .compte button { justify-self: start; }
  @media (max-width: 600px) { .compte { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .recap { display: grid; grid-template-columns: max-content 1fr; gap: 0.3rem 1rem; margin: 0; }
  .recap dt { color: var(--texte-doux); }
  .recap dd { margin: 0; }
  .recap ul { margin: 0; padding-left: 1.1rem; }
  .navigation { display: flex; justify-content: space-between; gap: 0.5rem; margin-top: 0.5rem; }
</style>

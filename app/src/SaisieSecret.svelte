<script>
  // Saisie d'un secret de fichier protégé : mot de passe (avec confirmation à la création) et
  // fichier-clé (choisir un fichier existant, ou en créer un).
  import { choisirFichierCle, choisirNouveauFichierCle, creerFichierCle, choisirCopieFichierCle, copierFichierCle } from "./lib/api.js";

  let {
    secret = $bindable(),
    confirmation = $bindable(),
    avecMotDePasse = true,
    avecCle = false,
    confirmer = false,
    creation = false,
    etiquette = "Mot de passe",
    autofocus = false,
  } = $props();

  let voir = $state(false);
  let erreur = $state("");
  // Fichier-clé créé ici : sa copie de secours est demandée tant qu'elle n'est pas faite.
  let cleCreee = $state(null);
  let copieFaite = $state("");
  const nomCle = $derived(secret.fichier_cle ? secret.fichier_cle.split(/[\\/]/).pop() : "");

  async function choisir() {
    erreur = "";
    const c = await choisirFichierCle();
    if (c) secret.fichier_cle = c;
  }

  async function creer() {
    erreur = "";
    try {
      const c = await choisirNouveauFichierCle();
      if (!c) return;
      await creerFichierCle(c);
      secret.fichier_cle = c;
      cleCreee = c;
      copieFaite = "";
    } catch (e) {
      erreur = String(e);
    }
  }

  async function copier() {
    erreur = "";
    try {
      const cible = await choisirCopieFichierCle();
      if (!cible) return;
      await copierFichierCle(cleCreee, cible);
      copieFaite = cible.split(/[\\/]/).pop();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<div class="secret">
  {#if avecMotDePasse}
    <label>{etiquette}
      <span class="ligne">
        <!-- svelte-ignore a11y_autofocus -->
        <input type={voir ? "text" : "password"} bind:value={secret.mot_de_passe} autocomplete={creation ? "new-password" : "current-password"} {autofocus} />
        <button type="button" class="mini" onclick={() => (voir = !voir)} aria-pressed={voir} title={voir ? "Masquer" : "Afficher"}>{voir ? "Masquer" : "Afficher"}</button>
      </span>
    </label>
    {#if confirmer}
      <label>Confirmer le mot de passe
        <input type={voir ? "text" : "password"} bind:value={confirmation} autocomplete="new-password" />
      </label>
    {/if}
  {/if}
  {#if avecCle}
    <div class="cle">
      <span>Fichier-clé : {#if nomCle}<strong title={secret.fichier_cle}>{nomCle}</strong>{:else}<em>aucun</em>{/if}</span>
      <button type="button" onclick={choisir}>Choisir…</button>
      {#if creation}<button type="button" onclick={creer} title="Crée un fichier de 64 octets aléatoires">Créer un fichier-clé…</button>{/if}
    </div>
    {#if creation && cleCreee && cleCreee === secret.fichier_cle}
      {#if copieFaite}
        <p class="copie-ok">Copie de secours enregistrée : <strong>{copieFaite}</strong>. Rangez-la ailleurs que la clé d'origine.</p>
      {:else}
        <div class="copie" role="alert">
          <p>Faites maintenant une <strong>copie de secours</strong> du fichier-clé, sur un autre support : si la clé est perdue ou abîmée, le fichier de comptes et toutes ses sauvegardes ne s'ouvriront plus, sans aucun recours.</p>
          <button type="button" class="primaire" onclick={copier}>Enregistrer une copie de secours…</button>
        </div>
      {/if}
    {:else if creation}<p class="aide">Gardez une copie du fichier-clé en lieu sûr : s'il est perdu, le fichier de comptes ne s'ouvre plus.</p>{/if}
  {/if}
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
</div>

<style>
  .secret { display: grid; gap: 0.6rem; }
  label { display: grid; gap: 0.2rem; font-size: 0.9rem; color: var(--texte-doux); }
  .ligne { display: flex; gap: 0.4rem; }
  .ligne input { flex: 1; min-width: 0; }
  .cle { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; }
  .aide { font-size: 0.85rem; color: var(--texte-doux); margin: 0; }
  .copie { display: grid; gap: 0.5rem; justify-items: start; padding: 0.6rem 0.75rem; border-radius: 8px; border: 1px solid var(--avertissement); background: color-mix(in srgb, var(--avertissement) 10%, transparent); }
  .copie p, .copie-ok { margin: 0; font-size: 0.88rem; }
  .copie-ok { color: var(--texte-doux); }
</style>

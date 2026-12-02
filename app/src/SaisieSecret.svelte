<script>
  // Saisie d'un secret de fichier protégé : mot de passe (avec confirmation à la création) et
  // fichier-clé (choisir un fichier existant, ou en créer un).
  import { choisirFichierCle, choisirNouveauFichierCle, creerFichierCle } from "./lib/api.js";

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
    {#if creation}<p class="aide">Gardez une copie du fichier-clé en lieu sûr : s'il est perdu, le fichier de comptes ne s'ouvre plus.</p>{/if}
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
</style>

<script>
  // Version portable : ouvrir les fichiers .pointo avec ce pointo.exe (double-clic dans l'Explorateur).
  // L'installateur (Setup.exe ou MSI) s'en charge déjà pour la version installée.
  import { onMount } from "svelte";
  import { associationFichiers, associerFichiers, dissocierFichiers, ouvrirApplicationsParDefaut } from "./lib/api.js";

  let etat = $state(null);
  let erreur = $state("");
  let info = $state("");
  let enCours = $state(false);

  onMount(async () => {
    try {
      etat = await associationFichiers();
    } catch (e) {
      erreur = String(e);
    }
  });

  async function agir(action) {
    erreur = info = "";
    enCours = true;
    try {
      await action();
    } catch (e) {
      erreur = String(e);
    } finally {
      enCours = false;
    }
  }

  const associer = () =>
    agir(async () => {
      const r = await associerFichiers();
      etat = r.etat;
      info = r.etat.par_defaut
        ? "C'est fait : un double-clic sur un fichier .pointo l'ouvre maintenant avec Pointo."
        : r.page_ouverte
          ? "Windows garde l'application choisie auparavant : dans la fenêtre « Applications par défaut » qui vient de s'ouvrir, cliquez sur .pointo puis choisissez « Pointo (version portable) »."
          : "Pointo est déclaré à Windows. Faites un clic droit sur un fichier .pointo › Ouvrir avec › Choisir une autre application, puis « Pointo » et « Toujours ».";
    });

  const retirer = () =>
    agir(async () => {
      etat = await dissocierFichiers();
      info = etat.version_installee
        ? "C'est retiré : les fichiers .pointo s'ouvrent de nouveau avec la version installée de Pointo."
        : "C'est retiré : Windows demandera avec quelle application ouvrir les fichiers .pointo.";
    });

  const ouvrirWindows = () => agir(ouvrirApplicationsParDefaut);
</script>

{#if etat?.disponible && (etat.portable || etat.enregistre)}
  <section class="carte">
    <h3>Fichiers .pointo</h3>
    <p class="aide">
      {#if etat.portable}
        Cette version de Pointo est portable (sans installation). Pour ouvrir vos fichiers de comptes d'un double-clic
        dans l'Explorateur, déclarez-la à Windows comme application des fichiers .pointo. Rien n'est installé et aucun
        droit d'administrateur n'est demandé&nbsp;; vous pouvez le retirer à tout moment.
      {:else}
        La version installée de Pointo ouvre déjà les fichiers .pointo. Une version portable avait été déclarée à Windows :
        vous pouvez la retirer ici.
      {/if}
    </p>

    <div class="ligne">
      {#if etat.par_defaut && etat.ce_pointo}
        <span class="succes">✓ Les fichiers .pointo s'ouvrent avec cette version de Pointo</span>
      {:else if etat.ce_pointo}
        <span class="attention">Pointo est déclaré, mais Windows ouvre encore les fichiers .pointo avec une autre application.</span>
      {:else if etat.enregistre}
        <span class="attention">Les fichiers .pointo sont associés à un autre pointo.exe :</span>
        <code class="valeur">{etat.enregistre}</code>
      {/if}
    </div>

    <div class="ligne">
      {#if etat.portable && !(etat.par_defaut && etat.ce_pointo)}
        <button class="primaire" onclick={associer} disabled={enCours}>
          {etat.enregistre && !etat.ce_pointo ? "Utiliser ce pointo.exe à la place" : "Ouvrir les fichiers .pointo avec cette application"}
        </button>
      {/if}
      {#if etat.ce_pointo && !etat.par_defaut}
        <button class="mini" onclick={ouvrirWindows} disabled={enCours}>Applications par défaut de Windows</button>
      {/if}
      {#if etat.enregistre}
        <button class="mini" onclick={retirer} disabled={enCours}>Retirer l'association</button>
      {/if}
    </div>

    {#if info}<p class="succes">{info}</p>{/if}
    {#if erreur}<p class="erreur">{erreur}</p>{/if}
    {#if etat.portable}
      <p class="aide">
        Si vous déplacez le dossier de Pointo (ou que la clé USB change de lettre), l'association suit au lancement suivant
        de Pointo depuis son nouvel emplacement.
      </p>
    {/if}
  </section>
{/if}

<style>
  h3 { margin-top: 0; }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.3rem 0 0.6rem; }
  .ligne { display: flex; flex-wrap: wrap; gap: 0.8rem; align-items: center; margin: 0.4rem 0; }
  .ligne:empty { display: none; }
  .valeur { background: var(--brume); padding: 0.2rem 0.5rem; border-radius: 6px; font-size: 0.82rem; word-break: break-all; max-width: 100%; }
  .attention { color: var(--crayon); }
  .succes { color: var(--succes); }
</style>

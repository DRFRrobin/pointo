<script>
  import { onMount } from "svelte";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import { annoncer } from "./lib/annonces.svelte.js";
  import {
    listeComptes, exporterOperations, exporterArchive, listeSauvegardes, restaurerSauvegarde,
    choisirEnregistrement, aujourdHui,
  } from "./lib/api.js";
  import { erreurProtege } from "./lib/chiffrement.js";
  import SaisieSecret from "./SaisieSecret.svelte";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {} } = $props();

  let comptes = $state([]);
  let compteId = $state(null);
  let format = $state("csv");
  let du = $state("");
  let au = $state("");
  let sauvegardes = $state([]);
  let aRestaurer = $state(null); // sauvegarde choisie, en attente de confirmation
  // Sauvegarde d'un ancien mot de passe : il est demandé (null tant que ce n'est pas le cas).
  let secretSauvegarde = $state(null);
  let erreur = $state("");

  const FORMATS = {
    csv: ["CSV (Excel)", "csv"],
    xlsx: ["Classeur Excel (XLSX)", "xlsx"],
    qif: ["QIF (Money, Quicken)", "qif"],
    ofx: ["OFX (relevé bancaire)", "ofx"],
  };

  async function charger() {
    try {
      sauvegardes = await listeSauvegardes();
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(async () => {
    comptes = await listeComptes().catch(() => []);
    compteId = comptes.find((c) => !c.ferme)?.id ?? comptes[0]?.id ?? null;
    charger();
  });
  $effect(() => {
    rafraichir;
    charger();
  });

  async function exporterCompte() {
    erreur = "";
    const compte = comptes.find((c) => c.id === compteId);
    const [libelle, ext] = FORMATS[format];
    try {
      const chemin = await choisirEnregistrement("Exporter les opérations", `${compte?.nom ?? "Compte"}.${ext}`, libelle, ext);
      if (!chemin) return;
      const n = await exporterOperations(compteId, format, chemin, du, au);
      annoncer(n > 1 ? `${n} opérations exportées dans ${chemin}` : `${n} opération exportée dans ${chemin}`);
    } catch (e) {
      erreur = String(e);
    }
  }

  async function exporterTout() {
    erreur = "";
    try {
      const chemin = await choisirEnregistrement("Export complet", `Pointo export ${aujourdHui()}.zip`, "Archive ZIP", "zip");
      if (!chemin) return;
      await exporterArchive(chemin);
      annoncer(`Export complet enregistré : ${chemin}`);
    } catch (e) {
      erreur = String(e);
    }
  }

  async function restaurer() {
    erreur = "";
    try {
      await restaurerSauvegarde(aRestaurer.chemin, secretSauvegarde);
      annoncer(`Sauvegarde du ${aRestaurer.date} restaurée. L'état précédent a lui-même été sauvegardé.`);
      aRestaurer = null;
      secretSauvegarde = null;
      await charger();
      onmodifie();
    } catch (e) {
      if ((erreurProtege(e) || /autre mot de passe/.test(String(e))) && !secretSauvegarde) {
        // Sauvegarde d'un ancien mot de passe : le champ s'ouvre sous la confirmation.
        secretSauvegarde = { mot_de_passe: "", fichier_cle: null };
      } else {
        erreur = String(e);
      }
    }
  }
</script>

<div class="entete-page"><h2>Exports et sauvegardes</h2></div>
{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

<section class="carte">
<h3>Exporter les opérations d'un compte</h3>
<p class="doux">Pour Excel, un autre logiciel de comptes ou votre comptable. Sans dates, tout le compte est exporté.</p>
<div class="champs-ligne">
  <label>Compte
    <select bind:value={compteId}>
      {#each comptes as c}<option value={c.id}>{c.nom}{c.ferme ? " (fermé)" : ""}</option>{/each}
    </select>
  </label>
  <label>Format
    <select bind:value={format}>
      {#each Object.entries(FORMATS) as [code, [libelle]]}<option value={code}>{libelle}</option>{/each}
    </select>
  </label>
  <label>Du <input type="date" min="1900-01-01" max="2100-12-31" bind:value={du} /></label>
  <label>Au <input type="date" min="1900-01-01" max="2100-12-31" bind:value={au} /></label>
  <button class="primaire" disabled={compteId == null} onclick={exporterCompte}>Exporter…</button>
</div>
</section>

<section class="carte">
<h3>Export complet</h3>
<p class="doux">
  Une archive ZIP avec toutes vos données : un fichier CSV par table, les mêmes données en JSON
  et les photos des pièces jointes. Elle se relit sans Pointo.
</p>
<button onclick={exporterTout}>Exporter tout le fichier…</button>
</section>

<section class="carte">
<h3>Sauvegardes</h3>
<p class="doux">
  Pointo sauvegarde le fichier à sa fermeture (s'il a été modifié), avant chaque import et avant
  une mise à jour du format, dans le dossier <code>Sauvegardes</code> à côté du fichier, et une
  copie de secours sur ce PC. Sont gardées : les 10 plus récentes, la dernière de chaque jour
  sur deux semaines et la dernière de chaque mois sur six mois.
</p>
{#if sauvegardes.length === 0}
  <p>Aucune sauvegarde pour l'instant : la première se fera à la fermeture du fichier.</p>
{:else}
  <table>
    <thead><tr><th>Date</th><th class="montant">Taille</th><th></th></tr></thead>
    <tbody>
      {#each sauvegardes as s (s.chemin)}
        <tr class:choisie={aRestaurer?.chemin === s.chemin}>
          <td title={s.chemin}>{s.date}{#if s.secours} <span class="secours" title="Copie de secours rangée sur ce PC">copie de ce PC</span>{/if}</td>
          <td class="montant">{s.taille_ko} Ko</td>
          <td class="montant">
            {#if !lectureSeule}
              <button class="mini" onclick={() => { aRestaurer = s; secretSauvegarde = null; erreur = ""; }}>Restaurer…</button>
            {/if}
          </td>
        </tr>
        {#if aRestaurer?.chemin === s.chemin}
          <tr class="choisie"><td colspan="3">{@render confirmation()}</td></tr>
        {/if}
      {/each}
    </tbody>
  </table>
{/if}
</section>

<!-- La question s'affiche sous la sauvegarde choisie, pas en bas de la page. -->
{#snippet confirmation()}
  <div class="confirmation" role="alertdialog" aria-label="Restaurer une sauvegarde" transition:slide={{ duration: duree(180) }}>
    <p>
      Remplacer le fichier actuel par la sauvegarde du <strong>{aRestaurer.date}</strong> ?
      L'état actuel sera d'abord sauvegardé, vous pourrez y revenir. Le fichier garde sa
      protection actuelle (mot de passe ou fichier-clé).
    </p>
    {#if secretSauvegarde}
      <p role="alert">Cette sauvegarde date d'avant un changement de mot de passe : saisissez celui qu'avait le fichier à cette date.</p>
      <SaisieSecret bind:secret={secretSauvegarde} avecCle={!!secretSauvegarde.fichier_cle} etiquette="Mot de passe de la sauvegarde" autofocus />
    {/if}
    <button class="primaire" onclick={restaurer}>Restaurer</button>
    <button class="mini" onclick={() => { aRestaurer = null; secretSauvegarde = null; }}>Annuler</button>
  </div>
{/snippet}

<style>
  h3 { margin-top: 0; }
  .doux { color: var(--texte-doux); }
  tr.choisie { background: color-mix(in srgb, var(--encre) 8%, transparent); }
  .confirmation { border-left: 3px solid var(--crayon); padding: 0.4rem 0.8rem; display: grid; gap: 0.5rem; justify-items: start; }
  .confirmation p { margin: 0; }
  .secours { font-size: 0.78rem; color: var(--texte-doux); border: 1px solid var(--bordure); border-radius: 999px; padding: 0 0.45rem; margin-left: 0.35rem; }
</style>

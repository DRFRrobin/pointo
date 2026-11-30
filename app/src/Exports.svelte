<script>
  import { onMount } from "svelte";
  import {
    listeComptes, exporterOperations, exporterArchive, listeSauvegardes, restaurerSauvegarde,
    choisirEnregistrement, aujourdHui,
  } from "./lib/api.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {} } = $props();

  let comptes = $state([]);
  let compteId = $state(null);
  let format = $state("csv");
  let du = $state("");
  let au = $state("");
  let sauvegardes = $state([]);
  let aRestaurer = $state(null); // sauvegarde choisie, en attente de confirmation
  let erreur = $state("");
  let info = $state("");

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
    info = "";
    const compte = comptes.find((c) => c.id === compteId);
    const [libelle, ext] = FORMATS[format];
    try {
      const chemin = await choisirEnregistrement("Exporter les opérations", `${compte?.nom ?? "Compte"}.${ext}`, libelle, ext);
      if (!chemin) return;
      const n = await exporterOperations(compteId, format, chemin, du, au);
      info = `${n} opération(s) exportée(s) dans ${chemin}`;
    } catch (e) {
      erreur = String(e);
    }
  }

  async function exporterTout() {
    erreur = "";
    info = "";
    try {
      const chemin = await choisirEnregistrement("Export complet", `Pointo export ${aujourdHui()}.zip`, "Archive ZIP", "zip");
      if (!chemin) return;
      await exporterArchive(chemin);
      info = `Export complet enregistré : ${chemin}`;
    } catch (e) {
      erreur = String(e);
    }
  }

  async function restaurer() {
    erreur = "";
    info = "";
    try {
      await restaurerSauvegarde(aRestaurer.chemin);
      info = `Sauvegarde du ${aRestaurer.date} restaurée. L'état précédent a lui-même été sauvegardé.`;
      aRestaurer = null;
      await charger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

{#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
{#if info}<p>{info}</p>{/if}

<h2>Exporter les opérations d'un compte</h2>
<div class="barre">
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
  <label>Du <input type="date" bind:value={du} /></label>
  <label>Au <input type="date" bind:value={au} /></label>
  <button class="primaire" disabled={compteId == null} onclick={exporterCompte}>Exporter…</button>
</div>

<h2>Export complet</h2>
<p>
  Une archive ZIP avec toutes vos données : un fichier CSV par table, les mêmes données en JSON
  et les photos des pièces jointes. Elle se relit sans Pointo.
</p>
<button onclick={exporterTout}>Exporter tout le fichier…</button>

<h2>Sauvegardes</h2>
<p>
  Pointo sauvegarde le fichier à sa fermeture (s'il a été modifié), avant chaque import et avant
  une mise à jour du format. Les 10 plus récentes sont gardées dans le dossier
  <code>Sauvegardes</code>, à côté du fichier.
</p>
{#if sauvegardes.length === 0}
  <p><em>Aucune sauvegarde pour l'instant.</em></p>
{:else}
  <table>
    <thead><tr><th>Date</th><th class="montant">Taille</th><th></th></tr></thead>
    <tbody>
      {#each sauvegardes as s (s.chemin)}
        <tr class:choisie={aRestaurer?.chemin === s.chemin}>
          <td title={s.chemin}>{s.date}</td>
          <td class="montant">{s.taille_ko} Ko</td>
          <td>
            {#if !lectureSeule}
              <button class="lien" onclick={() => (aRestaurer = s)}>Restaurer…</button>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}
{#if aRestaurer}
  <div class="confirmation" role="alertdialog">
    <p>
      Remplacer le fichier actuel par la sauvegarde du <strong>{aRestaurer.date}</strong> ?
      L'état actuel sera d'abord sauvegardé, vous pourrez y revenir.
    </p>
    <button class="primaire" onclick={restaurer}>Restaurer</button>
    <button class="lien" onclick={() => (aRestaurer = null)}>Annuler</button>
  </div>
{/if}

<style>
  tr.choisie { background: rgba(58, 115, 198, 0.12); }
  .confirmation { border-left: 3px solid #c62828; padding: 0.4rem 0.8rem; margin-top: 0.6rem; }
</style>

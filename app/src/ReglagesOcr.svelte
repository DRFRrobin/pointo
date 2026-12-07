<script>
  // Module de lecture locale des tickets (facultatif) : on le télécharge, puis on l'active.
  // Tout se passe sur ce PC : la photo ne quitte jamais l'ordinateur.
  import { onMount } from "svelte";
  import Visionneuse from "./Visionneuse.svelte";
  import Aide from "./Aide.svelte";
  import {
    etatModuleOcr, telechargerModuleOcr, annulerModuleOcr, activerModuleOcr, supprimerModuleOcr,
    ecouterModuleOcr, rechercherMajModuleOcr, lireTicket, choisirFichier, apercuTicket, imageTicket,
  } from "./lib/api.js";

  // { module: { etat, presents?, total? }, actif, taille, en_cours, version, redemarrage, maj: { version, taille } | null }
  let vue = $state(null);
  let recherche = $state(false);
  let progression = $state(null); // { recus, total }
  let message = $state(null); // { ok, texte }
  let occupe = $state(false);
  let confirmerSuppression = $state(false);
  let lecture = $state(null);
  let photo = $state(null); // { chemin, apercu }
  let pleinEcran = $state(false);
  let lectureEnCours = $state(false);

  const installe = $derived(vue?.module.etat === "installe");
  const telechargement = $derived(progression !== null || vue?.en_cours);
  const pourcent = $derived(progression?.total ? Math.floor((progression.recus * 100) / progression.total) : 0);

  const mo = (octets) => `${Math.max(1, Math.round(octets / 1_000_000))} Mo`;

  onMount(() => {
    etatModuleOcr().then((v) => (vue = v)).catch((e) => (message = { ok: false, texte: String(e) }));
    return ecouterModuleOcr((p) => (progression = p));
  });

  async function telecharger() {
    message = null;
    occupe = true;
    progression = { recus: vue?.module.presents ?? 0, total: vue?.taille ?? 0 };
    try {
      vue = await telechargerModuleOcr();
      message = { ok: true, texte: "Module téléchargé et vérifié. Activez-le pour lire vos tickets sur ce PC." };
    } catch (e) {
      message = { ok: false, texte: String(e) };
      vue = await etatModuleOcr().catch(() => vue);
    }
    progression = null;
    occupe = false;
  }

  // Bouton « Rechercher une mise à jour » ; la recherche automatique se fait au lancement.
  async function rechercher() {
    message = null;
    recherche = true;
    try {
      vue = await rechercherMajModuleOcr(true);
      if (!vue.maj) message = { ok: true, texte: `Le module est à jour (version ${vue.version}).` };
    } catch (e) {
      message = { ok: false, texte: String(e) };
    }
    recherche = false;
  }

  async function mettreAJour() {
    message = null;
    occupe = true;
    progression = { recus: 0, total: vue?.maj?.taille ?? 0 };
    try {
      vue = await telechargerModuleOcr();
      message = {
        ok: true,
        texte: `Module mis à jour (version ${vue.version}).` +
          (vue.redemarrage ? " Il servira au prochain lancement de Pointo." : ""),
      };
    } catch (e) {
      message = { ok: false, texte: `${e} La version actuelle reste en service.` };
      vue = await etatModuleOcr().catch(() => vue);
    }
    progression = null;
    occupe = false;
  }

  async function basculer(e) {
    const actif = e.currentTarget.checked;
    message = null;
    occupe = true;
    try {
      vue = await activerModuleOcr(actif);
      message = actif ? { ok: true, texte: "Lecture locale activée : vos prochains tickets seront lus sur ce PC." } : null;
    } catch (err) {
      e.currentTarget.checked = !actif;
      message = { ok: false, texte: String(err) };
    }
    occupe = false;
  }

  async function supprimer() {
    confirmerSuppression = false;
    message = null;
    lecture = null;
    photo = null;
    try {
      vue = await supprimerModuleOcr();
      message = { ok: true, texte: "Module supprimé de ce PC." };
    } catch (e) {
      message = { ok: false, texte: String(e) };
    }
  }

  // Essai sur une photo : rien n'est enregistré, le résultat est seulement affiché.
  async function essayer() {
    const chemin = await choisirFichier("Photo d'un ticket de caisse", ["jpg", "jpeg", "png"]);
    if (!chemin) return;
    lectureEnCours = true;
    message = null;
    lecture = null;
    photo = { chemin, apercu: null };
    apercuTicket(chemin).then((a) => photo?.chemin === chemin && (photo.apercu = a)).catch(() => {});
    try {
      lecture = await lireTicket(chemin);
    } catch (e) {
      message = { ok: false, texte: String(e) };
    }
    lectureEnCours = false;
  }
</script>

<section class="carte">
  <div class="titre">
    <h3>Module de lecture locale</h3>
    <Aide titre="À propos du module de lecture locale">
      Le montant, la date et le commerçant sont trouvés sur la photo, puis la catégorie d'après vos règles et vos corrections
      passées. La photo ne quitte jamais votre ordinateur. Vous validez toujours. Une fois activé, il remplace l'IA pour la lecture
      des tickets.
    </Aide>
  </div>

  {#if !vue}
    <p class="aide">Chargement…</p>
  {:else if !installe}
    {#if telechargement}
      <div class="progression">
        <progress max="100" value={pourcent} aria-label="Téléchargement du module">{pourcent} %</progress>
        <span aria-live="polite">{pourcent} %{#if progression} · {mo(progression.recus)} sur {mo(progression.total)}{/if}</span>
      </div>
      <div class="ligne">
        <button class="mini" onclick={annulerModuleOcr}>Interrompre</button>
      </div>
    {:else}
      <div class="ligne">
        <button class="primaire" onclick={telecharger} disabled={occupe}>
          {vue.module.etat === "partiel" ? "Reprendre le téléchargement" : "Télécharger"} ({mo(vue.taille)})
        </button>
        {#if vue.module.etat === "partiel"}
          <span class="aide-ligne">Déjà reçu : {mo(vue.module.presents)} sur {mo(vue.module.total)}.</span>
        {/if}
      </div>
      <p class="aide">
        Téléchargé depuis la page du projet Pointo sur GitHub et vérifié. Comptez 1 à 3 secondes par ticket sur un PC modeste.
      </p>
    {/if}
  {:else}
    <label class="interrupteur">
      <input type="checkbox" role="switch" checked={vue.actif} onchange={basculer} disabled={occupe} />
      <span class="piste" aria-hidden="true"><span class="bouton"></span></span>
      <span>
        <strong>Lire mes tickets avec le module local</strong>
        <small>{vue.actif ? "Activé : il remplace l'IA pour la lecture des tickets." : "Désactivé."}</small>
      </span>
    </label>
    {#if telechargement}
      <div class="progression">
        <progress max="100" value={pourcent} aria-label="Mise à jour du module">{pourcent} %</progress>
        <span aria-live="polite">{pourcent} %{#if progression} · {mo(progression.recus)} sur {mo(progression.total)}{/if}</span>
      </div>
      <div class="ligne">
        <button class="mini" onclick={annulerModuleOcr}>Interrompre</button>
      </div>
    {:else if vue.maj}
      <div class="ligne maj">
        <span><strong>Mise à jour disponible :</strong> version {vue.maj.version} ({mo(vue.maj.taille)}).</span>
        <button class="primaire" onclick={mettreAJour} disabled={occupe}>Mettre à jour</button>
      </div>
    {/if}
    <div class="ligne">
      <span class="aide-ligne">Version {vue.version} installée{vue.redemarrage ? " (en service au prochain lancement)" : ""}.</span>
      <button class="mini" onclick={rechercher} disabled={recherche || occupe || telechargement}>
        {recherche ? "Recherche…" : "Rechercher une mise à jour"}
      </button>
    </div>
    <div class="ligne">
      {#if vue.actif}
        <button onclick={essayer} disabled={lectureEnCours}>{lectureEnCours ? "Lecture du ticket…" : "Essayer sur une photo de ticket"}</button>
      {/if}
      {#if confirmerSuppression}
        <span class="aide-ligne">Supprimer le module ({mo(vue.taille)}) ?</span>
        <button class="mini danger" onclick={supprimer}>Oui, supprimer</button>
        <button class="mini" onclick={() => (confirmerSuppression = false)}>Non</button>
      {:else}
        <button class="mini danger" onclick={() => (confirmerSuppression = true)}>Supprimer le module</button>
      {/if}
    </div>
  {/if}

  {#snippet champsLus()}
    <dl>
      <dt>Commerçant</dt><dd>{lecture.commercant ?? "—"}</dd>
      <dt>Date</dt><dd>{lecture.date ?? "—"}</dd>
      <dt>Total</dt><dd><strong>{lecture.total}</strong></dd>
      {#if lecture.moyen_paiement}<dt>Paiement</dt><dd>{lecture.moyen_paiement}</dd>{/if}
    </dl>
  {/snippet}

  {#if lecture}
    <div class="lecture">
      <div class="lecture-tete">
        {#if photo?.apercu}
          <button class="vignette" onclick={() => (pleinEcran = true)} title="Voir la photo en grand">
            <img src={photo.apercu} alt="Ticket essayé (cliquer pour l'agrandir)" />
          </button>
        {/if}
        <div>
          {@render champsLus()}
          {#if photo}<button class="mini" onclick={() => (pleinEcran = true)}>⛶ Voir la photo en grand</button>{/if}
        </div>
      </div>
      {#each lecture.alertes as a}<p class="alerte">⚠ {a}</p>{/each}
      {#if lecture.texte?.length}
        <details>
          <summary>Texte lu ({lecture.texte.length} lignes)</summary>
          <pre>{lecture.texte.join("\n")}</pre>
        </details>
      {/if}
      <p class="aide">Lu en {(lecture.duree_ms / 1000).toFixed(1)} s, sur ce PC. Essai seulement : rien n'est enregistré.</p>
    </div>
    {#if pleinEcran && photo}
      <Visionneuse src={photo.apercu} charger={() => imageTicket(photo.chemin)} titre="Photo essayée" onfermer={() => (pleinEcran = false)}>
        <h3>Ce qui a été lu</h3>
        <div class="lecture-panneau">{@render champsLus()}</div>
        {#if lecture.texte?.length}
          <details open>
            <summary>Texte lu ({lecture.texte.length} lignes)</summary>
            <pre class="texte">{lecture.texte.join("\n")}</pre>
          </details>
        {/if}
      </Visionneuse>
    {/if}
  {/if}
  {#if message}
    <p class={message.ok ? "succes" : "negatif"} role="status">{message.texte}</p>
  {/if}
</section>

<style>
  .titre { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; margin-bottom: 0.6rem; }
  .titre h3 { margin: 0; }
  h3 { margin-top: 0; }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.3rem 0 0.8rem; }
  .aide-ligne { color: var(--texte-doux); font-size: 0.9rem; }
  .ligne { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; margin: 0.4rem 0; }
  .succes { color: var(--succes); }
  .maj { border: 1px solid var(--bordure); border-radius: 10px; padding: 0.5rem 0.75rem; }
  .progression { display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap; margin: 0.4rem 0; }
  .progression progress { flex: 1 1 14rem; height: 0.6rem; accent-color: var(--encre); }
  .progression span { font-variant-numeric: tabular-nums; color: var(--texte-doux); font-size: 0.9rem; }
  .interrupteur { display: flex; align-items: center; gap: 0.75rem; cursor: pointer; margin: 0.2rem 0 0.4rem; }
  .interrupteur input { position: absolute; opacity: 0; pointer-events: none; }
  .interrupteur small { display: block; color: var(--texte-doux); font-size: 0.88rem; }
  .piste {
    flex: none; position: relative; width: 2.6rem; height: 1.5rem; border-radius: 999px;
    background: var(--bordure); transition: background var(--vitesse);
  }
  .bouton {
    position: absolute; top: 0.2rem; left: 0.2rem; width: 1.1rem; height: 1.1rem; border-radius: 50%;
    background: var(--surface); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3); transition: transform var(--vitesse);
  }
  .interrupteur input:checked + .piste { background: var(--encre); }
  .interrupteur input:checked + .piste .bouton { transform: translateX(1.1rem); }
  .interrupteur input:focus-visible + .piste { outline: 2px solid var(--encre-texte); outline-offset: 2px; }
  .interrupteur input:disabled + .piste { opacity: 0.6; }
  .lecture { border: 1px solid var(--bordure); border-radius: 10px; padding: 0.6rem 0.8rem; margin: 0.6rem 0; }
  .lecture-tete { display: flex; gap: 0.8rem; align-items: flex-start; }
  .vignette { flex: none; padding: 0; border: 1px solid var(--bordure); border-radius: 6px; overflow: hidden; background: var(--brume); cursor: zoom-in; }
  .vignette img { display: block; width: 6rem; max-height: 9rem; object-fit: cover; object-position: top; }
  .lecture-panneau dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.2rem 0.8rem; margin: 0 0 0.5rem; }
  .lecture-panneau dt { color: var(--texte-doux); }
  .lecture-panneau dd { margin: 0; }
  .texte { white-space: pre-wrap; font-size: 0.85rem; background: var(--brume); padding: 0.5rem; border-radius: 6px; }
  .lecture dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.2rem 0.8rem; margin: 0 0 0.5rem; }
  .lecture dt { color: var(--texte-doux); }
  .lecture dd { margin: 0; }
  .lecture pre { white-space: pre-wrap; font-size: 0.85rem; max-height: 16rem; overflow: auto; background: var(--brume); padding: 0.5rem; border-radius: 6px; }
  .alerte { color: var(--avertissement); margin: 0.3rem 0; }
</style>

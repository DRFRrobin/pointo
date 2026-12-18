<script>
  import { calculerMontant } from "./lib/saisie.js";
  import { sansDoublon } from "./lib/garde.js";
  import ChoixCategorie from "./ChoixCategorie.svelte";
  import ChoixTiers from "./ChoixTiers.svelte";
  import MontantSens from "./MontantSens.svelte";
  import Visionneuse from "./Visionneuse.svelte";
  import VisionneusePdf from "./VisionneusePdf.svelte";
  import MiniaturePdf from "./MiniaturePdf.svelte";
  import { ouvrirMenu } from "./lib/menuContextuel.svelte.js";
  import { onMount } from "svelte";
  import {
    detailOperation, enregistrerOperation, supprimerOperation, aujourdHui, tiersDuCompte,
    listePieces, ajouterPiece, supprimerPiece, choisirFichier, imagePiece, listeComptes,
    contenuPiece, ouvrirPiece, enregistrerPieceSous, copiePiece, tournerPiece, lireTicket, annuler,
  } from "./lib/api.js";
  import { differences } from "./lib/reanalyse.js";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import Icone from "./Icone.svelte";
  import { versionWeb } from "./lib/web.js";

  let { id, compteId, categories, lectureSeule, onferme, onmodifie, onvirement } = $props();

  let op = $state(null);
  let erreur = $state("");
  let pieces = $state([]);
  let pieceVue = $state(null); // photo ou PDF joint affiché en grand
  const estPdf = (p) => p?.type_mime === "application/pdf";
  let confirmeRapproche = $state(false);
  let caseRapproche = $state();
  const MESSAGE_RAPPROCHE = "Cochez « Je confirme » ci-dessus pour modifier cette opération rapprochée.";
  /** Opération rapprochée non confirmée : on le dit et on place le curseur sur la case. */
  function bloqueParRapprochement() {
    if (!rapprochee || confirmeRapproche) return false;
    erreur = MESSAGE_RAPPROCHE;
    caseRapproche?.focus();
    return true;
  }
  let tiersCompte = $state([]);
  let devise = $state(false);
  let comptes = $state([]);
  let dialogue;
  // Fermer avec des changements non enregistrés (croix, Échap, « Fermer ») : on demande d'abord.
  let depart = "";
  let quitter = $state(false);
  const changee = () => !lectureSeule && !!op && depart !== JSON.stringify(op);
  function fermer() {
    if (changee() && !quitter) quitter = true;
    else dialogue.close();
  }
  function echap(e) {
    if (!changee() || quitter) return;
    e.preventDefault();
    quitter = true;
  }
  // Comptes vers lesquels une ligne de ventilation peut virer sa part : même devise, ouverts.
  const autresComptes = $derived.by(() => {
    const ici = comptes.find((c) => c.id === (op?.compte_id ?? compteId));
    return comptes.filter((c) => c.id !== ici?.id && !c.ferme && c.devise === ici?.devise);
  });

  const MOYENS = [
    ["carte", "Carte"], ["prelevement", "Prélèvement"], ["virement", "Virement"],
    ["cheque", "Chèque"], ["especes", "Espèces"], ["tip", "TIP"],
  ];

  onMount(async () => {
    try {
      op = id
        ? await detailOperation(id)
        : {
            id: 0, compte_id: compteId, date: aujourdHui(), tiers: "", montant: "", moyen_paiement: null,
            numero: "", memo: "", categorie_id: null, ventilation: [], etat: "non_pointe",
            virement_id: null, origine_devise: "", origine_montant: "", origine_taux: "",
          };
      devise = !!op.origine_devise;
      depart = JSON.stringify(op);
      comptes = await listeComptes().catch(() => []);
      tiersCompte = await tiersDuCompte(op.compte_id).catch(() => []);
      if (id) pieces = await listePieces(id);
    } catch (e) {
      erreur = String(e);
    }
    dialogue?.showModal();
  });

  // Même lecture que le formulaire du registre (« 1 234,56 € », « −12 », calculs) ; une ligne
  // vide ou illisible compte pour 0 dans le reste à répartir.
  const parseCentimes = (t) => calculerMontant(t) ?? 0;
  const reste = $derived(
    op && op.ventilation.length ? parseCentimes(op.montant) - op.ventilation.reduce((s, l) => s + parseCentimes(l.montant), 0) : 0,
  );
  // Sens proposé pour une nouvelle ligne de ventilation : celui du montant total.
  const sensPrincipal = $derived(String(op?.montant ?? "").trim().startsWith("-") || !op?.montant ? "debit" : "credit");
  const formater = (c) => (c / 100).toFixed(2).replace(".", ",");

  function ventiler() {
    op.ventilation = [{ categorie_id: op.categorie_id ?? categories[0]?.id, montant: op.montant, memo: "" }];
    op.categorie_id = null;
  }
  function ajouterLigne() {
    // Pas de catégorie d'office : une ligne oubliée serait rangée dans la première de la liste.
    op.ventilation.push({ categorie_id: null, montant: reste ? formater(reste) : "", memo: "" });
  }

  // Nouvelle opération : un tiers connu remplit la catégorie et le moyen de paiement vides.
  function choisirTiers(t) {
    if (op.id) return;
    if (op.categorie_id === null && !op.ventilation.length && t.categorie_id) op.categorie_id = t.categorie_id;
    if (!op.moyen_paiement && t.moyen_paiement) op.moyen_paiement = t.moyen_paiement;
  }

  const enregistrer = sansDoublon(enregistrerSansGarde);

  async function enregistrerSansGarde() {
    erreur = "";
    if (bloqueParRapprochement()) return;
    try {
      await enregistrerOperation(op, confirmeRapproche);
      onmodifie(op.id ? "Opération modifiée." : "Opération enregistrée.");
    } catch (e) {
      erreur = String(e);
    }
  }

  const supprimer = sansDoublon(supprimerSansGarde);

  async function supprimerSansGarde() {
    erreur = "";
    if (bloqueParRapprochement()) return;
    try {
      await supprimerOperation(op.id, confirmeRapproche);
      onmodifie(`Opération « ${op.tiers || op.memo || op.montant} » supprimée.`);
    } catch (e) {
      erreur = String(e);
    }
  }

  const joindre = sansDoublon(joindreSansGarde);

  async function joindreSansGarde() {
    const chemin = await choisirFichier("Photo ou PDF", ["jpg", "jpeg", "png", "pdf"]);
    if (!chemin) return;
    try {
      await ajouterPiece(op.id, chemin);
      pieces = await listePieces(op.id);
    } catch (e) {
      erreur = String(e);
    }
  }
  // Une pièce retirée par erreur se remet tout de suite, sans quitter la fiche.
  let retiree = $state("");
  async function retirer(pid) {
    const nom = pieces.find((p) => p.id === pid)?.nom ?? "";
    try {
      await supprimerPiece(pid);
      pieces = await listePieces(op.id);
      retiree = nom;
    } catch (e) {
      erreur = String(e);
    }
  }
  async function remettre() {
    retiree = "";
    try {
      await annuler();
      pieces = await listePieces(op.id);
    } catch (e) {
      erreur = String(e);
    }
  }
  // Tourner une photo jointe (prise de travers) : enregistrée dans ce sens, miniature comprise.
  async function tourner(pid, quarts = 1) {
    try {
      await tournerPiece(pid, quarts);
      pieces = await listePieces(op.id);
    } catch (e) {
      erreur = String(e);
    }
  }

  // « Réanalyser » : l'IA relit la pièce comme un ticket ; ce qui diffère de l'opération est
  // proposé champ par champ, à appliquer au formulaire (rien n'est enregistré sans « Enregistrer »).
  let reanalyse = $state(null); // { pid, nom, propositions, choisies: Set, message }
  async function reanalyser(p) {
    erreur = "";
    reanalyse = null;
    try {
      const lecture = await lireTicket(await copiePiece(p.id));
      const propositions = differences(op, lecture);
      reanalyse = {
        pid: p.id, nom: p.nom, propositions,
        choisies: new Set(propositions.map((x) => x.champ)),
        message: propositions.length ? "" : "L'IA a relu la pièce : elle correspond déjà à l'opération.",
        alertes: lecture.alertes ?? [],
      };
    } catch (e) {
      if (!/annul/i.test(String(e))) erreur = `Réanalyse impossible : ${e}`;
    }
  }
  function appliquerReanalyse() {
    for (const x of reanalyse.propositions) if (reanalyse.choisies.has(x.champ)) op[x.champ] = x.valeur;
    reanalyse = null;
  }
  function basculer(champ) {
    const c = new Set(reanalyse.choisies);
    c.has(champ) ? c.delete(champ) : c.add(champ);
    reanalyse.choisies = c;
  }

  async function actionPiece(action) {
    try {
      await action();
    } catch (e) {
      erreur = String(e);
    }
  }

  const rapprochee = $derived(op?.etat === "rapproche");

  // Clic droit sur une pièce jointe (photo ou PDF) : l'afficher, l'ouvrir, l'enregistrer, la retirer.
  function menuPiece(e, p) {
    ouvrirMenu(e, [
      (p.miniature || estPdf(p)) && { libelle: estPdf(p) ? "Afficher le PDF" : "Voir en grand", icone: "oeil", action: () => (pieceVue = p) },
      !lectureSeule && !versionWeb && { libelle: "Réanalyser avec l'IA", icone: "etincelle", action: () => reanalyser(p) },
      !lectureSeule && p.miniature && { libelle: "Tourner à droite", icone: "regenerer", action: () => tourner(p.id, 1) },
      !versionWeb && { libelle: "Ouvrir avec l'application par défaut", action: () => actionPiece(() => ouvrirPiece(p.id)) },
      { libelle: "Enregistrer sous…", icone: "import", action: () => actionPiece(() => enregistrerPieceSous(p)) },
      "-",
      !lectureSeule && { libelle: "Retirer la pièce jointe", icone: "corbeille", danger: true, action: () => retirer(p.id) },
    ], p.nom);
  }
</script>

<dialog bind:this={dialogue} class="fiche" onclose={onferme} oncancel={echap} onkeydown={(e) => { if (e.key === "Enter" && e.ctrlKey && op && !lectureSeule) { e.preventDefault(); enregistrer(); } }}>
  {#if op}
    <div class="tete-dialogue">
      <h2>{op.id ? "Modifier l'opération" : "Opération ventilée"}</h2>
      <button onclick={fermer} aria-label="Fermer" title="Fermer (Échap)"><Icone nom="fermer" /></button>
    </div>
    {#if op.placement}
      <p>Cette opération est un mouvement de titres : son montant et sa date se modifient dans l'écran Placements.</p>
    {/if}
    {#if op.ventilation_source}
      <p>Cette opération vient de la ventilation d'une opération du compte « {op.ventilation_source} » : son montant et sa date se modifient là-bas.</p>
    {/if}
    {#if op.virement_id}
      <p>
        Cette opération fait partie d'un virement : la date et le montant se modifient avec le virement.
        <button class="mini" onclick={() => onvirement(op.virement_id)}>Modifier le virement</button>
      </p>
    {/if}
    {#if rapprochee}
      <label class="confirme-rapproche" class:cochee={confirmeRapproche}>
        <input type="checkbox" bind:this={caseRapproche} bind:checked={confirmeRapproche} />
        <span><strong>Opération rapprochée.</strong> Je confirme vouloir la modifier (le rapprochement ne tombera plus juste).</span>
      </label>
    {/if}
    <div class="grille">
      <label>Date <input type="date" min="1900-01-01" max="2100-12-31" bind:value={op.date} disabled={!!op.virement_id} /></label>
      <label>Tiers
        <ChoixTiers tiers={tiersCompte} bind:value={op.tiers} onchoix={choisirTiers} />
      </label>
      <div class="champ">Montant <MontantSens bind:value={op.montant} disabled={!!op.virement_id} /></div>
      <label>Moyen de paiement
        <select bind:value={op.moyen_paiement}>
          <option value={null}>—</option>
          {#each MOYENS as [code, nom]}<option value={code}>{nom}</option>{/each}
        </select>
      </label>
      {#if op.numero}<div class="champ">N° de chèque <span class="lecture" title="Numéro repris de l'import ou d'une saisie antérieure">{op.numero}</span></div>{/if}
      <label>Mémo <input bind:value={op.memo} /></label>
      {#if !op.ventilation.length}
        <label>Catégorie
          <ChoixCategorie {categories} bind:value={op.categorie_id} />
        </label>
      {/if}
    </div>

    <label class="ligne"><input type="checkbox" bind:checked={devise} /> Montant dans une autre devise</label>
    {#if devise}
      <div class="grille" transition:slide={{ duration: duree(160) }}>
        <label>Devise <input bind:value={op.origine_devise} size="4" placeholder="USD" /></label>
        <div class="champ">Montant d'origine <MontantSens bind:value={op.origine_montant} label="Montant d'origine" placeholder="100,00" /></div>
        <label>Taux (vide = dernier taux saisi) <input bind:value={op.origine_taux} placeholder="0,92" /></label>
      </div>
      <small>Laissez le montant en euros vide pour qu'il soit calculé (arrondi au centime pair le plus proche en cas d'égalité).</small>
    {/if}

    <h3>Ventilation</h3>
    {#if op.ventilation.length}
      {#each op.ventilation as l, i}
        <div class="barre ligne-vent">
          <ChoixCategorie {categories} comptes={autresComptes} bind:value={l.categorie_id} bind:compte={l.compte_virement} />
          <MontantSens bind:value={l.montant} size="9" label="Montant de la ligne" defaut={sensPrincipal} />
          <input bind:value={l.memo} placeholder="Article / mémo" />
          <button class="mini danger" onclick={() => op.ventilation.splice(i, 1)}>Retirer</button>
        </div>
      {/each}
      <div class="barre">
        <button onclick={ajouterLigne}><Icone nom="plus" taille="1em" /> Ajouter une ligne</button>
        <strong class:complet={reste === 0} class:manque={reste !== 0} role="status">{reste === 0 ? "Ventilation complète." : `Reste non affecté : ${formater(reste)}`}</strong>
      </div>
    {:else}
      <button onclick={ventiler} disabled={!op.montant}>Ventiler sur plusieurs catégories</button>
    {/if}

    {#if op.id}
      <h3>Pièces jointes</h3>
      {#if retiree}
        <p class="retiree" role="status" transition:slide={{ duration: duree(160) }}>« <span translate="no">{retiree}</span> » retirée. <button class="lien" onclick={remettre}>La remettre</button></p>
      {/if}
      <div class="barre">
        {#each pieces as p}
          <figure oncontextmenu={(e) => menuPiece(e, p)}>
            {#if p.miniature}
              <button class="vignette" onclick={() => (pieceVue = p)} title="Voir la photo en grand">
                <img src={p.miniature} alt="{p.nom} (cliquer pour l'agrandir)" />
              </button>
            {:else if estPdf(p)}
              <button class="vignette" onclick={() => (pieceVue = p)} title="Afficher le PDF dans Pointo">
                <MiniaturePdf nom={p.nom} charger={() => contenuPiece(p.id)} />
              </button>
              <button class="mini" onclick={() => (pieceVue = p)}>Afficher le PDF</button>
            {:else}<Icone nom="document" taille="2rem" />{/if}
            <figcaption>{p.nom} ({Math.round(p.taille / 1000)} Ko)
              {#if !lectureSeule}
                <span class="actions-piece">
                  {#if !versionWeb}<button class="mini" onclick={() => reanalyser(p)} title="Faire relire cette pièce par l'IA et comparer avec l'opération"><Icone nom="etincelle" taille="0.95em" /> Réanalyser</button>{/if}
                  {#if p.miniature}<button class="mini" onclick={() => tourner(p.id, 1)} title="Tourner la photo à droite (enregistrée dans ce sens)" aria-label="Tourner la photo à droite"><Icone nom="regenerer" taille="0.95em" /></button>{/if}
                  <button class="mini danger" onclick={() => retirer(p.id)}>Retirer</button>
                </span>
              {/if}
            </figcaption>
          </figure>
        {/each}
        {#if !lectureSeule}<button class="joindre" onclick={joindre}><Icone nom="trombone" taille="1.2em" /> Joindre une photo ou un PDF…</button>{/if}
      </div>
      {#if reanalyse}
        <div class="reanalyse" role="status">
          <strong><Icone nom="etincelle" taille="1em" /> Relu par l'IA : {reanalyse.nom}</strong>
          {#if reanalyse.message}
            <p>{reanalyse.message}</p>
          {:else}
            <ul>
              {#each reanalyse.propositions as x (x.champ)}
                <li>
                  <label class="ligne proposition">
                    <input type="checkbox" checked={reanalyse.choisies.has(x.champ)} onchange={() => basculer(x.champ)} />
                    <span class="nom-champ">{x.libelle}</span>
                    <span class="avant">{x.avant}</span> → <span class="apres">{x.apres}</span>
                  </label>
                </li>
              {/each}
            </ul>
          {/if}
          {#each reanalyse.alertes as a}<p class="alerte">{a}</p>{/each}
          <div class="barre">
            {#if !reanalyse.message}<button class="primaire" disabled={!reanalyse.choisies.size} onclick={appliquerReanalyse}>Appliquer à l'opération</button>{/if}
            <button onclick={() => (reanalyse = null)}>{reanalyse.message ? "OK" : "Ignorer"}</button>
          </div>
        </div>
      {/if}
    {/if}

    {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
    <div class="pied-dialogue">
      {#if quitter}
        <strong role="alert">Fermer sans enregistrer vos changements ?</strong>
        <button class="fin danger" onclick={() => dialogue.close()}>Ne pas enregistrer</button>
        <button onclick={() => (quitter = false)}>Continuer</button>
        <button class="primaire" onclick={enregistrer}>Enregistrer</button>
      {:else}
      {#if op.id && !lectureSeule}<button class="danger" onclick={supprimer}><Icone nom="corbeille" taille="1em" /> Supprimer</button>{/if}
      {#if rapprochee && !confirmeRapproche && !lectureSeule && erreur !== MESSAGE_RAPPROCHE}<span class="bloque-rapproche">🔒 Cochez « Je confirme » pour enregistrer.</span>{/if}
      <button class="fin" onclick={fermer}>Fermer</button>
      {#if !lectureSeule}<button class="primaire" onclick={enregistrer} title={rapprochee && !confirmeRapproche ? MESSAGE_RAPPROCHE : "Enregistrer (Ctrl+Entrée)"}>Enregistrer</button>{/if}
      {/if}
    </div>
  {:else if erreur}
    <p class="erreur">{erreur}</p>
    <button onclick={() => dialogue?.close()}>Fermer</button>
  {/if}
</dialog>

{#if pieceVue && estPdf(pieceVue)}
  {@const p = pieceVue}
  <VisionneusePdf
    charger={() => contenuPiece(p.id)}
    titre={p.nom}
    onfermer={() => (pieceVue = null)}
    onouvrir={versionWeb ? null : () => actionPiece(() => ouvrirPiece(p.id))}
    onenregistrer={() => actionPiece(() => enregistrerPieceSous(p))}
    onretirer={lectureSeule ? null : () => { pieceVue = null; retirer(p.id); }}
  />
{:else if pieceVue}
  {@const p = pieceVue}
  <Visionneuse src={p.miniature} charger={() => imagePiece(p.id)} titre={p.nom} onfermer={() => { pieceVue = null; listePieces(op.id).then((l) => (pieces = l)).catch(() => {}); }}
    onsens={lectureSeule ? null : (quarts) => tournerPiece(p.id, quarts)} />
{/if}

<style>
  .fiche h3 { margin-top: 1.1rem; }
  .fiche button:has(:global(svg)) { display: inline-flex; align-items: center; gap: 0.35rem; }
  .complet { color: var(--succes); }
  .manque { color: var(--crayon); }
  .retiree { margin: 0 0 0.5rem; color: var(--texte-doux); }
  .joindre { border-style: dashed; padding: 0.8rem 1rem; }
  .grille { display: grid; grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr)); gap: 0.6rem; margin-bottom: 0.5rem; }
  label, .champ { display: flex; flex-direction: column; font-size: 0.85rem; gap: 0.15rem; }
  .lecture { font-size: 0.95rem; color: var(--texte); padding: 0.35rem 0; font-variant-numeric: tabular-nums; }
  label.ligne { flex-direction: row; align-items: center; gap: 0.4rem; }
  .actions-piece { display: inline-flex; flex-wrap: wrap; gap: 0.25rem; margin-top: 0.2rem; }
  .actions-piece .mini { display: inline-flex; align-items: center; gap: 0.25rem; }
  .reanalyse {
    margin-top: 0.6rem; padding: 0.7rem 0.85rem; border: 1px solid color-mix(in srgb, var(--encre) 35%, var(--bordure));
    border-radius: 10px; background: color-mix(in srgb, var(--encre) 6%, var(--surface));
  }
  .reanalyse strong { display: inline-flex; align-items: center; gap: 0.35rem; }
  .reanalyse ul { list-style: none; margin: 0.5rem 0; padding: 0; display: grid; gap: 0.3rem; }
  label.proposition { flex-wrap: wrap; font-size: 0.9rem; }
  .reanalyse .nom-champ { min-width: 8.5rem; color: var(--texte-doux); }
  .reanalyse .avant { text-decoration: line-through; color: var(--texte-doux); }
  .reanalyse .apres { font-weight: 600; }
  .reanalyse p { margin: 0.4rem 0; }
  .reanalyse .alerte { color: var(--alerte, #b45309); font-size: 0.9em; }
  figure { margin: 0; max-width: 9rem; font-size: 0.75rem; display: flex; flex-direction: column; gap: 0.25rem; align-items: flex-start; }
  figure img { max-width: 100%; border-radius: 4px; display: block; }
  .vignette { padding: 0; border: none; background: none; cursor: zoom-in; }
  .vignette:focus-visible { outline: 2px solid var(--encre-texte); outline-offset: 2px; }
</style>

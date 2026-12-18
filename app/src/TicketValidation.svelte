<script>
  import Icone from "./Icone.svelte";
  import { calculerMontant } from "./lib/saisie.js";
  import ChoixCategorie from "./ChoixCategorie.svelte";
  import ChoixTiers from "./ChoixTiers.svelte";
  import MontantSens from "./MontantSens.svelte";
  import Visionneuse from "./Visionneuse.svelte";
  import VisionneusePdf from "./VisionneusePdf.svelte";
  import { estPdf, premierePage, messagePdf } from "./lib/pdf.js";
  // Écran de validation d'un ticket photographié (2.3, F-60, F-63) : la photo à gauche, ce que
  // l'IA a lu à droite, corrigeable. On crée une opération ou on rattache la photo à une
  // opération existante (par exemple déjà importée du relevé). Sans IA, ou si la lecture
  // échoue, le formulaire s'ouvre vide avec la photo.
  import { onMount, onDestroy } from "svelte";
  import {
    apercuTicket, imageTicket, lireTicket, contenuPdf, arreterLectureTicket, reglagesIa, candidatsTicket, validerTicket, suggestionsTiers, tiersDuCompte, aujourdHui,
  } from "./lib/api.js";
  import { normaliser } from "./lib/guide.js";

  // En lot (F-62) : `position` (« 3 sur 12 »), `lectureEnCours` (lecture déjà lancée par le lot)
  // et `onpasser` (ticket suivant sans rien enregistrer).
  let { chemin, compteId, categories, onferme, onmodifie, position = null, lectureEnCours = null, onpasser = null, onecarter = null } = $props();

  let dialogue;
  // Ticket ou facture en PDF : affiché et lu à partir de sa première page, joint tel quel.
  const pdf = $derived(estPdf(chemin));
  let apercu = $state(null);
  let pleinEcran = $state(false);
  let lecture = $state(null);
  let lectureLocale = $state(false);
  let etatLecture = $state("attente"); // attente | en_cours | lu | sans_ia | echec | annulee

  // Échap ou « Annuler » pendant la lecture : la demande (module local ou IA) est arrêtée, rien
  // n'est rempli ni enregistré ; le formulaire reste vide pour une saisie à la main.
  function annulerLecture() {
    if (etatLecture !== "en_cours") return;
    etatLecture = "annulee";
    arreterLectureTicket(chemin).catch(() => {});
  }
  // Échap ferme d'abord la lecture, pas la fenêtre.
  function echap(e) {
    if (etatLecture === "en_cours") {
      e.preventDefault();
      annulerLecture();
    }
  }
  onDestroy(() => {
    if (etatLecture === "en_cours") arreterLectureTicket(chemin).catch(() => {});
  });
  let messageLecture = $state("");
  let erreur = $state("");
  let occupe = $state(false);
  let op = $state({
    id: 0, compte_id: compteId, date: aujourdHui(), tiers: "", montant: "", moyen_paiement: null,
    numero: "", memo: "", categorie_id: null, ventilation: [],
  });
  let candidats = $state([]);
  let rattacher = $state(null); // null = nouvelle opération
  // Chèque lu : « emis » (vous l'avez écrit : dépense, tiers = bénéficiaire) ou « recu » (à
  // remettre à la banque : entrée d'argent, tiers = émetteur imprimé sur le chèque).
  let sensCheque = $state("emis");
  const cheque = $derived(!!lecture?.cheque);
  let proposition = null; // ce que l'IA a proposé, pour savoir si l'utilisateur l'a corrigé

  const MOYENS = [
    ["carte", "Carte"], ["prelevement", "Prélèvement"], ["virement", "Virement"],
    ["cheque", "Chèque"], ["especes", "Espèces"], ["tip", "TIP"],
  ];

  const enTexte = (centimes) => (centimes / 100).toFixed(2).replace(".", ",");
  // null pour un champ vide ou illisible (Number("") valait 0 : un total à 0 € partait en exemple).
  const enCentimes = (t) => calculerMontant(t);

  function moyen(texte) {
    const t = normaliser(texte ?? "");
    if (/carte|\bcb\b|visa|mastercard|sans contact/.test(t)) return "carte";
    if (/espece|cash/.test(t)) return "especes";
    if (/cheque/.test(t)) return "cheque";
    return null;
  }

  /** Catégorie de Pointo la plus proche des catégories proposées pour les articles (la plus dépensée d'abord). */
  function categorieDesArticles(articles) {
    const totaux = new Map();
    for (const a of articles) if (a.categorie) totaux.set(a.categorie, (totaux.get(a.categorie) ?? 0) + a.centimes);
    const parMontant = [...totaux.entries()].sort((a, b) => b[1] - a[1]);
    for (const [nom] of parMontant) {
      const n = normaliser(nom);
      const trouvee =
        categories.find((c) => normaliser(c.libelle.split(":").pop().trim()) === n) ??
        categories.find((c) => normaliser(c.libelle).includes(n));
      if (trouvee) return trouvee.id;
    }
    return null;
  }

  async function proposerCategorie() {
    // Lecture locale : catégorie déjà trouvée par vos règles ou vos corrections passées.
    if (lecture?.categorie_id) return (op.categorie_id = lecture.categorie_id);
    if (op.tiers) {
      const s = await suggestionsTiers(op.tiers, compteId).catch(() => []);
      const exacte = s.find((x) => x.nom.toLowerCase() === op.tiers.toLowerCase());
      if (exacte?.categorie_id) return (op.categorie_id = exacte.categorie_id);
    }
    if (lecture) op.categorie_id = categorieDesArticles(lecture.articles);
  }

  async function chercherCandidats() {
    const c = enCentimes(op.montant);
    if (c === null || !c || !op.date) return (candidats = []);
    try {
      candidats = await candidatsTicket(compteId, c, op.date);
    } catch {
      candidats = [];
    }
    if (rattacher !== null && !candidats.some((x) => x.id === rattacher)) rattacher = null;
  }

  let tiersCompte = $state([]);
  onMount(async () => {
    tiersDuCompte(compteId).then((t) => (tiersCompte = t)).catch(() => {});
    dialogue?.showModal();
    if (pdf) {
      contenuPdf(chemin)
        .then((octets) => premierePage(octets, 900))
        .then((a) => (apercu = a))
        .catch((e) => (erreur = e?.name ? messagePdf(e) : String(e)));
    } else {
      apercuTicket(chemin).then((a) => (apercu = a)).catch((e) => (erreur = String(e)));
    }
    let actif = false;
    try {
      const v = await reglagesIa();
      // IA réglée, ou module de lecture locale activé.
      actif = v.reglages.fournisseur !== "desactivee" || v.ocr_actif;
      lectureLocale = v.ocr_actif;
    } catch {
      actif = false;
    }
    if (!actif) {
      etatLecture = "sans_ia";
    } else {
      etatLecture = "en_cours";
      try {
        const lue = await (lectureEnCours ?? lireTicket(chemin));
        if (etatLecture !== "en_cours") return; // annulée entre-temps : résultat ignoré
        lecture = lue;
        etatLecture = "lu";
        if (lecture.date) op.date = lecture.date;
        op.tiers = lecture.commercant ?? "";
        op.montant = lecture.total_centimes ? `-${enTexte(lecture.total_centimes)}` : "";
        op.moyen_paiement = moyen(lecture.moyen_paiement);
        if (lecture.cheque) {
          op.moyen_paiement = "cheque";
          op.numero = lecture.numero_cheque ?? "";
        }
        await proposerCategorie();
        proposition = { tiers: op.tiers, date: op.date, montant: op.montant, categorie_id: op.categorie_id };
      } catch (e) {
        if (etatLecture !== "en_cours") return;
        // Arrêtée depuis la fenêtre de chargement (Échap, « Annuler »).
        if (String(e).startsWith("Lecture annulée")) {
          etatLecture = "annulee";
          return;
        }
        etatLecture = "echec";
        messageLecture = String(e);
      }
    }
    await chercherCandidats();
    // Une opération de même montant, proche et sans pièce jointe : c'est très probablement elle.
    const evidente = candidats.find((x) => x.montant_egal && Math.abs(x.ecart_jours) <= 3 && !x.a_une_piece);
    if (evidente) rattacher = evidente.id;
  });

  const confiance = (champ) => lecture?.confiance.find(([c]) => c === champ)?.[1];
  const douteux = (champ) => {
    const c = confiance(champ);
    return c !== undefined && c < 70;
  };

  /** Lecture corrigée par l'utilisateur, gardée comme exemple pour les prochaines (F-61). */
  function exempleCorrige() {
    if (!lecture || !proposition) return null;
    const corrige = ["tiers", "date", "montant", "categorie_id"].some(
      (k) => String(op[k] ?? "").trim() !== String(proposition[k] ?? "").trim(),
    );
    if (!corrige) return null;
    const choisie = categories.find((c) => c.id === op.categorie_id);
    const nomChoisi = op.categorie_id !== proposition.categorie_id && choisie
      ? choisie.libelle.split(":").pop().trim()
      : null;
    return {
      commercant: op.tiers.trim() || null,
      date: op.date || null,
      total_centimes: Math.abs(enCentimes(op.montant) ?? lecture.total_centimes),
      devise: lecture.devise,
      articles: lecture.articles.map((a) => ({
        libelle: a.libelle, quantite: a.quantite, centimes: a.centimes, categorie: nomChoisi ?? a.categorie,
      })),
    };
  }

  async function valider() {
    erreur = "";
    occupe = true;
    try {
      await validerTicket(chemin, op, rattacher, exempleCorrige());
      onmodifie(rattacher === null ? `Opération enregistrée (${[op.tiers, op.montant].filter(Boolean).join(", ")}).` : "Justificatif joint à l'opération.");
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  }

  /** Chèque émis ou reçu : le sens du montant et le tiers proposé suivent. */
  function changerSensCheque(sens) {
    if (sens === sensCheque || !lecture) return;
    const ancienTiers = sensCheque === "emis" ? lecture.commercant : lecture.emetteur_cheque;
    sensCheque = sens;
    if (lecture.total_centimes) op.montant = `${sens === "emis" ? "-" : ""}${enTexte(lecture.total_centimes)}`;
    // Le tiers n'est remplacé que s'il n'a pas été corrigé à la main.
    if ((op.tiers ?? "") === (ancienTiers ?? "")) {
      op.tiers = (sens === "emis" ? lecture.commercant : lecture.emetteur_cheque) ?? "";
    }
    chercherCandidats();
  }

  const jours = (n) => (n === 0 ? "même jour" : `${n > 0 ? "+" : ""}${n} j`);
</script>

<dialog bind:this={dialogue} onclose={onferme} oncancel={echap} class="ticket">
  <h2>{cheque ? "Chèque" : "Ticket de caisse"}{#if position}<small class="position"> · {position}</small>{/if}</h2>
  <div class="colonnes">
    <figure class="photo">
      {#if apercu}
        <button class="agrandir-photo" onclick={() => (pleinEcran = true)} title={pdf ? "Afficher le PDF en grand (toutes les pages)" : "Voir la photo en grand"}>
          <img src={apercu} alt="{pdf ? 'Première page du PDF' : 'Ticket de caisse'} (cliquer pour l'agrandir)" />
        </button>
        <button class="mini plein-ecran" onclick={() => (pleinEcran = true)}><Icone nom="oeil" taille="1em" /> Plein écran</button>
        {#if pdf}<span class="badge-pdf">PDF</span>{/if}
      {:else}<div class="attente">{pdf ? "Affichage du PDF…" : "Chargement de la photo…"}</div>{/if}
    </figure>

    <div class="saisie">
      {#if etatLecture === "en_cours"}
        <p class="statut"><span class="roue" aria-hidden="true"></span> Lecture du ticket {lectureLocale ? "sur ce PC" : "par l'IA"}…
          <button class="mini" onclick={annulerLecture} title="Arrêter la lecture (Échap) : vous saisirez l'opération vous-même">Annuler</button>
          <small>(Échap)</small></p>
      {:else if etatLecture === "annulee"}
        <p class="statut">Lecture annulée. Saisissez l'opération, {pdf ? "le PDF y sera joint" : "la photo y sera jointe"}.</p>
      {:else if etatLecture === "sans_ia"}
        <p class="statut">Aucune lecture automatique (IA ou module local, voir les Paramètres) : saisissez l'opération, {pdf ? "le PDF y sera joint" : "la photo y sera jointe"}.</p>
      {:else if etatLecture === "echec"}
        <p class="statut alerte">La lecture a échoué ({messageLecture}). Saisissez l'opération, {pdf ? "le PDF y sera joint" : "la photo y sera jointe"}.</p>
      {:else if etatLecture === "lu"}
        <p class="statut">Lu{lecture.source === "local" ? " sur ce PC" : ""}{lecture.duree_ms ? ` en ${(lecture.duree_ms / 1000).toFixed(1)} s` : ""}. Vérifiez avant de valider : les champs douteux sont en orange.</p>
      {/if}
      {#if etatLecture === "lu" && lecture?.bascule}<p class="statut">ⓘ {lecture.bascule}</p>{/if}
      {#each lecture?.alertes ?? [] as a}<p class="alerte">⚠ {a}</p>{/each}

      {#if cheque}
        <div class="sens-cheque" role="radiogroup" aria-label="Ce chèque">
          <button role="radio" aria-checked={sensCheque === "emis"} class:actif={sensCheque === "emis"} disabled={rattacher !== null}
            onclick={() => changerSensCheque("emis")} title="Vous avez écrit ce chèque : dépense, le tiers est le bénéficiaire">Chèque émis <small>(dépense)</small></button>
          <button role="radio" aria-checked={sensCheque === "recu"} class:actif={sensCheque === "recu"} disabled={rattacher !== null}
            onclick={() => changerSensCheque("recu")} title="Vous avez reçu ce chèque et le remettez à votre banque : entrée d'argent, le tiers est l'émetteur">Chèque reçu <small>(à encaisser)</small></button>
        </div>
        {#if lecture.emetteur_cheque}<p class="statut">Émetteur imprimé sur le chèque : <span translate="no">{lecture.emetteur_cheque}</span></p>{/if}
      {/if}

      <div class="grille">
        <label class:douteux={douteux("date")}>Date
          <input type="date" min="1900-01-01" max="2100-12-31" bind:value={op.date} onchange={chercherCandidats} disabled={rattacher !== null} />
        </label>
        <div class="champ" class:douteux={douteux("total")}>Montant
          <MontantSens bind:value={op.montant} onchange={chercherCandidats} disabled={rattacher !== null} />
        </div>
        <label class:douteux={douteux("commercant")}>Tiers
          <ChoixTiers tiers={tiersCompte} bind:value={op.tiers} onchoix={proposerCategorie} onchange={proposerCategorie} />
        </label>
        <label>Catégorie
          <ChoixCategorie {categories} bind:value={op.categorie_id} />
        </label>
        <label>Moyen de paiement
          <select bind:value={op.moyen_paiement} disabled={rattacher !== null}>
            <option value={null}>—</option>
            {#each MOYENS as [code, nom]}<option value={code}>{nom}</option>{/each}
          </select>
        </label>
        {#if op.moyen_paiement === "cheque"}
          <label class:douteux={douteux("numero")}>N° de chèque
            <input bind:value={op.numero} inputmode="numeric" maxlength="20" placeholder={cheque ? "non lu" : ""} disabled={rattacher !== null} />
          </label>
        {/if}
        <label>Mémo <input bind:value={op.memo} disabled={rattacher !== null} /></label>
      </div>

      <fieldset>
        <legend>{cheque ? "Que faire de ce chèque ?" : "Que faire de ce ticket ?"}</legend>
        <label class="choix"><input type="radio" bind:group={rattacher} value={null} /> Créer une nouvelle opération avec {pdf ? "le PDF" : "la photo"}</label>
        {#each candidats as c}
          <label class="choix">
            <input type="radio" bind:group={rattacher} value={c.id} />
            Joindre la photo à : {c.date} · {c.libelle || "sans libellé"} · <span class="montant">{c.montant}</span>
            <small>({jours(c.ecart_jours)}{c.montant_egal ? "" : ", montant différent"}{c.a_une_piece ? ", a déjà une pièce jointe" : ""})</small>
          </label>
        {/each}
        {#if rattacher !== null}
          <small>L'opération garde sa date et son montant ; le tiers et la catégorie ne sont repris que s'ils manquaient.</small>
        {/if}
      </fieldset>

      {#if lecture?.articles.length}
        <details>
          <summary>{lecture.articles.length} article{lecture.articles.length > 1 ? "s" : ""} lu{lecture.articles.length > 1 ? "s" : ""}</summary>
          <table>
            <tbody>
              {#each lecture.articles as a}
                <tr><td>{a.libelle}{a.quantite > 1 ? ` × ${a.quantite}` : ""}</td><td><small>{a.categorie ?? ""}</small></td><td class="montant">{a.prix}</td></tr>
              {/each}
            </tbody>
          </table>
        </details>
      {/if}

      {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
      <div class="pied-dialogue">
        <button class="primaire" onclick={valider} disabled={occupe || etatLecture === "en_cours"}>
          {rattacher === null ? "Créer l'opération" : "Joindre la photo"}
        </button>
        {#if onpasser}<button onclick={onpasser} disabled={occupe}>Passer ce ticket</button>{/if}
        {#if onecarter}<button onclick={onecarter} disabled={occupe} title="Photo floue ou envoyée par erreur : elle quitte la liste des tickets reçus">{pdf ? "Supprimer le PDF" : "Supprimer la photo"}</button>{/if}
        <button onclick={() => dialogue.close()}>{onpasser ? "Arrêter le lot" : "Annuler"}</button>
      </div>
    </div>
  </div>
</dialog>

{#snippet champsLus()}
    <h3 class="panneau-titre">Ce qui a été lu</h3>
    <p class="statut">Comparez avec {pdf ? "le PDF" : "la photo"} et corrigez ici : le formulaire du ticket suit.</p>
    <div class="grille une-colonne">
      <label class:douteux={douteux("commercant")}>Tiers
        <ChoixTiers tiers={tiersCompte} bind:value={op.tiers} onchoix={proposerCategorie} onchange={proposerCategorie} />
      </label>
      <label class:douteux={douteux("date")}>Date
        <input type="date" min="1900-01-01" max="2100-12-31" bind:value={op.date} onchange={chercherCandidats} disabled={rattacher !== null} />
      </label>
      <div class="champ" class:douteux={douteux("total")}>Montant
        <MontantSens bind:value={op.montant} onchange={chercherCandidats} disabled={rattacher !== null} />
      </div>
      <label>Catégorie
        <ChoixCategorie {categories} bind:value={op.categorie_id} />
      </label>
      <label>Moyen de paiement
        <select bind:value={op.moyen_paiement} disabled={rattacher !== null}>
          <option value={null}>—</option>
          {#each MOYENS as [code, nom]}<option value={code}>{nom}</option>{/each}
        </select>
      </label>
      {#if op.moyen_paiement === "cheque"}
        <label class:douteux={douteux("numero")}>N° de chèque
          <input bind:value={op.numero} inputmode="numeric" maxlength="20" disabled={rattacher !== null} />
        </label>
      {/if}
    </div>
    {#if lecture?.texte?.length}
      <details>
        <summary>Texte lu ({lecture.texte.length} lignes)</summary>
        <pre class="texte-lu">{lecture.texte.join("\n")}</pre>
      </details>
    {/if}
{/snippet}

{#if pleinEcran && pdf}
  <VisionneusePdf charger={() => contenuPdf(chemin)} titre="Ticket ou facture (PDF)" onfermer={() => (pleinEcran = false)} children={champsLus} />
{:else if pleinEcran}
  <Visionneuse src={apercu} charger={() => imageTicket(chemin)} titre="Photo du ticket" onfermer={() => (pleinEcran = false)} children={champsLus} />
{/if}

<style>
  dialog.ticket { width: min(64rem, 94vw); }
  .colonnes { display: grid; grid-template-columns: minmax(12rem, 2fr) 3fr; gap: 1rem; align-items: start; }
  @media (max-width: 760px) { .colonnes { grid-template-columns: 1fr; } }
  .photo { margin: 0; max-height: 72vh; overflow: auto; border: 1px solid var(--bordure); border-radius: var(--rayon); background: var(--brume); }
  .photo { position: relative; }
  .photo img { display: block; width: 100%; }
  .agrandir-photo { display: block; width: 100%; padding: 0; border: none; border-radius: 0; background: none; cursor: zoom-in; }
  .agrandir-photo:focus-visible { outline: 2px solid var(--encre-texte); outline-offset: -2px; }
  .badge-pdf {
    position: absolute; top: 0.5rem; left: 0.5rem; padding: 0 0.4rem; border-radius: 4px;
    background: #c62828; color: #fff; font-size: 0.75rem; font-weight: 700;
  }
  .plein-ecran { position: absolute; top: 0.5rem; right: 0.5rem; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.25); }
  .plein-ecran { display: inline-flex; align-items: center; gap: 0.3rem; }
  .panneau-titre { margin: 0 0 0.3rem; }
  .une-colonne { grid-template-columns: 1fr; }
  .texte-lu { white-space: pre-wrap; font-size: 0.85rem; background: var(--brume); padding: 0.5rem; border-radius: 6px; }
  .attente { padding: 3rem 1rem; text-align: center; color: var(--texte-doux); }
  .grille { display: grid; grid-template-columns: repeat(auto-fill, minmax(12rem, 1fr)); gap: 0.6rem; margin: 0.5rem 0; }
  .grille label, .grille .champ { display: flex; flex-direction: column; font-size: 0.85rem; gap: 0.15rem; }
  .douteux input, .douteux select { border-color: #d97706; box-shadow: 0 0 0 1px #d97706; }
  .douteux { color: var(--avertissement); }
  .statut { color: var(--texte-doux); margin: 0 0 0.4rem; display: flex; gap: 0.5rem; align-items: center; }
  .alerte { color: var(--avertissement); margin: 0.2rem 0; }
  fieldset { border: 1px solid var(--bordure); border-radius: var(--rayon); margin: 0.6rem 0; display: grid; gap: 0.35rem; }
  .choix { display: block; cursor: pointer; }
  .sens-cheque { display: inline-flex; border: 1px solid var(--bordure); border-radius: var(--rayon); overflow: hidden; margin: 0 0 0.4rem; }
  .sens-cheque button { border: none; border-radius: 0; background: none; padding: 0.3rem 0.8rem; user-select: none; }
  .sens-cheque button + button { border-left: 1px solid var(--bordure); }
  .sens-cheque button.actif { background: var(--encre); color: var(--sur-encre, #fff); }
  .sens-cheque button.actif small { color: inherit; opacity: 0.85; }
  .position { color: var(--texte-doux); font-weight: normal; font-size: 0.8em; }
  details table { width: 100%; }
  .roue { width: 1em; height: 1em; border-radius: 50%; border: 2px solid var(--bordure); border-top-color: var(--encre); animation: tourne 0.8s linear infinite; }
  @keyframes tourne { to { transform: rotate(360deg); } }
  :global([data-animations="non"]) .roue { animation: none; }
</style>

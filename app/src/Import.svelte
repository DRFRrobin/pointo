<script>
  import { dateFr, motifLibelle } from "./lib/format.js";
  import { compteActif, choisirCompte } from "./lib/compteActif.svelte.js";
  import ChoixCategorie from "./ChoixCategorie.svelte";
  import RepriseMoney from "./RepriseMoney.svelte";
  import { onMount } from "svelte";
  import Icone from "./Icone.svelte";
  import { annoncer } from "./lib/annonces.svelte.js";
  import {
    listeComptes, choisirFichier, apercuFichier, analyserImport, validerImport,
    enregistrerProfilImport, supprimerProfilImport, annuler,
    reglagesIa, categoriserImport, listeCategories, enregistrerRegle,
  } from "./lib/api.js";

  let { lectureSeule = false, onmodifie = () => {}, onaller = () => {} } = $props();

  let comptes = $state([]);
  let compteId = $state(null);
  let charge = $state(false); // comptes lus : on peut dire s'il n'y en a aucun
  let chemin = $state("");
  let apercu = $state(null);
  let profil = $state(null);
  let moisEnPremier = $state(false);
  let compteOfx = $state(null); // OFX à plusieurs comptes : numéro du compte du fichier à importer
  let analyse = $state(null);
  let decisions = $state([]); // { action, operation }
  let pointer = $state(false);
  let resultat = $state(null);
  let erreur = $state("");
  let occupe = $state(false);
  // 2.7 : reprise d'un fichier Money (.mny), indépendante du compte choisi.
  let repriseMoney = $state(false);
  let cheminMoney = $state("");

  // 2.6 : l'IA propose un tiers lisible et une catégorie ; on garde ou corrige avant de valider.
  let iaActive = $state(false);
  let categories = $state([]);
  let propositions = $state(new Map()); // index → { tiers, categorie_id, categorie, confiance }
  let iaEnCours = $state(false);
  let iaMessage = $state(null); // { ok, texte }

  onMount(async () => {
    comptes = (await listeComptes().catch(() => [])).filter((c) => !c.ferme);
    compteId = choisirCompte(comptes);
    charge = true;
    categories = await listeCategories().catch(() => []);
    iaActive = await reglagesIa()
      .then((v) => v.reglages.fournisseur !== "desactivee")
      .catch(() => false);
  });

  // Lignes que l'IA peut aider : à créer, sans catégorie trouvée par le fichier, une règle ou l'historique.
  const aClasser = $derived(
    analyse ? analyse.lignes.filter((l, i) => decisions[i]?.action === "creer" && !l.categorie_id && !propositions.has(i)) : [],
  );

  const pluriel = (n, mot) => `${n} ${mot}${n > 1 ? "s" : ""}`;

  async function proposerIa() {
    iaEnCours = true;
    iaMessage = null;
    try {
      if (!categories.length) categories = await listeCategories();
      // Compté avant l'envoi : une fois les catégories proposées, ces lignes ne sont plus « à classer ».
      const envoyees = aClasser.length;
      const r = await categoriserImport(aClasser.map((l) => ({ index: l.index, libelle: l.libelle, centimes: l.centimes })));
      const m = new Map(propositions);
      for (const p of r.propositions) {
        m.set(p.index, p);
        const d = decisions[p.index];
        if (p.categorie_id) d.categorie_id = p.categorie_id;
        if (p.tiers && !analyse.lignes[p.index].tiers) d.tiers = p.tiers;
      }
      propositions = m;
      const secondes = Math.max(1, Math.round(r.duree_ms / 1000));
      iaMessage = {
        ok: !r.erreurs.length,
        texte: `${pluriel(r.propositions.length, "proposition")} pour ${pluriel(envoyees, "ligne")}, en ${secondes} s. Vérifiez-les avant de valider.`
          + (r.erreurs.length ? ` Une partie n'a pas abouti : ${r.erreurs[0]}` : "")
          + (r.bascule ? ` ${r.bascule}` : ""),
      };
    } catch (e) {
      iaMessage = { ok: false, texte: String(e) };
    }
    iaEnCours = false;
  }

  function oublierProposition(i) {
    const d = decisions[i];
    d.categorie_id = null;
    d.tiers = null;
    const m = new Map(propositions);
    m.delete(i);
    propositions = m;
  }

  let soldeInitial = $state(true);
  const options = $derived({
    profil, qif_mois_en_premier: moisEnPremier, compte_ofx: compteOfx,
    appliquer_solde_initial: soldeInitial && !!analyse?.solde_initial,
  });
  const SEPARATEURS = [[59, "point-virgule ;"], [44, "virgule ,"], [9, "tabulation"], [124, "barre |"]];
  const FORMATS_DATE = ["%d/%m/%Y", "%d/%m/%y", "%Y-%m-%d", "%d-%m-%Y", "%d.%m.%Y"];
  const colonnes = $derived(apercu?.cellules?.length ? Math.max(...apercu.cellules.map((l) => l.length)) : 0);
  const typeMontant = $derived(profil && "Unique" in profil.montant ? "unique" : "debit_credit");

  async function choisir() {
    erreur = "";
    resultat = null;
    analyse = null;
    const c = await choisirFichier("Relevé bancaire", EXTENSIONS);
    if (c) await prendreFichier(c);
  }

  // Fichier déposé depuis l'Explorateur : comme s'il avait été choisi.
  const EXTENSIONS = ["ofx", "qfx", "qif", "csv", "txt", "xlsx", "mny"];
  let survolDepot = $state(false);
  onMount(() => {
    const webview = window.__TAURI__?.webview?.getCurrentWebview?.();
    if (!webview || lectureSeule) return;
    let fin = null;
    let detruit = false;
    webview
      .onDragDropEvent(({ payload }) => {
        // Une analyse ou une reprise est en cours : un fichier déposé par mégarde ne l'efface pas.
        const libre = !analyse && !repriseMoney && !occupe;
        if (payload.type !== "drop") return (survolDepot = libre && payload.type !== "leave");
        survolDepot = false;
        const f = payload.paths?.[0];
        if (!f || !libre) return;
        if (!EXTENSIONS.includes(f.split(".").pop().toLowerCase())) return annoncer("Ce fichier n'est pas un relevé : OFX, QIF, CSV, XLSX ou MNY.", { genre: "erreur" });
        erreur = "";
        resultat = null;
        if (compteId !== null) prendreFichier(f);
      })
      .then((f) => (detruit ? f() : (fin = f)))
      .catch(() => {});
    return () => {
      detruit = true;
      fin?.();
    };
  });

  async function prendreFichier(c) {
    // Un fichier Money ne s'importe pas dans un compte : il se reprend en entier.
    if (/\.mny$/i.test(c)) {
      cheminMoney = c;
      repriseMoney = true;
      return;
    }
    chemin = c;
    await ouvrirApercu();
  }

  async function ouvrirApercu(separateur = null) {
    try {
      apercu = await apercuFichier(chemin, separateur);
      profil = apercu.besoin_profil ? (apercu.profil_devine ?? null) : null;
      if (profil) profil.nom = apercu.nom.replace(/\.[^.]+$/, "") || "Mon profil";
      compteOfx = apercu.comptes_ofx?.[0]?.id ?? null;
      // OFX à plusieurs comptes : on demande d'abord lequel importer.
      if (!apercu.besoin_profil && !(apercu.comptes_ofx?.length > 1)) await lancerAnalyse();
    } catch (e) {
      erreur = String(e);
      apercu = null;
    }
  }

  async function relireAvecSeparateur() {
    const garde = profil;
    await ouvrirApercu(garde.separateur);
    if (apercu && garde) profil = { ...(apercu.profil_devine ?? garde), ...garde, separateur: garde.separateur };
  }

  function changerTypeMontant(t) {
    profil.montant = t === "unique" ? { Unique: 2 } : { DebitCredit: { debit: 2, credit: 3 } };
  }

  async function lancerAnalyse() {
    erreur = "";
    occupe = true;
    try {
      analyse = await analyserImport(compteId, chemin, options);
      decisions = analyse.lignes.map((l) => ({
        categorie_id: null,
        tiers: null,
        ...(l.groupe === "ignoree"
          ? { action: "ignorer", operation: null }
          : l.groupe === "deja_saisie"
            ? { action: "fusionner", operation: l.existante?.id ?? null }
            : { action: "creer", operation: null }),
      }));
      propositions = new Map();
      iaMessage = null;
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  }

  async function memoriser() {
    try {
      await enregistrerProfilImport(profil);
      apercu = await apercuFichier(chemin, profil.separateur);
    } catch (e) {
      erreur = String(e);
    }
  }

  function choisirProfil(nom) {
    const p = apercu.profils_memorises.find((x) => x.nom === nom);
    if (p) profil = $state.snapshot(p); // structuredClone échoue sur une donnée réactive
  }

  async function valider() {
    erreur = "";
    occupe = true;
    try {
      // Catégories choisies à l'écran (IA ou à la main) : proposées ensuite comme règles.
      const vues = new Set();
      const suggestions = [];
      analyse.lignes.forEach((l, i) => {
        const d = decisions[i];
        if (d.action !== "creer" || !d.categorie_id || l.origine_categorie) return;
        const motif = motifLibelle(l.libelle);
        if (!motif || vues.has(motif)) return;
        vues.add(motif);
        suggestions.push({ motif, categorie_id: d.categorie_id, tiers: d.tiers?.trim() || l.tiers || "", garder: true });
      });
      resultat = await validerImport(
        compteId, chemin, options,
        decisions.map((d, index) => ({
          index, ...d,
          // Seules les lignes créées gardent un choix de catégorie ou de tiers.
          categorie_id: d.action === "creer" ? d.categorie_id : null,
          tiers: d.action === "creer" ? d.tiers?.trim() || null : null,
        })),
        pointer,
      );
      reglesProposees = suggestions;
      reglesMessage = "";
      analyse = null;
      apercu = null;
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
    occupe = false;
  }

  let reglesProposees = $state([]);
  let reglesMessage = $state("");
  const libelleCategorie = (id) => categories.find((c) => c.id === id)?.libelle ?? "";
  async function creerRegles() {
    const a_creer = reglesProposees.filter((r) => r.garder && r.motif.trim());
    let n = 0;
    try {
      for (const r of a_creer) {
        await enregistrerRegle({
          id: 0, champ: "libelle", operateur: "contient", valeur: r.motif.trim(),
          categorie_id: r.categorie_id, tiers: r.tiers, priorite: 100,
        });
        n += 1;
      }
      reglesMessage = `${pluriel(n, "règle")} ${n > 1 ? "créées" : "créée"} : les prochains relevés seront classés tout seuls. Elles se modifient dans Gérer › Règles.`;
      reglesProposees = [];
      onmodifie();
    } catch (e) {
      reglesMessage = n > 1 ? `${n} règles créées, puis erreur : ${e}` : n ? `${n} règle créée, puis erreur : ${e}` : `Erreur : ${e}`;
    }
  }

  async function annulerImport() {
    await annuler();
    resultat = null;
    onmodifie();
  }

  const decompte = $derived({
    creer: decisions.filter((d) => d.action === "creer").length,
    fusionner: decisions.filter((d) => d.action === "fusionner").length,
    ignorer: decisions.filter((d) => d.action === "ignorer").length,
  });

  function changerAction(i, action) {
    const d = decisions[i];
    d.action = action;
    if (action === "fusionner" && d.operation === null) d.operation = analyse.non_liees[0]?.id ?? null;
  }
</script>

{#snippet money()}
  <div class="depot carte">
    <span class="rond"><Icone nom="dossier" taille="1.7rem" /></span>
    <div>
      <h3>Vous venez de Microsoft Money ? <span class="beta">bêta</span></h3>
      <p class="doux">Pointo reprend le fichier .mny en entier : comptes, catégories, opérations et échéances. Le fichier Money n'est pas modifié.</p>
      <button onclick={() => (repriseMoney = true)}>Reprendre un fichier Money (.mny)…</button>
    </div>
  </div>
{/snippet}

<h2>Importer un relevé</h2>
{#if lectureSeule}
  <p class="erreur">Le fichier est en lecture seule : l'import est impossible.</p>
{:else}
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}

  {#if repriseMoney}
    <RepriseMoney bind:chemin={cheminMoney} onmodifie={async () => { onmodifie(); comptes = (await listeComptes().catch(() => [])).filter((c) => !c.ferme); compteId ??= choisirCompte(comptes); }} onfermer={() => { repriseMoney = false; cheminMoney = ""; }} />
  {/if}

  {#if repriseMoney}
    <!-- reprise Money en cours -->
  {:else if resultat}
    <div class="carte">
      <p><strong>Import terminé.</strong> {pluriel(resultat.creees, "opération")} {resultat.creees > 1 ? "créées" : "créée"}, {resultat.fusionnees} {resultat.fusionnees > 1 ? "fusionnées" : "fusionnée"}, {resultat.ignorees} {resultat.ignorees > 1 ? "ignorées" : "ignorée"}.</p>
      <p><small>Une copie du fichier a été faite dans le dossier « Sauvegardes ». L'import entier s'annule d'un coup (Ctrl+Z).</small></p>
      <button onclick={annulerImport}>Annuler cet import</button>
      <button class="primaire" onclick={() => (resultat = null)}>Importer un autre relevé</button>
    </div>
    {#if reglesProposees.length}
      <div class="carte">
        <h3>Classer tout seuls les prochains relevés ?</h3>
        <p><small>Vous avez choisi ces catégories à l'écran. Une règle les appliquera d'office aux prochains libellés qui contiennent le texte indiqué (modifiable).</small></p>
        <table>
          <thead><tr><th></th><th>Si le libellé contient</th><th>Catégorie</th><th>Tiers</th></tr></thead>
          <tbody>
            {#each reglesProposees as r}
              <tr>
                <td><input type="checkbox" bind:checked={r.garder} aria-label="Créer cette règle" /></td>
                <td><input bind:value={r.motif} aria-label="Texte à chercher dans le libellé" size="18" /></td>
                <td>{libelleCategorie(r.categorie_id)}</td>
                <td>{r.tiers}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        <div class="barre" style="margin-top: 0.5rem">
          <button class="primaire" onclick={creerRegles} disabled={!reglesProposees.some((r) => r.garder)}>
            Créer {pluriel(reglesProposees.filter((r) => r.garder).length, "règle")}
          </button>
          <button onclick={() => (reglesProposees = [])}>Non merci</button>
        </div>
      </div>
    {/if}
    {#if reglesMessage}<p class="succes" role="status">{reglesMessage}</p>{/if}
  {:else if !analyse && charge && !comptes.length}
    <p>Un relevé s'importe dans un compte. Commencez par créer votre premier compte.</p>
    <button class="primaire" onclick={() => onaller("comptes")}>Créer un compte</button>
    {@render money()}
  {:else if !analyse}
    <!-- Glisser un relevé depuis l'Explorateur (événements de la fenêtre Tauri) ou le choisir. -->
    <div class="depot carte" class:survol={survolDepot}>
      <span class="rond"><Icone nom="import" taille="1.7rem" /></span>
      <div>
        <h3>Un relevé téléchargé depuis le site de votre banque</h3>
        <p class="doux">Glissez le fichier ici, ou choisissez-le. Formats : OFX, QIF, CSV, XLSX. Les opérations déjà présentes sont reconnues, et rien n'est enregistré avant votre accord.</p>
        <div class="champs-ligne">
          <label>Dans le compte
            <select bind:value={compteId} onchange={() => (compteActif.id = compteId)}>{#each comptes as c}<option value={c.id}>{c.nom}</option>{/each}</select>
          </label>
          <button class="primaire" onclick={choisir} disabled={compteId === null}>Choisir un fichier…</button>
        </div>
      </div>
    </div>
    {#if apercu?.comptes_ofx?.length > 1}
      <div class="carte">
        <h3>Ce fichier contient {apercu.comptes_ofx.length} comptes</h3>
        <p><small>Importez-les un par un : choisissez ci-dessus le compte Pointo qui reçoit les opérations, puis le compte du fichier.</small></p>
        <label>Compte du fichier
          <select bind:value={compteOfx}>
            {#each apercu.comptes_ofx as c}
              <option value={c.id}>
                {c.id} · {c.nb_lignes > 1 ? `${c.nb_lignes} opérations` : `${c.nb_lignes} opération`}{c.solde ? ` · solde ${c.solde}` : ""}{c.date_solde ? ` au ${c.date_solde}` : ""}
              </option>
            {/each}
          </select>
        </label>
        <button class="primaire" onclick={lancerAnalyse} disabled={compteId === null || !compteOfx}>Analyser ce compte</button>
      </div>
    {/if}
    {#if apercu?.format === "QIF"}
      <label><input type="checkbox" bind:checked={moisEnPremier} /> Dates américaines (mois/jour/année)</label>
    {/if}

    {#if apercu?.besoin_profil}
      <div class="carte">
        <h3>Colonnes du fichier {apercu.nom}</h3>
        {#if apercu.profils_memorises.length}
          <label>Profil mémorisé
            <select onchange={(e) => choisirProfil(e.target.value)}>
              <option value="">—</option>
              {#each apercu.profils_memorises as p}<option value={p.nom}>{p.nom}</option>{/each}
            </select>
          </label>
        {/if}
        {#if profil}
          <div class="barre">
            <label>Séparateur
              <select bind:value={profil.separateur} onchange={() => relireAvecSeparateur()}>
                {#each SEPARATEURS as [code, nom]}<option value={code}>{nom}</option>{/each}
              </select>
            </label>
            <label>Lignes d'en-tête <input type="number" min="0" bind:value={profil.lignes_entete} style="width:4rem" /></label>
            <label>Format de date
              <select bind:value={profil.format_date}>{#each FORMATS_DATE as f}<option>{f}</option>{/each}</select>
            </label>
          </div>
          <div class="barre">
            <label>Colonne date <input type="number" min="0" bind:value={profil.colonne_date} style="width:4rem" /></label>
            <label>Colonne libellé <input type="number" min="0" bind:value={profil.colonne_libelle} style="width:4rem" /></label>
            <label>Montant
              <select value={typeMontant} onchange={(e) => changerTypeMontant(e.target.value)}>
                <option value="unique">Une colonne signée</option>
                <option value="debit_credit">Débit et crédit séparés</option>
              </select>
            </label>
            {#if "Unique" in profil.montant}
              <label>Colonne <input type="number" min="0" bind:value={profil.montant.Unique} style="width:4rem" /></label>
            {:else}
              <label>Débit <input type="number" min="0" bind:value={profil.montant.DebitCredit.debit} style="width:4rem" /></label>
              <label>Crédit <input type="number" min="0" bind:value={profil.montant.DebitCredit.credit} style="width:4rem" /></label>
            {/if}
            <label><input type="checkbox" bind:checked={profil.inverser_signe} /> Inverser le signe</label>
          </div>
          <small>Numérotation des colonnes à partir de 0 ; le profil est deviné d'après le contenu, corrigez-le si besoin.</small>
        {:else}
          <p class="erreur">Colonnes non reconnues automatiquement : renseignez-les ci-dessous.</p>
        {/if}
        <table>
          <thead><tr>{#each Array(colonnes) as _, c}<th>{c}</th>{/each}</tr></thead>
          <tbody>{#each apercu.cellules as l}<tr>{#each Array(colonnes) as _, c}<td>{l[c] ?? ""}</td>{/each}</tr>{/each}</tbody>
        </table>
        {#if profil}
          <div class="barre">
            <label>Nom du profil <input bind:value={profil.nom} /></label>
            <button onclick={memoriser}>Mémoriser ce profil</button>
            <button class="primaire" onclick={lancerAnalyse} disabled={occupe}>Analyser le fichier</button>
          </div>
        {/if}
      </div>
    {/if}
    {#if !apercu}{@render money()}{/if}
  {:else}
    <p><strong>{analyse.nom}</strong> ({analyse.format}) : {pluriel(analyse.lignes.length, "ligne")}, dont
      {decompte.creer} {decompte.creer > 1 ? "nouvelles" : "nouvelle"}, {decompte.fusionner} déjà {decompte.fusionner > 1 ? "saisies" : "saisie"}
      et {decompte.ignorer} {decompte.ignorer > 1 ? "ignorées" : "ignorée"}.</p>
    {#if iaActive && aClasser.length}
      <div class="barre">
        <button onclick={proposerIa} disabled={iaEnCours || occupe}>
          {iaEnCours ? "L'IA classe les lignes…" : `✨ Proposer tiers et catégories (${aClasser.length} ligne${aClasser.length > 1 ? "s" : ""} sans catégorie)`}
        </button>
        <small>L'IA ne voit que le libellé et le montant de ces lignes ; elle propose, vous décidez.</small>
      </div>
    {/if}
    {#if iaMessage}<p class={iaMessage.ok ? "succes" : "erreur"} role="status">{iaMessage.texte}</p>{/if}
    {#if analyse.avertissement_reimport}
      <p class="erreur" role="alert">⚠ {analyse.avertissement_reimport} Les lignes déjà importées sont ignorées.</p>
    {/if}
    <table>
      <thead><tr><th>Date</th><th>Libellé du relevé</th><th class="montant">Montant</th><th>Décision</th><th>Détail</th></tr></thead>
      <tbody>
        {#each analyse.lignes as l, i}
          <tr class:ignoree={decisions[i].action === "ignorer"} class:fusion={decisions[i].action === "fusionner"}>
            <td>{dateFr(l.date)}</td>
            <td>{l.libelle}</td>
            <td class="montant" class:negatif={l.centimes < 0}>{l.montant}</td>
            <td>
              <select value={decisions[i].action} onchange={(e) => changerAction(i, e.target.value)}>
                <option value="creer">Créer</option>
                <option value="fusionner">Fusionner avec une saisie</option>
                <option value="ignorer">Ignorer</option>
              </select>
            </td>
            <td>
              {#if decisions[i].action === "fusionner"}
                <select bind:value={decisions[i].operation}>
                  {#each analyse.non_liees as o}<option value={o.id}>{dateFr(o.date)} {o.libelle} {o.montant}</option>{/each}
                </select>
                {#if l.confiance && decisions[i].operation === l.existante?.id}<small>confiance {l.confiance} %</small>{/if}
              {:else if decisions[i].action === "creer" && l.origine_categorie}
                <small>catégorie proposée ({l.origine_categorie}){l.tiers ? ` · tiers ${l.tiers}` : ""}</small>
              {:else if decisions[i].action === "creer"}
                <div class="proposition-ia" class:douteuse={propositions.get(i)?.confiance < 70}>
                  {#if propositions.has(i)}
                    <span class="badge-ia" title={propositions.get(i).confiance < 70 ? `Proposé par l'IA, peu sûre (${propositions.get(i).confiance} %) : vérifiez` : `Proposé par l'IA, confiance ${propositions.get(i).confiance} %`}>✨ {propositions.get(i).confiance} %</span>
                  {/if}
                  {#if !l.tiers}
                    <input aria-label="Tiers" placeholder="Tiers" bind:value={decisions[i].tiers} />
                  {/if}
                  <ChoixCategorie {categories} bind:value={decisions[i].categorie_id} vide="— sans catégorie —" />
                  {#if propositions.has(i)}
                    <button class="mini" onclick={() => oublierProposition(i)} title="Ignorer la proposition">✕</button>
                  {/if}
                </div>
              {/if}
              {#if decisions[i].action === "creer" && l.echeance}
                <small style="display:block">↻ échéance : {l.echeance}</small>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    <div class="barre valider-import">
      <strong>{decompte.creer} à créer, {decompte.fusionner} à fusionner, {decompte.ignorer} {decompte.ignorer > 1 ? "ignorées" : "ignorée"}</strong>
      {#if analyse.solde_initial}
        <label><input type="checkbox" bind:checked={soldeInitial} />
          Reprendre le solde initial du fichier ({analyse.solde_initial.montant} au {analyse.solde_initial.date})</label>
      {/if}
      <label><input type="checkbox" bind:checked={pointer} /> Pointer les opérations importées</label>
      <button onclick={() => { analyse = null; }}>Retour</button>
      <button class="primaire" onclick={valider} disabled={occupe}>Valider l'import</button>
    </div>
  {/if}
{/if}

<style>
  .depot { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 1rem; padding: 1.1rem 1.2rem; max-width: 46rem; }
  .depot h3 { margin: 0 0 0.2rem; }
  .depot p { margin: 0 0 0.8rem; }
  .depot .champs-ligne select { max-width: 18rem; }
  .depot.survol { border: 2px dashed var(--encre); background: color-mix(in srgb, var(--encre) 8%, var(--surface)); }
  .rond { display: grid; place-items: center; width: 3rem; height: 3rem; border-radius: 50%; color: var(--encre-texte); background: color-mix(in srgb, var(--encre) 12%, transparent); transition: transform var(--vitesse); }
  .survol .rond { transform: translateY(4px) scale(1.08); }
  .doux { color: var(--texte-doux); }
  .proposition-ia { display: flex; flex-wrap: wrap; align-items: center; gap: 0.3rem; }
  .proposition-ia input { width: 10rem; }
  .proposition-ia select { max-width: 14rem; }
  tr.ignoree td { opacity: 0.55; }
  tr.fusion td:first-child { box-shadow: inset 3px 0 0 var(--bordure); }
  .douteuse .badge-ia { background: color-mix(in srgb, #f59e0b 22%, transparent); color: inherit; }
  .douteuse :global(.choix-categorie input) { border-color: #f59e0b; }
  /* Résumé et boutons de validation toujours visibles au bas de la fenêtre. */
  .valider-import {
    position: sticky; bottom: 0; z-index: 3; margin: 0; padding: 0.5rem 0.75rem;
    background: var(--surface); border-top: 1px solid var(--bordure); box-shadow: 0 -6px 14px -10px rgba(0, 0, 0, 0.35);
  }
  .badge-ia {
    font-size: 0.75rem; padding: 0.05rem 0.35rem; border-radius: 999px;
    background: color-mix(in srgb, var(--encre) 14%, transparent); color: var(--encre-texte); white-space: nowrap;
  }
</style>

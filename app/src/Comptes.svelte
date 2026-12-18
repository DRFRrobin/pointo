<script>
  import { sansDoublon } from "./lib/garde.js";
  // Gérer › Comptes : les comptes rangés par catégorie, comme dans la barre latérale. On crée,
  // renomme, supprime et réordonne les catégories, et on déplace les comptes (glisser-déposer
  // ou flèches, au clavier aussi). Tout est enregistré dans le fichier et s'annule par Ctrl+Z.
  import { onMount, tick } from "svelte";
  import { flip } from "svelte/animate";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import { annoncerAnnulable } from "./lib/annonces.svelte.js";
  import {
    listeComptes, typesDeCompte, enregistrerCompte, fermerCompte, supprimerCompte,
    rangementComptes, rangerComptes, creerRubrique, renommerRubrique, supprimerRubrique, definirTriComptes,
    definirCompteParDefaut,
  } from "./lib/api.js";
  import CompteFormulaire from "./CompteFormulaire.svelte";
  import Icone from "./Icone.svelte";
  import { versionWeb } from "./lib/web.js";
  import { appareil } from "./lib/appareil.svelte.js";
  import { iso } from "./lib/saisie.js";
  import { prendre, demande, compteActif } from "./lib/compteActif.svelte.js";
  import { ouvrirMenu } from "./lib/menuContextuel.svelte.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {}, onaller = () => {} } = $props();

  // Clic droit sur un compte de la liste : les mêmes actions que ses boutons, et son registre.
  function menuCompte(e, r, i, k, c) {
    const detail = parId.get(c.id);
    const n = rangement.rubriques.length;
    ouvrirMenu(e, [
      { libelle: "Ouvrir le registre", icone: "registre", action: () => { compteActif.id = c.id; onaller("registre"); } },
      "-",
      !lectureSeule && { libelle: "Modifier…", icone: "crayon", desactive: !detail, action: () => (edition = { ...detail, rubrique_id: r.id }) },
      !lectureSeule && !versionWeb && !c.ferme && (rangement.defaut === c.id
        ? { libelle: "Ne plus utiliser par défaut", icone: "etoile", action: () => choisirParDefaut(c) }
        : { libelle: "Définir comme compte par défaut", icone: "etoile", action: () => choisirParDefaut(c) }),
      !lectureSeule && { libelle: "Monter", icone: "chevron-haut", desactive: i === 0 && k === 0, action: () => decalerCompte(r, k, -1) },
      !lectureSeule && { libelle: "Descendre", icone: "chevron-bas", desactive: i === n - 1 && k === r.comptes.length - 1, action: () => decalerCompte(r, k, 1) },
      "-",
      !lectureSeule && { libelle: c.ferme ? "Rouvrir le compte" : "Fermer le compte", action: () => basculerFerme(c) },
      !lectureSeule && { libelle: "Supprimer", icone: "corbeille", danger: true, action: () => supprimer(c) },
    ], c.nom);
  }
  let comptes = $state([]);
  let types = $state([]);
  let rangement = $state({ tri: "manuel", defaut: null, rubriques: [] });
  let edition = $state(null); // compte en cours d'édition, ou null
  let erreur = $state("");
  let annonce = $state(""); // lue par les lecteurs d'écran après un déplacement
  let pret = $state(false);
  let nouvelleRubrique = $state(null); // nom saisi, ou null si le champ est fermé
  let renommage = $state(null); // { id, nom }
  let suppression = $state(null); // { id, nom, destination }
  let glisse = $state(null); // { type: "compte" | "rubrique", id }
  let cible = $state(null); // { type, id, apres } : où l'élément tiré serait déposé

  const LIBELLES_TRI = { nom: "par nom", solde: "par solde", type: "par type de compte", activite: "par dernière opération" };
  const parId = $derived(new Map(comptes.map((c) => [c.id, c])));

  // « Nouveau compte » depuis la barre latérale ou Ctrl+K (même si l'écran est déjà affiché).
  $effect(() => {
    if (pret && demande.nom === "nouveau-compte" && prendre("nouveau-compte") != null && !lectureSeule) nouveau();
  });

  async function charger() {
    [comptes, rangement] = await Promise.all([listeComptes(), rangementComptes()]);
  }

  onMount(async () => {
    types = await typesDeCompte();
    await charger();
    pret = true;
  });

  // Ctrl+Z / Ctrl+Y (ou une modification ailleurs) : l'écran se recharge.
  let dernier = rafraichir;
  $effect(() => {
    if (rafraichir !== dernier) {
      dernier = rafraichir;
      if (pret) charger().catch(() => {});
    }
  });

  function nouveau() {
    const aujourdhui = iso(new Date());
    edition = {
      id: 0, nom: "", type_compte: "compte_courant", banque: "", numero: "", devise: "EUR",
      solde_ouverture: "0,00", date_ouverture: aujourdhui, taux_interet: "", plafond: "",
      compte_lie: null, jour_prelevement: null, groupe: "courants", couleur: "", notes: "", ferme: false,
      rubrique_id: null,
    };
  }

  const action = sansDoublon(actionSansGarde);

  async function actionSansGarde(f, message = "") {
    erreur = "";
    try {
      await f();
      if (message) annoncerAnnulable(message);
      await charger();
      onmodifie();
      return true;
    } catch (e) {
      erreur = String(e?.message ?? e);
      return false;
    }
  }

  const enregistrer = (compte) =>
    action(async () => {
      await enregistrerCompte(compte);
      edition = null;
    }, compte.id ? "Compte modifié." : `Compte « ${compte.nom} » créé.`);
  const basculerFerme = (c) => action(() => fermerCompte(c.id, !c.ferme), c.ferme ? `« ${c.nom} » est rouvert.` : `« ${c.nom} » est fermé : son historique est gardé.`);
  const supprimer = (c) => action(() => supprimerCompte(c.id), `Compte « ${c.nom} » supprimé.`);

  // --- Rangement ------------------------------------------------------------------------------

  /** Plan envoyé au fichier : chaque catégorie, dans l'ordre, avec ses comptes dans l'ordre. */
  const plan = (rubriques) => rubriques.map((r) => ({ rubrique: r.id, comptes: r.comptes.map((c) => c.id) }));

  async function appliquer(rubriques, message, focus) {
    if (lectureSeule) return;
    const avant = rangement.rubriques;
    rangement.rubriques = rubriques; // tout de suite à l'écran
    erreur = "";
    try {
      rangement = await rangerComptes(plan(rubriques));
      annonce = message;
      onmodifie();
    } catch (e) {
      rangement.rubriques = avant;
      erreur = String(e?.message ?? e);
    }
    if (focus) {
      await tick();
      document.querySelector(`[data-focus="${focus}"]`)?.focus();
    }
  }

  const copie = () => rangement.rubriques.map((r) => ({ ...r, comptes: [...r.comptes] }));

  function deplacerCompte(id, versRubrique, index, focus) {
    const rubriques = copie();
    const source = rubriques.find((r) => r.comptes.some((c) => c.id === id));
    const compte = source.comptes.find((c) => c.id === id);
    const ancienIndex = source.comptes.indexOf(compte);
    source.comptes.splice(ancienIndex, 1);
    const dest = rubriques.find((r) => r.id === versRubrique);
    const i = Math.max(0, Math.min(index, dest.comptes.length));
    if (source === dest && i === ancienIndex) return;
    dest.comptes.splice(i, 0, compte);
    const msg = source === dest
      ? `${compte.nom} : position ${i + 1} sur ${dest.comptes.length} dans ${dest.nom}.`
      : `${compte.nom} déplacé dans ${dest.nom}, position ${i + 1} sur ${dest.comptes.length}.`;
    appliquer(rubriques, msg, focus);
  }

  /** Flèche haut / bas sur un compte : il monte ou descend, et passe à la catégorie voisine aux bords. */
  function decalerCompte(r, k, sens) {
    const c = r.comptes[k];
    const iR = rangement.rubriques.indexOf(r);
    const focus = `compte-${c.id}-${sens < 0 ? "haut" : "bas"}`;
    if (k + sens >= 0 && k + sens < r.comptes.length) return deplacerCompte(c.id, r.id, k + sens, focus);
    const voisine = rangement.rubriques[iR + sens];
    if (voisine) deplacerCompte(c.id, voisine.id, sens < 0 ? voisine.comptes.length : 0, focus);
  }

  function deplacerRubrique(id, index, focus) {
    const rubriques = copie();
    const i0 = rubriques.findIndex((r) => r.id === id);
    const [r] = rubriques.splice(i0, 1);
    const i = Math.max(0, Math.min(index, rubriques.length));
    if (i === i0) return;
    rubriques.splice(i, 0, r);
    appliquer(rubriques, `Catégorie ${r.nom} : position ${i + 1} sur ${rubriques.length}.`, focus);
  }

  async function changerRubrique(c, versId) {
    const dest = rangement.rubriques.find((r) => r.id === versId);
    deplacerCompte(c.id, versId, dest.comptes.length, `compte-${c.id}-categorie`);
  }

  async function ajouterRubrique(e) {
    e.preventDefault();
    if (await action(async () => (rangement = await creerRubrique(nouvelleRubrique ?? "")))) {
      annonce = `Catégorie ${nouvelleRubrique.trim()} créée.`;
      nouvelleRubrique = null;
    }
  }

  async function validerRenommage(e) {
    e?.preventDefault();
    if (!renommage) return;
    const r = rangement.rubriques.find((x) => x.id === renommage.id);
    const { id, nom } = renommage;
    if (!r || nom.trim() === r.nom) {
      renommage = null;
      return;
    }
    if (await action(async () => (rangement = await renommerRubrique(id, nom)))) {
      renommage = null;
      await tick();
      document.querySelector(`[data-focus="rubrique-${id}-nom"]`)?.focus();
    }
  }

  function demanderSuppression(r) {
    if (!r.comptes.length) return action(async () => (rangement = await supprimerRubrique(r.id)));
    const autre = rangement.rubriques.find((x) => x.id !== r.id);
    suppression = { id: r.id, nom: r.nom, nombre: r.comptes.length, destination: autre?.id ?? null };
  }

  const confirmerSuppression = sansDoublon(confirmerSuppressionSansGarde);

  async function confirmerSuppressionSansGarde() {
    const { id, destination } = suppression;
    if (await action(async () => (rangement = await supprimerRubrique(id, destination)))) suppression = null;
  }

  const revenirAuManuel = () => action(() => definirTriComptes("manuel"));

  // --- Glisser-déposer ------------------------------------------------------------------------
  // Avec les événements du pointeur plutôt que le glisser-déposer HTML : dans la fenêtre Pointo,
  // Windows réserve ce dernier aux fichiers déposés (photo de ticket, relevé), et le
  // déplacement d'un compte n'arrivait jamais. Souris, stylet et doigt marchent pareil.

  const SEUIL = 4; // pixels avant de commencer à déplacer (un simple clic ne fait rien)
  let depart = null; // { type, id, x, y, pointeur }

  function debutGlisse(e, type, id) {
    if (lectureSeule || e.button !== 0) return;
    e.preventDefault();
    depart = { type, id, x: e.clientX, y: e.clientY };
    e.currentTarget.setPointerCapture?.(e.pointerId);
  }

  const apres = (el, y) => {
    const b = el.getBoundingClientRect();
    return y > b.top + b.height / 2;
  };

  function bougeGlisse(e) {
    if (!depart) return;
    if (!glisse) {
      if (Math.hypot(e.clientX - depart.x, e.clientY - depart.y) < SEUIL) return;
      glisse = { type: depart.type, id: depart.id };
    }
    const sous = document.elementFromPoint(e.clientX, e.clientY);
    if (glisse.type === "compte") {
      const li = sous?.closest("[data-compte]");
      const sec = sous?.closest("[data-rubrique]");
      if (li) cible = { type: "compte", id: Number(li.dataset.compte), apres: apres(li, e.clientY) };
      else if (sec && !rangement.rubriques.find((r) => r.id === Number(sec.dataset.rubrique))?.comptes.length) {
        cible = { type: "vide", id: Number(sec.dataset.rubrique) };
      } else if (sec) {
        // En-tête ou bord de la catégorie : au début ou à la fin de sa liste.
        const r = rangement.rubriques.find((x) => x.id === Number(sec.dataset.rubrique));
        const premier = r.comptes[0], dernier = r.comptes.at(-1);
        const enHaut = e.clientY < sec.getBoundingClientRect().top + 48;
        cible = enHaut ? { type: "compte", id: premier.id, apres: false } : { type: "compte", id: dernier.id, apres: true };
      }
    } else {
      const sec = sous?.closest("[data-rubrique]");
      if (sec) cible = { type: "rubrique", id: Number(sec.dataset.rubrique), apres: apres(sec, e.clientY) };
    }
    // Près des bords de la zone qui défile, la page suit.
    const zone = document.getElementById("defilement");
    if (zone) {
      const b = zone.getBoundingClientRect();
      if (e.clientY < b.top + 40) zone.scrollBy(0, -12);
      else if (e.clientY > b.bottom - 40) zone.scrollBy(0, 12);
    }
  }

  function finGlisse() {
    depart = null;
    glisse = null;
    cible = null;
  }

  function lacheGlisse() {
    const g = glisse, c = cible;
    finGlisse();
    if (g && c) deposer(g, c);
  }

  function deposer(g, c) {
    if (g.type === "rubrique" && c.type === "rubrique") {
      if (c.id === g.id) return;
      const sans = rangement.rubriques.map((r) => r.id).filter((id) => id !== g.id);
      deplacerRubrique(g.id, sans.indexOf(c.id) + (c.apres ? 1 : 0));
    } else if (g.type === "compte" && c.type === "vide") {
      deplacerCompte(g.id, c.id, 0);
    } else if (g.type === "compte" && c.type === "compte" && c.id !== g.id) {
      const dest = rangement.rubriques.find((r) => r.comptes.some((x) => x.id === c.id));
      const sans = dest.comptes.filter((x) => x.id !== g.id);
      const i = sans.findIndex((x) => x.id === c.id) + (c.apres ? 1 : 0);
      deplacerCompte(g.id, dest.id, i);
    }
  }

  // Échap pendant un déplacement : on annule.
  function clavierGlisse(e) {
    if (glisse && e.key === "Escape") {
      e.stopPropagation();
      finGlisse();
    }
  }

  // --- Compte par défaut ------------------------------------------------------------------

  async function choisirParDefaut(c) {
    if (lectureSeule) return;
    const id = rangement.defaut === c.id ? null : c.id;
    erreur = "";
    try {
      rangement = await definirCompteParDefaut(id);
      annonce = id ? `${c.nom} est maintenant le compte par défaut.` : "Plus de compte par défaut.";
      onmodifie();
    } catch (e) {
      erreur = String(e?.message ?? e);
    }
  }
</script>

<svelte:window onkeydowncapture={clavierGlisse} />

<div class="entete">
  <h2>Comptes</h2>
  <div class="actions">
    <button onclick={() => (nouvelleRubrique = "")} disabled={lectureSeule || nouvelleRubrique !== null}>
      <Icone nom="plus" taille="1em" /> Nouvelle catégorie
    </button>
    <button class="primaire" onclick={nouveau} disabled={lectureSeule}>Nouveau compte</button>
  </div>
</div>

{#if erreur}<p class="negatif" role="alert">{erreur}</p>{/if}
<p class="lecteur" aria-live="polite">{annonce}</p>

{#if edition}
  <CompteFormulaire
    compte={edition}
    {types}
    rubriques={rangement.rubriques}
    courants={comptes.filter((c) => c.type_compte === "compte_courant" && c.id !== edition.id)}
    onenregistrer={enregistrer}
    onannuler={() => (edition = null)}
  />
{:else}
  <p class="aide">
    {#if appareil.tactile}
    Les comptes sont rangés par catégorie, dans cet ordre, dans le menu et sur l'Accueil. Les flèches changent l'ordre.
    {:else}
    Les comptes sont rangés par catégorie, dans cet ordre, dans la barre latérale et sur l'Accueil.
    Faites glisser un compte ou une catégorie par sa poignée <Icone nom="poignee" taille="1em" />, ou utilisez les flèches.
    {#if !versionWeb}L'étoile <Icone nom="etoile" taille="1em" /> choisit le compte par défaut, où l'IA ajoute une opération quand vous ne nommez pas de compte.{/if}
    <kbd>Ctrl</kbd>+<kbd>Z</kbd> annule.
    {/if}
  </p>

  {#if rangement.tri !== "manuel"}
    <p class="bandeau" role="status">
      La barre latérale trie en ce moment les comptes {LIBELLES_TRI[rangement.tri]} dans chaque catégorie :
      l'ordre des comptes choisi ici s'applique avec « Ordre personnalisé ».
      <button class="mini" onclick={revenirAuManuel} disabled={lectureSeule}>Utiliser l'ordre personnalisé</button>
    </p>
  {/if}

  {#if nouvelleRubrique !== null}
    <form class="nouvelle" transition:slide={{ duration: duree(160) }} onsubmit={ajouterRubrique}>
      <label>Nom de la nouvelle catégorie
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={nouvelleRubrique} maxlength="60" placeholder="Par exemple : Cartes, Enfants, Comptes pro" autofocus
          onkeydown={(e) => e.key === "Escape" && (nouvelleRubrique = null)} />
      </label>
      <button type="submit" class="primaire" disabled={!nouvelleRubrique.trim()}>Créer</button>
      <button type="button" onclick={() => (nouvelleRubrique = null)}>Annuler</button>
    </form>
  {/if}

  <div class="categories" class:en-glisse={glisse}>
    {#each rangement.rubriques as r, i (r.id)}
      <section
        class="categorie"
        class:tiree={glisse?.type === "rubrique" && glisse.id === r.id}
        class:avant={cible?.type === "rubrique" && cible.id === r.id && !cible.apres}
        class:apres={cible?.type === "rubrique" && cible.id === r.id && cible.apres}
        aria-labelledby="rubrique-{r.id}"
        data-rubrique={r.id}
        animate:flip={{ duration: duree(220) }}
      >
        <header>
          <span
            class="poignee"
            class:inactive={lectureSeule}
            onpointerdown={(e) => debutGlisse(e, "rubrique", r.id)}
            onpointermove={bougeGlisse}
            onpointerup={lacheGlisse}
            onpointercancel={finGlisse}
            title="Faire glisser pour déplacer la catégorie"
            aria-hidden="true"
          ><Icone nom="poignee" /></span>
          {#if renommage?.id === r.id}
            <form class="renommer" onsubmit={validerRenommage}>
              <!-- svelte-ignore a11y_autofocus -->
              <input
                bind:value={renommage.nom}
                maxlength="60"
                aria-label="Nouveau nom de la catégorie {r.nom}"
                autofocus
                onkeydown={(e) => e.key === "Escape" && (renommage = null)}
                onblur={() => validerRenommage()}
              />
            </form>
          {:else}
            <h3 id="rubrique-{r.id}">
              <button
                class="nom-rubrique"
                data-focus="rubrique-{r.id}-nom"
                title="Renommer la catégorie"
                disabled={lectureSeule}
                onclick={() => (renommage = { id: r.id, nom: r.nom })}
              >{r.nom}<Icone nom="crayon" taille="0.85em" /></button>
            </h3>
          {/if}
          <span class="nombre">{r.comptes.length} compte{r.comptes.length > 1 ? "s" : ""}</span>
          <span class="outils">
            <button class="icone" data-focus="rubrique-{r.id}-haut" aria-label="Monter la catégorie {r.nom}" title="Monter la catégorie"
              disabled={lectureSeule || i === 0} onclick={() => deplacerRubrique(r.id, i - 1, `rubrique-${r.id}-haut`)}><Icone nom="chevron-haut" /></button>
            <button class="icone" data-focus="rubrique-{r.id}-bas" aria-label="Descendre la catégorie {r.nom}" title="Descendre la catégorie"
              disabled={lectureSeule || i === rangement.rubriques.length - 1} onclick={() => deplacerRubrique(r.id, i + 1, `rubrique-${r.id}-bas`)}><Icone nom="chevron-bas" /></button>
            <button class="icone danger" aria-label="Supprimer la catégorie {r.nom}" title="Supprimer la catégorie"
              disabled={lectureSeule || rangement.rubriques.length <= 1} onclick={() => demanderSuppression(r)}><Icone nom="corbeille" /></button>
          </span>
        </header>

        {#if suppression?.id === r.id}
          <div class="confirmer" role="group" aria-label="Supprimer la catégorie {r.nom}">
            <span>{suppression.nombre > 1 ? `Ses ${suppression.nombre} comptes vont` : "Son compte va"} dans :</span>
            <select bind:value={suppression.destination} aria-label="Catégorie qui reçoit les comptes">
              {#each rangement.rubriques.filter((x) => x.id !== r.id) as x}<option value={x.id}>{x.nom}</option>{/each}
            </select>
            <button class="mini danger" onclick={confirmerSuppression}>Supprimer « {r.nom} »</button>
            <button class="mini" onclick={() => (suppression = null)}>Annuler</button>
          </div>
        {/if}

        {#if r.comptes.length}
          <ul>
            {#each r.comptes as c, k (c.id)}
              {@const detail = parId.get(c.id)}
              <li
                class:ferme={c.ferme}
                class:tiree={glisse?.type === "compte" && glisse.id === c.id}
                class:avant={cible?.type === "compte" && cible.id === c.id && !cible.apres}
                class:apres={cible?.type === "compte" && cible.id === c.id && cible.apres}
                data-compte={c.id}
                animate:flip={{ duration: duree(200) }}
                oncontextmenu={(e) => { if (!e.target.closest("select")) menuCompte(e, r, i, k, c); }}
              >
                <span
                  class="poignee"
                  class:inactive={lectureSeule}
                  onpointerdown={(e) => debutGlisse(e, "compte", c.id)}
                  onpointermove={bougeGlisse}
                  onpointerup={lacheGlisse}
                  onpointercancel={finGlisse}
                  title="Faire glisser pour déplacer le compte"
                  aria-hidden="true"
                ><Icone nom="poignee" /></span>
                {#if !versionWeb}<button
                  class="etoile"
                  class:choisie={rangement.defaut === c.id}
                  aria-pressed={rangement.defaut === c.id}
                  aria-label={rangement.defaut === c.id ? `${c.nom} : compte par défaut` : `Définir ${c.nom} comme compte par défaut`}
                  title={rangement.defaut === c.id ? "Compte par défaut : l'IA y ajoute les opérations quand vous ne nommez pas de compte. Cliquer pour le retirer." : "Définir comme compte par défaut"}
                  disabled={lectureSeule || c.ferme}
                  onclick={() => choisirParDefaut(c)}
                ><Icone nom="etoile" taille="1em" /></button>{/if}
                <span class="nom"><span translate="no">{c.nom}</span>{#if rangement.defaut === c.id}<span class="etiquette defaut">par défaut</span>{/if}{#if c.ferme}<span class="etiquette">fermé</span>{/if}</span>
                <span class="type">{c.libelle_type}{#if detail?.banque} · {detail.banque}{/if}{#if detail?.numero_masque} · {detail.numero_masque}{/if}</span>
                <span class="outils">
                  <button class="icone" data-focus="compte-{c.id}-haut" aria-label="Monter {c.nom}" title="Monter"
                    disabled={lectureSeule || (i === 0 && k === 0)} onclick={() => decalerCompte(r, k, -1)}><Icone nom="chevron-haut" /></button>
                  <button class="icone" data-focus="compte-{c.id}-bas" aria-label="Descendre {c.nom}" title="Descendre"
                    disabled={lectureSeule || (i === rangement.rubriques.length - 1 && k === r.comptes.length - 1)} onclick={() => decalerCompte(r, k, 1)}><Icone nom="chevron-bas" /></button>
                  <select
                    class="deplacer"
                    data-focus="compte-{c.id}-categorie"
                    aria-label="Catégorie de {c.nom}"
                    title="Changer de catégorie"
                    value={r.id}
                    disabled={lectureSeule}
                    onchange={(e) => changerRubrique(c, Number(e.currentTarget.value))}
                  >
                    {#each rangement.rubriques as x}<option value={x.id}>{x.nom}</option>{/each}
                  </select>
                  <button class="mini" onclick={() => (edition = { ...detail, rubrique_id: r.id })} disabled={lectureSeule || !detail}>Modifier</button>
                  <button class="mini" onclick={() => basculerFerme(c)} disabled={lectureSeule}>{c.ferme ? "Rouvrir" : "Fermer"}</button>
                  <button class="mini danger" onclick={() => supprimer(c)} disabled={lectureSeule}>Supprimer</button>
                </span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="vide" class:survol={cible?.type === "vide" && cible.id === r.id}>
            Aucun compte. Faites glisser un compte ici, ou choisissez « {r.nom} » dans la liste d'un compte.
          </p>
        {/if}
      </section>
    {:else}
      <p class="vide">Aucun compte. Créez le premier avec « Nouveau compte ».</p>
    {/each}
  </div>

  <p class="note">
    Une catégorie vide n'apparaît pas dans la barre latérale. Un compte qui contient des opérations ne peut pas
    être supprimé : fermez-le, son historique est conservé.
  </p>
{/if}

<style>
  .entete { display: flex; align-items: center; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
  .entete h2 { margin: 0; }
  .actions { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  .actions button { display: inline-flex; align-items: center; gap: 0.35rem; }
  .aide { color: var(--texte-doux); font-size: 0.9rem; margin: 0.8rem 0; }
  .aide :global(svg) { vertical-align: -0.15em; }
  kbd {
    font: inherit; font-size: 0.85em; padding: 0 0.3em; border: 1px solid var(--bordure);
    border-bottom-width: 2px; border-radius: 4px; background: var(--surface);
  }
  .lecteur { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); margin: 0; }
  .bandeau {
    display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap; padding: 0.6rem 0.8rem; border-radius: var(--rayon, 10px);
    background: color-mix(in srgb, var(--encre) 9%, var(--surface)); border: 1px solid color-mix(in srgb, var(--encre) 25%, transparent);
    font-size: 0.9rem;
  }
  .nouvelle { display: flex; align-items: end; gap: 0.5rem; flex-wrap: wrap; margin: 0.6rem 0 1rem; }
  .nouvelle label { display: grid; gap: 0.25rem; font-size: 0.9rem; flex: 1 1 18rem; max-width: 26rem; }
  .nouvelle input { font: inherit; padding: 0.4rem 0.5rem; }

  .categories { display: grid; gap: 0.9rem; }
  .categorie {
    background: var(--surface); border: 1px solid var(--bordure); border-radius: var(--rayon, 10px);
    box-shadow: var(--ombre); overflow: clip; transition: opacity var(--vitesse, 0.15s);
  }
  .categorie.tiree, li.tiree { opacity: 0.45; }
  .categorie.avant { box-shadow: 0 -3px 0 var(--encre), var(--ombre); }
  .categorie.apres { box-shadow: 0 3px 0 var(--encre), var(--ombre); }
  header {
    display: flex; align-items: center; gap: 0.5rem; padding: 0.45rem 0.6rem 0.45rem 0.4rem;
    background: color-mix(in srgb, var(--encre) 7%, var(--surface)); border-bottom: 1px solid var(--bordure);
  }
  h3 { margin: 0; font-size: 0.8rem; letter-spacing: 0.06em; text-transform: uppercase; min-width: 0; }
  button.nom-rubrique {
    display: inline-flex; align-items: center; gap: 0.4rem; max-width: 100%;
    padding: 0.2rem 0.35rem; border: 1px solid transparent; border-radius: 6px; background: transparent;
    box-shadow: none; transform: none; font: inherit; color: var(--encre-texte); cursor: text;
    overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  }
  button.nom-rubrique :global(svg) { opacity: 0; transition: opacity var(--vitesse, 0.15s); }
  button.nom-rubrique:hover:not(:disabled), button.nom-rubrique:focus-visible { border-color: var(--bordure); background: var(--surface); }
  button.nom-rubrique:hover :global(svg), button.nom-rubrique:focus-visible :global(svg) { opacity: 0.7; }
  .renommer input { font: inherit; font-size: 0.9rem; font-weight: 600; padding: 0.25rem 0.4rem; width: min(22rem, 60vw); }
  .nombre { color: var(--texte-doux); font-size: 0.82rem; white-space: nowrap; }
  .outils { margin-left: auto; display: inline-flex; align-items: center; gap: 0.3rem; flex-wrap: wrap; justify-content: flex-end; }
  button.icone {
    display: inline-grid; place-items: center; width: 1.9rem; height: 1.9rem; padding: 0;
    border-radius: 6px; color: var(--texte-doux);
  }
  button.icone:hover:not(:disabled) { color: var(--texte); }
  button.icone:disabled { opacity: 0.35; }
  .poignee {
    display: inline-grid; place-items: center; width: 1.5rem; height: 1.9rem; flex: none;
    color: var(--texte-doux); cursor: grab; border-radius: 5px;
  }
  .poignee:hover { background: color-mix(in srgb, var(--encre) 10%, transparent); color: var(--texte); }
  .poignee:active, .en-glisse, .en-glisse * { cursor: grabbing; }
  .poignee { touch-action: none; }
  .poignee.inactive { cursor: default; opacity: 0.4; }
  .en-glisse { user-select: none; }
  button.etoile {
    display: inline-grid; place-items: center; width: 1.7rem; height: 1.7rem; padding: 0; flex: none;
    border: 0; background: none; box-shadow: none; transform: none; color: var(--texte-doux); opacity: 0.45;
  }
  button.etoile:hover:not(:disabled) { opacity: 1; color: #d39b00; background: color-mix(in srgb, #f5b400 14%, transparent); }
  button.etoile.choisie { opacity: 1; color: #e0a800; }
  button.etoile.choisie :global(svg) { fill: currentColor; }
  button.etoile:disabled { opacity: 0.2; }
  .etiquette.defaut { background: color-mix(in srgb, #f5b400 22%, var(--surface)); color: var(--texte); }
  .confirmer {
    display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; padding: 0.55rem 0.8rem;
    background: color-mix(in srgb, var(--crayon) 8%, var(--surface)); border-bottom: 1px solid var(--bordure); font-size: 0.9rem;
  }
  .confirmer select { font: inherit; padding: 0.25rem 0.4rem; }

  ul { list-style: none; margin: 0; padding: 0; }
  li {
    display: flex; align-items: center; gap: 0.6rem; padding: 0.35rem 0.6rem 0.35rem 0.4rem;
    border-top: 1px solid color-mix(in srgb, var(--bordure) 60%, transparent);
  }
  li:first-child { border-top: 0; }
  li:hover { background: color-mix(in srgb, var(--encre) 4%, transparent); }
  /* Les outils s'effacent un peu tant qu'on ne vise pas la ligne : les noms ressortent. */
  li .outils { opacity: 0.62; transition: opacity var(--vitesse); }
  li:hover .outils, li:focus-within .outils { opacity: 1; }
  li.avant { box-shadow: inset 0 3px 0 var(--encre); }
  li.apres { box-shadow: inset 0 -3px 0 var(--encre); }
  li.ferme .nom, li.ferme .type { opacity: 0.6; }
  .nom { font-weight: 500; flex: 0 1 15rem; min-width: 9rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .type { color: var(--texte-doux); font-size: 0.88rem; flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .etiquette {
    margin-left: 0.4rem; padding: 0 0.4rem; border-radius: 999px; font-size: 0.75rem; font-weight: 500;
    background: var(--brume); color: var(--texte-doux);
  }
  select.deplacer { font: inherit; font-size: 0.85rem; padding: 0.2rem 0.3rem; max-width: 11rem; }
  .vide {
    margin: 0; padding: 0.9rem; text-align: center; color: var(--texte-doux); font-size: 0.9rem;
    border: 2px dashed transparent; border-radius: 8px;
  }
  .vide.survol { border-color: var(--encre); background: color-mix(in srgb, var(--encre) 6%, transparent); }
  .note { opacity: 0.7; font-size: 0.85rem; }

  /* Fenêtre étroite : les boutons passent sous le nom du compte. */
  @media (max-width: 760px) {
    li { flex-wrap: wrap; }
    li .type { flex-basis: calc(100% - 2.5rem); order: 3; margin-left: 2.1rem; }
    li .outils { order: 4; width: 100%; }
    .nom { flex: 1; }
  }
</style>

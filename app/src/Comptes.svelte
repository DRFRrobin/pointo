<script>
  // Gérer › Comptes : les comptes rangés par catégorie, comme dans la barre latérale. On crée,
  // renomme, supprime et réordonne les catégories, et on déplace les comptes (glisser-déposer
  // ou flèches, au clavier aussi). Tout est enregistré dans le fichier et s'annule par Ctrl+Z.
  import { onMount, tick } from "svelte";
  import {
    listeComptes, typesDeCompte, enregistrerCompte, fermerCompte, supprimerCompte,
    rangementComptes, rangerComptes, creerRubrique, renommerRubrique, supprimerRubrique, definirTriComptes,
  } from "./lib/api.js";
  import CompteFormulaire from "./CompteFormulaire.svelte";
  import Icone from "./Icone.svelte";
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
      !lectureSeule && { libelle: "Monter", icone: "chevron-haut", desactive: i === 0 && k === 0, action: () => decalerCompte(r, k, -1) },
      !lectureSeule && { libelle: "Descendre", icone: "chevron-bas", desactive: i === n - 1 && k === r.comptes.length - 1, action: () => decalerCompte(r, k, 1) },
      "-",
      !lectureSeule && { libelle: c.ferme ? "Rouvrir le compte" : "Fermer le compte", action: () => basculerFerme(c) },
      !lectureSeule && { libelle: "Supprimer", icone: "corbeille", danger: true, action: () => supprimer(c) },
    ], c.nom);
  }
  let comptes = $state([]);
  let types = $state([]);
  let rangement = $state({ tri: "manuel", rubriques: [] });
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

  async function action(f) {
    erreur = "";
    try {
      await f();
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
    });
  const basculerFerme = (c) => action(() => fermerCompte(c.id, !c.ferme));
  const supprimer = (c) => action(() => supprimerCompte(c.id));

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

  async function confirmerSuppression() {
    const { id, destination } = suppression;
    if (await action(async () => (rangement = await supprimerRubrique(id, destination)))) suppression = null;
  }

  const revenirAuManuel = () => action(() => definirTriComptes("manuel"));

  // --- Glisser-déposer ------------------------------------------------------------------------

  function debutGlisse(e, type, id) {
    if (lectureSeule) return e.preventDefault();
    glisse = { type, id };
    e.dataTransfer.effectAllowed = "move";
    e.dataTransfer.setData("text/plain", `${type}:${id}`);
  }

  function finGlisse() {
    glisse = null;
    cible = null;
  }

  const apres = (e) => {
    const b = e.currentTarget.getBoundingClientRect();
    return e.clientY > b.top + b.height / 2;
  };

  function survolCompte(e, c) {
    if (glisse?.type !== "compte") return;
    e.preventDefault();
    e.stopPropagation();
    cible = { type: "compte", id: c.id, apres: apres(e) };
  }

  function survolRubrique(e, r) {
    if (!glisse) return;
    e.preventDefault();
    if (glisse.type === "rubrique") cible = { type: "rubrique", id: r.id, apres: apres(e) };
    else if (!r.comptes.length) cible = { type: "vide", id: r.id };
  }

  function deposer(e) {
    e.preventDefault();
    const g = glisse, c = cible;
    finGlisse();
    if (!g || !c) return;
    if (g.type === "rubrique" && c.type === "rubrique") {
      const ids = rangement.rubriques.map((r) => r.id);
      const sans = ids.filter((id) => id !== g.id);
      let i = sans.indexOf(c.id) + (c.apres ? 1 : 0);
      if (c.id === g.id) return;
      deplacerRubrique(g.id, i);
    } else if (g.type === "compte" && c.type === "vide") {
      deplacerCompte(g.id, c.id, 0);
    } else if (g.type === "compte" && c.type === "compte" && c.id !== g.id) {
      const dest = rangement.rubriques.find((r) => r.comptes.some((x) => x.id === c.id));
      const sans = dest.comptes.filter((x) => x.id !== g.id);
      const i = sans.findIndex((x) => x.id === c.id) + (c.apres ? 1 : 0);
      deplacerCompte(g.id, dest.id, i);
    }
  }
</script>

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
    Les comptes sont rangés par catégorie, dans cet ordre, dans la barre latérale et sur l'Accueil.
    Faites glisser un compte ou une catégorie par sa poignée <Icone nom="poignee" taille="1em" />, ou utilisez les flèches.
    <kbd>Ctrl</kbd>+<kbd>Z</kbd> annule.
  </p>

  {#if rangement.tri !== "manuel"}
    <p class="bandeau" role="status">
      La barre latérale trie en ce moment les comptes {LIBELLES_TRI[rangement.tri]} dans chaque catégorie :
      l'ordre des comptes choisi ici s'applique avec « Ordre personnalisé ».
      <button class="mini" onclick={revenirAuManuel} disabled={lectureSeule}>Utiliser l'ordre personnalisé</button>
    </p>
  {/if}

  {#if nouvelleRubrique !== null}
    <form class="nouvelle" onsubmit={ajouterRubrique}>
      <label>Nom de la nouvelle catégorie
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={nouvelleRubrique} maxlength="60" placeholder="Par exemple : Cartes, Enfants, Comptes pro" autofocus
          onkeydown={(e) => e.key === "Escape" && (nouvelleRubrique = null)} />
      </label>
      <button type="submit" class="primaire" disabled={!nouvelleRubrique.trim()}>Créer</button>
      <button type="button" onclick={() => (nouvelleRubrique = null)}>Annuler</button>
    </form>
  {/if}

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="categories" ondrop={deposer} ondragover={(e) => glisse && e.preventDefault()}>
    {#each rangement.rubriques as r, i (r.id)}
      <section
        class="categorie"
        class:tiree={glisse?.type === "rubrique" && glisse.id === r.id}
        class:avant={cible?.type === "rubrique" && cible.id === r.id && !cible.apres}
        class:apres={cible?.type === "rubrique" && cible.id === r.id && cible.apres}
        aria-labelledby="rubrique-{r.id}"
        ondragover={(e) => survolRubrique(e, r)}
      >
        <header>
          <span
            class="poignee"
            draggable={!lectureSeule}
            ondragstart={(e) => debutGlisse(e, "rubrique", r.id)}
            ondragend={finGlisse}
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
                ondragover={(e) => survolCompte(e, c)}
                oncontextmenu={(e) => { if (!e.target.closest("select")) menuCompte(e, r, i, k, c); }}
              >
                <span
                  class="poignee"
                  draggable={!lectureSeule}
                  ondragstart={(e) => debutGlisse(e, "compte", c.id)}
                  ondragend={finGlisse}
                  title="Faire glisser pour déplacer le compte"
                  aria-hidden="true"
                ><Icone nom="poignee" /></span>
                <span class="nom">{c.nom}{#if c.ferme}<span class="etiquette">fermé</span>{/if}</span>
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
  .poignee:active { cursor: grabbing; }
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

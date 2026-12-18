<script>
  let { compte, types, courants, rubriques = [], onenregistrer, onannuler } = $props();
  let f = $state({ ...compte });

  const estCarte = $derived(f.type_compte === "carte_debit_differe");

  function changerType() {
    const t = types.find((t) => t.code === f.type_compte);
    if (t) f.groupe = t.groupe;
  }

  function soumettre(e) {
    e.preventDefault();
    onenregistrer({
      ...f,
      compte_lie: estCarte && f.compte_lie ? Number(f.compte_lie) : null,
      jour_prelevement: estCarte && f.jour_prelevement ? Number(f.jour_prelevement) : null,
    });
  }
</script>

<form class="carte" onsubmit={soumettre}>
  <h3>{f.id ? "Modifier le compte" : "Nouveau compte"}</h3>

  <!-- svelte-ignore a11y_autofocus -->
  <label>Nom <input bind:value={f.nom} required autofocus /></label>

  <label>Type
    <select bind:value={f.type_compte} onchange={changerType}>
      {#each types as t}<option value={t.code}>{t.libelle}</option>{/each}
    </select>
  </label>

  {#if rubriques.length}
    <label>Catégorie dans la barre latérale
      <select bind:value={f.rubrique_id}>
        {#if !f.id}<option value={null}>Selon le type de compte</option>{/if}
        {#each rubriques as r}<option value={r.id}>{r.nom}</option>{/each}
      </select>
    </label>
  {/if}

  {#if estCarte}
    <label>Compte courant prélevé
      <select bind:value={f.compte_lie} required>
        <option value={null}>— choisir —</option>
        {#each courants as c}<option value={c.id}>{c.nom}</option>{/each}
      </select>
    </label>
    <label>Jour de prélèvement (1 à 31)
      <input type="number" min="1" max="31" bind:value={f.jour_prelevement} required />
    </label>
  {/if}

  <div class="deux">
    <label>Solde d'ouverture <input bind:value={f.solde_ouverture} inputmode="decimal" required /></label>
    <label>Date d'ouverture <input type="date" min="1900-01-01" max="2100-12-31" bind:value={f.date_ouverture} required /></label>
  </div>

  <!-- L'essentiel tient en quatre champs ; le reste se remplit quand on veut. -->
  <details open={!!f.id}>
  <summary>Banque, devise, taux et notes (facultatif)</summary>
  <div class="suite">
  <label>Banque <input bind:value={f.banque} /></label>
  <label>Numéro de compte <input bind:value={f.numero} autocomplete="off" /></label>
  <label>Devise (code ISO, ex. EUR) <input bind:value={f.devise} maxlength="3" required /></label>
  <label>Taux d'intérêt annuel (%) <input bind:value={f.taux_interet} inputmode="decimal" /></label>
  <label>Plafond <input bind:value={f.plafond} inputmode="decimal" /></label>
  <label>Couleur <input type="color" value={f.couleur || "#1d3bd1"} oninput={(e) => (f.couleur = e.currentTarget.value)} /></label>
  <label>Notes <textarea bind:value={f.notes} rows="3"></textarea></label>
  </div>
  </details>

  <div class="boutons">
    <button type="submit" class="primaire">Enregistrer</button>
    <button type="button" onclick={onannuler}>Annuler</button>
  </div>
</form>

<style>
  form {
    display: grid;
    gap: 0.75rem;
    max-width: 32rem;
  }
  label {
    display: grid;
    gap: 0.25rem;
    font-size: 0.9rem;
  }
  input,
  select,
  textarea {
    font: inherit;
    padding: 0.4rem 0.5rem;
  }
  h3 { margin: 0; }
  .deux { display: grid; grid-template-columns: 1fr 1fr; gap: 0.75rem; }
  .suite { display: grid; gap: 0.75rem; padding-top: 0.75rem; }
  summary { cursor: pointer; color: var(--encre-texte); }
  .boutons {
    display: flex;
    gap: 0.75rem;
  }
</style>

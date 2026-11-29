// Interface provisoire : appelle les commandes Rust définies dans app/src-tauri/src/main.rs.
const { invoke } = window.__TAURI__.core;

function cellule(texte, classe) {
  const td = document.createElement("td");
  td.textContent = texte;
  if (classe) td.className = classe;
  if (texte.startsWith("-")) td.classList.add("negatif");
  return td;
}

async function demarrer() {
  document.getElementById("version").textContent = "v" + (await invoke("version"));
  const comptes = await invoke("accueil");
  const corps = document.querySelector("#comptes tbody");
  for (const c of comptes) {
    const tr = document.createElement("tr");
    tr.append(
      cellule(c.nom), cellule(c.type_compte),
      cellule(c.solde_actuel, "n"), cellule(c.solde_pointe, "n"), cellule(c.solde_a_venir, "n"),
    );
    corps.append(tr);
  }
}

demarrer().catch((e) => {
  document.querySelector("main").insertAdjacentHTML("beforeend", `<p class="negatif">Erreur : ${e}</p>`);
});

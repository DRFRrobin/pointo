// Pont vers les commandes Rust (app/src-tauri/src/main.rs). Hors de la fenêtre Tauri
// (par exemple `npm run dev` dans un navigateur), on renvoie des données factices.
const dansTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function appeler(commande, args) {
  if (dansTauri) {
    const { invoke } = window.__TAURI__.core;
    return invoke(commande, args);
  }
  return factice[commande];
}

const factice = {
  version: "dev",
  accueil: {
    groupes: [
      {
        titre: "Comptes courants",
        comptes: [
          {
            id: 1,
            nom: "Compte courant (factice)",
            type_compte: "Compte courant",
            devise: "EUR",
            solde_actuel: "684,81 €",
            solde_pointe: "704,80 €",
            solde_a_venir: "934,81 €",
            actuel_centimes: 68481,
          },
        ],
      },
    ],
    totaux: [{ devise: "EUR", actuel: "684,81 €", pointe: "704,80 €", a_venir: "934,81 €" }],
  },
};

export const version = () => appeler("version");
export const accueil = () => appeler("accueil");

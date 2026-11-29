// Pont vers les commandes Rust (app/src-tauri/src/main.rs). Hors de la fenêtre Tauri
// (par exemple `npm run dev` dans un navigateur), on renvoie des données factices.
const dansTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function appeler(commande, args) {
  if (dansTauri) {
    return window.__TAURI__.core.invoke(commande, args);
  }
  if (commande in factice) return structuredClone(factice[commande]);
  throw new Error(`« ${commande} » n'est disponible que dans l'application Pointo.`);
}

const comptesFactices = [
  {
    id: 1, nom: "Compte courant (factice)", type_compte: "compte_courant", libelle_type: "Compte courant",
    banque: "", numero: "", numero_masque: "", devise: "EUR", solde_ouverture: "1 500,00",
    date_ouverture: "2026-11-01", taux_interet: "", plafond: "", compte_lie: null,
    jour_prelevement: null, groupe: "courants", couleur: "", notes: "", ferme: false,
  },
];

const factice = {
  version: "dev",
  etat_fichier: { ouvert: true, nom: "Aperçu navigateur", chemin: null, lecture_seule: false, occupant: null, demo: true },
  fichiers_recents: [],
  liste_comptes: comptesFactices,
  types_de_compte: [
    { code: "compte_courant", libelle: "Compte courant", groupe: "courants" },
    { code: "livret_a", libelle: "Livret A", groupe: "epargne" },
  ],
  accueil: {
    groupes: [
      {
        titre: "Comptes courants",
        comptes: [
          { id: 1, nom: "Compte courant (factice)", type_compte: "Compte courant", devise: "EUR",
            solde_actuel: "684,81 €", solde_pointe: "704,80 €", solde_a_venir: "934,81 €", actuel_centimes: 68481 },
        ],
      },
    ],
    totaux: [{ devise: "EUR", actuel: "684,81 €", pointe: "704,80 €", a_venir: "934,81 €" }],
  },
};

export const version = () => appeler("version");
export const accueil = () => appeler("accueil");
export const etatFichier = () => appeler("etat_fichier");
export const fichiersRecents = () => appeler("fichiers_recents");
export const nouveauFichier = (chemin) => appeler("nouveau_fichier", { chemin });
export const ouvrirFichier = (chemin, forcer = false) => appeler("ouvrir_fichier", { chemin, forcer });
export const ouvrirDemo = () => appeler("ouvrir_demo");
export const fermerFichier = () => appeler("fermer_fichier");
export const typesDeCompte = () => appeler("types_de_compte");
export const listeComptes = () => appeler("liste_comptes");
export const enregistrerCompte = (compte) => appeler("enregistrer_compte", { compte });
export const fermerCompte = (id, ferme) => appeler("fermer_compte", { id, ferme });
export const supprimerCompte = (id) => appeler("supprimer_compte", { id });

const FILTRE = [{ name: "Fichier de comptes Pointo", extensions: ["pointo"] }];

/** Boîte « Enregistrer sous » ; renvoie le chemin choisi ou null. */
export async function choisirNouveauFichier() {
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.save({ title: "Nouveau fichier de comptes", defaultPath: "Mes comptes.pointo", filters: FILTRE });
}

/** Boîte « Ouvrir » ; renvoie le chemin choisi ou null. */
export async function choisirFichierExistant() {
  if (!dansTauri) return null;
  return window.__TAURI__.dialog.open({ title: "Ouvrir un fichier de comptes", multiple: false, filters: FILTRE });
}

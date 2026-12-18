<script>
  // Petites icônes au trait (24 × 24, couleur du texte) pour la barre latérale et la barre du
  // haut. Dessinées ici : aucune police d'icônes à charger.
  let { nom, taille = "1.15em", plein = false } = $props();

  const TRACES = {
    accueil: "M3 11.5 12 4l9 7.5M5.5 9.5V20h5v-5.5h3V20h5V9.5",
    apparence: "M12 3.5a8.5 8.5 0 1 0 0 17c1.2 0 1.8-.9 1.8-1.8 0-1.3-1.1-1.6-1.1-2.7 0-1 .8-1.7 1.8-1.7h2.2a3.8 3.8 0 0 0 3.8-3.8c0-3.9-3.8-7-8.5-7zM7.5 11.5h.01M9.5 7.5h.01M14.5 7.5h.01",
    journal: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 8v4.5l3 2",
    donnees: "M12 4c4.4 0 7.5 1.3 7.5 2.8v10.4c0 1.5-3.1 2.8-7.5 2.8s-7.5-1.3-7.5-2.8V6.8C4.5 5.3 7.6 4 12 4zM4.5 6.8c0 1.5 3.1 2.8 7.5 2.8s7.5-1.3 7.5-2.8M4.5 12c0 1.5 3.1 2.8 7.5 2.8s7.5-1.3 7.5-2.8",
    registre: "M5 4h14v16H5zM8.5 8h7M8.5 12h7M8.5 16h4",
    echeancier: "M4 6h16v14H4zM4 10h16M8.5 3.5v4M15.5 3.5v4M8 14h2M12 14h2M16 14h0.01M8 17h2",
    rapports: "M4 20V4M4 20h16M8 16v-5M12 16V8M16 16v-3M20 16V6",
    budgets: "M12 3a9 9 0 1 0 9 9h-9zM14.5 3.4A9 9 0 0 1 20.6 9.5H14.5z",
    assistant: "M4 5h16v11H9l-5 4zM8 9h8M8 12h5",
    cadenas: "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3M12 14.5v2.5",
    placements: "M3 17l5-5 4 4 8-8M15 8h5v5",
    import: "M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19h14",
    rapprochement: "M4 7h16M4 12h10M4 17h7M15.5 16.5l2 2 3.5-4",
    gerer: "M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4",
    comptes: "M3.5 7.5h17v11h-17zM3.5 7.5l2-3h13l2 3M16 13h2",
    precedent: "M15 5 8 12l7 7",
    suivant: "M9 5l7 7-7 7",
    recherche: "M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.5 15.5 20 20",
    plus: "M12 5v14M5 12h14",
    reduire: "M14 6l-6 6 6 6M19 6v12",
    deplier: "M10 6l6 6-6 6M5 6v12",
    categories: "M4 5h7v7H4zM13 5h7v7h-7zM4 14h7v6H4zM13 14h7v6h-7z",
    regles: "M5 6h14M5 12h9M5 18h5M16 15l3 3-3 3",
    devises: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM15 9.2a3.4 3.4 0 1 0 0 5.6M8 11h5M8 13h5",
    exports: "M12 15V4M7.5 8.5 12 4l4.5 4.5M5 14v6h14v-6",
    fermer: "M6 6l12 12M18 6 6 18",
    enregistrer: "M5 4h11.5L20 7.5V20H5zM8.5 4v4.5h6.5V4M8 20v-6h8v6",
    chevron: "M7 10l5 5 5-5",
    quitter: "M14 4H5v16h9M10 12h10M16.5 8.5 20 12l-3.5 3.5",
    "tout-en-haut": "M5 4.5h14M12 20V9M7 13.5 12 8.5l5 5",
    "tout-en-bas": "M5 19.5h14M12 4v11M7 10.5l5 5 5-5",
    aujourdhui: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 10.5a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3z",
    "aller-date": "M4 6h16v14H4zM4 10h16M8.5 3.5v4M15.5 3.5v4M10 13.5l3 2.5-3 2.5",
    // Assistant (onglet « Questions »).
    crayon: "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4",
    corbeille: "M4.5 6.5h15M9.5 6.5V4.5h5v2M6.5 6.5l1 13h9l1-13M10 10.5v5.5M14 10.5v5.5",
    copier: "M9 9h11v11H9zM5 15H4V4h11v1",
    coche: "M5 12.5l4.5 4.5L19 7.5",
    regenerer: "M19.5 12a7.5 7.5 0 1 1-2.2-5.3M19.5 4v4.5H15",
    "nouvelle-discussion": "M12 4.5H5.5v14h14V12M17.5 3.5l3 3-7.5 7.5H10V11z",
    telephone: "M7.5 3h9a1.5 1.5 0 0 1 1.5 1.5v15a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19.5v-15A1.5 1.5 0 0 1 7.5 3zM10.5 18h3",
    trombone: "M19 11.5l-7 7a4.6 4.6 0 0 1-6.5-6.5l7.5-7.5a3 3 0 0 1 4.3 4.3l-7.5 7.4a1.5 1.5 0 0 1-2.1-2.1l6.8-6.8",
    envoyer: "M12 19V5M6 11l6-6 6 6",
    stop: "M7.5 7.5h9v9h-9z",
    "fleche-bas": "M12 5v14M6 13l6 6 6-6",
    annuler: "M9 7 4.5 11.5 9 16M4.5 11.5H15a4.5 4.5 0 0 1 0 9h-2",
    document: "M6 3.5h8l4 4v13H6zM14 3.5v4h4M9 12h6M9 15h6M9 18h4",
    ticket: "M6 3.5h12v17l-2-1.5-2 1.5-2-1.5-2 1.5-2-1.5-2 1.5zM9 8h6M9 11.5h6M9 15h3",
    etincelle: "M12 3.5l1.9 5.1 5.1 1.9-5.1 1.9L12 17.5l-1.9-5.1L5 10.5l5.1-1.9zM18.5 16l.8 2 2 .8-2 .8-.8 2-.8-2-2-.8 2-.8z",
    main: "M9 11V5.5a1.5 1.5 0 0 1 3 0V10M12 10V4.5a1.5 1.5 0 0 1 3 0V10M15 10V6a1.5 1.5 0 0 1 3 0v7.5a6.5 6.5 0 0 1-12.2 3.1L4 13a1.6 1.6 0 0 1 2.6-1.8L9 13.5",
    eclair: "M13 3 5 13.5h6L10 21l8-10.5h-6z",
    muet: "M4 5h16v11H9l-5 4zM4 4l16 16",
    "chevron-bas": "M6 9.5l6 6 6-6",
    oeil: "M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12zM12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z",
    // Rangement des comptes (barre latérale, Gérer › Comptes).
    trier: "M7 4v16M3.5 16.5 7 20l3.5-3.5M17 20V4M13.5 7.5 17 4l3.5 3.5",
    etoile: "M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.3-4.1 5.9-.9z",
    poignee: "M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01",
    "chevron-haut": "M6 14.5l6-6 6 6",
    info: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 11v5M12 8h.01",
    alerte: "M12 4.5 20.5 19h-17zM12 10v4M12 16.5h.01",
    depense: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM8 12h8",
    recette: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM8 12h8M12 8v8",
    virement: "M4 8.5h14M14.5 5 18 8.5 14.5 12M20 15.5H6M9.5 12 6 15.5 9.5 19",
    reglages: "M10.5 5.8L10.6 3.1L13.4 3.1L13.5 5.8L15.3 6.5L17.3 4.7L19.3 6.7L17.5 8.7L18.2 10.5L20.9 10.6L20.9 13.4L18.2 13.5L17.5 15.3L19.3 17.3L17.3 19.3L15.3 17.5L13.5 18.2L13.4 20.9L10.6 20.9L10.5 18.2L8.7 17.5L6.7 19.3L4.7 17.3L6.5 15.3L5.8 13.5L3.1 13.4L3.1 10.6L5.8 10.5L6.5 8.7L4.7 6.7L6.7 4.7L8.7 6.5zM12 9.2a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6z",
    aide: "M9 9a3 3 0 1 1 4.2 2.7c-.8.4-1.2 1-1.2 1.8v.5M12 17.5h.01",
    retablir: "M15 7l4.5 4.500L15 16M19.5 11.500H9a4.5 4.5 0 0 0 0 9h2",
    clavier: "M3.5 6.500h17v11h-17zM7 10h.01M10.5 10h.01M14 10h.01M17 10h.01M8 14h8",
    visite: "M8 5.500v13l10.5-6.500z",
    dossier: "M3.5 6.500h6l2 2h9v10h-17z",
    outil: "M14.5 6.5a4 4 0 0 0 5 5L12 19a2.1 2.1 0 0 1-3-3l7.5-7.5zM14.5 6.5l3-3 3 3-3 3",
  };
</script>

<svg
  class="icone-svg"
  viewBox="0 0 24 24"
  width={taille}
  height={taille}
  fill={plein ? "currentColor" : "none"}
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
><path d={TRACES[nom] ?? ""} /></svg>

<style>
  .icone-svg { flex: none; display: inline-block; vertical-align: -0.15em; }
</style>

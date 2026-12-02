<script>
  // Petites icônes au trait (24 × 24, couleur du texte) pour la barre latérale et la barre du
  // haut. Dessinées ici : aucune police d'icônes à charger.
  let { nom, taille = "1.15em" } = $props();

  const TRACES = {
    accueil: "M3 11.5 12 4l9 7.5M5.5 9.5V20h5v-5.5h3V20h5V9.5",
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
    "tout-en-haut": "M5 4.5h14M12 20V9M7 13.5 12 8.5l5 5",
    "tout-en-bas": "M5 19.5h14M12 4v11M7 10.5l5 5 5-5",
    aujourdhui: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 10.5a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3z",
    "aller-date": "M4 6h16v14H4zM4 10h16M8.5 3.5v4M15.5 3.5v4M10 13.5l3 2.5-3 2.5",
  };
</script>

<svg
  class="icone-svg"
  viewBox="0 0 24 24"
  width={taille}
  height={taille}
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
><path d={TRACES[nom] ?? ""} /></svg>

<style>
  .icone-svg { flex: none; display: inline-block; vertical-align: -0.15em; }
</style>

<script>
  import { onMount } from "svelte";
  import { reprendre as reprendreEnvoiTelephone } from "./lib/telephone.svelte.js";
  import { resumeComptes, definirTriComptes, actualiserTauxBce, version, demarragePret, verifierMiseAJour, installerMiseAJour, rechercherMajModuleOcr, mettreAJourModuleOcr, traiterEcheances, echeancesAVenir, planifierRappels, etatFichier, etatChiffrement, fermerFichier, enregistrerFichier, enregistrerCopie, choisirCopieFichier, enregistrerEtQuitter, ecouterFermeturePourMaj, ecouterVerrouPerdu, ouvrirFichier, erreurLancement, ouvertureEnCours, ecouterOuvertureExterne, etatAnnuler, annuler, refaire, listeBrouillons, ecouterBrouillons, fichierProtegeEnAttente, etatRessources, ecouterRessources } from "./lib/api.js";
  import { erreurProtege } from "./lib/chiffrement.js";
  import { suiviInactivite } from "./lib/verrouillage.js";
  import { chargement } from "./lib/chargement.svelte.js";
  import AValider from "./AValider.svelte";
  import ActionsMcp from "./ActionsMcp.svelte";
  import Bienvenue from "./Bienvenue.svelte";
  import Accueil from "./Accueil.svelte";
  import Registre from "./Registre.svelte";
  import { chargerEcran, prechargerEcrans } from "./lib/ecrans.js";
  import DemandeMotDePasse from "./DemandeMotDePasse.svelte";
  import { fly, slide } from "svelte/transition";
  import Guide from "./Guide.svelte";
  import Visite from "./Visite.svelte";
  import Chargement from "./Chargement.svelte";
  import { enregistrerZoneNotifs } from "./lib/notifs.js";
  import { appliquer, duree } from "./lib/reglages.svelte.js";
  import { compteActif, demander } from "./lib/compteActif.svelte.js";
  import BarreLaterale from "./BarreLaterale.svelte";
  import Palette from "./Palette.svelte";
  import Raccourcis from "./Raccourcis.svelte";
  import Annonces from "./Annonces.svelte";
  import { annoncer, brancherAnnuler } from "./lib/annonces.svelte.js";
  import { appareil } from "./lib/appareil.svelte.js";
  import BarreBas from "./BarreBas.svelte";
  import { PAGES_PARAMETRES, reglagesVisibles } from "./lib/parametres.js";
  import { RUBRIQUES } from "./lib/guide.js";
  import { ecranDisponible, rubriqueDisponible } from "./lib/enLigne.js";
  import Icone from "./Icone.svelte";
  import BoutonsFenetre from "./BoutonsFenetre.svelte";
  import { versionWeb } from "./lib/web.js";
  import { menuFenetreAuClic, suivreHauteurBandeau } from "./lib/bandeauModal.js";
  import { zoneDefilement, defilementClavier } from "./lib/defilement.js";
  import { ouvrirMenu, fermerMenu, menuContextuel, texteSelectionne, copierTexte } from "./lib/menuContextuel.svelte.js";
  import { champEditable } from "./lib/menuContextuel.js";
  import { brancherAssistant, nouvelle as nouvelleDiscussion, chat } from "./lib/discussion.svelte.js";
  import { t } from "./lib/traduction.js";
  import { HORIZON, composerRappels } from "./lib/rappels.js";
  import { reglages } from "./lib/reglages.svelte.js";
  import { appliquerAffichageLeger } from "./lib/ressources.js";
  import { nouvelHistorique, visiter, remplacer, reculer, avancer, courante, peutReculer, peutAvancer } from "./lib/historique.js";

  appliquer();
  // Affichage léger sur un PC modeste ou quand la mémoire libre devient rare (ressources.rs).
  if (!versionWeb) etatRessources().then(appliquerAffichageLeger).catch(() => {});
  ecouterRessources(appliquerAffichageLeger);

  // Les grandes zones (barre latérale, Ctrl+1 à Ctrl+7, dans cet ordre de raccourcis) et les
  // réglages occasionnels rangés sous « Gérer ». Les comptes eux-mêmes sont listés dans la barre.
  const RACCOURCIS = ["accueil", "registre", "import", "rapprochement", "echeances", "rapports", "budgets"];
  // Même ordre que les raccourcis Ctrl+1 à Ctrl+7 ; `debut` ouvre un groupe (tenir, puis comprendre).
  const ZONES = [
    ["accueil", "Accueil", "accueil"],
    ["import", "Importer un relevé", "import", true],
    ["rapprochement", "Rapprochements", "rapprochement"],
    ["echeances", "Échéancier", "echeancier"],
    ["rapports", "Rapports", "rapports", true],
    ["budgets", "Budgets", "budgets"],
    ["placements", "Placements", "placements"],
    ["assistant", "Questions", "assistant"],
  ].filter(([c]) => ecranDisponible(c, versionWeb)).map(([c, l, i, debut]) => [c, l, i, RACCOURCIS.includes(c) ? `Ctrl+${RACCOURCIS.indexOf(c) + 1}` : null, debut]);
  const GERER = [
    ["comptes", "Comptes", "comptes"],
    ["categories", "Catégories et tiers", "categories"],
    ["regles", "Règles", "regles"],
    ["taux", "Devises", "devises"],
    ["exports", "Exports et sauvegardes", "exports"],
    ["chiffrement", "Chiffrement", "cadenas"],
  ].filter(([c]) => ecranDisponible(c, versionWeb));
  const LIBELLES = Object.fromEntries([
    ...ZONES.map(([c, l]) => [c, l]),
    ...GERER.map(([c, l]) => [c, l]),
    ["registre", "Registre"],
    ["parametres", "Paramètres"],
  ]);

  // Barre latérale : complète, réduite à des icônes (réglage, ou fenêtre moyenne), ou tiroir
  // (fenêtre étroite, ouvert par le bouton menu).
  let largeur = $state(typeof window === "undefined" ? 1400 : window.innerWidth);
  // En ligne, une tablette tenue droite a aussi la barre du bas : pas de survol pour déplier la barre latérale.
  const etroite = $derived(largeur < 760 || appareil.volet);
  const reduite = $derived(!etroite && (reglages.barre === "icones" || (largeur < 1100 && !appareil.tactile)));
  let tiroirOuvert = $state(false);
  $effect(() => {
    if (!etroite) tiroirOuvert = false;
  });

  // Historique façon navigateur : Précédent / Suivant, Alt+← / Alt+→, boutons de la souris.
  let historique = $state(nouvelHistorique({ onglet: "accueil", compte: null, params: null }));
  let params = $state(null); // paramètres de l'écran courant (rapport ouvert…)
  let sens = $state(0); // dernier déplacement : -1 Précédent, 1 Suivant, 0 direct (animation)

  // Paramètres : l'écran d'où on vient, pour y revenir (bouton Retour, Échap, ⚙ à nouveau).
  let avantParametres = $state({ onglet: "accueil", params: null });
  function aller(o, p = null) {
    // Pointo en ligne : un écran absent (raccourci, lien) mène à la page qui dit où le trouver.
    if (!ecranDisponible(o, versionWeb)) return aller("parametres", { page: "application" });
    if (o === "parametres" && onglet !== "parametres") avantParametres = { onglet, params };
    onglet = o;
    params = p;
    sens = 0;
    tiroirOuvert = false;
    historique = visiter(historique, { onglet: o, compte: o === "registre" ? compteActif.id : null, params: p });
  }

  function fermerParametres() {
    if (onglet !== "parametres") return;
    const { onglet: o, params: p } = fichier?.ouvert ? avantParametres : { onglet: "accueil", params: null };
    aller(o === "parametres" ? "accueil" : o, p);
  }
  // Libellé du bouton Retour des Paramètres : l'écran où il ramène.
  const retourParametres = $derived.by(() => {
    if (!fichier?.ouvert) return "Retour au démarrage";
    const o = avantParametres.onglet;
    const nom = o === "parametres" ? "Accueil" : LIBELLES[o];
    return nom ? `Retour : ${nom}` : "Retour";
  });

  function appliquerEtape(e) {
    if (e.compte != null) compteActif.id = e.compte;
    onglet = e.onglet;
    params = e.params ?? null;
  }
  function precedent() {
    if (!peutReculer(historique)) return;
    sens = -1;
    historique = reculer(historique);
    appliquerEtape(courante(historique));
  }
  function suivant() {
    if (!peutAvancer(historique)) return;
    sens = 1;
    historique = avancer(historique);
    appliquerEtape(courante(historique));
  }
  // Le compte change dans le registre (liste de l'en-tête) : l'étape courante suit, sans en
  // ajouter une.
  $effect(() => {
    const id = compteActif.id;
    const e = courante(historique);
    if (onglet === "registre" && e?.onglet === "registre" && e.compte !== id) {
      historique = remplacer(historique, { ...e, compte: id });
    }
  });

  /** Accueil, barre latérale, Ctrl+K : un clic sur un compte ouvre son registre. */
  function ouvrirCompte(id) {
    compteActif.id = id;
    aller("registre");
  }

  // Résumé des comptes (barre latérale, badge de l'Échéancier), rechargé à chaque modification.
  let resume = $state(null);
  async function chargerResume() {
    if (!fichier?.ouvert) {
      resume = null;
      return;
    }
    try {
      resume = await resumeComptes();
    } catch {
      // La barre garde les derniers soldes connus.
    }
  }
  // Tri des comptes de la barre latérale : enregistré dans le fichier, il le suit d'un PC à l'autre.
  async function changerTri(tri) {
    if (resume) resume.tri = tri;
    try {
      await definirTriComptes(tri);
    } catch {
      // Fichier en lecture seule : le tri n'est pas enregistré, la barre revient à l'ancien.
    }
    modifie();
  }
  $effect(() => {
    rafraichir;
    fichier?.ouvert;
    fichier?.chemin;
    chargerResume();
  });

  // Ctrl+K : aller à un écran, un compte, une action, ou retrouver une opération.
  let paletteOuverte = $state(false);
  const nomCompteActif = $derived(
    resume?.groupes.flatMap((g) => g.comptes).find((c) => c.id === compteActif.id)?.nom ?? null,
  );
  const entreesPalette = $derived.by(() => {
    const comptes = resume?.groupes.flatMap((g) => g.comptes) ?? [];
    const MOTS_ECRANS = {
      echeances: "echeance facture abonnement loyer calendrier prelevement recurrent", rapports: "graphique statistique camembert analyse",
      budgets: "limite plafond enveloppe objectif epargne", assistant: "ia intelligence artificielle chat question claude aide", placements: "titre action bourse pea plus-value dividende",
      import: "ofx qif csv xlsx banque releve money mny telecharger", rapprochement: "pointer releve banque equilibrer ecart", registre: "operations journal compte",
      comptes: "compte banque livret fermer supprimer ordre defaut", categories: "categorie tiers fusionner renommer commercant", regles: "regle automatique classer affectation",
      taux: "devise taux change dollar bce euro", exports: "exporter csv excel sauvegarde restaurer archive zip copie", chiffrement: "mot de passe proteger securite cle crypter",
      parametres: "reglages options preferences configuration", accueil: "tableau de bord resume",
    };
    const ecrans = [...ZONES.map(([c, l, i, r]) => [c, l, r, i]), ["registre", "Registre", "Ctrl+2", "registre"], ...GERER.map(([c, l, i]) => [c, l, null, i]), ["parametres", "Paramètres", null, "reglages"]]
      .map(([c, l, r, i]) => ({ cle: `ecran:${c}`, groupe: "Aller à", libelle: l, raccourci: r, icone: i, mots: MOTS_ECRANS[c], faire: () => aller(c) }));
    const ecrit = !fichier?.lecture_seule;
    const actions = [
      ...(ecrit ? creations(nomCompteActif).map((x) => ({ ...x, groupe: "Actions" })) : []),
      ...(ecrit ? comptes.map((c) => ({ cle: `rapprocher:${c.id}`, surRecherche: true, groupe: "Actions", libelle: `Rapprocher ${c.nom}`, icone: "rapprochement", mots: "releve pointer equilibrer", faire: () => { compteActif.id = c.id; demander("rapprocher"); aller("registre"); } })) : []),
      ...(ecrit ? [{ cle: "action:annuler", surRecherche: true, groupe: "Actions", libelle: "Annuler la dernière modification", icone: "annuler", raccourci: "Ctrl+Z", mots: "defaire revenir erreur", faire: () => defaire(annuler) }] : []),
      ...entreesFichier().filter((x) => x !== "-" && !x.desactive).map((x) => ({ cle: `fichier:${x.icone}`, surRecherche: true, groupe: "Fichier", libelle: x.libelle, icone: x.icone, raccourci: x.raccourci, mots: x.icone === "enregistrer" || x.icone === "copier" ? "fichier sauvegarder copie" : "fichier sortir", faire: x.action })),
      { cle: "action:guide", surRecherche: true, groupe: "Aide", libelle: "Ouvrir le guide", icone: "aide", mots: "aide mode emploi documentation", raccourci: "F1", faire: () => ouvrirGuide() },
      { cle: "action:raccourcis", surRecherche: true, groupe: "Aide", libelle: "Raccourcis clavier", icone: "clavier", mots: "aide touche clavier ctrl", raccourci: "?", faire: () => (raccourcisOuverts = true) },
      { cle: "action:visite", surRecherche: true, groupe: "Aide", libelle: "Visite guidée", icone: "visite", mots: "aide decouvrir debuter", faire: lancerVisite },
    ];
    const rapports = [
      ["ou-va", "Où va mon argent"], ["mensuel", "Évolution mois par mois"], ["revenus", "Revenus et dépenses"],
      ["tiers", "Qui je paie"], ["patrimoine", "Évolution du patrimoine"], ["prevision", "Prévision de trésorerie"],
    ].map(([id, l]) => ({ cle: `rapport:${id}`, surRecherche: true, groupe: "Rapports", libelle: l, icone: "rapports", mots: "rapport graphique statistique", faire: () => aller("rapports", { rapport: id }) }));
    const pages = Object.fromEntries(PAGES_PARAMETRES.map((p) => [p.id, p]));
    const reglagesTrouvables = reglagesVisibles(versionWeb).map((r) => ({
      cle: `reglage:${r.libelle}`, surRecherche: true, groupe: "Réglages", libelle: r.libelle, detail: r.detail, icone: pages[r.page]?.icone, mots: `reglage parametre ${r.mots}`,
      faire: () => aller("parametres", { page: r.page, ancre: r.ancre ?? "" }),
    }));
    const aides = RUBRIQUES.filter((r) => rubriqueDisponible(r.id, versionWeb)).map((r) => ({ cle: `guide:${r.id}`, surRecherche: true, groupe: "Guide", libelle: r.titre, icone: "aide", mots: "aide comment", faire: () => ouvrirGuide(r.id) }));
    return [
      ...actions,
      ...ecrans,
      ...comptes.map((c) => ({ cle: `compte:${c.id}`, surRecherche: true, groupe: "Comptes", libelle: c.nom, detail: c.libelle_type, icone: "comptes", montant: c.solde_actuel, negatif: c.actuel_centimes < 0, mots: "compte", faire: () => ouvrirCompte(c.id) })),
      ...rapports,
      ...reglagesTrouvables,
      ...aides,
    ];
  });

  /** Tout ce qu'on peut créer, au même endroit : bouton « Nouveau », Ctrl+K et Accueil. */
  function saisir(mode = null) {
    demander("saisie", mode ?? true);
    aller("registre");
  }
  const creations = (nomCompte = null) => [
    { cle: "action:saisie", libelle: nomCompte ? `Nouvelle opération dans ${nomCompte}` : "Nouvelle opération", icone: "plus", raccourci: versionWeb ? null : "Ctrl+N", mots: "saisir depense recette ajouter creer", faire: () => saisir() },
    { cle: "action:virement", libelle: "Nouveau virement", icone: "virement", mots: "transfert entre comptes beneficiaire externe personne", faire: () => saisir("virement") },
    ...(versionWeb ? [] : [
      { cle: "action:ticket", libelle: "Lire un ticket ou une facture…", icone: "ticket", mots: "photo pdf recu justificatif cheque scanner", faire: () => { demander("tickets"); aller("registre"); } },
      { cle: "action:import", libelle: "Importer un relevé", icone: "import", mots: "ofx qif csv banque", faire: () => aller("import") },
    ]),
    { cle: "action:echeance", libelle: "Nouvelle échéance", icone: "echeancier", mots: "facture abonnement loyer recurrent", faire: () => { demander("nouvelle-echeance"); aller("echeances"); } },
    { cle: "action:objectif", libelle: "Nouvel objectif d'épargne", icone: "budgets", mots: "epargner economiser cible projet", faire: () => { demander("nouvel-objectif"); aller("budgets"); } },
    { cle: "action:compte", libelle: "Nouveau compte", icone: "comptes", mots: "creer livret", faire: () => { demander("nouveau-compte"); aller("comptes"); } },
  ];
  let boutonNouveau = $state(null);
  const menuNouveauOuvert = $derived(menuContextuel.ouvert && menuContextuel.titre === "Nouveau");
  let fermerNouveau = false;
  function ouvrirMenuNouveau() {
    if (fermerNouveau) {
      fermerNouveau = false;
      return fermerMenu(true);
    }
    const [operation, virement, ...autres] = creations().map((x) => ({ libelle: x.libelle, icone: x.icone, raccourci: x.raccourci, action: x.faire }));
    menuSous(boutonNouveau, [
      { libelle: "Dépense", icone: "depense", raccourci: operation.raccourci, action: () => saisir("depense") },
      { libelle: "Recette", icone: "recette", action: () => saisir("recette") },
      { ...virement, libelle: "Virement" },
      "-",
      ...autres,
    ], "Nouveau");
  }
  /** Menu ouvert juste sous un bouton de la barre du haut. */
  function menuSous(bouton, entrees, titre) {
    const r = bouton.getBoundingClientRect();
    const y = r.top > innerHeight / 2 ? r.top - 4 : r.bottom + 4; // barre du bas : au-dessus
    ouvrirMenu({ preventDefault() {}, stopPropagation() {}, clientX: r.left, clientY: y, target: bouton }, entrees, titre);
  }
  // Pointo en ligne, au doigt : le geste « retour » ferme ce qui est ouvert, puis revient à l'écran
  // précédent, au lieu de quitter la page. Le navigateur ignore une étape ajoutée avant un toucher.
  let retourPret = false;
  function preparerRetour() {
    if (!appareil.tactile || retourPret) return;
    retourPret = true;
    history.pushState({ pointo: true }, "");
  }
  function gesteRetour() {
    if (!retourPret) return;
    retourPret = false;
    const modale = [...document.querySelectorAll("dialog[open]")].at(-1);
    if (modale) modale.requestClose ? modale.requestClose() : modale.close();
    else if (menuContextuel.ouvert) fermerMenu(true);
    else if (document.querySelector(".volet-saisie.ouvert")) document.querySelector(".tete-volet button")?.click();
    else if (tiroirOuvert) tiroirOuvert = false;
    else if (guideOuvert) guideOuvert = false;
    else if (fichier?.ouvert && peutReculer(historique)) precedent();
    else return history.back();
    preparerRetour();
  }
  let raccourcisOuverts = $state(false);

  function ouvrirOperation(o) {
    compteActif.id = o.compte_id;
    demander("operation", o.id);
    aller("registre");
  }

  let defile = $state(false);
  // Fichier protégé ouvert par Windows (double-clic) pendant qu'un autre est ouvert.
  let protegeExterne = $state(null);
  // Le mot de passe demandé sert à reprendre la main sur un fichier occupé ailleurs.
  let protegeForcer = $state(false);
  let boutonMenu = $state(null);
  // Boutons latéraux de la souris (3 = précédent, 4 = suivant).
  function boutonSouris(e) {
    if (!fichier?.ouvert) return;
    if (e.button === 3) {
      e.preventDefault();
      precedent();
    } else if (e.button === 4) {
      e.preventDefault();
      suivant();
    }
  }
  function clicAilleurs(e) {
    if (tiroirOuvert && !e.target.closest?.(".laterale") && !boutonMenu?.contains(e.target)) tiroirOuvert = false;
  }

  let numero = $state("");
  let fichier = $state(null);
  let onglet = $state("accueil");
  let erreur = $state("");

  // Compteur incrémenté à chaque modification : les écrans qui l'écoutent se rechargent.
  let rafraichir = $state(0);
  let peutAnnuler = $state(false);
  let peutRefaire = $state(false);

  // Mise à jour automatique : { statut, version, notes } (voir src-tauri/src/maj.rs).
  let maj = $state(null);
  let majMessage = $state("");
  let majEnCours = $state(false);
  let majMasquee = $state(false);

  async function chercherMiseAJour(manuel = false) {
    majMessage = "";
    try {
      maj = await verifierMiseAJour();
      if (manuel) {
        majMasquee = false;
        majMessage = {
          a_jour: "Pointo est à jour.",
          portable: "Recherche impossible pour cette version portable (release trop ancienne) : téléchargez la nouvelle version à la main.",
          inactive: "La mise à jour automatique n'est pas activée dans cette version.",
          disponible: "",
        }[maj.statut];
      }
    } catch (e) {
      // Hors ligne ou serveur injoignable : silencieux au démarrage, signalé sur demande.
      if (manuel) majMessage = `Recherche impossible : ${e}`;
    }
  }

  // La notification d'information se referme seule.
  $effect(() => {
    if (!majMessage) return;
    const t = setTimeout(() => (majMessage = ""), 8000);
    return () => clearTimeout(t);
  });

  async function installerMaj() {
    majEnCours = true;
    majMessage = "";
    try {
      // Le fichier ouvert est enregistré puis fermé juste avant l'installation (maj.rs).
      await installerMiseAJour(); // l'application redémarre à la fin
    } catch (e) {
      majMessage = `Mise à jour impossible : ${e}`;
      majEnCours = false;
      // Installation échouée après la fermeture : le fichier a été rouvert (ou non) côté Rust.
      fichier = await etatFichier().catch(() => fichier);
    }
  }
  onMount(() => ecouterFermeturePourMaj(() => (majMessage = "Fichier enregistré et fermé : installation de la mise à jour…")));
  // Un autre PC a repris la main : plus aucune écriture ne part d'ici, l'interface le montre.
  let verrouPerdu = $state(null); // chemin du fichier dont la main a été reprise ailleurs
  onMount(() => ecouterVerrouPerdu(async () => {
    fichier = await etatFichier().catch(() => fichier);
    verrouPerdu = fichier?.chemin ?? null;
  }));
  // Copies de conflit déjà signalées et écartées pour ce fichier (le temps de la session).
  let conflitsVus = $state("");
  const cleConflits = $derived(fichier?.ouvert ? `${fichier.chemin}|${(fichier.copies_conflit ?? []).join("|")}` : "");

  // Bouton « Enregistrer » (Ctrl+S) : chaque modification est déjà sur le disque, mais une
  // partie attend dans le journal voisin (.pointo-wal) ; ceci la recopie dans le fichier.
  let enregistre = $state(false);
  let enregistrement = $state(false);
  async function enregistrer() {
    if (!fichier?.ouvert || fichier.lecture_seule || fichier.demo || enregistrement) return;
    enregistrement = true;
    try {
      await enregistrerFichier();
      enregistre = true;
    } catch (e) {
      majMessage = `Enregistrement impossible : ${e}`;
    } finally {
      enregistrement = false;
    }
  }
  $effect(() => {
    if (!enregistre) return;
    const t = setTimeout(() => (enregistre = false), 2500);
    return () => clearTimeout(t);
  });

  // Menu Fichier › « Enregistrer sous… » (Ctrl+Maj+S) : copie complète du fichier, avec la même
  // protection, ailleurs (clé USB, autre dossier). Pointo reste sur le fichier ouvert : chaque
  // saisie continue d'aller dans celui-ci, jamais dans la copie.
  async function enregistrerSous() {
    if (!fichier?.ouvert || fichier.demo || enregistrement) return;
    const cible = await choisirCopieFichier(fichier.nom);
    if (!cible) return;
    enregistrement = true;
    try {
      await enregistrerCopie(cible);
      majMessage = `Copie enregistrée : ${cible}. Pointo reste sur ${fichier.nom}.pointo.`;
    } catch (e) {
      majMessage = `Copie impossible : ${e}`;
    } finally {
      enregistrement = false;
    }
  }

  // Menu Fichier › « Enregistrer et quitter » : le fichier est enregistré et fermé (sauvegarde
  // de fermeture, verrou libéré), puis Pointo se ferme. Si l'enregistrement échoue, rien ne ferme.
  async function enregistrerQuitter() {
    if (enregistrement) return;
    enregistrement = true;
    try {
      await enregistrerEtQuitter();
    } catch (e) {
      majMessage = `Pointo n'a pas quitté : ${e}`;
      enregistrement = false;
    }
  }

  // Bouton « Fichier » de la barre du haut : son menu s'ouvre juste en dessous. Un second clic
  // le referme (le clic ailleurs le fermerait, puis le rouvrirait aussitôt).
  let boutonFichier = $state(null);
  let menuFichierOuvert = $derived(menuContextuel.ouvert && menuContextuel.titre === "Fichier");
  let fermerAuClic = false;
  function entreesFichier() {
    const modifiable = !fichier.lecture_seule && !fichier.demo;
    const raison = fichier.demo ? "Fichier de démonstration : rien à enregistrer." : "Fichier en lecture seule ici : il est enregistré par le PC qui l'a ouvert.";
    return [
      { libelle: "Enregistrer", icone: "enregistrer", raccourci: "Ctrl+S", desactive: !modifiable, aide: modifiable ? `Tout recopier dans ${fichier.nom}.pointo` : raison, action: enregistrer },
      { libelle: "Enregistrer sous…", icone: "copier", raccourci: "Ctrl+Maj+S", desactive: fichier.demo, aide: "Enregistrer une copie complète ailleurs (clé USB, autre dossier), avec la même protection. Pointo reste sur le fichier ouvert.", action: enregistrerSous },
      "-",
      { libelle: "Fermer le fichier", icone: "fermer", action: fermer },
      ...(versionWeb ? [] : [{ libelle: modifiable ? "Enregistrer et quitter" : "Quitter Pointo", icone: "quitter", aide: "Fermer le fichier, puis Pointo", action: enregistrerQuitter }]),
    ];
  }
  function ouvrirMenuFichier() {
    if (fermerAuClic) {
      fermerAuClic = false;
      return fermerMenu(true);
    }
    menuSous(boutonFichier, entreesFichier(), "Fichier");
  }

  // Module de lecture des tickets : recherche discrète au lancement (au plus une fois par jour,
  // silencieuse hors ligne), puis proposition de mise à jour.
  let majOcr = $state(null); // { version, taille } ou null
  let majOcrEnCours = $state(false);
  async function chercherMajOcr() {
    try {
      majOcr = (await rechercherMajModuleOcr(false)).maj ?? null;
    } catch {
      // Rien à signaler : la recherche recommencera au prochain lancement.
    }
  }
  async function installerMajOcr() {
    majOcrEnCours = true;
    majMessage = "";
    try {
      const vue = await mettreAJourModuleOcr();
      majOcr = null;
      majMessage = `Module de lecture mis à jour (version ${vue.version}).` +
        (vue.redemarrage ? " Il servira au prochain lancement de Pointo." : "");
    } catch (e) {
      majMessage = `Mise à jour du module impossible : ${e}. La version actuelle reste en service.`;
    }
    majOcrEnCours = false;
  }

  // Boîte « À valider » : opérations proposées par un assistant (serveur MCP).
  let brouillons = $state(0);
  let boiteOuverte = $state(false);
  async function compterBrouillons() {
    brouillons = fichier?.ouvert ? (await listeBrouillons().catch(() => [])).length : 0;
  }
  $effect(() => {
    rafraichir;
    fichier?.chemin;
    compterBrouillons();
  });
  onMount(() => ecouterBrouillons(() => compterBrouillons()));
  // Envoi depuis le téléphone : une session encore ouverte avant le redémarrage reprend (même code).
  onMount(() => {
    if (!versionWeb) setTimeout(() => reprendreEnvoiTelephone().catch(() => {}), 1500);
  });

  let essaiEcran = $state(0); // « Réessayer » après un écran qui n'a pas pu être chargé
  onMount(() => {
    if (versionWeb) setTimeout(prechargerEcrans, 3000);
  });

  // Fichier .pointo ouvert depuis Windows (double-clic) : au lancement ou Pointo déjà ouvert.
  let erreurOuverture = $state("");
  // Fichier en cours d'ouverture (double-clic dans Windows) : son nom, affiché en attendant.
  let enOuverture = $state(null);
  let delaiOuverture;
  // Au-delà, on cesse d'attendre : message clair et écran d'accueil, au lieu d'un écran vide.
  const DELAI_OUVERTURE_MS = 60_000;

  let ouvertureTerminee = false;
  function finOuverture() {
    ouvertureTerminee = true;
    enOuverture = null;
    clearTimeout(delaiOuverture);
  }

  // L'état peut ne pas être prêt dans les tout premiers instants : quelques nouvelles tentatives.
  async function avecReessais(f, essais = 20) {
    for (let i = 1; ; i++) {
      try {
        return await f();
      } catch (e) {
        if (i >= essais) throw e;
        await new Promise((ok) => setTimeout(ok, 250));
      }
    }
  }

  onMount(() => {
    let arret = () => {};
    let fini = false;
    (async () => {
      try {
        const f = await ecouterOuvertureExterne(({ etat, erreur }) => {
          finOuverture();
          erreurOuverture = erreur ?? "";
          if (erreur && fichier?.ouvert) fichierProtegeEnAttente().then((c) => (protegeExterne = c ?? null)).catch(() => {});
          if (etat) {
            const autre = etat.chemin !== fichier?.chemin;
            fichier = etat;
            if (autre) {
              // Les numéros de compte de l'ancien fichier ne veulent rien dire dans le nouveau.
              compteActif.id = null;
              onglet = "accueil";
              params = null;
              historique = nouvelHistorique({ onglet: "accueil", compte: null, params: null });
              modifie();
            }
          }
        });
        if (fini) f();
        else arret = f;
      } catch {
        // Sans écoute, les ouvertures suivantes ne seront pas relayées ; le reste fonctionne.
      }
      try {
        numero = await version();
        const nom = await avecReessais(ouvertureEnCours);
        const etat = await avecReessais(etatFichier);
        // L'événement de fin d'ouverture a pu arriver entre-temps : ne pas l'écraser.
        if (!fichier?.ouvert) fichier = etat;
        if (nom && !etat.ouvert && !ouvertureTerminee) {
          enOuverture = nom;
          delaiOuverture = setTimeout(() => {
            if (!enOuverture) return;
            erreurOuverture = `L'ouverture de « ${enOuverture} » prend anormalement longtemps. Le fichier est peut-être sur un disque réseau ou dans un dossier synchronisé (OneDrive…) indisponible. Vous pouvez en ouvrir un autre ci-dessous.`;
            enOuverture = null;
          }, DELAI_OUVERTURE_MS);
        }
        erreurOuverture = (await erreurLancement()) ?? erreurOuverture;
      } catch (e) {
        // Jamais d'écran bloqué sur « Chargement… » : l'erreur est affichée, avec l'écran d'accueil.
        fichier ??= { ouvert: false };
        erreurOuverture = `Pointo n'a pas pu se préparer : ${e}`;
      } finally {
        // Deux images plus tard, l'interface est peinte : la fenêtre peut apparaître sans éclair blanc.
        requestAnimationFrame(() => requestAnimationFrame(() => demarragePret().catch(() => {})));
      }
      if (!versionWeb) {
        chercherMiseAJour();
        chercherMajOcr();
      }
    })();
    return () => {
      fini = true;
      arret();
      clearTimeout(delaiOuverture);
    };
  });

  async function majAnnuler() {
    try {
      const e = await etatAnnuler();
      peutAnnuler = e.annuler;
      peutRefaire = e.refaire;
    } catch {
      peutAnnuler = peutRefaire = false;
    }
  }

  // L'assistant peut finir sa réponse sur un autre onglet : il prévient l'application quand il
  // a modifié le fichier.
  brancherAssistant({ onmodifie: () => modifie() });

  function modifie() {
    rafraichir += 1;
    majAnnuler();
  }

  async function defaire(f) {
    const retour = f === annuler;
    try {
      const fait = await f();
      modifie();
      if (fait === false) annoncer(retour ? "Plus rien à annuler." : "Plus rien à rétablir.", { genre: "info" });
      else if (retour) annoncer("Modification annulée.", { action: { libelle: "Rétablir", faire: () => defaire(refaire) } });
      else annoncer("Modification rétablie.", { action: { libelle: "Annuler", faire: () => defaire(annuler) } });
    } catch (e) {
      annoncer(String(e), { genre: "erreur" });
    }
  }
  brancherAnnuler(() => defaire(annuler));

  // Ctrl+Z / Ctrl+Y (ou Ctrl+Maj+Z) : sauf dans un champ de saisie, où ils gardent leur sens.
  // Guide (F1, bouton « ? ») et visite guidée, proposée d'office à la première démonstration.
  let guideOuvert = $state(false);
  let rubriqueGuide = $state(null); // rubrique à déplier (recherche universelle)
  function ouvrirGuide(rubrique = null) {
    rubriqueGuide = rubrique;
    guideOuvert = true;
  }
  let visiteOuverte = $state(false);
  /** Guide › « Demander de l'aide à l'IA » : une nouvelle discussion, la recherche du guide
   *  déjà écrite dans la question ; l'IA consulte le guide pour répondre. */
  function demanderAideIa(recherche) {
    guideOuvert = false;
    nouvelleDiscussion();
    chat.brouillon = recherche ? t(`Comment faire dans Pointo : ${recherche} ?`) : "";
    aller("assistant");
  }

  function lancerVisite() {
    guideOuvert = false;
    aller("accueil");
    visiteOuverte = true;
  }
  $effect(() => {
    if (!fichier?.demo || !fichier.ouvert) return;
    let dejaVue = true;
    try {
      dejaVue = localStorage.getItem("pointo.visite") === "vue";
      localStorage.setItem("pointo.visite", "vue");
    } catch {}
    if (!dejaVue) setTimeout(lancerVisite, 400);
  });

  function clavier(e) {
    // Page préc./suiv., Début, Fin, flèches, Espace : la page défile même si le focus est dans la
    // barre bleue ou nulle part (la zone qui défile n'est plus la page entière).
    if (defilementClavier(e, zoneDefilement())) return;
    if (e.key === "F1") {
      e.preventDefault();
      if (visiteOuverte) return;
      if (guideOuvert) guideOuvert = false;
      else ouvrirGuide();
      return;
    }
    if (e.key === "Escape" && guideOuvert) {
      guideOuvert = false;
      return;
    }
    if (e.key === "Escape" && tiroirOuvert) {
      tiroirOuvert = false;
      boutonMenu?.focus();
      return;
    }
    // Échap dans les Paramètres : retour à l'écran précédent (ou à l'écran de démarrage), sauf
    // depuis un champ (Échap y vide la recherche) ou quand une fenêtre ou un menu est ouvert.
    if (e.key === "Escape" && onglet === "parametres" && !e.defaultPrevented && !paletteOuverte && !visiteOuverte
      && !champEditable(e.target) && !document.querySelector("dialog[open], [aria-modal=true], [role=menu]")) {
      e.preventDefault();
      fermerParametres();
      return;
    }
    // Une fenêtre modale ouverte (détail d'une opération, mot de passe…) garde le clavier :
    // changer d'écran la détruirait avec sa saisie, et Ctrl+Z défairait une action derrière
    // elle, qu'« Enregistrer » réécrirait ensuite avec des données périmées.
    const modaleOuverte = paletteOuverte || visiteOuverte || raccourcisOuverts
      || document.querySelector("dialog[open]:modal, [aria-modal=true]");
    if (modaleOuverte && (e.ctrlKey || e.metaKey || e.altKey) && e.key.toLowerCase() !== "s") return;
    // Ctrl+1 à Ctrl+7 : écrans principaux, même depuis un champ de saisie.
    if (fichier?.ouvert && (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && /^[1-7]$/.test(e.key)) {
      e.preventDefault();
      aller(RACCOURCIS[Number(e.key) - 1]);
      return;
    }
    // Ctrl+K : recherche universelle.
    if (fichier?.ouvert && (e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      paletteOuverte = true;
      return;
    }
    // « ? » hors d'un champ : la liste des raccourcis.
    if (e.key === "?" && !e.ctrlKey && !e.altKey && !e.metaKey && !modaleOuverte && !champEditable(e.target)) {
      e.preventDefault();
      raccourcisOuverts = true;
      return;
    }
    // Ctrl+N depuis n'importe quel écran (le registre le gère lui-même quand il est affiché).
    if (fichier?.ouvert && !fichier.lecture_seule && onglet !== "registre" && (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "n") {
      e.preventDefault();
      saisir();
      return;
    }
    // Alt+← / Alt+→ : Précédent / Suivant.
    if (fichier?.ouvert && e.altKey && !e.ctrlKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
      e.preventDefault();
      if (e.key === "ArrowLeft") precedent();
      else suivant();
      return;
    }
    if (!fichier?.ouvert || fichier.lecture_seule || !(e.ctrlKey || e.metaKey)) return;
    // Ctrl+S : enregistrer, même depuis un champ (le navigateur proposerait « Enregistrer la page »).
    if (!e.altKey && e.key.toLowerCase() === "s") {
      e.preventDefault();
      if (e.shiftKey) enregistrerSous();
      else enregistrer();
      return;
    }
    const dansChamp = ["INPUT", "TEXTAREA", "SELECT"].includes(e.target?.tagName);
    if (dansChamp) return;
    const k = e.key.toLowerCase();
    if (k === "z" && !e.shiftKey) {
      e.preventDefault();
      defaire(annuler);
    } else if (k === "y" || (k === "z" && e.shiftKey)) {
      e.preventDefault();
      defaire(refaire);
    }
  }

  $effect(() => {
    if (fichier?.ouvert) majAnnuler();
  });

  // Clic droit hors des lignes (qui ont leur propre menu) : menu général de Pointo à la place de
  // celui du navigateur (Précédent, Actualiser, Enregistrer l'image sous…). Les champs de saisie
  // gardent le menu du système (Couper, Copier, Coller).
  function menuGeneral(e) {
    if (e.defaultPrevented) return;
    if (champEditable(e.target) && !e.target.disabled) return;
    const texte = texteSelectionne();
    const copier = texte && { libelle: "Copier", icone: "copier", raccourci: "Ctrl+C", action: () => copierTexte(texte) };
    // Dans une fenêtre (dialogue), seules les actions de la fenêtre comptent.
    if (e.target.closest?.("dialog, [role=dialog], .visionneuse")) return ouvrirMenu(e, [copier]);
    const ouvert = !!fichier?.ouvert;
    const modifiable = ouvert && !fichier.lecture_seule;
    ouvrirMenu(e, [
      copier,
      "-",
      modifiable && { libelle: "Annuler", icone: "annuler", raccourci: "Ctrl+Z", desactive: !peutAnnuler, action: () => defaire(annuler) },
      modifiable && { libelle: "Rétablir", icone: "regenerer", raccourci: "Ctrl+Y", desactive: !peutRefaire, action: () => defaire(refaire) },
      modifiable && !fichier.demo && { libelle: "Enregistrer", icone: "enregistrer", raccourci: "Ctrl+S", action: enregistrer },
      "-",
      ouvert && { libelle: "Rechercher…", icone: "recherche", raccourci: "Ctrl+K", action: () => (paletteOuverte = true) },
      ouvert && { libelle: "Précédent", icone: "precedent", raccourci: "Alt+←", desactive: !peutReculer(historique), action: precedent },
      ouvert && { libelle: "Suivant", icone: "suivant", raccourci: "Alt+→", desactive: !peutAvancer(historique), action: suivant },
      "-",
      { libelle: "Guide", icone: "aide", raccourci: "F1", action: () => ouvrirGuide() },
      { libelle: "Raccourcis clavier", icone: "clavier", raccourci: "?", action: () => (raccourcisOuverts = true) },
      { libelle: "Paramètres", icone: "reglages", action: () => aller("parametres") },
    ]);
  }

  // À l'ouverture d'un fichier : création des échéances automatiques échues, rappels à valider.
  let echeancesInfo = $state(null);
  let fichierTraite = "";
  $effect(() => {
    const cle = fichier?.ouvert ? (fichier.chemin ?? fichier.nom) : "";
    if (!cle || cle === fichierTraite) return;
    fichierTraite = cle;
    traiterEcheances()
      .then((r) => {
        if (r.creees) modifie();
        echeancesInfo = r.creees || r.a_valider.length ? r : null;
      })
      .catch(() => {});
    if (versionWeb) return;
    // Taux BCE du jour (silencieux : hors connexion, les taux connus continuent de servir).
    actualiserTauxBce(false)
      .then((message) => {
        if (message) modifie();
      })
      .catch(() => {});
  });

  // Rappels d'échéances confiés à Windows (rappels.rs) : refaits à l'ouverture du fichier, après
  // chaque modification et quand leur réglage ou la langue change. Fichier fermé ou de
  // démonstration : les rappels déjà confiés restent, sauf si l'on vient de les désactiver.
  async function rappeler(f, { actif, jours, heure, details }) {
    if (!actif) return planifierRappels({ actif: false });
    if (!f?.ouvert || f.demo || !f.chemin) return;
    const aVenir = await echeancesAVenir(HORIZON, true);
    if (fichier?.chemin !== f.chemin) return; // un autre fichier s'est ouvert entre-temps
    const rappels = composerRappels(aVenir, { jours, details: details && !f.chiffre, t });
    await planifierRappels({ actif: true, chemin: f.chemin, jours, heure, rappels });
  }
  $effect(() => {
    if (versionWeb) return;
    const f = fichier;
    rafraichir;
    reglages.langue;
    const choix = { actif: reglages.rappels, jours: reglages.rappels_jours, heure: reglages.rappels_heure, details: reglages.rappels_details };
    const minuterie = setTimeout(() => rappeler(f, choix).catch(() => {}), 500);
    return () => clearTimeout(minuterie);
  });

  async function fermer() {
    fichier = await fermerFichier();
    compteActif.id = null;
    onglet = "accueil";
    params = null;
    historique = nouvelHistorique({ onglet: "accueil", compte: null, params: null });
  }

  // Fichier protégé laissé ouvert : fermé après le délai choisi dans Gérer › Chiffrement, puis le
  // mot de passe est redemandé. Pas en ligne (fermer le fichier demande d'abord de le télécharger),
  // ni si le mot de passe est mémorisé sur ce PC : le fichier se rouvrirait sans rien demander.
  let verrouille = $state(false);
  let verrouillageEnCours = false;
  const inactivite = suiviInactivite(() => reglages.verrouillage);

  async function verrouiller() {
    if (verrouillageEnCours || !fichier?.ouvert || fichier.demo || chargement.taches.length) return;
    verrouillageEnCours = true;
    try {
      const e = await etatChiffrement();
      if (!e.chiffre || e.memorise) return inactivite.repartir();
      const chemin = fichier.chemin;
      await fermer();
      paletteOuverte = guideOuvert = visiteOuverte = raccourcisOuverts = false;
      verrouille = true;
      protegeExterne = chemin;
      inactivite.repartir();
    } catch {
      // Fichier occupé un instant : nouvel essai à la vérification suivante.
    } finally {
      verrouillageEnCours = false;
    }
  }

  onMount(() => {
    if (versionWeb) return;
    const gestes = ["pointerdown", "pointermove", "keydown", "wheel", "touchstart"];
    // En capture : un geste arrêté par un écran compte aussi. Un geste qui arrive trop tard (PC
    // sorti de veille) verrouille au lieu de prolonger.
    const geste = () => {
      if (!inactivite.activite()) verrouiller();
    };
    for (const g of gestes) window.addEventListener(g, geste, { capture: true, passive: true });
    const minuterie = setInterval(() => inactivite.ecoule() && verrouiller(), 5000);
    return () => {
      for (const g of gestes) window.removeEventListener(g, geste, { capture: true });
      clearInterval(minuterie);
    };
  });

  async function reprendreVerrou() {
    erreur = "";
    const chemin = fichier.chemin;
    try {
      fichier = await ouvrirFichier(chemin, true);
      verrouPerdu = null;
    } catch (e) {
      // L'essai a fermé le fichier : l'interface suit l'état réel.
      fichier = await etatFichier().catch(() => fichier);
      if (erreurProtege(e)) {
        protegeForcer = true;
        protegeExterne = chemin;
      } else {
        erreur = String(e);
      }
    }
  }
</script>

{#if protegeExterne}
  <DemandeMotDePasse chemin={protegeExterne} forcer={protegeForcer} {verrouille} onouvert={(e) => { protegeExterne = null; verrouille = false; inactivite.repartir(); protegeForcer = false; erreurOuverture = ""; fichier = e; onglet = "accueil"; params = null; historique = nouvelHistorique({ onglet: "accueil", compte: null, params: null }); modifie(); }} onannuler={() => { protegeExterne = null; protegeForcer = false; verrouille = false; }} />
{/if}

<svelte:window bind:innerWidth={largeur} onkeydown={clavier} onclick={preparerRetour} onpopstate={gesteRetour} onpointerdown={clicAilleurs} onmouseup={boutonSouris} oncontextmenu={menuGeneral} />

<!-- La barre bleue sert de barre de titre : on y fait glisser la fenêtre et un double-clic
     l'agrandit ou la restaure (zones libres, logo et nom du fichier ; jamais les boutons ni la
     recherche). Clic droit sur une zone libre : menu de la fenêtre, comme dans Windows. -->
<header class:defile data-tauri-drag-region="deep" oncontextmenu={menuFenetreAuClic} {@attach suivreHauteurBandeau}>
  {#if fichier?.ouvert && etroite && !versionWeb}
    <button class="icone menu" bind:this={boutonMenu} aria-expanded={tiroirOuvert} aria-controls="navigation" onclick={() => (tiroirOuvert = !tiroirOuvert)} aria-label="Menu" title="Menu">
      <span class="hamburger" class:croix={tiroirOuvert} aria-hidden="true"><i></i><i></i><i></i></span>
    </button>
  {/if}
  <div class="marque">
    <span class="logo"><img src="logo.svg" alt="" width="30" height="30" /><h1>Pointo</h1></span>
    {#if fichier?.ouvert}
      <span class="fichier" title={fichier.chemin ?? fichier.nom}>{fichier.nom}{fichier.demo ? " (démonstration)" : ""}</span>
    {/if}
  </div>
  {#if fichier?.ouvert}
    <div class="naviguer">
      <button class="icone" onclick={precedent} disabled={!peutReculer(historique)} title="Précédent (Alt+←)" aria-label="Précédent"><Icone nom="precedent" /></button>
      <button class="icone" onclick={suivant} disabled={!peutAvancer(historique)} title="Suivant (Alt+→)" aria-label="Suivant"><Icone nom="suivant" /></button>
    </div>
    <button class="chercher" onclick={() => (paletteOuverte = true)} title="Aller à un compte, un écran, une action ou une opération (Ctrl+K)">
      <Icone nom="recherche" /><span class="texte-chercher">Rechercher…</span><kbd>Ctrl+K</kbd>
    </button>
    {#if !fichier.lecture_seule && !(versionWeb && etroite)}
      <button class="nouveau" class:ouvert={menuNouveauOuvert} bind:this={boutonNouveau} onpointerdown={() => (fermerNouveau = menuNouveauOuvert)} onclick={ouvrirMenuNouveau} aria-haspopup="menu" aria-expanded={menuNouveauOuvert} aria-label="Nouveau" title={versionWeb ? "Nouveau : dépense, recette, virement, échéance, compte…" : "Nouveau : dépense, recette, virement, ticket, échéance, compte… (Ctrl+N : opération)"}>
        <Icone nom="plus" taille="1.05em" /><span class="texte-nouveau">Nouveau</span>
      </button>
    {/if}
  {/if}
  <div class="actions">
    {#if fichier?.ouvert && !fichier.lecture_seule}
      <button class="icone annuler-refaire" onclick={() => defaire(annuler)} disabled={!peutAnnuler} title="Annuler (Ctrl+Z)" aria-label="Annuler"><Icone nom="annuler" /></button>
      <button class="icone annuler-refaire" onclick={() => defaire(refaire)} disabled={!peutRefaire} title="Rétablir (Ctrl+Y)" aria-label="Rétablir"><Icone nom="retablir" /></button>
    {/if}
    {#if brouillons > 0}
      <button class="icone boite" onclick={() => (boiteOuverte = true)} title="{brouillons} opération{brouillons > 1 ? 's' : ''} proposée{brouillons > 1 ? 's' : ''} par un assistant, à valider" aria-label="À valider"><Icone nom="import" /><span class="compte">{brouillons}</span></button>
    {/if}
    <button class="icone" class:actif={onglet === "parametres"} aria-pressed={onglet === "parametres"} onclick={() => (onglet === "parametres" ? fermerParametres() : aller("parametres"))} title={onglet === "parametres" ? "Fermer les Paramètres (Échap)" : "Paramètres"} aria-label="Paramètres"><span class="engrenage"><Icone nom="reglages" /></span></button>
    <button class="icone" class:actif={guideOuvert} onclick={() => (guideOuvert ? (guideOuvert = false) : ouvrirGuide())} title="Guide (F1)" aria-label="Guide"><Icone nom="aide" /></button>
    {#if fichier?.ouvert}
      <button
        class="fermer fichier-menu"
        class:fait={enregistre}
        class:a-enregistrer={appareil.aEnregistrer && !enregistre}
        class:ouvert={menuFichierOuvert}
        bind:this={boutonFichier}
        onpointerdown={() => (fermerAuClic = menuFichierOuvert)}
        onclick={ouvrirMenuFichier}
        disabled={enregistrement}
        aria-haspopup="menu"
        aria-expanded={menuFichierOuvert}
        aria-label={appareil.aEnregistrer && !enregistre ? "Fichier : modifications à enregistrer" : undefined}
        title={enregistre ? `Tout est enregistré dans ${fichier.nom}.pointo` : "Enregistrer, enregistrer sous, fermer le fichier, quitter"}
      >
        <Icone nom={enregistre ? "coche" : "enregistrer"} taille="1.05em" /><span class="texte-fichier">{enregistre ? "Enregistré" : "Fichier"}</span><Icone nom="chevron" taille="0.95em" />
      </button>
    {/if}
    <!-- Version et mises à jour : un seul accès, la page Paramètres › Mises à jour (version
         installée, recherche, nouveautés). Pointo cherche déjà une mise à jour à chaque lancement. -->
    <button class="version" onclick={() => aller("parametres", { page: versionWeb ? "journal" : "maj" })} title={versionWeb ? `Pointo v${numero} : voir les nouveautés` : `Pointo v${numero} : rechercher une mise à jour, voir les nouveautés`} aria-label={versionWeb ? `Version ${numero}, nouveautés` : `Version ${numero}, mises à jour`}>v{numero}</button>
  </div>
  {#if !versionWeb}<BoutonsFenetre />{/if}
</header>

<!-- Tout ce qui est sous la barre bleue défile ici : l'ascenseur commence sous la barre, et les
     boutons de la fenêtre restent dans le coin, comme dans une fenêtre Windows. -->
<div class="defilement" id="defilement" onscroll={(e) => (defile = e.currentTarget.scrollTop > 4)}>
<!-- Mise à jour : notification flottante en bas à droite (recherche à chaque lancement). -->
<div class="notifs" aria-live="polite" {@attach enregistrerZoneNotifs}>
  {#if maj?.statut === "disponible" && !majMasquee}
    <div class="notif" role="dialog" aria-labelledby="notif-maj" in:fly={{ x: 40, y: 10, duration: duree(320) }} out:fly={{ x: 40, duration: duree(200) }}>
      <div class="notif-tete">
        <span class="notif-icone" aria-hidden="true">⬆</span>
        <div>
          <strong id="notif-maj">Mise à jour disponible</strong>
          <span class="notif-sous">Pointo {maj.version} (vous avez la v{numero})</span>
        </div>
        <button class="notif-fermer" onclick={() => (majMasquee = true)} disabled={majEnCours} aria-label="Fermer">✕</button>
      </div>
      {#if maj.portable}<p>Version portable : seul le dossier de pointo.exe est modifié, puis Pointo se relance.</p>{/if}
      {#if maj.notes}<details><summary>Nouveautés</summary><pre>{maj.notes}</pre></details>{/if}
      <div class="notif-actions">
        <button onclick={() => (majMasquee = true)} disabled={majEnCours}>Plus tard</button>
        <button class="primaire" onclick={installerMaj} disabled={majEnCours}>
          {majEnCours ? (maj.portable ? "Remplacement…" : "Installation…") : maj.portable ? "Remplacer pointo.exe" : "Installer et redémarrer"}
        </button>
      </div>
    </div>
  {/if}
  {#if majOcr}
    <div class="notif" role="dialog" aria-labelledby="notif-maj-ocr" in:fly={{ x: 40, y: 10, duration: duree(320) }} out:fly={{ x: 40, duration: duree(200) }}>
      <div class="notif-tete">
        <span class="notif-icone" aria-hidden="true">⬆</span>
        <div>
          <strong id="notif-maj-ocr">Mise à jour du module de lecture disponible</strong>
          <span class="notif-sous">Version {majOcr.version} · {Math.max(1, Math.round(majOcr.taille / 1_000_000))} Mo à télécharger</span>
        </div>
        <button class="notif-fermer" onclick={() => (majOcr = null)} disabled={majOcrEnCours} aria-label="Fermer">✕</button>
      </div>
      <p>La version actuelle reste en service jusqu'à ce que la nouvelle soit téléchargée et vérifiée.</p>
      <div class="notif-actions">
        <button onclick={() => (majOcr = null)} disabled={majOcrEnCours}>Plus tard</button>
        <button class="primaire" onclick={installerMajOcr} disabled={majOcrEnCours}>{majOcrEnCours ? "Mise à jour…" : "Mettre à jour"}</button>
      </div>
    </div>
  {/if}
  {#if majMessage}
    <div class="notif" role="status" in:fly={{ x: 40, y: 10, duration: duree(320) }} out:fly={{ x: 40, duration: duree(200) }}>
      <div class="notif-tete">
        <span class="notif-icone" aria-hidden="true">ℹ</span>
        <span class="notif-texte">{majMessage}</span>
        <button class="notif-fermer" onclick={() => (majMessage = "")} aria-label="Fermer">✕</button>
      </div>
    </div>
  {/if}
</div>

{#if !versionWeb}<ActionsMcp onmodifie={modifie} />{/if}

<div class="corps" class:avec-barre={fichier?.ouvert && !etroite}>
{#if fichier?.ouvert && (!etroite || tiroirOuvert)}
  <BarreLaterale
    {onglet}
    compteId={compteActif.id}
    {resume}
    {reduite}
    tiroir={etroite}
    zones={ZONES}
    gerer={GERER}
    onaller={aller}
    oncompte={ouvrirCompte}
    onnouveaucompte={() => { demander("nouveau-compte"); aller("comptes"); }}
    onreduire={() => (reglages.barre = reglages.barre === "icones" ? "complete" : "icones")}
    ontri={changerTri}
    lectureSeule={fichier.lecture_seule}
  />
{/if}
<div class="colonne">
{#if echeancesInfo}
  <div class="bandeau" role="status" transition:slide={{ duration: duree(200) }}>
    {#if echeancesInfo.creees}<span><strong>{echeancesInfo.creees}</strong> {echeancesInfo.creees > 1 ? "opérations créées par vos échéances." : "opération créée par vos échéances."}</span>{/if}
    {#if echeancesInfo.nombre}<span><strong>{echeancesInfo.nombre}</strong> {echeancesInfo.nombre > 1 ? "échéances à valider." : "échéance à valider."}</span>{/if}
    <button onclick={() => { aller("echeances"); echeancesInfo = null; }}>Voir l'échéancier</button>
    <button onclick={() => (echeancesInfo = null)}>Fermer</button>
  </div>
{/if}

{#if erreurOuverture}
  <div class="bandeau" role="alert" transition:slide={{ duration: duree(200) }}>
    <span class="negatif">{erreurOuverture}</span>
    <button onclick={() => (erreurOuverture = "")}>Fermer</button>
  </div>
{/if}

{#if fichier?.ouvert && fichier.endommage}
  <div class="bandeau grave" role="alert">
    <strong>Fichier endommagé.</strong> Le contrôle fait à l'ouverture a trouvé des erreurs dans ce
    fichier (copie interrompue, conflit de synchronisation…). Les sauvegardes automatiques sont
    suspendues pour ne pas remplacer les bonnes copies.
    {#if !versionWeb}<button onclick={() => aller("exports")}>Restaurer une sauvegarde…</button>{/if}
  </div>
{/if}

{#if fichier?.ouvert && fichier.copies_conflit?.length && conflitsVus !== cleConflits}
  <div class="bandeau" role="alert">
    <span><strong>Copies en conflit à côté de ce fichier :</strong> {fichier.copies_conflit.join(", ")}.
    Votre outil de synchronisation (OneDrive, Google Drive…) les a créées parce que deux PC ont
    modifié le fichier sans se voir : elles peuvent contenir des saisies faites sur l'autre PC.
    Ouvrez-les pour vérifier, reportez ce qui manque, puis supprimez-les.</span>
    <button onclick={() => (conflitsVus = cleConflits)}>J'ai compris</button>
  </div>
{/if}

{#if fichier?.ouvert && fichier.lecture_seule}
  <div class="bandeau" role="alert">
    {#if verrouPerdu && verrouPerdu === fichier.chemin}<strong>Un autre PC a repris la main.</strong> Vos saisies précédentes sont
    enregistrées ; à partir de maintenant ce fichier est en lecture seule ici ({fichier.occupant}).{:else}<strong>Lecture seule.</strong> Ce fichier est déjà ouvert ailleurs ({fichier.occupant}). Aucune
    modification n'est possible.{/if}
    {#if fichier.chemin}
      <button onclick={reprendreVerrou}>Reprendre la main</button>
      <small>À n'utiliser que si Pointo s'est mal fermé : sinon deux PC écriraient en même temps.</small>
    {/if}
    {#if erreur}<span class="negatif">{erreur}</span>{/if}
  </div>
{/if}

<main>
  {#key onglet}
  <div class="page" in:fly={{ x: sens * 18, y: sens ? 0 : 10, duration: duree(220) }}>

  {#if onglet !== "parametres" && !fichier}
    <p>Chargement…</p>
  {:else if onglet !== "parametres" && enOuverture}
    <p class="attente-ouverture" role="status"><span class="roue" aria-hidden="true"></span>Ouverture de « {enOuverture} »…</p>
  {:else if onglet !== "parametres" && !fichier.ouvert}
    <Bienvenue onouvert={(e) => { erreurOuverture = ""; fichier = e; }} />
  {:else if onglet === "accueil"}
    <Accueil lectureSeule={fichier.lecture_seule} {rafraichir} onouvrir={ouvrirCompte} onaller={aller} onmodifie={modifie} onoperation={ouvrirOperation} onsaisir={saisir} />
  {:else if onglet === "registre"}
    <Registre lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} onaller={aller} />
  {:else}
    <!-- Les autres écrans sont lus à leur première ouverture (lib/ecrans.js). -->
    {#key essaiEcran}
    {#await chargerEcran(onglet)}
      <p class="attente-ouverture attente-ecran" role="status"><span class="roue" aria-hidden="true"></span>Chargement…</p>
    {:then Ecran}
      {#if onglet === "parametres"}
        <Ecran onfermer={fermerParametres} retour={retourParametres} demande={params} fichierOuvert={!!fichier?.ouvert} fichierProtege={!!fichier?.chiffre} version={numero} onchercher={() => chercherMiseAJour(true)} onaller={aller} />
      {:else if onglet === "assistant"}
        <Ecran fichier={fichier.chemin ?? fichier.nom} onaller={aller} onoperation={ouvrirOperation} />
      {:else}
        <Ecran {params} lectureSeule={fichier.lecture_seule} {rafraichir} onmodifie={modifie} onaller={aller} onoperation={ouvrirOperation} />
      {/if}
    {:catch}
      <div class="ecran-vide" role="alert">
        <p>Cet écran n'a pas pu être chargé. Vérifiez la connexion, puis réessayez.</p>
        <button onclick={() => essaiEcran++}>Réessayer</button>
      </div>
    {/await}
    {/key}
  {/if}
  </div>
  {/key}
</main>
</div>
</div>
</div>
{#if versionWeb && etroite && fichier?.ouvert}
  <BarreBas
    {onglet}
    {tiroirOuvert}
    lectureSeule={fichier.lecture_seule}
    bind:boutonMenu
    onaller={(o) => { tiroirOuvert = false; aller(o); }}
    onnouveau={(b) => { boutonNouveau = b; ouvrirMenuNouveau(); }}
    onmenu={() => (tiroirOuvert = !tiroirOuvert)}
  />
{/if}

{#if paletteOuverte}
  <Palette entrees={entreesPalette} onfermer={() => (paletteOuverte = false)} onoperation={ouvrirOperation} />
{/if}

{#if guideOuvert}
  <Guide
    onglet={fichier?.ouvert ? onglet : "bienvenue"}
    onfermer={() => (guideOuvert = false)}
    rubrique={rubriqueGuide}
    onraccourcis={() => { guideOuvert = false; raccourcisOuverts = true; }}
    onvisite={fichier?.ouvert ? lancerVisite : null}
    onaide={fichier?.ouvert && !versionWeb ? demanderAideIa : null}
  />
{/if}
{#if visiteOuverte}
  <Visite onfermer={() => (visiteOuverte = false)} />
{/if}

{#if boiteOuverte}
  <AValider lectureSeule={fichier?.lecture_seule} onferme={() => (boiteOuverte = false)} onmodifie={modifie} />
{/if}

{#if raccourcisOuverts}
  <Raccourcis onfermer={() => (raccourcisOuverts = false)} />
{/if}

<Annonces />
<Chargement />

<style>
  /* Invisible un court instant : pas de clignotement quand l'écran est lu depuis le disque. */
  .attente-ecran { animation: apparaitre 0.01s 0.25s backwards; }
  @keyframes apparaitre { from { visibility: hidden; } }
  .attente-ouverture { display: flex; align-items: center; gap: 0.6rem; color: var(--texte-doux); }
  .roue {
    width: 1rem; height: 1rem; border-radius: 50%; border: 2px solid currentColor; border-right-color: transparent;
    animation: tourne 0.8s linear infinite;
  }
  @keyframes tourne { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .roue { animation: none; } }
  .boite { position: relative; }
  .boite .compte {
    position: absolute; top: -0.2rem; right: -0.3rem; min-width: 1.05rem; height: 1.05rem; padding: 0 0.2rem;
    border-radius: 999px; background: var(--crayon); color: var(--surface); font-size: 0.68rem; font-weight: 700;
    line-height: 1.05rem; text-align: center; box-sizing: border-box;
  }
  header {
    position: sticky;
    top: 0;
    z-index: 50;
    container: bandeau / inline-size;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    min-height: var(--hauteur-barre);
    padding: 0 clamp(0.75rem, 2vw, 1.5rem);
    background: var(--encre);
    background-image: linear-gradient(120deg, rgba(255, 255, 255, 0.12), rgba(255, 255, 255, 0) 45%);
    color: var(--sur-encre);
    box-sizing: border-box;
    transition: box-shadow var(--vitesse), background-color var(--vitesse);
  }
  /* Contour clavier : dans la barre, l'accent se confondrait avec le fond. */
  header :global(:focus-visible) {
    outline-color: var(--sur-encre);
  }
  header.defile {
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.18);
  }
  .logo {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex-shrink: 0;
  }
  .marque {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-width: 0;
    flex-shrink: 3;
  }
  h1 {
    font-family: "Archivo Variable", "Archivo", sans-serif;
    font-weight: 800;
    font-size: 1.35rem;
    margin: 0;
    letter-spacing: -0.01em;
  }
  .fichier {
    font-weight: 600;
    opacity: 0.85;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 16rem;
    padding-left: 0.6rem;
    border-left: 1px solid color-mix(in srgb, currentColor 35%, transparent);
  }
  .fermer,
  .icone {
    position: relative;
    white-space: nowrap;
    background: transparent;
    color: inherit;
    border: 1px solid transparent;
    border-radius: 8px;
    padding: var(--esp-onglet);
    cursor: pointer;
    font: inherit;
    box-shadow: none;
    transform: none;
  }
  .icone:not(:disabled):hover,
  .fermer:hover {
    background: color-mix(in srgb, currentColor 14%, transparent);
  }
  /* « Nouveau » : seul bouton plein de la barre, pour le trouver d'un coup d'œil. */
  .nouveau {
    display: inline-flex; align-items: center; gap: 0.35rem; flex-shrink: 0; padding: 0.35rem 0.8rem 0.35rem 0.6rem;
    border: 1px solid transparent; border-radius: 8px; font: inherit; font-weight: 600; white-space: nowrap; cursor: pointer;
    background: var(--sur-encre); color: var(--encre); box-shadow: none;
  }
  .nouveau:hover, .nouveau.ouvert { background: color-mix(in srgb, var(--sur-encre) 88%, var(--encre)); color: var(--encre); border-color: transparent; box-shadow: 0 4px 12px rgba(0, 0, 0, 0.22); }
  .nouveau :global(svg) { transition: rotate var(--vitesse); }
  .nouveau.ouvert :global(svg) { rotate: 45deg; }
  .engrenage { display: grid; transition: rotate calc(var(--vitesse) * 2) ease-out; }
  .icone:hover .engrenage, .icone.actif .engrenage { rotate: 60deg; }
  .icone :global(svg) { display: block; }
  .actions {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    margin-left: auto;
    /* Filet de sécurité : s'il manque encore de la place, ces boutons se rognent plutôt que de
       pousser ceux de la fenêtre hors de l'écran ; mais le nom du fichier et la recherche se
       raccourcissent bien avant eux. */
    flex-shrink: 0.05;
    min-width: 0;
    overflow: clip;
    overflow-clip-margin: 0.4rem;
  }
  .icone {
    font-size: 1.1rem;
    line-height: 1;
    padding: 0.35rem 0.55rem;
  }
  .icone.actif {
    background: color-mix(in srgb, currentColor 18%, transparent);
  }
  .icone:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .fermer {
    border-color: color-mix(in srgb, currentColor 45%, transparent);
    margin-left: 0.25rem;
  }
  .fichier-menu {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    min-width: 7.6rem;
    justify-content: center;
  }
  .fichier-menu:disabled { opacity: 0.7; cursor: progress; }
  .fichier-menu.fait { border-color: color-mix(in srgb, currentColor 70%, transparent); }
  .fichier-menu.ouvert { background: color-mix(in srgb, currentColor 18%, transparent); }
  .fichier-menu :global(svg:last-child) { opacity: 0.8; margin-left: -0.1rem; }
  .version {
    opacity: 0.9;
    font: inherit;
    font-size: 0.8rem;
    margin-left: 0.15rem;
    padding: 0.2rem 0.4rem;
    border: 0;
    border-radius: 6px;
    background: none;
    color: inherit;
    box-shadow: none;
    transform: none;
  }
  .version:hover { opacity: 1; background: color-mix(in srgb, currentColor 14%, transparent); }
  .menu { display: inline-flex; align-items: center; }
  .hamburger { display: inline-grid; gap: 3px; width: 1rem; }
  .hamburger i { display: block; height: 2px; border-radius: 2px; background: currentColor; transition: transform var(--vitesse), opacity var(--vitesse); }
  .hamburger.croix i:nth-child(1) { transform: translateY(5px) rotate(45deg); }
  .hamburger.croix i:nth-child(2) { opacity: 0; }
  .hamburger.croix i:nth-child(3) { transform: translateY(-5px) rotate(-45deg); }
  .naviguer { display: flex; gap: 0.1rem; flex-shrink: 0; }
  .chercher {
    display: flex; align-items: center; gap: 0.5rem; flex: 0 1 17rem; min-width: 2.4rem; margin-left: 0.5rem;
    padding: 0.35rem 0.6rem; border-radius: 8px; border: 1px solid color-mix(in srgb, currentColor 28%, transparent);
    background: color-mix(in srgb, currentColor 10%, transparent); color: inherit; font: inherit; cursor: text;
    box-shadow: none; transform: none; text-align: left; opacity: 0.92;
  }
  .chercher:hover { background: color-mix(in srgb, currentColor 16%, transparent); }
  .texte-chercher { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chercher kbd { font: inherit; font-size: 0.75rem; padding: 0 0.3rem; border: 1px solid color-mix(in srgb, currentColor 35%, transparent); border-radius: 4px; }
  .colonne { min-width: 0; }
  .corps { display: block; }
  .corps.avec-barre { display: grid; grid-template-columns: auto minmax(0, 1fr); align-items: start; }
  /* Bandeau étroit : les éléments secondaires cèdent la place, du moins utile au plus utile, pour
     que les boutons de la fenêtre (Réduire, Agrandir, Fermer) restent toujours dans le coin :
     d'abord le mot « Pointo » (le logo reste), puis Ctrl+K et la version, puis la recherche se
     réduit à une loupe, puis Annuler/Rétablir et le mot « Fichier », enfin Précédent/Suivant et
     le nom du fichier. Tout reste accessible au clavier (Ctrl+K, Ctrl+Z, Alt+←) et dans le menu
     Fichier. Les seuils sont en rem et mesurés sur le bandeau lui-même (requêtes de conteneur) :
     ils suivent la taille du texte choisie dans les Paramètres. À 100 %, 70rem = 1 120 px. */
  @container bandeau (max-width: 70rem) {
    h1 { display: none; }
  }
  @container bandeau (max-width: 64rem) {
    .version, .chercher kbd { display: none; }
    .chercher { flex-basis: 11rem; }
    .fichier { max-width: 12rem; }
  }
  @container bandeau (max-width: 56rem) {
    .texte-chercher, .texte-nouveau { display: none; }
    .nouveau { padding: 0.4rem 0.5rem; }
    .chercher { flex: none; padding: 0.35rem 0.55rem; }
    .fichier { max-width: 10rem; }
  }
  @container bandeau (max-width: 48rem) {
    .annuler-refaire, .texte-fichier { display: none; }
    .fichier-menu { min-width: 0; padding: 0.35rem 0.5rem; }
    .fichier { max-width: 7rem; }
  }
  @container bandeau (max-width: 40rem) {
    .naviguer, .fichier { display: none; }
  }
  @container bandeau (max-width: 22rem) {
    .logo, .chercher { display: none; }
  }

  .bandeau.grave {
    background: color-mix(in srgb, var(--crayon) 16%, var(--surface));
    border-bottom-color: color-mix(in srgb, var(--crayon) 45%, transparent);
  }
  .bandeau {
    background: color-mix(in srgb, #ffb703 22%, var(--surface));
    color: var(--texte);
    border-bottom: 1px solid color-mix(in srgb, #ffb703 45%, transparent);
    padding: 0.6rem clamp(0.75rem, 2vw, 1.5rem);
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: center;
  }
  main {
    padding: var(--esp-page);
    max-width: 1400px;
    margin: 0 auto;
    width: 100%;
    box-sizing: border-box;
    min-width: 0;
  }

  .notifs {
    position: fixed;
    right: clamp(0.75rem, 2vw, 1.5rem);
    bottom: clamp(0.75rem, 2vw, 1.5rem);
    z-index: 70;
    display: grid;
    gap: 0.6rem;
    width: min(23rem, calc(100vw - 1.5rem));
    pointer-events: none;
  }
  /* Au-dessus de la fenêtre « Chargement… » (lib/notifs.js) : on efface le style par défaut d'un popover. */
  .notifs:popover-open {
    inset: auto clamp(0.75rem, 2vw, 1.5rem) clamp(0.75rem, 2vw, 1.5rem) auto;
    height: auto;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    overflow: visible;
  }
  .notif {
    pointer-events: auto;
    background: var(--surface);
    color: var(--texte);
    border: 1px solid var(--bordure);
    border-left: 4px solid var(--encre);
    border-radius: 12px;
    padding: 0.8rem 0.9rem;
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.22);
  }
  .notif-tete {
    display: flex;
    gap: 0.7rem;
    align-items: flex-start;
  }
  .notif-tete > div,
  .notif-texte {
    flex: 1;
    display: grid;
    gap: 0.1rem;
  }
  .notif-sous {
    color: var(--texte-doux);
    font-size: 0.9rem;
  }
  .notif-icone {
    display: grid;
    place-items: center;
    flex: none;
    width: 2rem;
    height: 2rem;
    border-radius: 50%;
    background: var(--encre);
    color: var(--sur-encre);
    font-weight: 700;
    animation: pulse 1.8s ease-out 2;
  }
  .notif-fermer {
    flex: none;
    padding: 0.1rem 0.45rem !important;
    line-height: 1;
  }
  .notif p,
  .notif details {
    margin: 0.5rem 0 0 2.7rem;
    font-size: 0.9rem;
  }
  .notif pre {
    white-space: pre-wrap;
    font: inherit;
    max-height: 10rem;
    overflow-y: auto;
  }
  .notif-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 0.7rem;
  }
  @keyframes pulse {
    from { box-shadow: 0 0 0 0 color-mix(in srgb, var(--encre) 55%, transparent); }
    to { box-shadow: 0 0 0 12px transparent; }
  }
  @media (prefers-reduced-motion: reduce) {
    .notif-icone { animation: none; }
  }
</style>

<script>
  import { sansDoublon } from "./lib/garde.js";
  // Registre d'un compte, façon Money : en-tête du compte (soldes, Rapprocher…, Tickets), vues
  // rapides, liste des opérations suivie des échéances à venir (lignes hachurées), courbe de
  // prévision, et formulaire de saisie ancré en bas. Choisir une ligne la charge dans le
  // formulaire pour la corriger. Le rapprochement se fait ici même : la liste se limite aux
  // opérations du relevé, avec un bandeau Relevé / Pointé / Écart.
  import { zoneDefilement } from "./lib/defilement.js";
  import { dateFr } from "./lib/format.js";
  import { compteActif, choisirCompte, demande, prendre } from "./lib/compteActif.svelte.js";
  import { reglages, appliquer } from "./lib/reglages.svelte.js";
  import { onDestroy, tick, untrack } from "svelte";
  import {
    listeComptes, registre, listeCategories,
    genererPrelevementsCarte, aujourdHui, basculerPointage, pointerOperations, supprimerOperation, supprimerOperations, classerOperations, tiersDuCompte, choisirPhotos, lireTicket, reglagesIa,
    resumeComptes, previsionCompte, etatFichier, validerOccurrence, ignorerOccurrence,
    vueRapprochement, demarrerRapprochement, terminerRapprochement, abandonnerRapprochement,
  } from "./lib/api.js";
  import { suiteCompteActif } from "./lib/navigation.js";
  import { FILTRE_VIDE, VUE_PAR_DEFAUT, cleCompte, lireFiltres, ecrireFiltres, estPersonnalisee, filtreDeVue, prevuesFiltrees } from "./lib/filtresRegistre.js";
  import TicketValidation from "./TicketValidation.svelte";
  import EnvoiTelephone from "./EnvoiTelephone.svelte";
  import { etatEnvoiTelephone, retirerPhotoTelephone } from "./lib/api.js";
  import { surChangement } from "./lib/telephone.svelte.js";
  import OperationEdition from "./OperationEdition.svelte";
  import VisionneusePdf from "./VisionneusePdf.svelte";
  import Visionneuse from "./Visionneuse.svelte";
  import { contenuPiece, ouvrirPiece, enregistrerPieceSous, listePieces, arreterLectureTicket, imagePiece, tournerPiece } from "./lib/api.js";
  import VirementFormulaire from "./VirementFormulaire.svelte";
  import FormulaireSaisie from "./FormulaireSaisie.svelte";
  import ChoixCategorie from "./ChoixCategorie.svelte";
  import ChoixTiers from "./ChoixTiers.svelte";
  import Courbe from "./Courbe.svelte";
  import Icone from "./Icone.svelte";
  import Segments from "./Segments.svelte";
  import { versionWeb } from "./lib/web.js";
  import { appareil } from "./lib/appareil.svelte.js";
  import MontantAnime from "./MontantAnime.svelte";
  import { slide } from "svelte/transition";
  import { duree } from "./lib/reglages.svelte.js";
  import { annoncer, annoncerAnnulable } from "./lib/annonces.svelte.js";
  import { fenetreBasse, indexPourDate, totalSelection, resumeSuppression, dansChamp, SEUIL_FENETRE, fenetrePour, lignesLarges, largeurParCaracteres, texteTiers } from "./lib/registre.js";
  import { interpreterDate } from "./lib/saisie.js";
  import { montantCourt, symbole } from "./lib/format.js";
  import { ouvrirMenu, copierTexte } from "./lib/menuContextuel.svelte.js";

  let { lectureSeule = false, rafraichir = 0, onmodifie = () => {}, onaller = () => {} } = $props();

  let comptes = $state([]);
  let categories = $state([]);
  let compteId = $state(null);
  // Lignes du registre (filtres appliqués). Toujours remplacées, jamais modifiées sur place :
  // $state.raw évite d'envelopper chacune (des milliers sur un gros compte) dans un proxy réactif.
  let toutes = $state.raw([]);
  let erreur = $state("");
  let info = $state("");
  let tri = $state("date");
  let decroissant = $state(VUE_PAR_DEFAUT.decroissant);
  let filtre = $state({ ...FILTRE_VIDE });
  let filtresOuverts = $state(false);
  const ETATS = { non_pointe: "non pointées", pointe: "pointées", rapproche: "rapprochées" };
  const fr = (d) => d.split("-").reverse().join("/");
  /** Filtres en cours, en clair, chacun avec ce qu'il faut remettre à zéro pour l'enlever. */
  const filtresActifs = $derived.by(() => {
    const f = filtre;
    const l = [];
    if (f.texte.trim()) l.push([`« ${f.texte.trim()} »`, { texte: "" }]);
    if (f.du) l.push([`depuis le ${fr(f.du)}`, { du: "" }]);
    if (f.au) l.push([`jusqu'au ${fr(f.au)}`, { au: "" }]);
    if (f.montant_min) l.push([`montant ≥ ${f.montant_min}`, { montant_min: "" }]);
    if (f.montant_max) l.push([`montant ≤ ${f.montant_max}`, { montant_max: "" }]);
    if (f.categorie_id !== null) l.push([categories.find((c) => c.id === f.categorie_id)?.libelle ?? "catégorie", { categorie_id: null }]);
    if (f.etat) l.push([ETATS[f.etat], { etat: null }]);
    return l;
  });
  function retirerFiltre(remise) {
    Object.assign(filtre, remise);
    recharger();
  }
  /** Retire filtres et recherche, et revient au tri par date (dans le sens choisi). */
  function montrerPrevues() {
    deplierPrevues(true);
    vueRapide = "toutes";
    Object.assign(filtre, FILTRE_VIDE);
    if (tri !== "date") {
      tri = "date";
      decroissant = VUE_PAR_DEFAUT.decroissant;
    }
    recharger();
  }
  function effacerFiltres() {
    Object.assign(filtre, FILTRE_VIDE);
    recharger();
  }

  // Confirmation d'une modification, avec « Annuler » (comme Ctrl+Z) : affichée hors de la page,
  // pour que la liste ne bouge pas (lib/annonces.svelte.js).
  const confirmer = annoncerAnnulable;
  // Lignes qui viennent d'être saisies ou corrigées : éclairées un instant, pour les retrouver.
  let fraiches = $state(new Set());
  let pointeeA = $state(null); // id de la case qu'on vient de cliquer (animation)
  let edition = $state(null); // id d'opération en cours de modification (0 = nouvelle, ventilée)
  let pdfVu = $state(null); // { id, nom } du PDF joint ouvert depuis le trombone de la ligne
  let photoVue = $state(null); // { id, titre, miniature } de la photo jointe ouverte de même

  // Trombone d'une ligne : le PDF ou la photo joint s'affiche directement en grand ; sans l'un
  // ni l'autre (pièce illisible), le détail de l'opération s'ouvre.
  async function voirPieces(e, l) {
    e?.stopPropagation();
    if (!l.pdf) {
      const liste = await listePieces(l.id).catch(() => []);
      const photo = liste.find((p) => p.type_mime?.startsWith("image/"));
      if (!photo) return (edition = l.id);
      photoVue = { id: photo.id, miniature: photo.miniature, titre: `${texteTiers(l) || "Opération"} du ${dateFr(l.date)} · ${photo.nom}` };
      return;
    }
    pdfVu = { id: l.pdf, nom: `${texteTiers(l) || "Opération"} du ${dateFr(l.date)}` };
    // Vrai nom du fichier (titre, « Enregistrer sous… »).
    listePieces(l.id)
      .then((liste) => {
        const p = liste.find((x) => x.id === l.pdf);
        if (p && pdfVu?.id === p.id) pdfVu = { id: p.id, nom: p.nom };
      })
      .catch(() => {});
  }
  let virement = $state(null); // null | { id } pour la boîte de virement
  // Tickets photographiés à valider, un par un (F-62 : jusqu'à 20 à la fois).
  const LOT_MAX = 20;
  let lot = $state(null); // { chemins, index, lectures: Map chemin → Promise, valides, telephone }

  // Photos envoyées depuis le téléphone (QR code) : elles attendent dans une file jusqu'à leur
  // validation ici ; une photo validée quitte la file (elle est jointe à l'opération).
  let fenetreTelephone = $state(false);
  let recuesTelephone = $state(0);
  async function compterRecues() {
    recuesTelephone = await etatEnvoiTelephone().then((v) => v.en_attente.length).catch(() => recuesTelephone);
  }
  $effect(() => {
    if (versionWeb) return;
    untrack(compterRecues);
    return surChangement(compterRecues);
  });

  async function photographie() {
    const chemins = await choisirPhotos("Tickets et factures (photo ou PDF)");
    lancerLot(chemins, false);
  }

  async function traiterRecues(chemins = null) {
    const liste = chemins ?? (await etatEnvoiTelephone().then((v) => v.en_attente).catch(() => []));
    lancerLot(liste, true);
  }

  async function lancerLot(chemins, telephone) {
    if (!chemins.length) return;
    info = "";
    if (chemins.length > LOT_MAX) {
      info = `${chemins.length} photos choisies : les ${LOT_MAX} premières sont traitées.`;
      chemins = chemins.slice(0, LOT_MAX);
    }
    // En lot, les lectures s'enchaînent d'avance, une à la fois, pendant que vous validez.
    const lectures = new Map();
    let actif = false;
    if (chemins.length > 1) {
      actif = await reglagesIa().then((v) => v.reglages.fournisseur !== "desactivee").catch(() => false);
    }
    if (actif) {
      let chaine = Promise.resolve();
      for (const c of chemins) {
        const p = chaine.then(() => lireTicket(c));
        p.catch(() => {});
        lectures.set(c, p);
        chaine = p.catch(() => {});
      }
    }
    lot = { chemins, index: 0, lectures, valides: 0, telephone };
  }

  /** `retirer` : la photo quitte la file du téléphone (validée, donc jointe, ou écartée). */
  function suivant(valide, retirer = valide) {
    if (!lot) return;
    if (valide) lot.valides += 1;
    if (retirer && lot.telephone) retirerPhotoTelephone(lot.chemins[lot.index]).catch(() => {}).finally(compterRecues);
    if (lot.index + 1 < lot.chemins.length) lot.index += 1;
    else terminerLot();
  }

  function terminerLot() {
    // Lot arrêté : les lectures faites d'avance pour les tickets suivants sont abandonnées.
    if (lot && lot.lectures.size) arreterLectureTicket(null).catch(() => {});
    if (lot && lot.chemins.length > 1) {
      info = `${lot.valides} ticket${lot.valides > 1 ? "s" : ""} enregistré${lot.valides > 1 ? "s" : ""} sur ${lot.chemins.length}.`;
    }
    lot = null;
  }

  const compte = $derived(comptes.find((c) => c.id === compteId));

  // --- En-tête du compte : soldes (actuel, pointé, prévu en fin de mois) --------------------
  let resume = $state(null);
  const infos = $derived(resume?.groupes.flatMap((g) => g.comptes).find((c) => c.id === compteId) ?? null);
  async function chargerResume() {
    resume = await resumeComptes().catch(() => resume);
  }

  // --- Vues rapides ----------------------------------------------------------------------------
  const VUES = [
    ["toutes", "Toutes"],
    ["60j", "60 derniers jours"],
    ["mois", "Ce mois-ci"],
    ["non_pointees", "Non pointées"],
  ];
  let vueRapide = $state("toutes");
  function choisirVue(v) {
    vueRapide = v;
    Object.assign(filtre, filtreDeVue(v, aujourdHui()));
    recharger();
  }

  // --- Filtres mémorisés par compte (sur ce PC, entre deux ouvertures et au redémarrage) -------
  let fichier = null; // chemin du fichier ouvert : distingue les comptes de deux fichiers
  let memoireDe = null; // compte dont la vue mémorisée est appliquée
  const stockage = () => {
    try {
      return localStorage;
    } catch {
      return null;
    }
  };
  /** Avant chaque lecture : reprend la vue mémorisée en arrivant sur un compte, sinon la retient. */
  function suivreFiltres() {
    const cle = cleCompte(fichier, compteId);
    const etat = () => ({ vue: vueRapide, filtre, tri, decroissant });
    if (cle === memoireDe) return ecrireFiltres(stockage(), cle, etat());
    memoireDe = cle;
    const v = lireFiltres(stockage(), cle, aujourdHui());
    vueRapide = v.vue;
    Object.assign(filtre, v.filtre, { texte: filtre.texte });
    tri = v.tri;
    decroissant = v.decroissant;
  }
  const personnalisee = $derived(estPersonnalisee({ vue: vueRapide, filtre, tri, decroissant }));
  function reinitialiserFiltres() {
    vueRapide = "toutes";
    Object.assign(filtre, FILTRE_VIDE);
    tri = "date";
    decroissant = VUE_PAR_DEFAUT.decroissant;
    recharger();
  }

  // --- Échéances à venir (lignes hachurées) et courbe de prévision ------------------------------
  let prevision = $state(null);
  async function chargerPrevision() {
    const id = compteId;
    if (id === null) return (prevision = null);
    const p = await previsionCompte(id, 60).catch(() => null);
    if (id === compteId) prevision = p; // sinon le compte a changé entre-temps
  }
  /** La première occurrence de chaque échéance peut être saisie (les suivantes, une à une). */
  const premieres = $derived.by(() => {
    const vues = new Set();
    const ok = new Set();
    for (const l of prevision?.lignes ?? []) {
      if (!vues.has(l.echeance_id)) {
        vues.add(l.echeance_id);
        ok.add(`${l.echeance_id}:${l.date}`);
      }
    }
    return ok;
  });
  // Les lignes prévues suivent les opérations quand la liste est dans l'ordre des dates (plus
  // anciennes ou plus récentes en haut). « Ce mois-ci », « 60 derniers jours », « Non pointées »
  // et la recherche les gardent (voir prevuesFiltrees) ; les autres filtres les masquent.
  const prevuesGardees = $derived(!rappro && tri === "date" ? prevuesFiltrees(prevision?.lignes, filtre, aujourdHui()) : []);
  const afficherPrevues = $derived(prevuesGardees.length > 0);
  // Plus récentes en haut : la plus lointaine en premier, la plus proche contre les opérations.
  const lignesPrevues = $derived(decroissant ? [...prevuesGardees].reverse() : prevuesGardees);
  // Fenêtre basse (1280 × 800…) : courbe et échéances repliées d'origine, chacune se déplie d'un
  // clic. Le choix est mémorisé à part de celui fait sur un grand écran.
  let hauteurEcran = $state(0);
  const basse = $derived(fenetreBasse(hauteurEcran, reglages.taille));
  const courbeVisible = $derived(reglages.prevision_registre && (!basse || reglages.prevision_fenetre_basse));
  const prevuesDepliees = $derived(basse ? reglages.prevues_fenetre_basse : reglages.prevues_registre);
  const prevuesEnRetard = $derived(prevuesGardees.filter((l) => l.en_retard && l.date < aujourdHui()).length);
  function basculerCourbe() {
    const visible = !courbeVisible;
    if (basse) reglages.prevision_fenetre_basse = visible;
    if (visible || !basse) reglages.prevision_registre = visible;
    appliquer();
  }
  function deplierPrevues(oui) {
    reglages[basse ? "prevues_fenetre_basse" : "prevues_registre"] = oui;
    appliquer();
  }
  // Échéances attendues mais masquées par un filtre ou un tri : on le dit, sinon on les croit perdues.
  const prevuesMasquees = $derived(!rappro ? (prevision?.lignes.length ?? 0) - prevuesGardees.length : 0);
  let saisieMontant = $state(null); // { cle, montant } : montant ajusté avant « Saisir »
  const saisirPrevue = sansDoublon(saisirPrevueSansGarde);
  async function saisirPrevueSansGarde(l) {
    erreur = "";
    const cle = `${l.echeance_id}:${l.date}`;
    try {
      // Montant ajusté tapé sans signe : il garde le sens de l'échéance.
      const brut = saisieMontant?.cle === cle ? saisieMontant.montant.trim().replace(/^[-−+]\s*/, "") : "";
      const montant = brut ? (l.centimes < 0 && !l.virement ? `-${brut}` : brut) : null;
      await validerOccurrence(l.echeance_id, l.date, montant);
      saisieMontant = null;
      await recharger();
      onmodifie();
      confirmer(`Échéance « ${l.libelle} » du ${dateFr(l.date)} saisie.`);
    } catch (e) {
      erreur = String(e);
    }
  }
  const ignorerPrevue = sansDoublon(ignorerPrevueSansGarde);
  async function ignorerPrevueSansGarde(l) {
    erreur = "";
    try {
      await ignorerOccurrence(l.echeance_id, l.date);
      await recharger();
      onmodifie();
      confirmer(`Échéance « ${l.libelle} » du ${dateFr(l.date)} ignorée.`);
    } catch (e) {
      erreur = String(e);
    }
  }
  const pointBas = $derived(prevision?.point_bas ? prevision.points.findIndex((p) => p.date === prevision.point_bas.date) : null);

  // --- Rapprochement depuis le registre ------------------------------------------------------
  let rappro = $state(null); // vue du rapprochement en cours, quand le mode est actif
  let dialogueRappro = $state(null); // { date, solde, propose } : boîte de lancement
  let boiteRappro = $state();
  let confirmeAjustement = $state(false);
  const idsRappro = $derived(new Set((rappro?.en_cours?.operations ?? []).map((o) => o.id)));
  // En rapprochement, seules les opérations du relevé restent affichées.
  const lignes = $derived(rappro ? toutes.filter((l) => idsRappro.has(l.id)) : toutes);

  async function rapprocher() {
    erreur = "";
    try {
      const v = await vueRapprochement(compteId);
      if (v.en_cours) {
        rappro = v;
        confirmeAjustement = false;
        return;
      }
      dialogueRappro = {
        date: v.releve_propose?.date ?? aujourdHui(),
        solde: v.releve_propose?.solde ?? "",
        propose: !!v.releve_propose,
        debut: v.solde_debut,
        devise: v.devise,
        libelle: v.libelle_releve,
      };
      await tick();
      boiteRappro?.showModal();
    } catch (e) {
      erreur = String(e);
    }
  }
  const commencerRappro = sansDoublon(commencerRapproSansGarde);
  async function commencerRapproSansGarde() {
    erreur = "";
    try {
      await demarrerRapprochement(compteId, dialogueRappro.date, dialogueRappro.solde);
      boiteRappro?.close();
      dialogueRappro = null;
      rappro = await vueRapprochement(compteId);
      onmodifie();
    } catch (e) {
      dialogueRappro.erreur = String(e);
    }
  }
  async function majRappro() {
    if (!rappro) return;
    try {
      const v = await vueRapprochement(compteId);
      rappro = v.en_cours ? v : null;
    } catch {
      rappro = null;
    }
  }
  async function terminerRappro(ajuster) {
    erreur = "";
    try {
      const n = await terminerRapprochement(rappro.en_cours.id, ajuster);
      rappro = null;
      confirmeAjustement = false;
      await recharger();
      onmodifie();
      annoncer(n > 1 ? `Rapprochement terminé : ${n} opérations rapprochées.` : `Rapprochement terminé : ${n} opération rapprochée.`);
    } catch (e) {
      erreur = String(e);
    }
  }
  async function abandonnerRappro() {
    erreur = "";
    try {
      await abandonnerRapprochement(rappro.en_cours.id);
      rappro = null;
      await recharger();
      onmodifie();
      annoncer("Rapprochement abandonné (les opérations pointées le restent).", { genre: "info" });
    } catch (e) {
      erreur = String(e);
    }
  }
  function pauseRappro() {
    rappro = null;
    annoncer("Rapprochement en pause : le pointage est gardé. « Rapprocher… » le reprend.", { genre: "info" });
  }

  // --- Formulaire de saisie ancré ------------------------------------------------------------
  let formulaire = $state();
  let ligneFormulaire = $state(null); // id de l'opération chargée dans le formulaire
  let demandeMode = $state(null);
  let voletSaisie = $state(false); // Pointo en ligne, téléphone et tablette : la saisie s'ouvre dans un volet

  let chargement = false; // charger() en cours : il choisit lui-même le compte à afficher
  async function charger() {
    erreur = "";
    chargement = true;
    try {
      comptes = (await listeComptes()).filter((c) => !c.ferme);
      if (fichier === null) fichier = (await etatFichier().catch(() => null))?.chemin ?? "";
      categories = await listeCategories();
      // Le compte actif (choisi ailleurs, ou d'un clic à l'accueil) prime sur le compte affiché.
      if (compteId === null || compteId !== compteActif.id || !comptes.some((c) => c.id === compteId)) {
        compteId = choisirCompte(comptes);
        rappro = null;
        ligneFormulaire = null;
      }
      await recharger();
      await prendreDemandes();
    } catch (e) {
      erreur = String(e);
    } finally {
      chargement = false;
    }
  }

  // Défilement : boutons « ↑ Début » / « ↓ Dernières opérations » (Ctrl+Début / Ctrl+Fin), et à
  // l'ouverture d'un compte, la liste se place sur les opérations les plus récentes.
  let tableau = $state();
  let enHaut = $state(true);
  let enBas = $state(true);
  let dernierCompteAffiche = null;

  /** Élément qui fait défiler le registre (la page, ou un parent avec un ascenseur). */
  function defileur() {
    for (let el = tableau?.parentElement; el; el = el.parentElement) {
      const o = getComputedStyle(el).overflowY;
      if ((o === "auto" || o === "scroll") && el.scrollHeight > el.clientHeight) return el;
    }
    return document.scrollingElement ?? document.documentElement;
  }
  function majPosition() {
    const d = defileur();
    enHaut = d.scrollTop < 40;
    enBas = d.scrollHeight - d.clientHeight - d.scrollTop < 40;
  }
  async function defiler(versLeBas, doux = true) {
    // Gros registre : les lignes du bout visé sont mises en place avant de s'y rendre.
    if (fenetre) {
      placerFenetre(versLeBas ? lignes.length - 1 : 0);
      await tick();
      mesurerLignes();
      await tick();
    }
    const d = defileur();
    const depart = d.scrollTop;
    d.scrollTo({ top: versLeBas ? d.scrollHeight : 0, behavior: doux ? "smooth" : "auto" });
    // Les lignes réelles n'ont pas toutes la hauteur estimée : on finit bien au bout.
    if (fenetre) {
      const finir = () => {
        if (versLeBas && fenetre?.[1] === lignes.length) d.scrollTo({ top: d.scrollHeight });
        if (!versLeBas && fenetre?.[0] === 0) d.scrollTo({ top: 0 });
      };
      if (!doux) finir();
      else if (Math.abs(d.scrollTop - depart) > 1 || Math.abs((versLeBas ? d.scrollHeight - d.clientHeight : 0) - depart) > 1) {
        // Fin du défilement doux (au plus tard 2 s après, pour ne jamais rattraper un défilement de l'utilisateur).
        const cible = d === document.scrollingElement ? window : d;
        const fin = () => { clearTimeout(garde); finir(); };
        const garde = setTimeout(() => cible.removeEventListener("scrollend", fin), 2000);
        cible.addEventListener("scrollend", fin, { once: true });
      }
    }
  }

  // --- Gros registre : seules les lignes autour de l'écran sont dans la page (lib/registre.js) ---
  let debutFenetre = $state(0);
  let finFenetre = $state(0);
  let hauteurLigne = $state(34); // hauteur moyenne mesurée d'une ligne, pour les espaces vides
  const virtuel = $derived(lignes.length > SEUIL_FENETRE);
  /** [début, fin) des lignes dans la page, ou null si toutes y sont. */
  const fenetre = $derived.by(() => {
    if (!virtuel) return null;
    const n = lignes.length;
    if (finFenetre === 0) return fenetrePour(n, recentesEnBas ? n - 1 : 0, 30);
    const fin = Math.min(n, Math.max(finFenetre, 1));
    return [Math.min(debutFenetre, fin - 1), fin];
  });
  const visibles = $derived(fenetre ? lignes.slice(fenetre[0], fenetre[1]) : lignes);
  /** Lignes invisibles et sans hauteur qui fixent la largeur des colonnes (voir lignesLarges). */
  const larges = $derived(virtuel ? lignesLarges(lignes, mesureTexte()) : []);
  function mesureTexte() {
    const ctx = document.createElement("canvas").getContext("2d");
    if (!ctx || !tableau) return undefined;
    ctx.font = getComputedStyle(tableau).font;
    return largeurParCaracteres((c) => ctx.measureText(c).width);
  }
  function lignesDansEcran() {
    return Math.ceil(window.innerHeight / Math.max(hauteurLigne, 16)) + 1;
  }
  function placerFenetre(index) {
    [debutFenetre, finFenetre] = fenetrePour(lignes.length, index, lignesDansEcran());
  }
  /** Position des lignes affichées à l'écran ; met à jour la hauteur moyenne d'une ligne. */
  function mesurerLignes() {
    if (!fenetre || !corps) return null;
    const [d, f] = fenetre;
    const premiere = corps.rows[d > 0 ? 1 : 0];
    const derniere = corps.rows[(d > 0 ? 1 : 0) + (f - d) - 1];
    if (!premiere || !derniere) return null;
    const haut = premiere.getBoundingClientRect().top;
    const bas = derniere.getBoundingClientRect().bottom;
    if (bas > haut) hauteurLigne = (bas - haut) / (f - d);
    return { d, f, haut, bas };
  }
  /** Ligne du registre en haut de l'écran, estimée d'après les espaces vides et les lignes affichées. */
  function majFenetre() {
    const m = mesurerLignes();
    if (!m) return;
    const { d, f, haut, bas } = m;
    // Haut de l'écran utile : sous la barre du haut et les titres collés.
    const ecran = (tableau?.tHead?.getBoundingClientRect().bottom ?? 0) > 0 ? Math.max(0, tableau.tHead.getBoundingClientRect().bottom) : 0;
    let index;
    if (ecran < haut) index = d - (haut - ecran) / hauteurLigne;
    else if (ecran <= bas) index = d + (ecran - haut) / ((bas - haut) / (f - d));
    else index = f + (ecran - bas) / hauteurLigne;
    const nouvelle = fenetrePour(lignes.length, index, lignesDansEcran(), fenetre);
    if (nouvelle !== fenetre) [debutFenetre, finFenetre] = nouvelle;
  }
  let imageFenetre = 0;
  function surDefilement() {
    majPosition();
    if (fenetre && !imageFenetre) imageFenetre = requestAnimationFrame(() => { imageFenetre = 0; majFenetre(); });
  }
  // Les opérations les plus récentes : en bas si la liste est triée par date croissante.
  const recentesEnBas = $derived(!(tri === "date" && decroissant));
  $effect(() => {
    window.addEventListener("scroll", surDefilement, true);
    window.addEventListener("resize", surDefilement);
    return () => {
      window.removeEventListener("scroll", surDefilement, true);
      window.removeEventListener("resize", surDefilement);
      cancelAnimationFrame(imageFenetre);
    };
  });

  // Numéro de la dernière lecture demandée : une réponse plus ancienne (frappe rapide dans la
  // recherche, clics rapprochés sur deux comptes) n'écrase pas la plus récente.
  let derniereLecture = 0;

  // Hauteur de l'en-tête fixe : les titres de colonnes se collent dessous, et une ligne activée
  // au clavier ne se cache pas derrière (scroll-padding de la page).
  let hauteurTete = $state(0);
  $effect(() => {
    const zone = zoneDefilement();
    const fixe = matchMedia("(min-width: 760px) and (min-height: 561px)").matches;
    zone.style.scrollPaddingTop = fixe ? `calc(${hauteurTete}px + 3rem)` : "";
    return () => (zone.style.scrollPaddingTop = "");
  });
  // Recherche tapée au clavier : une seule relecture 200 ms après la dernière lettre (au lieu
  // de quatre appels par lettre). Seule la liste dépend du texte cherché.
  let minuterieRecherche;
  function rechercher() {
    clearTimeout(minuterieRecherche);
    minuterieRecherche = setTimeout(relireListe, 200);
  }
  async function relireListe() {
    const lecture = ++derniereLecture;
    if (compteId === null) return (toutes = []);
    suivreFiltres();
    try {
      const resultat = await registre(compteId, filtre, tri, decroissant);
      if (lecture !== derniereLecture) return;
      toutes = resultat;
      erreur = "";
      await tick();
      majPosition();
      majFenetre();
    } catch (e) {
      if (lecture === derniereLecture) erreur = String(e);
    }
  }
  onDestroy(() => clearTimeout(minuterieRecherche));

  async function recharger() {
    const lecture = ++derniereLecture;
    if (compteId === null) return (toutes = []);
    suivreFiltres();
    chargerResume();
    chargerPrevision();
    majRappro();
    try {
      const resultat = await registre(compteId, filtre, tri, decroissant);
      if (lecture !== derniereLecture) return;
      toutes = resultat;
      erreur = "";
      await tick();
      if (dernierCompteAffiche !== compteId) {
        dernierCompteAffiche = compteId;
        if (tri === "date") await defiler(recentesEnBas, false);
      }
      majPosition();
      majFenetre();
    } catch (e) {
      if (lecture === derniereLecture) erreur = String(e);
    }
  }

  // Premier chargement, puis à chaque modification ailleurs (l'effet s'exécute aussi au montage :
  // un onMount(charger) en plus chargeait tout deux fois).
  $effect(() => {
    rafraichir;
    untrack(charger);
  });

  /** Affiche un autre compte : le pointage, la saisie et la sélection en cours ne le suivent pas. */
  function afficherCompte(id) {
    compteId = id;
    compteActif.id = id;
    rappro = null;
    ligneFormulaire = null;
    selection = new Set();
    curseur = -1;
    recharger();
  }

  // Compte choisi ailleurs alors que le registre est déjà ouvert (barre latérale, Accueil, Ctrl+K,
  // Précédent / Suivant) : sans cet effet, le registre restait sur l'ancien compte.
  $effect(() => {
    const id = compteActif.id;
    untrack(() => {
      if (chargement) return;
      const suite = suiteCompteActif(id, compteId, comptes);
      if (suite === "basculer") afficherCompte(id);
      else if (suite === "recharger") charger();
    });
  });

  function trier(colonne) {
    if (tri === colonne) decroissant = !decroissant;
    else {
      tri = colonne;
      // La date repart dans le sens par défaut (plus récentes en haut).
      decroissant = colonne === "date" && VUE_PAR_DEFAUT.decroissant;
    }
    recharger();
  }

  /** Demandes venues d'ailleurs (Ctrl+K, rapports, Accueil) : ligne à montrer, saisie, rapprochement. */
  async function prendreDemandes() {
    const id = prendre("operation");
    if (id != null) {
      let i = lignes.findIndex((l) => l.id === id);
      if (i < 0 && (filtresActifs.length || vueRapide !== "toutes")) {
        Object.assign(filtre, FILTRE_VIDE);
        vueRapide = "toutes";
        await recharger();
        i = lignes.findIndex((l) => l.id === id);
      }
      if (i >= 0) {
        await tick();
        activer(i);
      }
    }
    if (prendre("tickets") != null && !lectureSeule && !versionWeb) photographie();
    const s = prendre("saisie");
    if (s != null && !lectureSeule) {
      await tick();
      ligneFormulaire = null;
      if (typeof s === "string") demandeMode = { mode: s };
      voletSaisie = true;
      // Dans le volet, pas de curseur : le clavier du téléphone couvrirait les champs.
      if (!appareil.volet) formulaire?.focaliser(true);
    }
    if (prendre("rapprocher") != null && !lectureSeule) rapprocher();
  }
  // Une demande arrive alors que le registre est déjà affiché. Pendant le premier chargement, c'est
  // charger() qui la prend, une fois les comptes et le formulaire en place (sinon le curseur ne
  // pouvait pas s'y placer).
  $effect(() => {
    if (demande.nom && !chargement && ["operation", "saisie", "rapprocher", "tickets"].includes(demande.nom)) untrack(prendreDemandes);
  });

  async function enregistre(message) {
    const corrigee = ligneFormulaire;
    const avant = new Set(toutes.map((l) => l.id));
    ligneFormulaire = null;
    voletSaisie = false;
    selection = new Set();
    curseur = -1;
    confirmer(message);
    await recharger();
    onmodifie();
    // Au-delà de deux nouvelles lignes, ce n'est pas la saisie : la vue a changé.
    const nouvelles = toutes.filter((l) => l.id === corrigee || !avant.has(l.id)).map((l) => l.id);
    if (nouvelles.length > 2) return;
    fraiches = new Set(nouvelles);
    setTimeout(() => (fraiches = new Set()), 2000);
  }

  // Sélection et déplacement au clavier dans la liste (flèches, Maj pour étendre).
  let curseur = $state(-1); // index de la ligne active, -1 = aucune
  let selection = $state(new Set()); // ids sélectionnés
  let ancre = -1; // début d'une sélection étendue (Maj+flèche ou Maj+clic)
  let corps = $state();
  let champRecherche = $state();
  const pointables = $derived(lignes.filter((l) => l.etat !== "rapproche"));
  const toutesPointees = $derived(pointables.length > 0 && pointables.every((l) => l.etat === "pointe"));
  const certainesPointees = $derived(pointables.some((l) => l.etat === "pointe"));

  // La liste change (filtre, compte, tri) : la sélection ne garde que les lignes encore visibles.
  $effect(() => {
    const ids = new Set(lignes.map((l) => l.id));
    if ([...selection].some((id) => !ids.has(id))) selection = new Set([...selection].filter((id) => ids.has(id)));
    if (curseur >= lignes.length) curseur = lignes.length - 1;
  });

  function activer(i, etendre = false, centrer = false) {
    if (!lignes.length) return;
    i = Math.max(0, Math.min(lignes.length - 1, i));
    if (etendre && ancre >= 0) {
      const [a, b] = ancre < i ? [ancre, i] : [i, ancre];
      selection = new Set(lignes.slice(a, b + 1).map((l) => l.id));
    } else {
      ancre = i;
      selection = new Set([lignes[i].id]);
    }
    curseur = i;
    etatLu = "";
    ligneFormulaire = selection.size === 1 ? lignes[i].id : null;
    montrerLigne(i, centrer);
  }
  async function montrerLigne(i, centrer) {
    if (fenetre && (i < fenetre[0] || i >= fenetre[1])) {
      placerFenetre(i - lignesDansEcran() / 2);
      await tick();
    }
    const decalage = fenetre ? (fenetre[0] > 0 ? 1 : 0) - fenetre[0] : 0;
    corps?.rows[i + decalage]?.scrollIntoView({ block: centrer ? "center" : "nearest" });
  }

  // --- Aller à : barre latérale de la liste (haut, aujourd'hui, une date, bas) -----------------
  /** Place la ligne `i` au milieu de l'écran, active, et rend le clavier à la liste. */
  function allerLigne(i) {
    if (i < 0) return;
    activer(i, false, true);
    tableau?.focus({ preventScroll: true });
  }
  function allerAujourdhui() {
    allerLigne(indexPourDate(lignes, aujourd(), tri, decroissant));
  }
  let boiteDate = $state(null); // null | { texte, erreur } : petite boîte « Aller à la date »
  let champAllerDate = $state();
  async function ouvrirAllerDate() {
    boiteDate = { texte: "", erreur: "" };
    await tick();
    champAllerDate?.focus();
  }
  function validerAllerDate() {
    const d = interpreterDate(boiteDate.texte, aujourd());
    if (!d) return (boiteDate.erreur = "Date non reconnue (ex. 15, 15/11, 15/11/2026).");
    boiteDate = null;
    allerLigne(indexPourDate(lignes, d, tri, decroissant));
  }
  const totalChoisi = $derived(totalSelection(lignes, selection));

  function clicLigne(e, i) {
    if (e.target.closest("button, input, select, a")) return;
    // Téléphone et tablette : toucher une opération ouvre sa fiche.
    if (appareil.volet) return void (edition = lignes[i].id);
    if (e.shiftKey && ancre >= 0) activer(i, true);
    else if (e.ctrlKey || e.metaKey) {
      const s = new Set(selection);
      s.has(lignes[i].id) ? s.delete(lignes[i].id) : s.add(lignes[i].id);
      selection = s;
      curseur = ancre = i;
      ligneFormulaire = s.size === 1 ? [...s][0] : null;
    } else activer(i);
    tableau?.focus({ preventScroll: true });
  }

  /** Lignes visées par une action : la sélection, sinon la ligne active. */
  function visees() {
    if (selection.size) return lignes.filter((l) => selection.has(l.id));
    return curseur >= 0 && lignes[curseur] ? [lignes[curseur]] : [];
  }

  async function appliquerPointage(liste, pointe) {
    erreur = "";
    info = "";
    try {
      const n = await pointerOperations(liste.map((l) => l.id), pointe);
      await recharger();
      onmodifie();
      if (liste.length > 1) {
        if (n) confirmer(pointe
          ? n > 1 ? `${n} opérations pointées.` : `${n} opération pointée.`
          : n > 1 ? `${n} opérations dépointées.` : `${n} opération dépointée.`);
        else annoncer(`Rien à changer : ces opérations sont déjà ${pointe ? "pointées" : "dépointées"} ou rapprochées.`, { genre: "info" });
      }
    } catch (e) {
      erreur = String(e);
    }
  }

  /** Espace : bascule la ligne active ; plusieurs lignes prennent l'état inverse de la première. */
  async function basculerVisees() {
    const choisies = visees();
    const liste = choisies.filter((l) => l.etat !== "rapproche");
    etatLu = "";
    if (!liste.length) {
      if (choisies.length) etatLu = "Rapprochée : verrouillée";
      return;
    }
    const pointe = liste[0].etat !== "pointe";
    await appliquerPointage(liste, pointe);
    // Plusieurs lignes : l'annonce affichée par appliquerPointage est déjà lue.
    if (liste.length === 1 && !erreur) etatLu = pointe ? "Pointée" : "Non pointée";
  }

  /** Clic sur une case (F-38) ; Maj+clic applique le même état à toutes les lignes entre les deux. */
  async function pointer(e, l, i) {
    if (e.shiftKey && ancre >= 0 && ancre !== i) {
      const [a, b] = ancre < i ? [ancre, i] : [i, ancre];
      const plage = lignes.slice(a, b + 1).filter((x) => x.etat !== "rapproche");
      curseur = i;
      selection = new Set(lignes.slice(a, b + 1).map((x) => x.id));
      return appliquerPointage(plage, l.etat !== "pointe");
    }
    ancre = curseur = i;
    pointeeA = l.id;
    erreur = "";
    try {
      await basculerPointage(l.id);
      await recharger();
      onmodifie();
    } catch (err) {
      erreur = String(err);
    }
  }

  function pointerTout() {
    return appliquerPointage(pointables, !toutesPointees);
  }

  async function supprimerActive() {
    const l = lignes[curseur];
    if (!l || l.etat === "rapproche") return;
    erreur = "";
    try {
      await supprimerOperation(l.id);
      confirmer(`Opération « ${texteTiers(l) || l.memo || l.montant} » supprimée.`);
      selection = new Set();
      await recharger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }

  // Suppression de plusieurs lignes : boîte de confirmation (nombre, total ; case d'approbation
  // si certaines sont rapprochées). Un seul Ctrl+Z rétablit tout.
  let suppression = $state(null); // null | { ids, centimes, rapprochees, confirme, erreur }
  let boiteSuppression = $state();
  let caseSuppression = $state();
  async function demanderSuppression() {
    const liste = visees();
    if (liste.length < 2) return supprimerActive();
    suppression = { ...resumeSuppression(liste), confirme: false, erreur: "" };
    await tick();
    boiteSuppression?.showModal();
  }
  const confirmerSuppression = sansDoublon(confirmerSuppressionSansGarde);
  async function confirmerSuppressionSansGarde() {
    const s = suppression;
    if (!s) return;
    if (s.rapprochees && !s.confirme) {
      s.erreur = s.rapprochees > 1 ? "Cochez « Je confirme » pour supprimer les opérations rapprochées." : "Cochez « Je confirme » pour supprimer l'opération rapprochée.";
      caseSuppression?.focus();
      return;
    }
    try {
      const n = await supprimerOperations(s.ids, s.rapprochees > 0);
      boiteSuppression?.close();
      suppression = null;
      selection = new Set();
      ligneFormulaire = null;
      erreur = "";
      confirmer(n > 1 ? `${n} opérations supprimées.` : `${n} opération supprimée.`);
      await recharger();
      onmodifie();
      tableau?.focus({ preventScroll: true });
    } catch (e) {
      s.erreur = String(e);
    }
  }

  // Changer la catégorie ou le tiers de plusieurs lignes (constat G1) : un champ laissé vide ne
  // change rien. Un seul Ctrl+Z rétablit tout.
  let classement = $state(null); // null | { ids, rapprochees, categorie_id, tiers, confirme, erreur }
  let boiteClassement = $state();
  let caseClassement = $state();
  let tiersClassement = $state.raw([]);
  async function demanderClassement() {
    const liste = visees();
    if (liste.length < 2) return;
    // Un virement garde son tiers et sa catégorie : rapproché, il n'a rien à confirmer.
    const { ids } = resumeSuppression(liste);
    const { rapprochees } = resumeSuppression(liste.filter((l) => !l.virement));
    classement = { ids, rapprochees, categorie_id: null, tiers: "", confirme: false, erreur: "" };
    tiersClassement = [];
    tiersDuCompte(compteId).then((t) => (tiersClassement = t)).catch(() => {});
    await tick();
    boiteClassement?.showModal();
  }
  const confirmerClassement = sansDoublon(async () => {
    const c = classement;
    if (!c) return;
    if (c.categorie_id == null && !c.tiers.trim()) {
      c.erreur = "Choisissez une catégorie ou un tiers.";
      return;
    }
    if (c.rapprochees && !c.confirme) {
      c.erreur = "Cochez « Je confirme » pour modifier des opérations rapprochées.";
      caseClassement?.focus();
      return;
    }
    try {
      const { modifiees: n, ignorees } = await classerOperations(c.ids, c, c.confirme);
      boiteClassement?.close();
      classement = null;
      erreur = "";
      if (!n) annoncer("Rien à changer dans ces opérations.", { genre: "info" });
      else if (ignorees) confirmer(`Opérations modifiées : ${n}. Laissées telles quelles (virement, ventilation ou titres) : ${ignorees}.`);
      else confirmer(`Opérations modifiées : ${n}.`);
      await recharger();
      onmodifie();
      tableau?.focus({ preventScroll: true });
    } catch (e) {
      if (classement) c.erreur = String(e);
      else erreur = String(e);
    }
  });

  // --- Clic droit sur une ligne : les actions de la ligne (ou de la sélection) ----------------
  function menuLigne(e, l, i) {
    // Comme dans l'Explorateur : un clic droit hors de la sélection choisit cette ligne seule.
    if (!selection.has(l.id)) activer(i);
    else if (selection.size === 1) curseur = i;
    tableau?.focus({ preventScroll: true });
    const liste = visees();
    if (liste.length > 1) {
      const pointables = liste.filter((x) => x.etat !== "rapproche");
      return ouvrirMenu(e, [
        !lectureSeule && { libelle: "Pointer", icone: "coche", raccourci: "Espace", desactive: !pointables.length, action: () => appliquerPointage(liste, true) },
        !lectureSeule && { libelle: "Dépointer", desactive: !pointables.length, action: () => appliquerPointage(liste, false) },
        !lectureSeule && { libelle: "Changer la catégorie ou le tiers…", icone: "crayon", action: demanderClassement },
        "-",
        { libelle: `Copier le total (${montantCourt(totalChoisi.centimes)})`, icone: "copier", action: () => copierTexte(montantCourt(totalChoisi.centimes)) },
        { libelle: "Désélectionner", raccourci: "Échap", action: () => { selection = new Set(); ligneFormulaire = null; } },
        "-",
        !lectureSeule && { libelle: `Supprimer les ${liste.length} lignes…`, icone: "corbeille", raccourci: "Suppr", danger: true, action: demanderSuppression },
      ], `${liste.length} lignes sélectionnées`);
    }
    const rapprochee = l.etat === "rapproche";
    ouvrirMenu(e, [
      !lectureSeule && { libelle: "Modifier", icone: "crayon", raccourci: "Entrée", action: () => (appareil.volet ? (edition = l.id) : formulaire?.focaliser()) },
      { libelle: "Détails et pièces jointes…", icone: "oeil", action: () => (edition = l.id) },
      l.pieces && { libelle: l.pdf ? "Afficher le PDF joint" : "Voir la pièce jointe", icone: "trombone", action: () => voirPieces(null, l) },
      "-",
      !lectureSeule && !rapprochee && (l.etat === "pointe"
        ? { libelle: "Dépointer", icone: "coche", raccourci: "Espace", action: () => appliquerPointage([l], false) }
        : { libelle: "Pointer", icone: "coche", raccourci: "Espace", action: () => appliquerPointage([l], true) }),
      rapprochee && { libelle: "Rapprochée : verrouillée", icone: "cadenas", desactive: true },
      "-",
      { libelle: "Copier le montant", icone: "copier", action: () => copierTexte(l.montant) },
      l.tiers && { libelle: "Copier le tiers", action: () => copierTexte(l.tiers) },
      "-",
      !lectureSeule && {
        libelle: "Supprimer", icone: "corbeille", raccourci: "Suppr", danger: true, desactive: rapprochee,
        aide: rapprochee ? "Opération rapprochée : ouvrez ses détails pour la supprimer" : "", action: supprimerActive,
      },
    ], texteTiers(l) || l.memo || dateFr(l.date));
  }

  function menuPrevue(e, l) {
    const cle = `${l.echeance_id}:${l.date}`;
    const suivante = !premieres.has(cle);
    const aide = suivante ? "Saisissez d'abord l'occurrence précédente de cette échéance" : "";
    ouvrirMenu(e, [
      !lectureSeule && { libelle: "Saisir maintenant", icone: "coche", desactive: suivante, aide, action: () => saisirPrevue(l) },
      !lectureSeule && { libelle: "Saisir avec un autre montant…", desactive: suivante, aide, action: () => (saisieMontant = { cle, montant: l.montant.replace(/^-/, "") }) },
      !lectureSeule && { libelle: "Ignorer cette occurrence", icone: "fermer", desactive: suivante, aide, action: () => ignorerPrevue(l) },
      "-",
      { libelle: "Ouvrir l'échéancier", icone: "echeancier", action: () => onaller("echeances") },
    ], `${l.libelle} · ${dateFr(l.date)}`);
  }

  function toucheListe(e) {
    if (e.target !== tableau) return;
    const page = 10;
    switch (e.key) {
      case "ArrowDown": e.preventDefault(); activer(curseur + 1, e.shiftKey); break;
      case "ArrowUp": e.preventDefault(); activer(curseur < 0 ? lignes.length - 1 : curseur - 1, e.shiftKey); break;
      case "PageDown": e.preventDefault(); activer(curseur + page, e.shiftKey); break;
      case "PageUp": e.preventDefault(); activer(curseur - page, e.shiftKey); break;
      case "Home": e.preventDefault(); activer(0, e.shiftKey); break;
      case "End": e.preventDefault(); activer(lignes.length - 1, e.shiftKey); break;
      case " ": e.preventDefault(); if (!lectureSeule) basculerVisees(); break;
      case "Enter": e.preventDefault(); if (lignes[curseur] && !lectureSeule) formulaire?.focaliser(); break;
      case "Delete": e.preventDefault(); if (!lectureSeule) demanderSuppression(); break;
      case "Escape": selection = new Set(); ligneFormulaire = null; break;
      case "t":
      case "T":
        if (!e.ctrlKey && !e.metaKey && !e.altKey) { e.preventDefault(); allerAujourdhui(); }
        break;
      case "a":
        if (e.ctrlKey || e.metaKey) { e.preventDefault(); selection = new Set(lignes.map((l) => l.id)); }
        break;
    }
  }

  // Clic dans la liste : le focus arrive sur la liste (mousedown) avant le clic sur la ligne.
  // Sans ce repère, focusListe activait une ligne au bout de la liste et y faisait défiler
  // l'écran avant que le clic ne choisisse la bonne ligne (saut tout en bas au premier clic).
  let focusParPointeur = false;
  function pointeurListe() {
    focusParPointeur = true;
    setTimeout(() => (focusParPointeur = false));
  }
  /** Focus au clavier (Tab) sans ligne active : la plus récente, en haut ou en bas selon le tri. */
  function focusListe() {
    if (focusParPointeur) return;
    if (curseur < 0 && lignes.length) activer(recentesEnBas ? lignes.length - 1 : 0);
  }

  // Raccourcis de l'écran : Ctrl+N (nouvelle opération), Ctrl+F (rechercher).
  function raccourcis(e) {
    if (edition !== null || virement || lot || dialogueRappro || suppression || classement || fenetreTelephone) return;
    // Début / Fin sur le registre, hors d'un champ et hors de la liste (qui les gère elle-même) :
    // tout en haut ou tout en bas, comme les boutons de la barre « Aller à ».
    if ((e.key === "Home" || e.key === "End") && !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey) {
      const surRegistre = e.target === document.body || !!e.target?.closest?.(".zone-liste, .tete-registre");
      if (surRegistre && !dansChamp(e.target) && e.target !== tableau) {
        e.preventDefault();
        defiler(e.key === "End");
      }
      return;
    }
    // Alt+D / R / V / E : onglet du formulaire (Dépense, Recette, Virement, Ventilée).
    if (e.altKey && !e.ctrlKey && !e.metaKey && !lectureSeule) {
      const m = { d: "depense", r: "recette", v: "virement", e: "ventilee" }[e.key.toLowerCase()];
      if (m && !e.target?.closest?.(".formulaire")) {
        e.preventDefault();
        formulaire?.choisirMode(m);
      }
      return;
    }
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    const k = e.key.toLowerCase();
    if ((e.key === "End" || e.key === "Home") && !dansChamp(e.target)) {
      e.preventDefault();
      defiler(e.key === "End");
      return;
    }
    if (k === "n" && !lectureSeule) {
      e.preventDefault();
      selection = new Set();
      curseur = -1;
      ligneFormulaire = null;
      formulaire?.focaliser(true);
    } else if (k === "g" && !e.shiftKey) {
      e.preventDefault();
      ouvrirAllerDate();
    } else if (k === "f") {
      e.preventDefault();
      champRecherche?.focus();
      champRecherche?.select();
    }
  }

  async function prelevement() {
    const [a, m] = aujourdHui().split("-").map(Number);
    try {
      const n = await genererPrelevementsCarte(a, m);
      info = n > 1 ? `${n} prélèvements de carte générés.` : n ? `${n} prélèvement de carte généré.` : "Rien à prélever pour ce mois (ou déjà généré).";
      await recharger();
      onmodifie();
    } catch (e) {
      erreur = String(e);
    }
  }

  // Relu à chaque usage : l'application peut rester ouverte après minuit.
  const aujourd = () => aujourdHui();
  const debitCredit = $derived(reglages.colonnes === "debit_credit");
  const nbColonnes = $derived(7 + (debitCredit ? 1 : 0) + (reglages.memo_seconde_ligne ? 0 : 1));
  // --- Lecteur d'écran : le focus reste sur le tableau (role="grid"), qui désigne sa ligne active ---
  const idLigne = (id) => `operation-${id}`;
  /** Ligne active, si elle est dans la page (gros registre : elle peut en être sortie au défilement). */
  const ligneDesignee = $derived(
    curseur >= 0 && lignes[curseur] && (!fenetre || (curseur >= fenetre[0] && curseur < fenetre[1])) ? idLigne(lignes[curseur].id) : undefined,
  );
  // Rang des lignes dans tout le tableau (1 = titres) : seules celles proches de l'écran sont dans la page.
  const nbPrevues = $derived(afficherPrevues ? (prevuesDepliees ? lignesPrevues.length : 0) + 1 : 0); // avec leur ligne de titre
  const rangOperations = $derived(2 + (decroissant ? nbPrevues : 0));
  const rangPrevues = $derived(2 + (decroissant ? 0 : lignes.length));
  const sensTri = (c) => (tri === c ? (decroissant ? "descending" : "ascending") : undefined);
  let etatLu = $state(""); // état de la ligne après Espace, lu à voix haute
  const fleche = (c) => (tri === c ? (decroissant ? " ▼" : " ▲") : "");
</script>

<svelte:window onkeydown={raccourcis} bind:innerHeight={hauteurEcran} />

{#if comptes.length === 0}
  <div class="vide-ecran">
    <p>Le registre liste les opérations d'un compte. Commencez par créer votre premier compte.</p>
    {#if !lectureSeule}<button class="primaire" onclick={() => onaller("comptes")}>Créer un compte</button>{/if}
  </div>
{:else}
  <!-- En-tête fixe : compte, soldes, actions, vues rapides, filtres, messages, rapprochement et
       sélection restent en haut ; seules les opérations défilent (les titres de colonnes se
       collent juste dessous, voir --hauteur-tete). -->
  <div class="tete-registre" bind:offsetHeight={hauteurTete}>
  <div class="entete-compte">
    <div class="titre-compte">
      <select class="choix-compte" bind:value={compteId} aria-label="Compte" onchange={() => afficherCompte(compteId)}>
        {#each comptes as c}<option value={c.id} translate="no">{c.nom}</option>{/each}
      </select>
      {#if infos}
        <span class="sous">{[infos.libelle_type, infos.banque, infos.numero_masque].filter(Boolean).join(" · ")}{#if infos.dernier_import}{" "}· relevé importé le {dateFr(infos.dernier_import)}{/if}{#if infos.dernier_rapprochement}{" "}· rapproché au {dateFr(infos.dernier_rapprochement)}{/if}</span>
      {/if}
    </div>
    {#if infos}
      <dl class="soldes">
        <div title="Toutes les opérations jusqu'à aujourd'hui"><dt>Solde actuel</dt><dd class:negatif={infos.actuel_centimes < 0}>{#key compteId}<MontantAnime centimes={infos.actuel_centimes} texte={infos.solde_actuel} />{/key}</dd></div>
        <div title="Opérations pointées ou rapprochées : ce que la banque a déjà passé"><dt>Pointé</dt><dd>{infos.solde_pointe}</dd></div>
        <div title="Solde attendu le dernier jour du mois, échéances comprises"><dt>Prévu fin de mois</dt><dd class:negatif={infos.fin_de_mois_centimes < 0}>{infos.solde_fin_de_mois}</dd></div>
      </dl>
    {/if}
    <div class="actions-compte">
      {#if !lectureSeule}
        <button class="primaire" onclick={rapprocher} title="Comparer le compte à votre relevé bancaire"><Icone nom="rapprochement" taille="1.05em" /> {infos?.rapprochement_en_cours ? "Reprendre le rapprochement" : "Rapprocher…"}</button>
        {#if !versionWeb}
        <button onclick={photographie} title="Une ou plusieurs photos ou PDF (20 au plus) : créer les opérations, ou joindre chaque ticket à une opération existante"><Icone nom="ticket" taille="1.05em" /> Tickets…</button>
        <button onclick={() => (fenetreTelephone = true)} title="Envoyer des photos de tickets ou des PDF depuis le téléphone, même en 4G : QR code ou code à taper"><Icone nom="telephone" taille="1.05em" /> Depuis le téléphone…</button>
        {#if recuesTelephone}
          <button class="primaire" onclick={() => traiterRecues()} title="Photos et PDF envoyés depuis le téléphone, en attente de validation">Tickets reçus ({recuesTelephone})</button>
        {/if}
        <button onclick={() => onaller("import")} title="Importer un relevé OFX, QIF ou CSV"><Icone nom="import" taille="1.05em" /> Importer…</button>
        {/if}
        {#if compte?.groupe === "credits"}
          <button onclick={() => onaller("pret", { compte_id: compteId })} title="Mensualité, coût du crédit, capital restant dû et échéancier du prêt">Tableau d'amortissement…</button>
        {/if}
        {#if compte?.groupe === "placements"}
          <button onclick={() => onaller("placements", { compte_id: compteId })} title="Titres du compte : achats, ventes, dividendes, cours, plus-values">Titres…</button>
        {/if}
        {#if compte?.type_compte === "carte_debit_differe"}
          <button onclick={prelevement} title="Calcule le prélèvement du mois sur le compte rattaché">Générer le prélèvement</button>
        {/if}
      {/if}
      <button class="bascule-prevision" class:actif={courbeVisible} aria-pressed={courbeVisible} onclick={basculerCourbe} title="Afficher ou masquer la courbe de prévision sur 60 jours"><Icone nom="placements" taille="1.05em" /> Prévision</button>
    </div>
  </div>

  <div class="barre">
    <div class="vues">
      <Segments etiquette="Vues rapides" options={VUES} valeur={vueRapide} onchoisir={choisirVue} />
      {#if personnalisee}
        <button class="lien" onclick={reinitialiserFiltres} title="Revenir à la vue Toutes, sans filtre, triée par date (la vue de chaque compte est mémorisée sur ce PC)">Réinitialiser</button>
      {/if}
    </div>
    <input class="recherche" placeholder={appareil.tactile ? "Rechercher…" : "Rechercher… (Ctrl+F)"} bind:value={filtre.texte} oninput={rechercher} bind:this={champRecherche} aria-label="Rechercher dans le registre" />
    <button
      class:actif={filtresOuverts}
      aria-expanded={filtresOuverts}
      aria-controls="filtres-registre"
      onclick={() => (filtresOuverts = !filtresOuverts)}
    >Filtres{filtresActifs.length - (filtre.texte.trim() ? 1 : 0) > 0 ? ` (${filtresActifs.length - (filtre.texte.trim() ? 1 : 0)})` : ""} <span class="fleche" class:ouvert={filtresOuverts} aria-hidden="true"><Icone nom="chevron" taille="1em" /></span></button>
  </div>
  {#if filtresOuverts}
    <div class="barre filtres" id="filtres-registre" transition:slide={{ duration: duree(160) }}>
      <label>Du <input type="date" min="1900-01-01" max="2100-12-31" bind:value={filtre.du} onchange={() => { vueRapide = null; recharger(); }} /></label>
      <label>Au <input type="date" min="1900-01-01" max="2100-12-31" bind:value={filtre.au} onchange={() => { vueRapide = null; recharger(); }} /></label>
      <label>Montant de <input size="7" bind:value={filtre.montant_min} onchange={recharger} placeholder="min" /></label>
      <label>à <input size="7" bind:value={filtre.montant_max} onchange={recharger} placeholder="max" /></label>
      <label>Catégorie
        <select bind:value={filtre.categorie_id} onchange={recharger}>
          <option value={null}>Toutes</option>
          {#each categories as c}<option value={c.id}>{c.libelle}</option>{/each}
        </select>
      </label>
      <label>Pointage
        <select bind:value={filtre.etat} onchange={() => { vueRapide = null; recharger(); }}>
          <option value={null}>Toutes</option>
          <option value="non_pointe">Non pointées</option>
          <option value="pointe">Pointées</option>
          <option value="rapproche">Rapprochées</option>
        </select>
      </label>
    </div>
  {/if}
  {#if filtresActifs.length}
    <div class="barre actifs" aria-label="Filtres actifs">
      <span>Filtré :</span>
      {#each filtresActifs as [texte, remise]}
        <button class="pastille" onclick={() => { retirerFiltre(remise); vueRapide = filtresActifs.length ? vueRapide : "toutes"; }} title="Retirer ce filtre" aria-label="Retirer le filtre {texte}">{texte} <span aria-hidden="true">✕</span></button>
      {/each}
      <button class="lien" onclick={() => { vueRapide = "toutes"; effacerFiltres(); }}>Tout effacer</button>
    </div>
  {/if}
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
  {#if info}<p role="status">{info}</p>{/if}

  {#if rappro?.en_cours}
    {@const r = rappro.en_cours}
    <div class="bande-rappro" class:juste={r.ecart_centimes === 0} transition:slide={{ duration: duree(180) }} role="region" aria-label="Rapprochement en cours">
      <strong class="titre-rappro">Rapprochement au {dateFr(r.date_releve)}</strong>
      <span>Début<br /><b>{r.solde_debut}</b></span>
      <span>{rappro.libelle_releve}<br /><b>{r.solde_fin}</b></span>
      <span>Pointé<br /><b>{r.total_pointe}</b></span>
      <span class="ecart">Écart<br /><b class:negatif={r.ecart_centimes !== 0}><MontantAnime centimes={r.ecart_centimes} texte={r.ecart} /></b></span>
      <span class="boutons-rappro">
        {#if !lectureSeule}
          <button class="primaire" disabled={r.ecart_centimes !== 0} onclick={() => terminerRappro(false)} title={r.ecart_centimes !== 0 ? "Pointez les opérations du relevé jusqu'à un écart nul" : "Verrouiller les opérations pointées"}>Terminer</button>
          <button onclick={pauseRappro}>Pause</button>
          <button class="danger" onclick={abandonnerRappro}>Abandonner</button>
        {/if}
        <button class="lien" onclick={() => onaller("rapprochement")}>Écran détaillé</button>
      </span>
      {#if r.ecart_centimes !== 0 && !lectureSeule}
        <label class="ajuster">
          <input type="checkbox" bind:checked={confirmeAjustement} />
          Écart introuvable : créer une opération « Écart de rapprochement » de {r.ecart}
          <button class="mini" disabled={!confirmeAjustement} onclick={() => terminerRappro(true)}>Ajuster et terminer</button>
        </label>
      {/if}
    </div>
  {/if}

  {#if selection.size > 1 && !lectureSeule}
    <div class="barre selection" role="toolbar" aria-label="Lignes sélectionnées">
      <strong>{selection.size} lignes sélectionnées</strong>
      <span class="total-choisi" title="Somme des montants des lignes sélectionnées">Total : <b class:negatif={totalChoisi.centimes < 0}>{montantCourt(totalChoisi.centimes)}</b></span>
      <button onclick={() => appliquerPointage(visees(), true)}>Pointer</button>
      <button onclick={() => appliquerPointage(visees(), false)}>Dépointer</button>
      <button onclick={demanderClassement} title="Changer la catégorie ou le tiers des lignes sélectionnées">Catégorie ou tiers…</button>
      <button class="danger" onclick={demanderSuppression} title="Supprimer les lignes sélectionnées (Suppr)">Supprimer…</button>
      <button class="mini" onclick={() => { selection = new Set(); ligneFormulaire = null; }}>Désélectionner</button>
    </div>
  {/if}
  </div>

  {#if courbeVisible && prevision && !rappro}
    <div class="prevision carte" transition:slide={{ duration: duree(200) }}>
      <div class="prevision-tete">
        <span>Solde prévu sur 60 jours</span>
        <span>Point le plus bas : <strong class:negatif={prevision.point_bas?.centimes < 0}>{prevision.point_bas_texte}</strong>{#if prevision.point_bas}{" "}le {dateFr(prevision.point_bas.date)}{/if}</span>
        <span>Dans 60 jours : <strong class:negatif={prevision.solde_fin_centimes < 0}>{prevision.solde_fin}</strong></span>
      </div>
      <Courbe points={prevision.points} repere={pointBas >= 0 ? pointBas : null} devise={prevision.devise} hauteur={78} titre="Solde prévu du compte" />
    </div>
  {/if}

  {#snippet ligne(l, i, mesure = false)}
        <tr
          id={mesure ? undefined : idLigne(l.id)}
          aria-rowindex={mesure ? undefined : rangOperations + i}
          class:active={!mesure && i === curseur}
          class:choisie={!mesure && selection.has(l.id)}
          class:futur={l.date > aujourd()}
          class:fraiche={!mesure && fraiches.has(l.id)}
          class:mesure
          onclick={(e) => clicLigne(e, i)}
          oncontextmenu={(e) => { if (!mesure) menuLigne(e, l, i); }}
          ondblclick={(e) => { if (!mesure && !e.target.closest("button")) edition = l.id; }}
          aria-selected={!mesure && selection.has(l.id)}
        >
          <td class="col-pointage">
            <button
              class="case"
              class:cochee={l.etat !== "non_pointe"}
              class:verrou={l.etat === "rapproche"}
              class:vient={pointeeA === l.id}
              tabindex="-1"
              onclick={(e) => pointer(e, l, i)}
              disabled={lectureSeule || l.etat === "rapproche"}
              title={l.etat === "rapproche" ? "Rapprochée : verrouillée par un rapprochement terminé" : l.etat === "pointe" ? "Pointée : cliquer pour dépointer (Maj+clic : toute une plage)" : "Non pointée : cliquer pour pointer (Maj+clic : toute une plage)"}
              aria-label={l.etat === "rapproche" ? "Rapprochée" : l.etat === "pointe" ? "Pointée" : "Non pointée"}
              aria-pressed={l.etat !== "non_pointe"}
            >{l.etat === "rapproche" ? "🔒" : l.etat === "pointe" ? "✓" : ""}</button>
          </td>
          <td class="date">{dateFr(l.date)}</td>
          <td class="tiers">
            <span>{#if l.virement_de && l.virement_vers}<span class="trajet" title={l.externe ? `Virement de « ${l.virement_de} » à « ${l.virement_vers} »` : `Virement du compte « ${l.virement_de} » vers le compte « ${l.virement_vers} »`}><span translate="no">{l.virement_de}</span> → <span translate="no">{l.virement_vers}</span></span>{#if l.tiers && !l.externe}{" · "}<span translate="no">{l.tiers}</span>{/if}{:else}<span translate="no">{l.tiers}</span>{/if}{#if l.virement || l.externe}{" "}<small>(virement)</small>{/if}{#if l.moyen_paiement === "cheque" && l.numero}{" "}<small>n° {l.numero}</small>{/if}{#if l.ventilee}{" "}<small title="Opération ventilée sur plusieurs catégories">(ventilée)</small>{/if}{#if l.pieces}{" "}<button
                class="trombone"
                tabindex="-1"
                onclick={(e) => voirPieces(e, l)}
                title={l.pdf ? "Afficher le PDF joint" : l.pieces > 1 ? `Voir la pièce jointe (${l.pieces} en tout)` : "Voir la pièce jointe"}
                aria-label={l.pdf ? "Afficher le PDF joint" : "Voir la pièce jointe"}
              ><Icone nom="trombone" taille="0.95em" />{#if l.pieces > 1}<small>{l.pieces}</small>{/if}</button>{/if}</span>
            {#if reglages.memo_seconde_ligne && l.memo}<small class="memo" translate="no">{l.memo}</small>{/if}
          </td>
          <td translate="no">{l.categorie}</td>
          {#if !reglages.memo_seconde_ligne}<td translate="no">{l.memo}</td>{/if}
          {#if debitCredit}
            <td class="montant negatif">{#if l.centimes < 0}<span class="visuellement-cache">Débit</span>{" "}{l.montant.replace(/^-/, "")}{#if l.devise_origine}{" "}<small>({l.devise_origine})</small>{/if}{/if}</td>
            <td class="montant">{#if l.centimes >= 0}<span class="visuellement-cache">Crédit</span>{" "}{l.montant}{#if l.devise_origine}{" "}<small>({l.devise_origine})</small>{/if}{/if}</td>
          {:else}
            <td class="montant" class:negatif={l.centimes < 0}>
              {l.montant}{#if l.devise_origine}{" "}<small>({l.devise_origine})</small>{/if}
            </td>
          {/if}
          <td class="montant" class:negatif={l.solde_centimes < 0}>{l.solde}</td>
          <td class="col-action"><button class="mini" tabindex="-1" onclick={() => (edition = l.id)} title="Devise étrangère, pièces jointes, suppression…">Plus…</button></td>
        </tr>
  {/snippet}
  <div class="zone-liste" style:--hauteur-tete="{hauteurTete}px">
  {#snippet prevues()}
    <tbody class="prevues" aria-label="Échéances à venir">
      <tr class="separateur" aria-rowindex={rangPrevues}><td colspan={nbColonnes}><button class="lien replier" aria-expanded={prevuesDepliees} title={prevuesDepliees ? "Masquer" : "Afficher"} onclick={() => deplierPrevues(!prevuesDepliees)}><span class="fleche" class:ouvert={prevuesDepliees} aria-hidden="true"><Icone nom="chevron" taille="1.1em" /></span> <span>À venir dans les 60 jours</span> ({prevuesGardees.length})</button>{#if prevuesEnRetard}{" "}<strong class="retards">{prevuesEnRetard} <span>en retard</span></strong>{/if}{" "}<button class="lien" onclick={() => onaller("echeances")}>Échéancier →</button></td></tr>
      {#each prevuesDepliees ? lignesPrevues : [] as l, k (`${l.echeance_id}:${l.date}`)}
        {@const cle = `${l.echeance_id}:${l.date}`}
        {@const retard = l.en_retard && l.date < aujourd()}
        <tr class="prevue" class:retard aria-rowindex={rangPrevues + 1 + k} oncontextmenu={(e) => menuPrevue(e, l)}>
          <td class="col-pointage"><span class="horloge" title={retard ? "Échéance en retard" : "Échéance à venir"} aria-hidden="true">{retard ? "!" : "◷"}</span></td>
          <td class="date">{dateFr(l.date)}</td>
          <td class="tiers">
            <span><span translate="no">{l.libelle}</span>{#if l.virement}{" "}<small>(virement)</small>{/if}</span>
            <small class="memo">{retard ? "En retard" : l.rappel ? "Rappel à valider" : "Automatique"}</small>
          </td>
          <td translate="no">{l.categorie}</td>
          {#if !reglages.memo_seconde_ligne}<td></td>{/if}
          {#if saisieMontant?.cle === cle}
            <td class="montant" colspan={debitCredit ? 2 : 1}>
              <input class="montant ajuste" bind:value={saisieMontant.montant} aria-label="Montant réel" size="9" onkeydown={(e) => { if (e.key === "Enter") saisirPrevue(l); if (e.key === "Escape") saisieMontant = null; }} />
            </td>
          {:else if debitCredit}
            <td class="montant negatif">{#if l.centimes < 0}<span class="visuellement-cache">Débit</span>{" "}{l.montant.replace(/^-/, "")}{/if}</td>
            <td class="montant">{#if l.centimes >= 0}<span class="visuellement-cache">Crédit</span>{" "}{l.montant}{/if}</td>
          {:else}
            <td class="montant" class:negatif={l.centimes < 0}>{l.montant}</td>
          {/if}
          <td class="montant" class:negatif={l.solde_centimes < 0}>{l.solde}</td>
          <td class="col-action prevue-actions">
            {#if !lectureSeule}
              {#if premieres.has(cle)}
                {#if saisieMontant?.cle === cle}
                  <button class="mini primaire" onclick={() => saisirPrevue(l)}>OK</button>
                {:else}
                  <button class="mini" onclick={() => saisirPrevue(l)} title="Créer l'opération maintenant, avec ce montant">Saisir</button>
                  <button class="mini" onclick={() => (saisieMontant = { cle, montant: l.montant.replace(/^-/, "") })} title="Saisir avec un autre montant (facture variable)" aria-label="Saisir avec un autre montant">±</button>
                {/if}
                <button class="mini" onclick={() => ignorerPrevue(l)} title="Sauter cette occurrence">Ignorer</button>
              {/if}
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  {/snippet}
  <p class="visuellement-cache" role="status">{etatLu}</p>
  <table
    class="registre"
    class:en-rappro={!!rappro}
    bind:this={tableau}
    role="grid"
    aria-multiselectable="true"
    aria-readonly="true"
    aria-rowcount={1 + nbPrevues + lignes.length}
    aria-activedescendant={ligneDesignee}
    tabindex="0"
    aria-label="Opérations : flèches pour se déplacer, Espace pour pointer, Entrée pour corriger dans le formulaire, Suppr pour supprimer"
    onkeydown={toucheListe}
    onfocus={focusListe}
    onpointerdown={pointeurListe}
    oncontextmenu={(e) => {
      // Touche Menu ou Maj+F10 au clavier : menu de la ligne active, affiché sur elle.
      if (e.target !== tableau || curseur < 0 || !lignes[curseur]) return;
      const decalage = fenetre ? (fenetre[0] > 0 ? 1 : 0) - fenetre[0] : 0;
      const r = corps.rows[curseur + decalage]?.getBoundingClientRect();
      menuLigne({ preventDefault: () => e.preventDefault(), stopPropagation: () => e.stopPropagation(), clientX: r ? r.left + 40 : 0, clientY: r ? r.bottom : 0, target: e.target }, lignes[curseur], curseur);
    }}
  >
    <thead>
      <tr aria-rowindex="1">
        <th class="col-pointage" aria-sort={sensTri("etat")}>
          <span class="tete-pointage">
            {#if !lectureSeule}
              <button
                class="case"
                class:cochee={toutesPointees}
                class:partielle={!toutesPointees && certainesPointees}
                disabled={!pointables.length}
                onclick={pointerTout}
                title={toutesPointees ? "Dépointer toutes les lignes affichées" : "Pointer toutes les lignes affichées (non rapprochées)"}
                aria-label={toutesPointees ? "Dépointer toutes les lignes affichées" : "Pointer toutes les lignes affichées"}
              >{toutesPointees ? "✓" : certainesPointees ? "–" : ""}</button>
            {/if}
            <button class="lien" onclick={() => trier("etat")} title="Trier par état de pointage">Pointé{fleche("etat")}</button>
          </span>
        </th>
        <th aria-sort={sensTri("date")}><button class="lien" onclick={() => trier("date")}>Date{fleche("date")}</button></th>
        <th aria-sort={sensTri("tiers")}><button class="lien" onclick={() => trier("tiers")}>Tiers{fleche("tiers")}</button>{#if reglages.memo_seconde_ligne}{" "}<small class="doux">et mémo</small>{/if}</th>
        <th aria-sort={sensTri("categorie")}><button class="lien" onclick={() => trier("categorie")}>Catégorie{fleche("categorie")}</button></th>
        {#if !reglages.memo_seconde_ligne}<th>Mémo</th>{/if}
        {#if debitCredit}
          <th class="montant" aria-sort={sensTri("montant")}><button class="lien" onclick={() => trier("montant")}>Débit{fleche("montant")}</button></th>
          <th class="montant">Crédit</th>
        {:else}
          <th class="montant" aria-sort={sensTri("montant")}><button class="lien" onclick={() => trier("montant")}>Montant{fleche("montant")}</button></th>
        {/if}
        <th class="montant">Solde</th>
        <th><span class="visuellement-cache">Actions</span></th>
      </tr>
    </thead>
    <!-- Plus récentes en haut : les échéances à venir passent au-dessus, la plus proche juste
         au-dessus de la dernière opération. -->
    {#if afficherPrevues && decroissant}{@render prevues()}{/if}
    <tbody bind:this={corps}>
      {#if fenetre && fenetre[0] > 0}<tr class="espace" aria-hidden="true"><td colspan={nbColonnes} style:height="{fenetre[0] * hauteurLigne}px"></td></tr>{/if}
      {#each visibles as l, j (l.id)}
        {@render ligne(l, (fenetre?.[0] ?? 0) + j)}
      {:else}
        <tr class="vide">
          <td colspan={nbColonnes}>
            {#if rappro}
              Aucune opération à rapprocher jusqu'à la date du relevé.
            {:else if filtresActifs.length}
              Aucune opération ne correspond aux filtres.
              <button class="lien" onclick={() => { vueRapide = "toutes"; effacerFiltres(); }}>Effacer les filtres</button>
            {:else}
              Aucune opération dans ce compte pour l'instant.
              {#if !lectureSeule}
                {#if versionWeb}
                  {#if appareil.volet}
                    <button class="primaire" onclick={() => (voletSaisie = true)}>Saisir une opération</button>
                  {:else}
                    Saisissez une première opération dans le formulaire ci-dessous.
                  {/if}
                {:else}
                  Importez un relevé de votre banque, ou saisissez une première opération dans le formulaire ci-dessous.
                  <button onclick={() => onaller("import")}>Importer un relevé…</button>
                {/if}
              {/if}
            {/if}
          </td>
        </tr>
      {/each}
      {#if fenetre && fenetre[1] < lignes.length}<tr class="espace" aria-hidden="true"><td colspan={nbColonnes} style:height="{(lignes.length - fenetre[1]) * hauteurLigne}px"></td></tr>{/if}
    </tbody>
    {#if larges.length}
      <tbody class="mesure" aria-hidden="true" inert>
        {#each larges as l (l.id)}{@render ligne(l, -1, true)}{/each}
      </tbody>
    {/if}
    {#if afficherPrevues && !decroissant}{@render prevues()}{/if}
  </table>
  {#if prevuesMasquees}
    <p class="prevues-masquees doux">
      {prevuesMasquees === 1 ? "1 échéance à venir est masquée" : `${prevuesMasquees} échéances à venir sont masquées`} par {filtresActifs.length ? "le filtre" : "le tri"}.
      <button class="lien" onclick={montrerPrevues}>Les afficher</button>
    </p>
  {/if}
  {#if lignes.length}
    <!-- Barre « Aller à » sur le côté de la liste : elle suit le défilement, juste sous les titres
         de colonnes. Les opérations les plus récentes sont en bas, sauf en tri par date décroissant. -->
    <nav class="rail" aria-label="Aller dans la liste">
      <button onclick={() => defiler(false)} disabled={enHaut} title="{recentesEnBas ? 'Tout en haut : premières opérations' : 'Tout en haut : dernières opérations'} (Début, Ctrl+Début)" aria-label="Tout en haut de la liste"><Icone nom="tout-en-haut" /></button>
      <button onclick={allerAujourdhui} title="Aujourd'hui (T dans la liste)" aria-label="Aller à aujourd'hui"><Icone nom="aujourdhui" /></button>
      <button onclick={ouvrirAllerDate} class:actif={!!boiteDate} aria-expanded={!!boiteDate} title="Aller à une date… (Ctrl+G)" aria-label="Aller à une date"><Icone nom="aller-date" /></button>
      <button onclick={() => defiler(true)} disabled={enBas} title="{recentesEnBas ? 'Tout en bas : dernières opérations' : 'Tout en bas : premières opérations'} (Fin, Ctrl+Fin)" aria-label="Tout en bas de la liste"><Icone nom="tout-en-bas" /></button>
      {#if boiteDate}
        <form class="boite-date" onsubmit={(e) => { e.preventDefault(); validerAllerDate(); }}>
          <label>Aller au
            <input bind:this={champAllerDate} bind:value={boiteDate.texte} placeholder="jj/mm/aaaa" size="10" autocomplete="off"
              onkeydown={(e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); boiteDate = null; tableau?.focus({ preventScroll: true }); } }}
              onblur={(e) => { if (!e.relatedTarget?.closest?.(".boite-date")) boiteDate = null; }} />
          </label>
          <button class="mini primaire" type="submit">Aller</button>
          {#if boiteDate.erreur}<small class="erreur" role="alert">{boiteDate.erreur}</small>{/if}
        </form>
      {/if}
    </nav>
  {/if}
  </div>
  {#if !lectureSeule && compteId !== null}
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="volet-saisie" class:ouvert={voletSaisie} onclick={(e) => { if (e.target === e.currentTarget) voletSaisie = false; }}>
    {#if appareil.volet && voletSaisie}
      <div class="tete-volet"><strong translate="no">{compte?.nom}</strong><button onclick={() => (voletSaisie = false)} aria-label="Fermer"><Icone nom="fermer" taille="1.3em" /></button></div>
    {/if}
    <FormulaireSaisie
      bind:this={formulaire}
      {compteId}
      {comptes}
      {categories}
      operationId={ligneFormulaire}
      {demandeMode}
      onenregistre={enregistre}
      onnouvelle={() => { ligneFormulaire = null; selection = new Set(); curseur = -1; }}
      onplus={(id) => { voletSaisie = false; edition = id; }}
    />
    </div>
  {/if}
{/if}

{#if dialogueRappro}
  <dialog class="boite-rappro" bind:this={boiteRappro} onclose={() => (dialogueRappro = null)} aria-labelledby="titre-boite-rappro">
    <h3 id="titre-boite-rappro">Rapprocher {compte?.nom}</h3>
    <p>Recopiez la date et le solde final de votre relevé. Vous pointerez ensuite, dans le registre, les opérations qui y figurent.</p>
    {#if dialogueRappro.propose}<p class="propose">Pré-rempli d'après le dernier relevé importé : vérifiez qu'il s'agit bien du relevé à rapprocher.</p>{/if}
    <p class="doux">Solde de début : <strong>{dialogueRappro.debut} {symbole(dialogueRappro.devise)}</strong> (fin du rapprochement précédent).</p>
    <div class="champs-rappro">
      <label>Date du relevé <input type="date" min="1900-01-01" max="2100-12-31" bind:value={dialogueRappro.date} /></label>
      <label>{dialogueRappro.libelle} : solde final <input bind:value={dialogueRappro.solde} placeholder="0,00" size="12" onkeydown={(e) => e.key === "Enter" && commencerRappro()} /></label>
    </div>
    {#if dialogueRappro.erreur}<p class="erreur" role="alert">{dialogueRappro.erreur}</p>{/if}
    <div class="boutons">
      <button onclick={() => boiteRappro?.close()}>Annuler</button>
      <button class="primaire" onclick={commencerRappro}>Commencer</button>
    </div>
  </dialog>
{/if}

{#if suppression}
  {@const s = suppression}
  <dialog class="boite-rappro" bind:this={boiteSuppression} onclose={() => (suppression = null)} aria-labelledby="titre-boite-suppression">
    <h3 id="titre-boite-suppression">Supprimer {s.ids.length} opérations ?</h3>
    <p>Total des lignes supprimées : <strong class:negatif={s.centimes < 0}>{montantCourt(s.centimes)}</strong>. Le solde du compte change d'autant. Ctrl+Z les rétablit toutes d'un coup.</p>
    {#if s.rapprochees}
      <label class="confirme-rapproche" class:cochee={s.confirme}>
        <input type="checkbox" bind:this={caseSuppression} bind:checked={s.confirme} />
        <span><strong>{s.rapprochees > 1 ? `${s.rapprochees} opérations rapprochées.` : "1 opération rapprochée."}</strong> Je confirme vouloir {s.rapprochees > 1 ? "les" : "la"} supprimer (le rapprochement ne tombera plus juste).</span>
      </label>
    {/if}
    {#if s.erreur}<p class="erreur" role="alert">{s.erreur}</p>{/if}
    <div class="boutons">
      <button onclick={() => boiteSuppression?.close()}>Annuler</button>
      <button class="primaire danger-plein" onclick={confirmerSuppression}>Supprimer</button>
    </div>
  </dialog>
{/if}

{#if classement}
  {@const c = classement}
  <dialog class="boite-rappro" bind:this={boiteClassement} onclose={() => (classement = null)} aria-labelledby="titre-boite-classement">
    <h3 id="titre-boite-classement">Modifier {c.ids.length} opérations</h3>
    <p>Un champ laissé vide ne change rien. Les virements ne changent pas, et les opérations ventilées gardent leurs catégories.</p>
    <div class="champs-ligne">
      <label>Catégorie
        <ChoixCategorie {categories} bind:value={c.categorie_id} vide="— inchangée —" placeholder="Inchangée" />
      </label>
      <label>Tiers
        <ChoixTiers tiers={tiersClassement} bind:value={c.tiers} placeholder="Inchangé" ariaLabel="Tiers" />
      </label>
    </div>
    {#if c.rapprochees}
      <label class="confirme-rapproche" class:cochee={c.confirme}>
        <input type="checkbox" bind:this={caseClassement} bind:checked={c.confirme} />
        <span><strong>{c.rapprochees > 1 ? `${c.rapprochees} opérations rapprochées.` : "1 opération rapprochée."}</strong> Je confirme vouloir les modifier (montants et rapprochement ne changent pas).</span>
      </label>
    {/if}
    {#if c.erreur}<p class="erreur" role="alert">{c.erreur}</p>{/if}
    <div class="boutons">
      <button onclick={() => boiteClassement?.close()}>Annuler</button>
      <button class="primaire" onclick={confirmerClassement}>Modifier</button>
    </div>
  </dialog>
{/if}

{#if pdfVu}
  {@const p = pdfVu}
  <VisionneusePdf
    charger={() => contenuPiece(p.id)}
    titre={p.nom}
    onfermer={() => (pdfVu = null)}
    onouvrir={versionWeb ? null : () => ouvrirPiece(p.id).catch((e) => (info = String(e)))}
    onenregistrer={() => enregistrerPieceSous({ id: p.id, nom: /\.pdf$/i.test(p.nom) ? p.nom : `${p.nom}.pdf` }).catch((e) => (info = String(e)))}
  />
{/if}

{#if photoVue}
  {@const p = photoVue}
  <Visionneuse
    src={p.miniature}
    charger={() => imagePiece(p.id)}
    titre={p.titre}
    onfermer={() => (photoVue = null)}
    onsens={(quarts) => tournerPiece(p.id, quarts)}
  />
{/if}

{#if edition !== null}
  <OperationEdition
    id={edition}
    {compteId}
    {categories}
    {lectureSeule}
    onferme={() => (edition = null)}
    onmodifie={(message) => { edition = null; ligneFormulaire = null; recharger(); onmodifie(); if (message) confirmer(message); }}
    onvirement={(id) => { edition = null; virement = { id }; }}
  />
{/if}
{#if fenetreTelephone}
  <EnvoiTelephone onferme={() => { fenetreTelephone = false; compterRecues(); }} ontraiter={(chemins) => traiterRecues(chemins)} />
{/if}
{#if lot && compteId !== null}
  {#key lot.index}
    <TicketValidation
      chemin={lot.chemins[lot.index]}
      {compteId}
      {categories}
      position={lot.chemins.length > 1 ? `${lot.index + 1} sur ${lot.chemins.length}` : null}
      lectureEnCours={lot.lectures.get(lot.chemins[lot.index]) ?? null}
      onpasser={lot.chemins.length > 1 ? () => suivant(false) : null}
      onecarter={lot.telephone ? () => suivant(false, true) : null}
      onferme={terminerLot}
      onmodifie={(message) => { recharger(); onmodifie(); suivant(true); if (message) confirmer(message); }}
    />
  {/key}
{/if}
{#if virement}
  <VirementFormulaire
    id={virement.id}
    {comptes}
    {compteId}
    onferme={() => (virement = null)}
    onmodifie={(message) => { virement = null; recharger(); onmodifie(); if (message) confirmer(message); }}
  />
{/if}

<style>
  .volet-saisie { display: contents; } /* un vrai volet sur téléphone, en ligne : web.css */
  /* Titres de colonnes visibles pendant le défilement (sous le bandeau de rapprochement). */
  .registre thead th { position: sticky; top: var(--hauteur-tete, 0px); z-index: 2; }
  .tete-registre {
    position: sticky; top: 0; z-index: 5;
    background: var(--papier); padding: 0.6rem 0 0.5rem; margin-top: -0.6rem;
  }
  .tete-registre > :last-child { margin-bottom: 0; }
  /* Fenêtre étroite ou basse : avec le formulaire de saisie ancré en bas, l'en-tête fixe ne
     laisserait voir que deux ou trois lignes ; il défile alors avec la page (les titres de
     colonnes, eux, restent collés). */
  @media (max-width: 759px), (max-height: 560px) {
    .tete-registre { position: static; }
    .registre thead th { top: 0; }
  }
  .registre.en-rappro thead th { top: var(--hauteur-rappro, 3.4rem); }
  .entete-compte {
    display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 0.5rem 1.5rem; margin-bottom: 0.6rem;
  }
  .actions-compte { grid-column: 1 / -1; }
  @media (max-width: 700px) { .entete-compte { grid-template-columns: minmax(0, 1fr); } }
  .titre-compte { display: grid; min-width: 0; overflow: hidden; }
  .choix-compte {
    font-family: "Archivo Variable", "Archivo", sans-serif; font-weight: 700; font-size: 1.35rem; color: var(--texte);
    border: 0; background: transparent; padding: 0.1rem 1.6rem 0.1rem 0; box-shadow: none; max-width: 100%; cursor: pointer; justify-self: start; width: auto;
  }
  .choix-compte:hover { color: var(--encre-texte); }
  .sous { color: var(--texte-doux); font-size: 0.85rem; overflow-wrap: anywhere; }
  .soldes { display: flex; gap: 1.5rem; margin: 0; }
  .soldes div { display: grid; }
  .soldes dt { font-size: 0.75rem; color: var(--texte-doux); text-transform: uppercase; letter-spacing: 0.04em; }
  .soldes dd { margin: 0; font-size: 1.15rem; font-weight: 600; font-variant-numeric: tabular-nums; }
  .actions-compte { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; }
  /* Les chiffres à gauche, la courbe à droite : la liste garde le plus de hauteur possible. */
  .prevision { display: grid; grid-template-columns: 15rem minmax(0, 1fr); gap: 0.3rem 1rem; align-items: center; padding: 0.4rem 0.75rem 0.2rem; margin-bottom: 0.6rem; }
  @media (max-width: 900px) { .prevision { grid-template-columns: minmax(0, 1fr); } }
  .prevision-tete { display: flex; flex-wrap: wrap; gap: 0.15rem 1.5rem; font-size: 0.88rem; color: var(--texte-doux); margin-bottom: 0.2rem; }
  .prevision-tete strong { color: var(--texte); }
  .vues { display: inline-flex; flex-wrap: wrap; align-items: center; gap: 0.3rem; min-width: 0; }
  .actions-compte button { display: inline-flex; align-items: center; gap: 0.4rem; }
  .bascule-prevision { margin-left: auto; }
  .fleche { display: inline-grid; vertical-align: -0.15em; transition: rotate var(--vitesse); }
  .fleche.ouvert { rotate: 180deg; }
  tr.fraiche td { animation: eclairer 1.8s ease-out; }
  .recherche { flex: 1 1 12rem; max-width: 22rem; }
  td.tiers { min-width: 10rem; }
  td.tiers span { display: block; }
  td.tiers .trajet, td.tiers .trajet span { display: inline; }
  td.tiers .trajet span { white-space: nowrap; }
  .trombone {
    display: inline-flex; align-items: center; gap: 0.1rem; padding: 0 0.25rem; min-height: 0; line-height: 1.2;
    border: 1px solid transparent; background: none; color: var(--encre-texte); vertical-align: baseline; cursor: pointer;
  }
  .trombone:hover, .trombone:focus-visible { border-color: var(--bordure); background: var(--brume); }
  td.tiers .memo { display: block; color: var(--texte-doux); font-size: 0.82rem; }
  td.date { white-space: nowrap; }
  .doux { color: var(--texte-doux); font-weight: 400; }
  tr.futur td { color: var(--texte-doux); }
  /* Échéances à venir : fines hachures discrètes sur un fond à peine teinté, texte en gris.
     Le motif est posé sur la ligne (et non sur chaque cellule) pour rester continu d'une
     colonne à l'autre ; les couleurs suivent le thème (clair, sombre, nuit). */
  tbody.prevues tr.prevue {
    --fond-prevue: color-mix(in srgb, var(--brume) 40%, var(--surface));
    background-color: var(--fond-prevue);
    background-image: repeating-linear-gradient(-45deg, color-mix(in srgb, var(--texte-doux) 13%, transparent) 0 1px, transparent 1px 8px);
  }
  tbody.prevues tr.prevue:hover { background-color: color-mix(in srgb, var(--encre) 6%, var(--fond-prevue)); }
  tbody.prevues tr.prevue td { color: var(--texte-doux); }
  tbody.prevues tr.retard td { color: color-mix(in srgb, var(--crayon) 90%, var(--texte)); }
  .prevues-masquees { font-size: 0.85rem; margin: 0.4rem 0.6rem; }
  tbody.prevues tr.separateur td { font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.05em; color: var(--texte-doux); padding-top: 0.8rem; }
  .replier { text-transform: inherit; letter-spacing: inherit; font-size: inherit; color: inherit; }
  .retards { color: var(--crayon); margin-inline: 0.5rem; }
  .horloge { display: inline-grid; place-items: center; width: 1.35rem; font-weight: 700; }
  .prevue-actions { white-space: nowrap; }
  tr.prevue td.col-action button { visibility: visible; }
  input.ajuste { width: 7rem; text-align: right; }
  /* Bandeau du rapprochement, collé sous la barre du haut. */
  .bande-rappro {
    --hauteur-rappro: 3.4rem;
    display: flex; flex-wrap: wrap; align-items: center; gap: 0.4rem 1.3rem;
    padding: 0.4rem 0.8rem; margin-bottom: 0.4rem; border-radius: var(--rayon); font-size: 0.9rem;
    background: color-mix(in srgb, #ffb703 18%, var(--surface)); border: 1px solid color-mix(in srgb, #ffb703 55%, var(--bordure));
    box-shadow: var(--ombre);
  }
  .bande-rappro.juste { background: color-mix(in srgb, var(--succes) 14%, var(--surface)); border-color: var(--succes); }
  .bande-rappro span { line-height: 1.2; color: var(--texte-doux); }
  .bande-rappro b { color: var(--texte); font-variant-numeric: tabular-nums; }
  .titre-rappro { flex-basis: 100%; }
  .boutons-rappro { margin-left: auto; display: flex; gap: 0.4rem; align-items: center; }
  .ajuster { flex-basis: 100%; display: flex; gap: 0.4rem; align-items: center; font-size: 0.85rem; }
  @media (min-width: 1000px) { .titre-rappro { flex-basis: auto; } }
  .boite-rappro { max-width: 32rem; border: 1px solid var(--bordure); border-radius: 14px; background: var(--surface); color: var(--texte); padding: 1rem 1.2rem; }
  .boite-rappro::backdrop { background: rgba(10, 14, 30, 0.35); }
  .boite-rappro h3 { margin-top: 0; }
  .boite-rappro .negatif { color: var(--crayon); }
  /* Rouge foncé fixe : texte blanc lisible en thème clair comme sombre. */
  button.danger-plein { background: linear-gradient(180deg, #c62828, #a91f1f); border-color: #8e1919; color: #fff; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.22), 0 2px 0 #6d1414, var(--ombre); }
  .champs-rappro { display: flex; flex-wrap: wrap; gap: 0.8rem; }
  .champs-rappro label { display: grid; gap: 0.2rem; font-size: 0.88rem; color: var(--texte-doux); }
  .propose { color: var(--encre-texte); font-size: 0.9rem; }
  .boutons { display: flex; justify-content: flex-end; gap: 0.5rem; margin-top: 1rem; }
  /* Gros registre (lib/registre.js) : espaces à la place des lignes loin de l'écran, et lignes
     invisibles sans hauteur qui gardent aux colonnes leur largeur. */
  tr.espace td { padding: 0; border: 0; }
  tbody tr.espace:hover { background: none; }
  tr.mesure { visibility: collapse; }
  table.registre:focus { outline: none; }
  table.registre:focus-visible tr.active { outline: 2px solid var(--encre-texte); outline-offset: -2px; }
  tr.active { background: color-mix(in srgb, var(--encre-texte) 12%, transparent); }
  tr.choisie { background: color-mix(in srgb, var(--encre-texte) 20%, transparent); }
  tbody tr, tbody td { cursor: default; user-select: none; }
  /* « Plus… » n'apparaît que sur la ligne survolée ou active. */
  td.col-action button { visibility: hidden; }
  tr:hover td.col-action button, tr.active td.col-action button, tr.choisie td.col-action button { visibility: visible; }
  th.col-pointage, td.col-pointage { width: 1%; white-space: nowrap; text-align: center; }
  .tete-pointage { display: inline-flex; align-items: center; gap: 0.15rem; }
  .selection {
    padding: 0.3rem 0.6rem;
    background: var(--surface); border: 1px solid var(--encre); border-radius: var(--rayon); box-shadow: var(--ombre);
  }
  .visuellement-cache { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  tr.vide td { padding: 1.2rem 0.8rem; color: var(--texte-doux); text-align: center; }
  tr.vide button { margin-left: 0.5rem; }
  .vide-ecran { padding: 2rem 0; display: grid; gap: 0.8rem; justify-items: start; }
  .filtres label { display: inline-flex; align-items: center; gap: 0.3rem; color: var(--texte-doux); font-size: 0.9rem; }
  .actifs { font-size: 0.9rem; color: var(--texte-doux); }
  button.pastille {
    padding: 0.05rem 0.55rem; border-radius: 999px; font-size: 0.85rem;
    background: color-mix(in srgb, var(--encre) 12%, var(--surface)); border-color: color-mix(in srgb, var(--encre) 35%, var(--bordure));
    color: var(--texte); box-shadow: none;
  }
  button.actif { border-color: var(--encre); color: var(--encre-texte); }
  td button.mini { white-space: nowrap; }
  table { table-layout: auto; }
  /* break-word et non anywhere : « anywhere » réduit la largeur minimale d'une colonne à une
     lettre, et en fenêtre moyenne la catégorie s'affichait une lettre par ligne. */
  td, th { overflow-wrap: break-word; }
  thead th { white-space: nowrap; }
  /* Liste et barre « Aller à » côte à côte. */
  /* La barre empiète sur la marge droite de la page : la liste ne perd presque pas de largeur. */
  .zone-liste {
    display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0.3rem; align-items: start;
    margin-right: calc(0.25rem - var(--esp-page));
  }
  .rail {
    position: sticky; top: calc(var(--hauteur-tete, 0px) + 2.8rem); z-index: 3;
    display: flex; flex-direction: column; gap: 0.3rem; margin-top: 2.8rem;
  }
  @media (max-width: 759px), (max-height: 560px) {
    .rail { top: 2.8rem; }
  }
  .rail > button {
    width: 2.25rem; height: 2.25rem; min-width: 0; padding: 0; border-radius: 999px;
    display: grid; place-items: center;
    background: var(--surface); color: var(--encre-texte); border: 1px solid var(--bordure);
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.12);
  }
  .rail > button:disabled { opacity: 0.35; box-shadow: none; }
  .rail > button:focus-visible { outline: 2px solid var(--encre-texte); outline-offset: 2px; }
  @media (max-width: 559px) { .rail > button { width: 1.9rem; height: 1.9rem; } }
  .boite-date {
    position: absolute; right: calc(100% + 0.4rem); top: 2.5rem; z-index: 6;
    display: flex; flex-wrap: wrap; align-items: center; gap: 0.4rem; width: max-content; max-width: 18rem;
    padding: 0.5rem 0.6rem; background: var(--surface); border: 1px solid var(--encre); border-radius: var(--rayon); box-shadow: var(--ombre);
  }
  .boite-date label { display: inline-flex; align-items: center; gap: 0.3rem; font-size: 0.88rem; color: var(--texte-doux); }
  .boite-date small { flex-basis: 100%; }
  /* Ligne active : liseré à gauche, visible même sans le focus clavier. */
  tr.active td:first-child { box-shadow: inset 3px 0 0 var(--encre); }
  .total-choisi { color: var(--texte-doux); font-variant-numeric: tabular-nums; }
  .total-choisi b { color: var(--texte); }
</style>

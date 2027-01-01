# Interface (app/src, Svelte 5)

Entrée : `main.js` (langue, thème, menu contextuel, garde du zoom, bandeau de secours) → `App.svelte` (bandeau bleu, onglets via `onglet`, historique Précédent/Suivant, ouverture de fichier). Styles : `app.css` (palette des graphiques `--serie-1..8`, `--serie-autres`), `noel.css`. Polices embarquées : `polices/`.

## Écrans et composants
- Coquille : `App.svelte` · `BarreLaterale.svelte` comptes · `BoutonsFenetre.svelte` Réduire/Agrandir/Fermer · `Palette.svelte` recherche Ctrl+K (classement : `lib/recherche.js`) · `Annonces.svelte` confirmations brèves · `Raccourcis.svelte` (touche « ? ») · `Segments.svelte` choix exclusif animé · `MontantAnime.svelte` · `MenuContextuel.svelte` · `Chargement.svelte` · `Repartition.svelte` (anneau ou barre), `Barres.svelte` (colonnes empilées), `Courbe.svelte` graphiques · `Icone.svelte`.
- Fichier : `Bienvenue.svelte` · `NouveauFichier.svelte` · `DemandeMotDePasse.svelte` · `Chiffrement.svelte` · `SaisieSecret.svelte`.
- Comptes/registre : `Accueil.svelte` modules · `Registre.svelte` (le plus gros ; le focus clavier est sur le `<table role="grid">`, pas sur son `tbody`) · `FormulaireSaisie.svelte` · `OperationEdition.svelte` · `VirementFormulaire.svelte` · `MontantSens.svelte` · `ChoixCategorie.svelte` · `ChoixTiers.svelte` · `Comptes.svelte` (Gérer › Comptes) · `CompteFormulaire.svelte`.
- Domaines : `Import.svelte` · `Rapprochement.svelte` · `Echeances.svelte` · `Recapitulatif.svelte` · `Rapports.svelte` · `Budgets.svelte` · `Objectifs.svelte` objectifs d'épargne (Budgets, et `apercu` sur l'Accueil) · `Pret.svelte` · `Placements.svelte` · `Taux.svelte` · `Regles.svelte`, `ReglesHistorique.svelte` (aperçu puis application à l'historique) · `CategoriesTiers.svelte` · `Exports.svelte` · `RepriseMoney.svelte` · `Journal.svelte`.
- IA : `Assistant.svelte` onglet Questions · `PieceDiscussion.svelte` · `TicketValidation.svelte` · `AValider.svelte` · `ActionsMcp.svelte` · `EnvoiTelephone.svelte`.
- Pièces : `Visionneuse.svelte` photo · `VisionneusePdf.svelte` · `MiniaturePdf.svelte`.
- Réglages : `Parametres.svelte` (pages, recherche) · `ReglagesIa`, `ReglagesAssistant`, `ReglagesMcp`, `ReglagesOcr`, `ReglagesFichiers`, `ReglagesRappels`, `Diagnostic`.svelte.
- Aide : `Aide.svelte` · `Guide.svelte` (F1) · `Visite.svelte` visite guidée.

Chargement : `App.svelte` n'importe que l'Accueil, le registre et `Bienvenue` ; les autres écrans sont lus à leur première ouverture (`lib/ecrans.js`, liste `CHARGEURS`).

## app/src/lib (fonctions ; `*.test.js` = tests `node --test`, listés dans `package.json`)
- `api.js` : pont vers Rust (`appeler`), `messageErreur`, commandes lentes. **Tout appel Rust passe ici.**
- `annonces.svelte.js` : `annoncer`, `annoncerAnnulable` (avec « Annuler »). `maconnerie.js` : cartes de l'Accueil sans trou. `recherche.js` : `classer`, `noter`, `retenir`.
- `appareil.svelte.js` : tactile, téléphone, volet, installation (en ligne). `installer.js` : marche à suivre par navigateur. `reprise.js` : copies gardées dans le navigateur. `fiches.js` : tableau en fiches sur téléphone.
- `web.css` (racine de `src`) : mise en page téléphone et tablette, chargée en ligne seulement ; `BarreBas.svelte`, `Installation.svelte`.
- `enLigne.js` : ce qui n'existe pas en ligne (écrans, pages, rubriques, méthodes de protection).
- `web.js` : Pointo en ligne (`versionWeb`, `appelerWeb`, choix et enregistrement des fichiers).
- État partagé (`*.svelte.js`) : `compteActif`, `discussion` (assistant), `chargement`, `reglages` (localStorage), `telephone` (WebRTC/PeerJS), `menuContextuel`.
- Logique pure testée : `navigation`, `historique`, `saisie` (dates abrégées), `registre`, `filtresRegistre`, `choixCategorie`, `choixTiers`, `menuContextuel`, `parametres` (pages + index), `assistant`, `carteAction`, `reanalyse`, `chiffrement`, `journal` (CHANGELOG embarqué), `noel`, `pdf`, `pdfDiscussion`, `pincement`, `zoomPage`, `defilement`, `fenetre`, `ressources`, `telephone`, `traduction`, `graphiques` (regroupement, couleurs, graduations), `garde` (`sansDoublon` : pas de double enregistrement), `rappels` (textes des notifications d'échéances), `verrouillage` (inactivité d'un fichier protégé).
- Divers : `format.js` affichage FR · `markdown.js` rendu réponses IA · `guide.js` contenu du guide · `notifs.js` · `bandeauModal.js` · `partageDiscussion.js` · `piecesDiscussion.js`.
- Traduction : `traduction.js` (MutationObserver) + `traduction-noyau.js` ; dictionnaires `langues/{en,de,es,it,nl,pt,ro}.json`, `langues/index.js`. `translate="no"` sur les données utilisateur.

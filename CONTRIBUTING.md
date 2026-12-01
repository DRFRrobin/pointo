# Contribuer à Pointo

Merci de votre intérêt ! Quelques règles simples.

## Avant de coder

- Chaque fonction se rattache à une exigence du cahier des charges (F-01 à F-83) ; citez-la
  dans le titre de la demande de fusion.
- Suivez l'ordre du [plan de développement](docs/PLAN_DE_DEVELOPPEMENT.md).

## Règles de code

- **Jamais de `f32` / `f64` pour un montant.** Utilisez `pointo_core::Montant` (centimes).
  Le lint `clippy::float_arithmetic` le rappelle.
- La logique métier va dans `pointo-core`, testée sans base ni interface. `pointo-app` ne fait
  que relayer.
- Toute écriture dans le fichier se fait dans une transaction (`pointo-store`).
- Une migration publiée ne se modifie jamais : on en ajoute une nouvelle.
- Noms en français, comme le vocabulaire du cahier des charges.
- Messages d'erreur écrits pour l'utilisateur final, en français.

## Avant d'envoyer

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test
```

Mettez à jour le [CHANGELOG](CHANGELOG.md) : une section `## [x.y.z] - AAAA-MM-JJ` pour la nouvelle version, en français et pour l'utilisateur. Elle devient la description de la release et s'affiche dans Paramètres › Journal des modifications ; `npm test` (dossier `app`) vérifie qu'elle existe.

## Données

Aucune donnée réelle dans le dépôt (F-76). Les relevés de test sont anonymisés : noms,
numéros de compte et IBAN remplacés. Les clés de signature vivent dans les secrets GitHub.

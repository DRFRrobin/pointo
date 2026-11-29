# Journal des modifications

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/), numérotation
[SemVer](https://semver.org/lang/fr/).

## [Non publié]

_Prochaines versions : v0.1.1, puis v0.1.2 (incrément de patch), avant de passer à 0.2.0 avec le lot 1 complet._

## [0.1.1] - à venir

### Ajouté
- Compilation automatique de l'installateur Windows non signé à chaque fusion dans `main` (artefact du run).
- Workflow de release : construit l'installateur Windows non signé (MSI et NSIS) sur un tag `v*` ou à la main.

## [0.1.0] - 2026-11-29

### Ajouté
- Squelette du projet : workspace Cargo avec `pointo-core`, `pointo-store`, `pointo-import`,
  `pointo-export`, `pointo-ia`, `pointo-mcp` et l'application Tauri `pointo-app`.
- Modèle de données de base : montants en centimes, devises, comptes, opérations, états de
  pointage, catégories, ventilation, règles, échéances, virements, rapprochements.
- Schéma SQLite initial et migrations versionnées.
- Moteur de détection des doublons à l'import.
- Intégration continue GitHub Actions, licence GPL-3.0.

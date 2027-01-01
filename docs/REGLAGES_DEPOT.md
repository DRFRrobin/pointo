# Réglages du dépôt GitHub

Ces réglages ne sont pas appliqués par les fichiers du dépôt : le propriétaire les active une fois
sur GitHub. Au 1er janvier 2027, aucun n'est en place.

## 1. Protéger `main`

Chaque nouvelle version arrivée dans `main` est publiée et proposée à tous les Pointo installés.
Les règles de [`.github/protection-main.json`](../.github/protection-main.json) :

- imposent une pull request pour modifier `main` (sans approbation obligatoire : on peut fusionner
  ses propres PR) ;
- exigent la réussite des cinq contrôles de la CI avant la fusion ;
- interdisent de supprimer `main` ou de réécrire son historique.

Pour les activer : [Settings › Rules › Rulesets](https://github.com/DRFRrobin/pointo/settings/rules),
« New ruleset », « Import a ruleset », choisir `protection-main.json`, puis « Create ».
Ou, depuis le dossier du dépôt, avec la CLI GitHub :

```powershell
gh api -X POST repos/DRFRrobin/pointo/rulesets --input .github/protection-main.json
```

À savoir :

- Les contrôles sont reconnus par leur **nom**. Si un job de `ci.yml` est renommé, corrigez aussi
  le fichier et la règle sur GitHub, sinon les PR attendront un contrôle qui n'arrivera jamais.
- « Licences et failles » peut échouer sans rapport avec la PR, quand une faille vient d'être
  publiée dans une dépendance : la mettre à jour débloque la fusion.
- En cas d'urgence, la règle se désactive au même endroit (« Enforcement status » : Disabled).

## 2. Sécurité

Dans [Settings › Advanced Security](https://github.com/DRFRrobin/pointo/settings/security_analysis),
activer :

- **Private vulnerability reporting** : fait apparaître le bouton « Report a vulnerability »
  annoncé par [SECURITY.md](../SECURITY.md) ;
- **Dependabot alerts** et **Dependabot security updates** : proposent une correction dès qu'une
  faille est connue, sans attendre le passage mensuel de `dependabot.yml`.

## 3. Description et mots-clés

GitHub ne les lit dans aucun fichier. Sur la page du dépôt, roue dentée à côté de « About »,
ou avec la CLI :

```powershell
gh repo edit DRFRrobin/pointo `
  --description "Logiciel libre de comptes personnels pour Windows, façon Microsoft Money : registre, pointage, rapprochement. Local, IA facultative." `
  --homepage "https://drfrrobin.github.io/pointo/" `
  --add-topic "personal-finance,accounting,money-manager,microsoft-money,budget,bank-reconciliation,ofx,rust,tauri,svelte,sqlite,windows,local-first,french"
```

## Relire une PR de Dependabot

- Elle ne change pas la version de Pointo : la fusionner ne publie pas de release. La mise à jour
  part avec la version suivante.
- `app/web` (Pointo en ligne) n'est pas compilé par la CI des PR : le construire avant de fusionner
  (`npm run moteur:web`, puis `npm run build:web`, depuis `app`).
- `app/web` utilise aussi les bibliothèques de `crates/` : `rusqlite` doit garder la même version
  dans `Cargo.toml` et `app/web/Cargo.toml`.
- `ort` et `wasm-bindgen` sont exclus du passage mensuel, car ils se changent avec un workflow
  (`module-ocr.yml` et `site.yml`).

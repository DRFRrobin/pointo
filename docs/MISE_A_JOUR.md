# Mise à jour automatique

Pointo vérifie au démarrage (et avec le bouton ⟳ de l'en-tête) s'il existe une version plus récente, et propose de l'installer. Cela ne marche que pour la version **installée** (NSIS ou MSI) : la version portable (`pointo.exe` seul) ne se met pas à jour toute seule.

## Comment ça marche

1. Le workflow **Release** construit les installateurs, les **signe** avec une clé privée (celle de la mise à jour, différente d'une signature de code Windows) et joint à la release les fichiers `.sig` et `latest.json`.
2. L'application interroge `https://github.com/DRFRrobin/pointo/releases/latest/download/latest.json`, vérifie la signature avec la clé publique intégrée, puis télécharge et lance l'installateur.
3. Tant que les deux secrets ci-dessous n'existent pas, le workflow fonctionne comme avant (sans fichiers de mise à jour) et l'application répond « mise à jour automatique non activée ». Rien ne casse.

Quand la mise à jour est active, les releases sont publiées comme **versions normales** et non comme pré-versions (GitHub ignore les pré-versions pour `releases/latest`).

## Activer (à faire une seule fois, sous PowerShell)

```powershell
# 1. Générer la paire de clés (dans le dossier du dépôt). Choisissez un mot de passe, ou laissez vide.
cd app
npx --yes @tauri-apps/cli@2 signer generate -w "$HOME\.tauri\pointo.key"

# 2. Ajouter les secrets au dépôt (nécessite la CLI GitHub : gh auth login)
Get-Content "$HOME\.tauri\pointo.key" -Raw     | gh secret set TAURI_SIGNING_PRIVATE_KEY --repo DRFRrobin/pointo
Get-Content "$HOME\.tauri\pointo.key.pub" -Raw | gh secret set TAURI_UPDATER_PUBKEY       --repo DRFRrobin/pointo
# Seulement si vous avez choisi un mot de passe :
"VOTRE_MOT_DE_PASSE" | gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo DRFRrobin/pointo
```

Sans la CLI `gh` : Réglages du dépôt → Secrets and variables → Actions → New repository secret, avec le contenu des fichiers `pointo.key` et `pointo.key.pub`.

**Gardez une copie de `pointo.key` en lieu sûr** (jamais dans le dépôt). Si elle est perdue ou change, les applications déjà installées ne pourront plus se mettre à jour : il faudra réinstaller à la main.

## Après l'activation

- La première version construite avec les clés (la prochaine release) doit être **installée à la main** : les versions déjà installées n'ont pas encore le code de mise à jour.
- Ensuite, chaque nouvelle release (version qui change dans `Cargo.toml`) sera proposée automatiquement aux applications installées.
- Pour essayer : installez la version N, publiez la N+1, relancez Pointo : le bandeau « Pointo N+1 est disponible » apparaît.

## Pas encore fait

Canaux Stable / Bêta (tâche 1d.11 du plan) et signature de code Windows (SmartScreen).

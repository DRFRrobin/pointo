#!/usr/bin/env bash
# Fait pointer le canal Bêta sur la version publiée $1 (vX.Y.Z) : ses fichiers de mise à jour sont
# copiés dans la pré-version fixe « canal-beta », dont l'adresse ne change jamais.
# Ne recule jamais : une version plus ancienne que celle du canal est ignorée.
# Attend GH_TOKEN et GH_REPO dans l'environnement.
set -euo pipefail

tag="$1"
canal="canal-beta"
dossier="$(mktemp -d)"

gh release download "$tag" --dir "$dossier" --pattern latest.json --pattern latest-portable.json

if gh release view "$canal" >/dev/null 2>&1; then
  if gh release download "$canal" --dir "$dossier/actuel" --pattern latest.json 2>/dev/null; then
    actuelle="v$(jq -r .version "$dossier/actuel/latest.json" | sed 's/^v//')"
    if [ "$actuelle" != "$tag" ] && [ "$(printf '%s\n' "$actuelle" "$tag" | sort -V | tail -n1)" = "$actuelle" ]; then
      echo "Canal Bêta déjà sur $actuelle, plus récente que $tag : inchangé."
      exit 0
    fi
  fi
else
  # `--latest=false` et pré-version : jamais proposée par `releases/latest` (canal Stable).
  gh release create "$canal" --prerelease --latest=false --target "$(gh api "repos/$GH_REPO/commits/$tag" --jq .sha)" \
    --title "Canal Bêta (fichiers de mise à jour)" \
    --notes "Fichiers lus par Pointo quand le canal Bêta est choisi dans Paramètres › Mises à jour. Rien à télécharger ici : voir les versions numérotées."
fi

gh release upload "$canal" "$dossier/latest.json" "$dossier/latest-portable.json" --clobber
echo "Canal Bêta : $tag"

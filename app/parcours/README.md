# Parcours automatiques

Les parcours principaux de Pointo, joués dans un vrai navigateur : saisie, import d'un relevé,
rapprochement. Ils ouvrent l'interface de l'application Windows et cliquent comme un utilisateur.

Tauri est remplacé par `moteur-parcours`, un petit programme qui exécute les vraies commandes Rust
(`app/src-tauri/src`) sur un fichier de comptes en mémoire : les soldes, les doublons et les écarts
sont donc vraiment calculés. Chaque parcours a son propre fichier.

```
cd app && npm ci
cd parcours && npm ci
npx playwright install chromium
npm run moteur   # à refaire après une modification en Rust
npm test
```

Ajouter un parcours : un `test(...)` dans un fichier `*.parcours.js`, avec les aides de `pointo.js`
(`ouvrir`, `aller`, `saisir`, `ligne`, `solde`). Relevés de test, anonymisés :
`crates/pointo-import/tests/donnees`.

Ce qui n'est pas couvert : ce qui dépend de Windows (fenêtre, mises à jour, fichier sur le disque,
chiffrement), l'IA et la lecture des tickets.

-- Clés d'API des fournisseurs d'IA (Claude, Gemini, Groq, OpenRouter, autre service), une par
-- service (`nom` : `cle-api-claude`, `cle-api-gemini`…). Elles suivent le fichier : chiffrées
-- avec lui s'il est protégé. Volontairement hors de « annuler / rétablir » (aucun déclencheur :
-- la clé ne doit pas être recopiée dans `annuler_journal`) et hors de l'export complet.
CREATE TABLE cle_api (
    nom    TEXT PRIMARY KEY,
    valeur TEXT NOT NULL
);

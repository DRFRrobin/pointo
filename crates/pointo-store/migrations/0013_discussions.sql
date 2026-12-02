-- Discussions avec l'assistant (onglet « Questions ») : enregistrées dans le fichier de comptes
-- ouvert, pour être rouvertes plus tard. `historique` est la conversation au format du modèle
-- (JSON), `messages` ce que l'écran affiche (JSON : questions, réponses, actions et leur état).
-- Ces lignes n'entrent pas dans « annuler / rétablir » : une discussion n'est pas une donnée
-- comptable, et l'enregistrer ne doit pas effacer ce qui peut être rétabli.
CREATE TABLE discussion (
    id         INTEGER PRIMARY KEY,
    titre      TEXT    NOT NULL,
    cree_le    TEXT    NOT NULL DEFAULT (datetime('now', 'localtime')),
    modifie_le TEXT    NOT NULL DEFAULT (datetime('now', 'localtime')),
    historique TEXT    NOT NULL DEFAULT '[]',
    messages   TEXT    NOT NULL DEFAULT '[]'
);
CREATE INDEX discussion_recente ON discussion(modifie_le);

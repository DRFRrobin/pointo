-- Exemples pour l'IA (F-61) : tickets dont l'utilisateur a corrigé la lecture, renvoyés au
-- modèle comme modèles (commerçants, catégories). JSON d'un `TicketExtrait` (crate pointo-ia).
-- Données d'apprentissage, pas de comptabilité : pas d'annuler / rétablir sur cette table.
CREATE TABLE exemple_ia (
    id      INTEGER PRIMARY KEY,
    cree_le TEXT    NOT NULL DEFAULT (datetime('now')),
    ticket  TEXT    NOT NULL
);

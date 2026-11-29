-- Profils d'import CSV mémorisés (F-30) : le contenu est un ProfilCsv sérialisé en JSON.
CREATE TABLE profil_import (
    id     INTEGER PRIMARY KEY,
    nom    TEXT NOT NULL UNIQUE,
    profil TEXT NOT NULL
);

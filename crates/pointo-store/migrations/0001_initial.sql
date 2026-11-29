-- Schéma initial du fichier .pointo (cahier des charges § 10.2).
-- Montants : entiers en plus petite unité de la devise (centimes). Dates : texte ISO AAAA-MM-JJ.

CREATE TABLE parametre (
    cle    TEXT PRIMARY KEY,
    valeur TEXT NOT NULL
);

CREATE TABLE compte (
    id               INTEGER PRIMARY KEY,
    nom              TEXT    NOT NULL,
    type             TEXT    NOT NULL,
    banque           TEXT,
    numero           TEXT,
    devise           TEXT    NOT NULL DEFAULT 'EUR',
    solde_ouverture  INTEGER NOT NULL DEFAULT 0,
    date_ouverture   TEXT    NOT NULL,
    taux_interet_pb  INTEGER,
    plafond          INTEGER,
    compte_lie       INTEGER REFERENCES compte(id),
    jour_prelevement INTEGER,
    groupe           TEXT    NOT NULL,
    couleur          TEXT,
    notes            TEXT    NOT NULL DEFAULT '',
    ferme            INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE categorie (
    id        INTEGER PRIMARY KEY,
    parent_id INTEGER REFERENCES categorie(id),
    nom       TEXT NOT NULL,
    nature    TEXT NOT NULL CHECK (nature IN ('depense', 'revenu')),
    UNIQUE (parent_id, nom)
);

CREATE TABLE tiers (
    id                   INTEGER PRIMARY KEY,
    nom                  TEXT NOT NULL UNIQUE,
    categorie_par_defaut INTEGER REFERENCES categorie(id)
);

CREATE TABLE tiers_libelle (
    tiers_id INTEGER NOT NULL REFERENCES tiers(id) ON DELETE CASCADE,
    libelle  TEXT    NOT NULL,
    PRIMARY KEY (tiers_id, libelle)
);

CREATE TABLE regle (
    id        INTEGER PRIMARY KEY,
    champ     TEXT    NOT NULL,
    operateur TEXT    NOT NULL,
    valeur    TEXT    NOT NULL,
    categorie INTEGER REFERENCES categorie(id),
    tiers     INTEGER REFERENCES tiers(id),
    priorite  INTEGER NOT NULL DEFAULT 100
);

CREATE TABLE import (
    id           INTEGER PRIMARY KEY,
    date         TEXT    NOT NULL,
    fichier      TEXT    NOT NULL,
    empreinte    TEXT    NOT NULL,
    format       TEXT    NOT NULL,
    profil       TEXT,
    nb_creees    INTEGER NOT NULL DEFAULT 0,
    nb_fusionnees INTEGER NOT NULL DEFAULT 0,
    nb_ignorees  INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX import_empreinte ON import(empreinte);

CREATE TABLE echeance (
    id                 INTEGER PRIMARY KEY,
    compte_id          INTEGER NOT NULL REFERENCES compte(id),
    compte_destination INTEGER REFERENCES compte(id),
    tiers_id           INTEGER REFERENCES tiers(id),
    categorie_id       INTEGER REFERENCES categorie(id),
    montant            INTEGER NOT NULL,
    memo               TEXT    NOT NULL DEFAULT '',
    periode            TEXT    NOT NULL CHECK (periode IN ('jours', 'semaines', 'mois')),
    intervalle         INTEGER NOT NULL CHECK (intervalle >= 1),
    jour               TEXT    NOT NULL, -- JourEcheance sérialisé en JSON
    date_debut         TEXT    NOT NULL,
    date_fin           TEXT,
    nb_occurrences     INTEGER,
    mode               TEXT    NOT NULL CHECK (mode IN ('automatique', 'rappel')),
    report_jour_ouvre  INTEGER NOT NULL DEFAULT 0,
    prochaine_date     TEXT
);

CREATE TABLE rapprochement (
    id            INTEGER PRIMARY KEY,
    compte_id     INTEGER NOT NULL REFERENCES compte(id),
    date_releve   TEXT    NOT NULL,
    solde_debut   INTEGER NOT NULL,
    solde_fin     INTEGER NOT NULL,
    date_cloture  TEXT,
    ajustement_id INTEGER -- référence vers operation(id), posée après création
);

CREATE TABLE virement (
    id                  INTEGER PRIMARY KEY,
    operation_sortie_id INTEGER NOT NULL,
    operation_entree_id INTEGER NOT NULL
);

CREATE TABLE operation (
    id               INTEGER PRIMARY KEY,
    compte_id        INTEGER NOT NULL REFERENCES compte(id),
    date             TEXT    NOT NULL,
    date_valeur      TEXT,
    tiers_id         INTEGER REFERENCES tiers(id),
    montant          INTEGER NOT NULL,
    devise_origine   TEXT,
    montant_origine  INTEGER,
    taux_micro       INTEGER,
    moyen_paiement   TEXT,
    numero           TEXT,
    memo             TEXT    NOT NULL DEFAULT '',
    categorie_id     INTEGER REFERENCES categorie(id),
    etat             TEXT    NOT NULL DEFAULT 'non_pointe'
                     CHECK (etat IN ('non_pointe', 'pointe', 'rapproche')),
    rapprochement_id INTEGER REFERENCES rapprochement(id),
    virement_id      INTEGER REFERENCES virement(id),
    echeance_id      INTEGER REFERENCES echeance(id),
    import_id        INTEGER REFERENCES import(id),
    id_bancaire      TEXT,
    libelle_bancaire TEXT
);
CREATE INDEX operation_compte_date ON operation(compte_id, date);
CREATE UNIQUE INDEX operation_id_bancaire ON operation(compte_id, id_bancaire)
    WHERE id_bancaire IS NOT NULL;

CREATE TABLE ligne_ventilation (
    id           INTEGER PRIMARY KEY,
    operation_id INTEGER NOT NULL REFERENCES operation(id) ON DELETE CASCADE,
    categorie_id INTEGER NOT NULL REFERENCES categorie(id),
    montant      INTEGER NOT NULL,
    memo         TEXT    NOT NULL DEFAULT '',
    article      TEXT
);

CREATE TABLE piece_jointe (
    id               INTEGER PRIMARY KEY,
    operation_id     INTEGER REFERENCES operation(id) ON DELETE CASCADE,
    nom              TEXT NOT NULL,
    type_mime        TEXT NOT NULL,
    contenu          BLOB NOT NULL, -- photo compressée (~300 Ko) stockée dans le fichier
    empreinte        TEXT NOT NULL,
    donnees_ia_brutes TEXT
);

CREATE TABLE taux_change (
    devise     TEXT    NOT NULL,
    date       TEXT    NOT NULL,
    taux_micro INTEGER NOT NULL, -- 1 unité de la devise = taux_micro / 1 000 000 de la devise de référence
    PRIMARY KEY (devise, date)
);

CREATE TABLE journal (
    id     INTEGER PRIMARY KEY,
    date   TEXT NOT NULL,
    action TEXT NOT NULL,
    objet  TEXT NOT NULL,
    avant  TEXT,
    apres  TEXT
);

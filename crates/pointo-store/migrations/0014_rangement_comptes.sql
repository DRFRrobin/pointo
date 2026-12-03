-- Rangement des comptes dans la barre latérale (Gérer › Comptes).
-- `rubrique_compte` : les catégories de comptes choisies par l'utilisateur (« Comptes courants »,
-- « Épargne », « Cartes »…), dans l'ordre `position`. `groupe` (facultatif) est le groupe
-- d'origine (`courants`, `epargne`…) : un nouveau compte de ce groupe y est rangé.
-- `compte_rangement` : la catégorie de chaque compte et sa place dans la catégorie (ordre
-- manuel). Un compte sans ligne ici est rangé dans la catégorie de son groupe.
-- Le mode de tri de la barre latérale est dans `parametre` (`tri_comptes`).
CREATE TABLE rubrique_compte (
    id       INTEGER PRIMARY KEY,
    nom      TEXT    NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    groupe   TEXT
);

CREATE TABLE compte_rangement (
    compte_id   INTEGER PRIMARY KEY REFERENCES compte(id) ON DELETE CASCADE,
    rubrique_id INTEGER NOT NULL REFERENCES rubrique_compte(id),
    position    INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX compte_rangement_rubrique ON compte_rangement (rubrique_id, position);

-- Catégories par défaut : celles qu'affichait la barre latérale jusqu'ici, dans le même ordre ;
-- chaque compte existant garde sa catégorie, rangé par nom comme avant.
INSERT INTO rubrique_compte (id, nom, position, groupe) VALUES
    (1, 'Comptes courants', 0, 'courants'),
    (2, 'Épargne', 1, 'epargne'),
    (3, 'Placements', 2, 'placements'),
    (4, 'Crédits', 3, 'credits'),
    (5, 'Biens', 4, 'biens');

INSERT INTO compte_rangement (compte_id, rubrique_id, position)
SELECT c.id, r.id, ROW_NUMBER() OVER (PARTITION BY r.id ORDER BY c.nom, c.id) - 1
FROM compte c JOIN rubrique_compte r ON r.groupe = c.groupe;

INSERT OR IGNORE INTO parametre (cle, valeur) VALUES ('tri_comptes', 'manuel');

-- Tout s'annule comme le reste (Ctrl+Z).
CREATE TRIGGER annuler_rubrique_compte_ins AFTER INSERT ON rubrique_compte BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM rubrique_compte WHERE id = ' || quote(NEW.id) || '');
END;

CREATE TRIGGER annuler_rubrique_compte_del AFTER DELETE ON rubrique_compte BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO rubrique_compte (id, nom, position, groupe) VALUES (' || quote(OLD.id) || ',' || quote(OLD.nom) || ',' || quote(OLD.position) || ',' || quote(OLD.groupe) || ')');
END;

CREATE TRIGGER annuler_rubrique_compte_upd AFTER UPDATE ON rubrique_compte BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE rubrique_compte SET id = ' || quote(OLD.id) || ', nom = ' || quote(OLD.nom) || ', position = ' || quote(OLD.position) || ', groupe = ' || quote(OLD.groupe) || ' WHERE id = ' || quote(OLD.id) || '');
END;

CREATE TRIGGER annuler_compte_rangement_ins AFTER INSERT ON compte_rangement BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM compte_rangement WHERE compte_id = ' || quote(NEW.compte_id) || '');
END;

CREATE TRIGGER annuler_compte_rangement_del AFTER DELETE ON compte_rangement BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO compte_rangement (compte_id, rubrique_id, position) VALUES (' || quote(OLD.compte_id) || ',' || quote(OLD.rubrique_id) || ',' || quote(OLD.position) || ')');
END;

CREATE TRIGGER annuler_compte_rangement_upd AFTER UPDATE ON compte_rangement BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE compte_rangement SET compte_id = ' || quote(OLD.compte_id) || ', rubrique_id = ' || quote(OLD.rubrique_id) || ', position = ' || quote(OLD.position) || ' WHERE compte_id = ' || quote(OLD.compte_id) || '');
END;

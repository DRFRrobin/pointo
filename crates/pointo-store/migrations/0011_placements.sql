-- Placements titre par titre (étape 3, tâche 3.10).
-- `titre` : un titre (action, fonds…), ISIN facultatif.
-- `cours_titre` : cours saisis à la main, prix d'une part en centimes, un par jour.
-- `mouvement_titre` : achat, vente ou dividende d'un compte de placement. `quantite` en
-- dix-millièmes de part (0 pour un dividende) ; `montant` en centimes, positif (payé frais
-- compris pour un achat, reçu net pour une vente ou un dividende). L'argent passe par
-- l'opération `operation_id` du même compte.
CREATE TABLE titre (
    id   INTEGER PRIMARY KEY,
    nom  TEXT NOT NULL,
    isin TEXT
);

CREATE TABLE cours_titre (
    titre_id INTEGER NOT NULL REFERENCES titre(id) ON DELETE CASCADE,
    date     TEXT    NOT NULL,
    prix     INTEGER NOT NULL CHECK (prix >= 0),
    PRIMARY KEY (titre_id, date)
);

CREATE TABLE mouvement_titre (
    id           INTEGER PRIMARY KEY,
    compte_id    INTEGER NOT NULL REFERENCES compte(id) ON DELETE CASCADE,
    titre_id     INTEGER NOT NULL REFERENCES titre(id),
    date         TEXT    NOT NULL,
    nature       TEXT    NOT NULL CHECK (nature IN ('achat', 'vente', 'dividende')),
    quantite     INTEGER NOT NULL CHECK (quantite >= 0),
    montant      INTEGER NOT NULL CHECK (montant >= 0),
    operation_id INTEGER REFERENCES operation(id) ON DELETE SET NULL
);
CREATE INDEX mouvement_titre_compte ON mouvement_titre (compte_id, date);
CREATE INDEX mouvement_titre_operation ON mouvement_titre (operation_id);

-- Tout s'annule comme le reste (Ctrl+Z).
CREATE TRIGGER annuler_titre_ins AFTER INSERT ON titre BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM titre WHERE id = ' || quote(NEW.id) || '');
END;

CREATE TRIGGER annuler_titre_del AFTER DELETE ON titre BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO titre (id, nom, isin) VALUES (' || quote(OLD.id) || ',' || quote(OLD.nom) || ',' || quote(OLD.isin) || ')');
END;

CREATE TRIGGER annuler_titre_upd AFTER UPDATE ON titre BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE titre SET id = ' || quote(OLD.id) || ', nom = ' || quote(OLD.nom) || ', isin = ' || quote(OLD.isin) || ' WHERE id = ' || quote(OLD.id) || '');
END;

CREATE TRIGGER annuler_cours_titre_ins AFTER INSERT ON cours_titre BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM cours_titre WHERE titre_id = ' || quote(NEW.titre_id) || ' AND date = ' || quote(NEW.date) || '');
END;

CREATE TRIGGER annuler_cours_titre_del AFTER DELETE ON cours_titre BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO cours_titre (titre_id, date, prix) VALUES (' || quote(OLD.titre_id) || ',' || quote(OLD.date) || ',' || quote(OLD.prix) || ')');
END;

CREATE TRIGGER annuler_cours_titre_upd AFTER UPDATE ON cours_titre BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE cours_titre SET titre_id = ' || quote(OLD.titre_id) || ', date = ' || quote(OLD.date) || ', prix = ' || quote(OLD.prix) || ' WHERE titre_id = ' || quote(OLD.titre_id) || ' AND date = ' || quote(OLD.date) || '');
END;

CREATE TRIGGER annuler_mouvement_titre_ins AFTER INSERT ON mouvement_titre BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM mouvement_titre WHERE id = ' || quote(NEW.id) || '');
END;

CREATE TRIGGER annuler_mouvement_titre_del AFTER DELETE ON mouvement_titre BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO mouvement_titre (id, compte_id, titre_id, date, nature, quantite, montant, operation_id) VALUES (' || quote(OLD.id) || ',' || quote(OLD.compte_id) || ',' || quote(OLD.titre_id) || ',' || quote(OLD.date) || ',' || quote(OLD.nature) || ',' || quote(OLD.quantite) || ',' || quote(OLD.montant) || ',' || quote(OLD.operation_id) || ')');
END;

CREATE TRIGGER annuler_mouvement_titre_upd AFTER UPDATE ON mouvement_titre BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE mouvement_titre SET id = ' || quote(OLD.id) || ', compte_id = ' || quote(OLD.compte_id) || ', titre_id = ' || quote(OLD.titre_id) || ', date = ' || quote(OLD.date) || ', nature = ' || quote(OLD.nature) || ', quantite = ' || quote(OLD.quantite) || ', montant = ' || quote(OLD.montant) || ', operation_id = ' || quote(OLD.operation_id) || ' WHERE id = ' || quote(OLD.id) || '');
END;

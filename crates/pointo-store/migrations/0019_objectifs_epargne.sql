-- Objectifs d'épargne : un montant à atteindre sur un compte, à une date. La progression est le
-- solde actuel du compte : un seul objectif par compte, pour ne pas compter deux fois le même argent.
CREATE TABLE objectif_epargne (
    id         INTEGER PRIMARY KEY,
    nom        TEXT    NOT NULL,
    compte_id  INTEGER NOT NULL UNIQUE REFERENCES compte(id) ON DELETE CASCADE,
    montant    INTEGER NOT NULL CHECK (montant > 0),
    date_cible TEXT    NOT NULL
);

CREATE TRIGGER annuler_objectif_epargne_ins AFTER INSERT ON objectif_epargne BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM objectif_epargne WHERE id = ' || quote(NEW.id) || '');
END;

CREATE TRIGGER annuler_objectif_epargne_del AFTER DELETE ON objectif_epargne BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO objectif_epargne (id, nom, compte_id, montant, date_cible) VALUES (' || quote(OLD.id) || ',' || quote(OLD.nom) || ',' || quote(OLD.compte_id) || ',' || quote(OLD.montant) || ',' || quote(OLD.date_cible) || ')');
END;

CREATE TRIGGER annuler_objectif_epargne_upd AFTER UPDATE ON objectif_epargne BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE objectif_epargne SET id = ' || quote(OLD.id) || ', nom = ' || quote(OLD.nom) || ', compte_id = ' || quote(OLD.compte_id) || ', montant = ' || quote(OLD.montant) || ', date_cible = ' || quote(OLD.date_cible) || ' WHERE id = ' || quote(OLD.id) || '');
END;

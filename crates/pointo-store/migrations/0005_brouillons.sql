-- Boîte « À valider » (F-64, F-65) : opérations proposées par un assistant (serveur MCP), en
-- attente de la décision de l'utilisateur. Rien n'entre au registre sans validation.
-- `ventilation` : JSON [{"categorie_id":…, "centimes":…, "memo":…}].
CREATE TABLE brouillon (
    id           INTEGER PRIMARY KEY,
    cree_le      TEXT    NOT NULL DEFAULT (datetime('now')),
    source       TEXT    NOT NULL,
    compte_id    INTEGER NOT NULL REFERENCES compte(id) ON DELETE CASCADE,
    date         TEXT    NOT NULL,
    montant      INTEGER NOT NULL,
    tiers        TEXT,
    categorie_id INTEGER REFERENCES categorie(id) ON DELETE SET NULL,
    memo         TEXT    NOT NULL DEFAULT '',
    ventilation  TEXT    NOT NULL DEFAULT '[]'
);

-- Valider ou rejeter un brouillon s'annule comme le reste (Ctrl+Z).
CREATE TRIGGER annuler_brouillon_ins AFTER INSERT ON brouillon BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM brouillon WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_brouillon_del AFTER DELETE ON brouillon BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO brouillon (id, cree_le, source, compte_id, date, montant, tiers, categorie_id, memo, ventilation) VALUES (' || quote(OLD.id) || ',' || quote(OLD.cree_le) || ',' || quote(OLD.source) || ',' || quote(OLD.compte_id) || ',' || quote(OLD.date) || ',' || quote(OLD.montant) || ',' || quote(OLD.tiers) || ',' || quote(OLD.categorie_id) || ',' || quote(OLD.memo) || ',' || quote(OLD.ventilation) || ')');
END;

CREATE TRIGGER annuler_brouillon_upd AFTER UPDATE ON brouillon BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE brouillon SET ' || 'id = ' || quote(OLD.id) || ', cree_le = ' || quote(OLD.cree_le) || ', source = ' || quote(OLD.source) || ', compte_id = ' || quote(OLD.compte_id) || ', date = ' || quote(OLD.date) || ', montant = ' || quote(OLD.montant) || ', tiers = ' || quote(OLD.tiers) || ', categorie_id = ' || quote(OLD.categorie_id) || ', memo = ' || quote(OLD.memo) || ', ventilation = ' || quote(OLD.ventilation) || ' WHERE id = ' || OLD.id);
END;

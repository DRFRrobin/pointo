-- Règles sur le montant et le compte (F-20). Bornes en centimes, comparées au montant sans son
-- signe ; NULL = pas de condition. Une règle propre à un compte disparaît avec lui : sans son
-- compte, elle s'appliquerait à tous les autres.
ALTER TABLE regle ADD COLUMN montant_min INTEGER;
ALTER TABLE regle ADD COLUMN montant_max INTEGER;
ALTER TABLE regle ADD COLUMN compte INTEGER REFERENCES compte(id) ON DELETE CASCADE;

DROP TRIGGER IF EXISTS annuler_regle_del;
DROP TRIGGER IF EXISTS annuler_regle_upd;

CREATE TRIGGER annuler_regle_del AFTER DELETE ON regle BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO regle (id, champ, operateur, valeur, categorie, tiers, priorite, montant_min, montant_max, compte) VALUES (' || quote(OLD.id) || ',' || quote(OLD.champ) || ',' || quote(OLD.operateur) || ',' || quote(OLD.valeur) || ',' || quote(OLD.categorie) || ',' || quote(OLD.tiers) || ',' || quote(OLD.priorite) || ',' || quote(OLD.montant_min) || ',' || quote(OLD.montant_max) || ',' || quote(OLD.compte) || ')');
END;

CREATE TRIGGER annuler_regle_upd AFTER UPDATE ON regle BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE regle SET ' || 'id = ' || quote(OLD.id) || ', champ = ' || quote(OLD.champ) || ', operateur = ' || quote(OLD.operateur) || ', valeur = ' || quote(OLD.valeur) || ', categorie = ' || quote(OLD.categorie) || ', tiers = ' || quote(OLD.tiers) || ', priorite = ' || quote(OLD.priorite) || ', montant_min = ' || quote(OLD.montant_min) || ', montant_max = ' || quote(OLD.montant_max) || ', compte = ' || quote(OLD.compte) || ' WHERE id = ' || OLD.id);
END;

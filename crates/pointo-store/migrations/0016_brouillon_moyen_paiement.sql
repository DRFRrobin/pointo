-- Mode de paiement d'une opération proposée par un assistant (boîte « À valider ») :
-- `carte`, `prelevement`, `virement`, `cheque`, `especes` ou `tip`, comme `operation.moyen_paiement`.
ALTER TABLE brouillon ADD COLUMN moyen_paiement TEXT;

DROP TRIGGER IF EXISTS annuler_brouillon_del;
DROP TRIGGER IF EXISTS annuler_brouillon_upd;

CREATE TRIGGER annuler_brouillon_del AFTER DELETE ON brouillon BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO brouillon (id, cree_le, source, compte_id, date, montant, tiers, categorie_id, memo, ventilation, moyen_paiement) VALUES (' || quote(OLD.id) || ',' || quote(OLD.cree_le) || ',' || quote(OLD.source) || ',' || quote(OLD.compte_id) || ',' || quote(OLD.date) || ',' || quote(OLD.montant) || ',' || quote(OLD.tiers) || ',' || quote(OLD.categorie_id) || ',' || quote(OLD.memo) || ',' || quote(OLD.ventilation) || ',' || quote(OLD.moyen_paiement) || ')');
END;

CREATE TRIGGER annuler_brouillon_upd AFTER UPDATE ON brouillon BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE brouillon SET ' || 'id = ' || quote(OLD.id) || ', cree_le = ' || quote(OLD.cree_le) || ', source = ' || quote(OLD.source) || ', compte_id = ' || quote(OLD.compte_id) || ', date = ' || quote(OLD.date) || ', montant = ' || quote(OLD.montant) || ', tiers = ' || quote(OLD.tiers) || ', categorie_id = ' || quote(OLD.categorie_id) || ', memo = ' || quote(OLD.memo) || ', ventilation = ' || quote(OLD.ventilation) || ', moyen_paiement = ' || quote(OLD.moyen_paiement) || ' WHERE id = ' || OLD.id);
END;

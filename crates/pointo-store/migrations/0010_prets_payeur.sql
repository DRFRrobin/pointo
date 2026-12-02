-- Mensualités des prêts inscrites par Pointo (tâche 3.9) : chaque échéance devient, à sa date,
-- une opération ventilée sur le compte qui paie (intérêts, assurance, capital → compte de prêt).
-- `compte_payeur` : compte d'où part la mensualité (NULL : rien n'est inscrit).
-- `inscription_auto` : 1 quand Pointo inscrit lui-même chaque échéance à sa date.
-- `generees` compte alors les échéances déjà inscrites (ou déjà dans les comptes).
ALTER TABLE pret ADD COLUMN compte_payeur INTEGER REFERENCES compte(id) ON DELETE SET NULL;
ALTER TABLE pret ADD COLUMN inscription_auto INTEGER NOT NULL DEFAULT 0;

DROP TRIGGER annuler_pret_del;
DROP TRIGGER annuler_pret_upd;

CREATE TRIGGER annuler_pret_del AFTER DELETE ON pret BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO pret (compte_id, capital, taux_pb, duree_mois, assurance_mode, assurance_valeur, premiere_echeance, generees, compte_payeur, inscription_auto) VALUES (' || quote(OLD.compte_id) || ',' || quote(OLD.capital) || ',' || quote(OLD.taux_pb) || ',' || quote(OLD.duree_mois) || ',' || quote(OLD.assurance_mode) || ',' || quote(OLD.assurance_valeur) || ',' || quote(OLD.premiere_echeance) || ',' || quote(OLD.generees) || ',' || quote(OLD.compte_payeur) || ',' || quote(OLD.inscription_auto) || ')');
END;

CREATE TRIGGER annuler_pret_upd AFTER UPDATE ON pret BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE pret SET capital = ' || quote(OLD.capital) || ', taux_pb = ' || quote(OLD.taux_pb) || ', duree_mois = ' || quote(OLD.duree_mois) || ', assurance_mode = ' || quote(OLD.assurance_mode) || ', assurance_valeur = ' || quote(OLD.assurance_valeur) || ', premiere_echeance = ' || quote(OLD.premiere_echeance) || ', generees = ' || quote(OLD.generees) || ', compte_payeur = ' || quote(OLD.compte_payeur) || ', inscription_auto = ' || quote(OLD.inscription_auto) || ' WHERE compte_id = ' || OLD.compte_id);
END;
